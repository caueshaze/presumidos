use super::*;
use serde_json::json;

fn document() -> serde_json::Value {
    json!({"format":"presumidos.bulk-import","schemaVersion":1,
        "event":{"key":"awards-2027","name":"Prêmios","year":2027,"lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-01T00:00:00Z"},
        "artists":[{"key":"one","name":"Artista","imageUrl":null}],
        "categories":[{"key":"song","name":"Música","options":[{"key":"a","name":"A","artists":[{"key":"one","roles":["primary","composer"]}]},{"key":"b","name":"B"}]}]})
}
#[test]
fn missing_null_and_empty_are_distinct_and_round_trip() {
    let parsed = parse_and_validate(&document().to_string(), &Limits::default()).unwrap();
    assert_eq!(parsed.artists[0].image_url, Field::Null);
    let Field::Value(options) = &parsed.categories[0].options else {
        panic!("options")
    };
    assert_eq!(options[0].image_url, Field::Missing);
    assert!(matches!(options[1].artists, Field::Missing));
    let mut v = document();
    v["categories"][0]["options"][1]["artists"] = json!([]);
    let parsed = parse_and_validate(&v.to_string(), &Limits::default()).unwrap();
    let Field::Value(options) = &parsed.categories[0].options else {
        panic!("options")
    };
    assert!(matches!(&options[1].artists,Field::Value(v) if v.is_empty()));
    assert!(serde_json::to_value(parsed).unwrap()["artists"][0]["imageUrl"].is_null());
}
#[test]
fn rejects_invalid_roles_duplicates_null_names_and_limits() {
    let limits = Limits::default();
    let mut v = document();
    v["categories"][0]["options"][0]["artists"][0]["roles"] = json!(["primary", "primary"]);
    assert!(parse_and_validate(&v.to_string(), &limits).is_err());
    let mut v = document();
    v["categories"][0]["options"][1]["key"] = json!("a");
    assert!(parse_and_validate(&v.to_string(), &limits).is_err());
    let mut v = document();
    v["event"]["name"] = serde_json::Value::Null;
    assert!(parse_and_validate(&v.to_string(), &limits).is_err());
    let mut v = document();
    v["event"]["imageUrl"] = json!("file:///secret");
    assert!(parse_and_validate(&v.to_string(), &limits).is_err());
    let short = Limits {
        bytes: 10,
        ..limits.clone()
    };
    assert!(parse_and_validate(&document().to_string(), &short).is_err());
    let shallow = Limits { depth: 2, ..limits };
    assert!(parse_and_validate(&document().to_string(), &shallow).is_err());
}
#[tokio::test]
async fn migrations_keep_identity_scopes_and_enforce_plan_ownership() {
    let db = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
    sqlx::raw_sql("PRAGMA foreign_keys=ON; CREATE TABLE events(id TEXT PRIMARY KEY); CREATE TABLE artists(id TEXT PRIMARY KEY); CREATE TABLE users(id TEXT PRIMARY KEY); INSERT INTO events VALUES('e'); INSERT INTO artists VALUES('a'); INSERT INTO users VALUES('u');") .execute(&db).await.unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0046_bulk_imports.sql"))
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO import_category_keys VALUES('e','category','category')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO import_option_keys VALUES('e','category','option','option')")
        .execute(&db)
        .await
        .unwrap();
    assert!(
        sqlx::query("INSERT INTO import_option_keys VALUES('e','category','other','option')")
            .execute(&db)
            .await
            .is_err()
    );
    assert!(sqlx::query("INSERT INTO import_plans(id,actor_user_id,payload_json,decisions_json,mode,event_key,target_slug,state_token,expires_at) VALUES('p','missing','{}','{}','merge','key','slug','x','2099-01-01')").execute(&db).await.is_err());
}

#[test]
fn projection_respects_modes_and_preserves_tri_state_fields() {
    let source = parse_and_validate(&document().to_string(), &Limits::default()).unwrap();
    let mut resolved = std::collections::HashMap::new();
    resolved.insert(
        "one".to_string(),
        crate::custom_event_manifest::ManifestArtist {
            id: "11111111-1111-4111-8111-111111111111".into(),
            name: "Artista".into(),
            kind: "person".into(),
            external_reference: None,
            image_url: None,
            image_asset: None,
        },
    );
    let initial = project(&source, None, "awards-2027", &resolved, ImportMode::Merge)
        .unwrap()
        .manifest;
    assert_eq!(initial.items[0].options.len(), 2);
    let mut next = document();
    next["categories"][0]["name"] = json!("Outra categoria");
    next["categories"][0]["options"][0]["name"] = json!("Renomeado");
    next["categories"][0]["options"][0]["artists"] = json!([]);
    next["categories"][0]["options"]
        .as_array_mut()
        .unwrap()
        .push(json!({"key":"c","name":"C"}));
    let next = parse_and_validate(&next.to_string(), &Limits::default()).unwrap();
    let created = project(
        &next,
        Some(initial.clone()),
        "awards-2027",
        &resolved,
        ImportMode::CreateOnly,
    )
    .unwrap()
    .manifest;
    assert_eq!(created.items[0].title, "Música");
    assert_eq!(created.items[0].options[0].label, "A");
    assert_eq!(
        crate::custom_event_manifest::option_participants(&created.items[0].options[0]).len(),
        1
    );
    assert_eq!(created.items[0].options.len(), 3);
    let merged = project(
        &next,
        Some(initial),
        "awards-2027",
        &resolved,
        ImportMode::Merge,
    )
    .unwrap()
    .manifest;
    assert_eq!(merged.items[0].title, "Outra categoria");
    assert_eq!(merged.items[0].options[0].label, "Renomeado");
    assert!(
        crate::custom_event_manifest::option_participants(&merged.items[0].options[0]).is_empty()
    );
    assert_eq!(merged.items[0].options.len(), 3);
}

#[tokio::test]
async fn reconcile_keeps_item_and_option_ids_when_reordering() {
    crate::http_tests::test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let actor = crate::http_tests::seed_user(
        &format!("bulk-{suffix}"),
        &format!("bulk-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let (token, csrf) = crate::http_tests::seed_session(&actor).await;
    let event =
        crate::custom_events::create(token.clone(), "Bulk teste".into(), None, None, csrf.clone())
            .await
            .unwrap();
    let item = crate::custom_events::add_item(
        token.clone(),
        event.id.clone(),
        "Categoria".into(),
        "2099-01-01T00:00:00Z".into(),
        "2099-01-02T00:00:00Z".into(),
        csrf.clone(),
    )
    .await
    .unwrap();
    let a = crate::custom_events::add_option(
        token.clone(),
        event.id.clone(),
        item.clone(),
        "A".into(),
        csrf.clone(),
    )
    .await
    .unwrap();
    let b =
        crate::custom_events::add_option(token, event.id.clone(), item.clone(), "B".into(), csrf)
            .await
            .unwrap();
    let version: (String,) =
        sqlx::query_as("SELECT id FROM event_versions WHERE event_id=?1 AND state='working'")
            .bind(&event.id)
            .fetch_one(crate::db::pool())
            .await
            .unwrap();
    let current = crate::custom_event_manifest::export_for_working_event(&event.id)
        .await
        .unwrap()
        .0;
    let category_key = &current.items[0].external_key;
    let a_key = &current.items[0].options[0].external_key;
    let b_key = &current.items[0].options[1].external_key;
    let source=json!({"format":"presumidos.bulk-import","schemaVersion":1,"event":{"key":"bulk","lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-02T00:00:00Z"},"categories":[{"key":category_key,"options":[{"key":b_key,"name":"B alterado"},{"key":a_key}]}]}).to_string();
    let source = parse_and_validate(&source, &Limits::default()).unwrap();
    let desired = project(
        &source,
        Some(current.clone()),
        &event.slug,
        &std::collections::HashMap::new(),
        ImportMode::Merge,
    )
    .unwrap()
    .manifest;
    let mut tx = crate::db::pool()
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    reconcile(&mut tx, &event.id, &version.0, &current, &desired)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let rows:Vec<(String,String,i64)>=sqlx::query_as("SELECT id,label,sort_order FROM custom_question_options WHERE item_id=?1 ORDER BY sort_order").bind(&item).fetch_all(crate::db::pool()).await.unwrap();
    assert_eq!(rows, vec![(b, "B alterado".into(), 0), (a, "A".into(), 1)]);
}

#[tokio::test]
async fn catalogue_resolution_requires_explicit_identity_and_conflict_choices() {
    crate::http_tests::test_server().await;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO catalog_entities(id,name,image_url) VALUES(?1,'Artista','https://example.test/old.png')").bind(&id).execute(crate::db::pool()).await.unwrap();
    let mut v = document();
    v["artists"][0]["imageUrl"] = json!("https://example.test/new.png");
    let source = parse_and_validate(&v.to_string(), &Limits::default()).unwrap();
    let mut conn = crate::db::pool().acquire().await.unwrap();
    let unresolved = resolve_artists(&mut conn, &source, ImportMode::Merge, &Decisions::default())
        .await
        .unwrap();
    assert!(!unresolved.conflicts.is_empty());
    let mut decisions = Decisions::default();
    decisions.artists.insert(
        "one".into(),
        ArtistDecision {
            action: "link".into(),
            artist_id: Some(id.clone()),
            on_conflict: Some("keep".into()),
        },
    );
    let kept = resolve_artists(&mut conn, &source, ImportMode::Merge, &decisions)
        .await
        .unwrap();
    assert!(kept.conflicts.is_empty());
    assert_eq!(kept.artists["one"].id, id);
    assert_eq!(
        kept.artists["one"].image_url.as_deref(),
        Some("https://example.test/old.png")
    );
    decisions.artists.get_mut("one").unwrap().on_conflict = Some("accept".into());
    let accepted = resolve_artists(&mut conn, &source, ImportMode::Merge, &decisions)
        .await
        .unwrap();
    assert!(accepted.conflicts.is_empty());
    assert!(accepted.writes[0].update);
    assert_eq!(
        accepted.artists["one"].image_url.as_deref(),
        Some("https://example.test/new.png")
    );
}
