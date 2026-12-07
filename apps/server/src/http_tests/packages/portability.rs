use super::*;
use crate::imports::{self, ApplyRequest, Decisions, ImportMode, PreviewRequest};

fn input() -> String {
    json!({"format":"presumidos.bulk-import","schemaVersion":1,"event":{"key":"grammy-2027","name":"Grammy 2027","lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-02T00:00:00Z"},"artists":[{"key":"artist-a","name":"Artista A"}],"categories":[{"key":"album","name":"Álbum","options":[{"key":"a","name":"Disco A","artists":[{"key":"artist-a","roles":["primary","composer"]}]},{"key":"b","name":"Disco B"}]}]}).to_string()
}
async fn bulk(actor: &str) -> imports::ApplyReport {
    let preview = imports::preview(
        PreviewRequest {
            content: input(),
            mode: ImportMode::Merge,
            decisions: Decisions::default(),
        },
        actor,
    )
    .await
    .unwrap();
    assert!(preview.conflicts.is_empty(), "{:?}", preview.conflicts);
    imports::apply(
        ApplyRequest {
            plan_id: preview.plan_id.unwrap(),
            state_token: preview.state_token.unwrap(),
            confirm_sync: false,
        },
        actor,
    )
    .await
    .unwrap()
}
async fn ids(
    event: &str,
) -> (
    Vec<(String, String)>,
    Vec<(String, String)>,
    Vec<(String, String)>,
) {
    let db = crate::db::pool();
    let items = sqlx::query_as(
        "SELECT external_key,id FROM prediction_items WHERE event_id=?1 ORDER BY external_key",
    )
    .bind(event)
    .fetch_all(db)
    .await
    .unwrap();
    let options = sqlx::query_as("SELECT o.external_key,o.id FROM custom_question_options o JOIN prediction_items i ON i.id=o.item_id WHERE i.event_id=?1 ORDER BY o.external_key").bind(event).fetch_all(db).await.unwrap();
    let artists = sqlx::query_as(
        "SELECT external_key,entity_id FROM import_entity_keys ORDER BY external_key",
    )
    .fetch_all(db)
    .await
    .unwrap();
    (items, options, artists)
}
#[tokio::test]
#[ignore = "usa processos e bancos SQLite isolados"]
async fn mapped_package_survives_transfer_and_bulk_reimport() {
    if let Ok(stage) = std::env::var("MAPPING_PACKAGE_STAGE") {
        let root = PathBuf::from(std::env::var("MAPPING_PACKAGE_ROOT").unwrap());
        package_smoke_env(
            &root.join(format!("{stage}.db")),
            &root.join(format!("{stage}-assets")),
        );
        crate::db::init().await;
        let actor = seed_user(
            &format!("admin-{stage}"),
            &format!("{stage}@example.test"),
            "Senha-forte-123",
            true,
        )
        .await;
        if stage == "source" {
            let applied = bulk(&actor).await;
            // External aliases need not match the logical keys stored in the version.
            sqlx::query("UPDATE import_category_keys SET item_key='album-local' WHERE event_id=?1 AND external_key='album'").bind(&applied.event_id).execute(crate::db::pool()).await.unwrap();
            sqlx::query("UPDATE prediction_items SET external_key='album-local' WHERE event_id=?1 AND external_key='album'").bind(&applied.event_id).execute(crate::db::pool()).await.unwrap();
            sqlx::query("UPDATE import_option_keys SET option_key='option-local' WHERE event_id=?1 AND external_key='a'").bind(&applied.event_id).execute(crate::db::pool()).await.unwrap();
            sqlx::query("UPDATE custom_question_options SET external_key='option-local' WHERE external_key='a' AND item_id IN (SELECT id FROM prediction_items WHERE event_id=?1)").bind(&applied.event_id).execute(crate::db::pool()).await.unwrap();
            let package = crate::event_package::export_working(&applied.event_id)
                .await
                .unwrap();
            let parsed = crate::event_package::parse(&package).unwrap();
            let mapping = parsed.mappings.unwrap();
            assert_eq!(
                (
                    mapping.events.len(),
                    mapping.categories.len(),
                    mapping.options.len(),
                    mapping.artists.len()
                ),
                (1, 1, 2, 1)
            );
            fs::write(root.join("event.zip"), package).unwrap();
        } else if stage == "destination" {
            let package = fs::read(root.join("event.zip")).unwrap();
            let p = crate::event_package::preview(&package).await.unwrap();
            let imported =
                crate::event_package::apply(&package, &p.manifest.base_fingerprint, &actor)
                    .await
                    .unwrap();
            let event = imported.result.event_id.unwrap();
            let before = ids(&event).await;
            let reapplied = bulk(&actor).await;
            assert_eq!(event, reapplied.event_id);
            assert_eq!(before, ids(&event).await);
            assert_eq!(before.0.len(), 1);
            assert_eq!(before.1.len(), 2);
            assert_eq!(before.2.len(), 1);
            let count: (i64,) =
                sqlx::query_as("SELECT COUNT(*) FROM events WHERE slug='grammy-2027'")
                    .fetch_one(crate::db::pool())
                    .await
                    .unwrap();
            assert_eq!(count.0, 1);
            // A logical key can differ from the external key after a transfer.
            sqlx::query("UPDATE import_category_keys SET item_key='album-local-2' WHERE event_id=?1 AND external_key='album'").bind(&event).execute(crate::db::pool()).await.unwrap();
            sqlx::query("UPDATE prediction_items SET external_key='album-local-2' WHERE event_id=?1 AND external_key='album-local'").bind(&event).execute(crate::db::pool()).await.unwrap();
            sqlx::query("UPDATE import_option_keys SET option_key='option-local-2' WHERE event_id=?1 AND external_key='a'").bind(&event).execute(crate::db::pool()).await.unwrap();
            sqlx::query("UPDATE custom_question_options SET external_key='option-local-2' WHERE external_key='option-local' AND item_id IN (SELECT id FROM prediction_items WHERE event_id=?1)").bind(&event).execute(crate::db::pool()).await.unwrap();
            let before_alias = ids(&event).await;
            let applied = bulk(&actor).await;
            assert_eq!(applied.event_id, event);
            assert_eq!(before_alias, ids(&event).await);
            // Existing logical and external mapping conflicts are visible and block application.
            let conflict = crate::event_package::preview(&package).await.unwrap();
            assert_eq!(
                conflict.manifest.action,
                crate::custom_event_manifest::ImportAction::Conflict
            );
            assert!(conflict
                .manifest
                .blocked_changes
                .iter()
                .any(|c| c.change.contains("categoria")));
            assert!(conflict
                .manifest
                .blocked_changes
                .iter()
                .any(|c| c.change.contains("opção")));
            assert!(crate::event_package::apply(
                &package,
                &conflict.manifest.base_fingerprint,
                &actor
            )
            .await
            .is_err());
            assert_eq!(before_alias, ids(&event).await);
        } else {
            let package = fs::read(root.join("event.zip")).unwrap();
            let other = uuid::Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO catalog_entities(id,name) VALUES(?1,'Outro')")
                .bind(&other)
                .execute(crate::db::pool())
                .await
                .unwrap();
            let (token, csrf) = seed_session(&actor).await;
            let other_event =
                crate::custom_events::create(token, "Outro evento".into(), None, None, csrf)
                    .await
                    .unwrap();
            let p = crate::event_package::preview(&package).await.unwrap();
            assert_eq!(
                p.manifest.action,
                crate::custom_event_manifest::ImportAction::Create
            );
            // Simulate a concurrent conflicting mapping after preview.
            sqlx::query(
                "INSERT INTO import_entity_keys(external_key,entity_id) VALUES('artist-a',?1)",
            )
            .bind(&other)
            .execute(crate::db::pool())
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO import_event_keys(external_key,event_id) VALUES('grammy-2027',?1)",
            )
            .bind(&other_event.id)
            .execute(crate::db::pool())
            .await
            .unwrap();
            let conflicts = crate::event_package::preview(&package).await.unwrap();
            assert_eq!(
                conflicts.manifest.action,
                crate::custom_event_manifest::ImportAction::Conflict
            );
            assert!(conflicts
                .manifest
                .blocked_changes
                .iter()
                .any(|c| c.change.contains("evento")));
            assert!(conflicts
                .manifest
                .blocked_changes
                .iter()
                .any(|c| c.change.contains("participante")));
            assert!(
                crate::event_package::apply(&package, &p.manifest.base_fingerprint, &actor)
                    .await
                    .is_err()
            );
            let count: (i64,) =
                sqlx::query_as("SELECT COUNT(*) FROM events WHERE slug='grammy-2027'")
                    .fetch_one(crate::db::pool())
                    .await
                    .unwrap();
            assert_eq!(count.0, 0);
        }
        return;
    }
    let root = std::env::temp_dir().join(format!("mapping-transfer-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    for stage in ["source", "destination", "conflict"] {
        let status = Command::new(std::env::current_exe().unwrap()).arg("--exact").arg("http_tests::packages::portability::mapped_package_survives_transfer_and_bulk_reimport").arg("--ignored").arg("--nocapture").env("MAPPING_PACKAGE_ROOT",&root).env("MAPPING_PACKAGE_STAGE",stage).status().unwrap();
        assert!(status.success(), "stage {stage} failed");
    }
    fs::remove_dir_all(root).unwrap();
}
