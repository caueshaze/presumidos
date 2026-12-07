use super::*;

#[tokio::test]
async fn consistency_token_changes_when_catalog_or_target_changes() {
    crate::http_tests::test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let actor = crate::http_tests::seed_user(
        &format!("bulk-token-{suffix}"),
        &format!("bulk-token-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let (token, csrf) = crate::http_tests::seed_session(&actor).await;
    let event = crate::custom_events::create(
        token.clone(),
        "Token evento".into(),
        None,
        None,
        csrf.clone(),
    )
    .await
    .unwrap();
    let mut conn = crate::db::pool().acquire().await.unwrap();
    let a = state_token(
        &mut conn,
        Some(&event.id),
        "event-key",
        &event.slug,
        "{}",
        "{}",
        "merge",
    )
    .await
    .unwrap();
    let repeated = state_token(
        &mut conn,
        Some(&event.id),
        "event-key",
        &event.slug,
        "{}",
        "{}",
        "merge",
    )
    .await
    .unwrap();
    assert_eq!(a, repeated);
    drop(conn);
    crate::custom_events::add_item(
        token,
        event.id.clone(),
        "Nova categoria".into(),
        "2099-01-01T00:00:00Z".into(),
        "2099-01-02T00:00:00Z".into(),
        csrf,
    )
    .await
    .unwrap();
    let mut conn = crate::db::pool().acquire().await.unwrap();
    let changed = state_token(
        &mut conn,
        Some(&event.id),
        "event-key",
        &event.slug,
        "{}",
        "{}",
        "merge",
    )
    .await
    .unwrap();
    assert_ne!(a, changed);
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO catalog_entities(id,name) VALUES(?1,'Novo artista')")
        .bind(id)
        .execute(&mut *conn)
        .await
        .unwrap();
    let catalog = state_token(
        &mut conn,
        Some(&event.id),
        "event-key",
        &event.slug,
        "{}",
        "{}",
        "merge",
    )
    .await
    .unwrap();
    assert_ne!(changed, catalog);
}
