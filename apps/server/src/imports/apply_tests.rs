use super::*;
use serde_json::json;

#[tokio::test]
async fn apply_is_atomic_idempotent_and_rejects_stale_or_reused_plans() {
    crate::http_tests::test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let actor = crate::http_tests::seed_user(
        &format!("bulk-{suffix}"),
        &format!("bulk-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let content = json!({"format":"presumidos.bulk-import","schemaVersion":1,
        "event":{"key":format!("event-{suffix}"),"name":"Evento","lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-02T00:00:00Z"},
        "categories":[{"key":"category","name":"Categoria","options":[{"key":"a","name":"A"},{"key":"b","name":"B"}]}]}).to_string();
    let request = || PreviewRequest {
        content: content.clone(),
        mode: ImportMode::Merge,
        decisions: Decisions::default(),
    };
    let p = preview(request(), &actor).await.unwrap();
    let plan_id = p.plan_id.unwrap();
    let token = p.state_token.unwrap();
    let applied = apply(
        ApplyRequest {
            plan_id: plan_id.clone(),
            state_token: token.clone(),
            confirm_sync: false,
        },
        &actor,
    )
    .await
    .unwrap();
    assert!(apply(
        ApplyRequest {
            plan_id,
            state_token: token,
            confirm_sync: false
        },
        &actor
    )
    .await
    .is_err());
    let before: Vec<(String,)> = sqlx::query_as("SELECT o.id FROM custom_question_options o JOIN prediction_items i ON i.id=o.item_id WHERE i.event_version_id=?1 ORDER BY o.sort_order").bind(&applied.version_id).fetch_all(crate::db::pool()).await.unwrap();
    let p = preview(request(), &actor).await.unwrap();
    let again = apply(
        ApplyRequest {
            plan_id: p.plan_id.unwrap(),
            state_token: p.state_token.unwrap(),
            confirm_sync: false,
        },
        &actor,
    )
    .await
    .unwrap();
    assert_eq!(applied.event_id, again.event_id);
    assert_eq!(applied.version_id, again.version_id);
    let after: Vec<(String,)> = sqlx::query_as("SELECT o.id FROM custom_question_options o JOIN prediction_items i ON i.id=o.item_id WHERE i.event_version_id=?1 ORDER BY o.sort_order").bind(&again.version_id).fetch_all(crate::db::pool()).await.unwrap();
    assert_eq!(before, after);
    let stale = preview(request(), &actor).await.unwrap();
    sqlx::query("UPDATE event_versions SET name='alterado' WHERE id=?1")
        .bind(&again.version_id)
        .execute(crate::db::pool())
        .await
        .unwrap();
    assert!(apply(
        ApplyRequest {
            plan_id: stale.plan_id.unwrap(),
            state_token: stale.state_token.unwrap(),
            confirm_sync: false
        },
        &actor
    )
    .await
    .is_err());
}
