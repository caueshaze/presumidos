use super::*;
use serde_json::{json, Value};

fn manifest() -> Value {
    json!({"schemaVersion":3,"name":"Evento","slug":"evento","kind":"custom",
        "artists":[{"id":"11111111-1111-4111-8111-111111111111","name":"A"},{"id":"22222222-2222-4222-8222-222222222222","name":"B"}],
        "items":[{"externalKey":"cat","kind":"single_choice","title":"Categoria","lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-01T00:00:00Z","options":[{"externalKey":"a","label":"A","artistIds":["11111111-1111-4111-8111-111111111111","22222222-2222-4222-8222-222222222222"]},{"externalKey":"b","label":"B"}]}]})
}
fn parsed(v: &Value) -> CustomEventManifest {
    parse_and_validate(&v.to_string()).unwrap()
}

#[test]
fn roles_canonicalize_and_preserve_legacy_fingerprints() {
    let v3 = manifest();
    // Golden value from the v3 canonical representation and its SHA-256.
    assert_eq!(
        fingerprint(&parsed(&v3)).unwrap(),
        "116ba84c910880db9573ad4ed2047aaf5d7fa63a8055b1501911cf704f3a94ed"
    );
    let mut v4 = v3.clone();
    v4["schemaVersion"] = json!(4);
    let option = &mut v4["items"][0]["options"][0];
    option.as_object_mut().unwrap().remove("artistIds");
    option["artists"] = json!([{"artistId":"11111111-1111-4111-8111-111111111111","roles":[]},{"artistId":"22222222-2222-4222-8222-222222222222","roles":[]}]);
    assert_eq!(
        fingerprint(&parsed(&v3)).unwrap(),
        fingerprint(&parsed(&v4)).unwrap()
    );
    let mut no_links = v3.clone();
    no_links["artists"] = json!([]);
    no_links["items"][0]["options"][0]["artistIds"] = json!([]);
    assert_ne!(
        fingerprint(&parsed(&v3)).unwrap(),
        fingerprint(&parsed(&no_links)).unwrap()
    );
    assert_eq!(
        serde_json::from_str::<Value>(&canonical_json(&parsed(&v4)).unwrap()).unwrap()
            ["schemaVersion"],
        3
    );
    let mut roles = v4.clone();
    roles["items"][0]["options"][0]["artists"][0]["roles"] = json!(["composer", "primary"]);
    let fp = fingerprint(&parsed(&roles)).unwrap();
    assert_ne!(fp, fingerprint(&parsed(&v3)).unwrap());
    let mut reverse = roles.clone();
    reverse["items"][0]["options"][0]["artists"][0]["roles"] = json!(["primary", "composer"]);
    assert_eq!(fp, fingerprint(&parsed(&reverse)).unwrap());
    reverse["items"][0]["options"][0]["artists"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_ne!(fp, fingerprint(&parsed(&reverse)).unwrap());
    let mut other = v4.clone();
    other["items"][0]["title"] = json!("Outro título");
    assert_ne!(
        fingerprint(&parsed(&v3)).unwrap(),
        fingerprint(&parsed(&other)).unwrap()
    );
}

#[test]
fn roles_reject_ambiguous_duplicate_and_unknown_values() {
    let mut v = manifest();
    v["schemaVersion"] = json!(4);
    let option = &mut v["items"][0]["options"][0];
    option.as_object_mut().unwrap().remove("artistIds");
    option["artists"] = json!([{"artistId":"11111111-1111-4111-8111-111111111111","roles":["primary"]},{"artistId":"22222222-2222-4222-8222-222222222222","roles":[]}]);
    let mut bad = v.clone();
    bad["items"][0]["options"][0]["artistIds"] = json!([]);
    assert!(parse_and_validate(&bad.to_string()).is_err());
    bad = v.clone();
    bad["items"][0]["options"][0]["artists"][0]["roles"] = json!(["primary", "primary"]);
    assert!(parse_and_validate(&bad.to_string()).is_err());
    bad = v.clone();
    bad["items"][0]["options"][0]["artists"][0]["roles"] = json!(["unknown"]);
    assert!(parse_and_validate(&bad.to_string()).is_err());
    bad = v.clone();
    bad["items"][0]["options"][0]["artists"][1]["artistId"] =
        json!("11111111-1111-4111-8111-111111111111");
    assert!(parse_and_validate(&bad.to_string()).is_err());
    bad = v;
    bad["schemaVersion"] = json!(3);
    assert!(parse_and_validate(&bad.to_string()).is_err());
}

#[tokio::test]
async fn migration_preserves_existing_links_without_inventing_roles() {
    let db = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
    sqlx::raw_sql("PRAGMA foreign_keys=ON; CREATE TABLE option_artists(option_id TEXT NOT NULL,artist_id TEXT NOT NULL,sort_order INTEGER NOT NULL,PRIMARY KEY(option_id,artist_id)); INSERT INTO option_artists VALUES('option','a',0),('option','b',1);")
        .execute(&db).await.unwrap();
    sqlx::raw_sql(include_str!(
        "../../../migrations/0045_option_artist_roles.sql"
    ))
    .execute(&db)
    .await
    .unwrap();
    let links: Vec<(String, i64)> =
        sqlx::query_as("SELECT artist_id,sort_order FROM option_artists ORDER BY sort_order")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(links, vec![("a".into(), 0), ("b".into(), 1)]);
    let count: (i64,) = sqlx::query_as("SELECT count(*) FROM option_artist_roles")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count.0, 0);
    sqlx::query("INSERT INTO option_artist_roles VALUES('option','a','composer')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM option_artists WHERE option_id='option' AND artist_id='a'")
        .execute(&db)
        .await
        .unwrap();
    let count: (i64,) = sqlx::query_as("SELECT count(*) FROM option_artist_roles")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count.0, 0);
}
