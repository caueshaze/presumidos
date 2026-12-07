use super::*;

pub async fn run(stage: &str, first: &str, second: &str) {
    if stage == "same_key" {
        let data = small();
        let a = make_plan(first, &data).await;
        let b = make_plan(second, &data).await;
        let (a, b) = tokio::join!(
            imports::apply(request(&a), first),
            imports::apply(request(&b), second)
        );
        assert_ne!(a.is_ok(), b.is_ok(), "exatamente uma aplicação deve vencer");
        let loser = if let Err(e) = a { e } else { b.unwrap_err() };
        assert!(loser.message().contains("destino mudou"), "{loser}");
        let count:(i64,i64,i64)=sqlx::query_as("SELECT (SELECT COUNT(*) FROM import_event_keys WHERE external_key='stress-event'),(SELECT COUNT(*) FROM import_entity_keys WHERE external_key='artist-a'),(SELECT COUNT(*) FROM events WHERE slug='stress-event')").fetch_one(crate::db::pool()).await.unwrap();
        assert_eq!(count, (1, 1, 1));
    } else if stage == "same_revision" {
        let first_version = import(first, &small()).await;
        let before = ids(&first_version.event_id, &first_version.version_id).await;
        let mut data = small();
        data["categories"][0]["options"][0]["name"] = json!("Obra revisada");
        let a = make_plan(first, &data).await;
        let b = make_plan(second, &data).await;
        let (a, b) = tokio::join!(
            imports::apply(request(&a), first),
            imports::apply(request(&b), second)
        );
        assert_ne!(a.is_ok(), b.is_ok());
        let loser = if let Err(e) = a { e } else { b.unwrap_err() };
        assert!(loser.message().contains("destino mudou"), "{loser}");
        let label: String = sqlx::query_scalar("SELECT o.label FROM custom_question_options o JOIN prediction_items i ON i.id=o.item_id WHERE i.event_version_id=?1 AND o.external_key='a'").bind(&first_version.version_id).fetch_one(crate::db::pool()).await.unwrap();
        assert_eq!(label, "Obra revisada");
        assert_eq!(
            before,
            ids(&first_version.event_id, &first_version.version_id).await
        );
        // Even two no-op plans compete for the same revision state.
        let a = make_plan(first, &data).await;
        let b = make_plan(second, &data).await;
        let (a, b) = tokio::join!(
            imports::apply(request(&a), first),
            imports::apply(request(&b), second)
        );
        assert_ne!(a.is_ok(), b.is_ok());
        let loser = if let Err(e) = a { e } else { b.unwrap_err() };
        assert!(loser.message().contains("destino mudou"), "{loser}");
    } else if stage == "catalog" {
        import(first, &small()).await;
        let plan = make_plan(first, &small()).await;
        sqlx::query("UPDATE catalog_entities SET name='Alterado' WHERE id=(SELECT entity_id FROM import_entity_keys WHERE external_key='artist-a')").execute(crate::db::pool()).await.unwrap();
        let error = imports::apply(request(&plan), first).await.unwrap_err();
        assert!(error.message().contains("destino mudou"), "{error}");
    } else {
        let data = small();
        let plan = make_plan(first, &data).await;
        sqlx::raw_sql("CREATE TRIGGER fail_bulk_test BEFORE INSERT ON custom_question_options WHEN NEW.external_key='b' BEGIN SELECT RAISE(ABORT,'falha injetada'); END;").execute(crate::db::pool()).await.unwrap();
        assert!(imports::apply(request(&plan), first).await.is_err());
        let counts:(i64,i64,i64,i64,i64,i64)=sqlx::query_as("SELECT (SELECT COUNT(*) FROM events WHERE slug='stress-event'),(SELECT COUNT(*) FROM catalog_entities WHERE name='Artista A'),(SELECT COUNT(*) FROM import_event_keys),(SELECT COUNT(*) FROM import_entity_keys),(SELECT COUNT(*) FROM audit_logs WHERE action='bulk_event_imported'),(SELECT COUNT(*) FROM import_plans WHERE consumed_at IS NOT NULL)").fetch_one(crate::db::pool()).await.unwrap();
        assert_eq!(counts, (0, 0, 0, 0, 0, 0));
        sqlx::query("DROP TRIGGER fail_bulk_test")
            .execute(crate::db::pool())
            .await
            .unwrap();
        let result = imports::apply(request(&plan), first).await.unwrap();
        assert!(!result.event_id.is_empty());
    }
}
