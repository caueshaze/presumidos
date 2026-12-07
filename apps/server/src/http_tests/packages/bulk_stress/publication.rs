use super::*;
use axum::{body::Body, extract::ConnectInfo, http::Request};
use std::net::SocketAddr;
use tower::ServiceExt;

pub async fn run(actor: &str) {
    let original = import(actor, &small()).await;
    crate::custom_event_manifest::publish_working_revision(
        &original.event_id,
        Some(&original.version_id),
        actor,
    )
    .await
    .unwrap();
    let (token, csrf) = seed_session(actor).await;
    let app = axum::Router::new()
        .nest("/api", crate::api::router())
        .layer(axum::middleware::from_fn(crate::api::context_middleware));
    let post = |path: &str, body: serde_json::Value| {
        Request::builder()
            .method("POST")
            .uri(path)
            .header("Content-Type", "application/json")
            .header(
                "Cookie",
                format!("{}={token}", crate::security::session_cookie_name()),
            )
            .header("X-CSRF-Token", &csrf)
            .extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 0))))
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let pool = response_json(
        app.clone()
            .oneshot(post(
                "/api/pools",
                json!({"name":"Bolão histórico","eventId":original.event_id}),
            ))
            .await
            .unwrap(),
    )
    .await;
    let pool = pool["id"].as_str().unwrap().to_string();
    let item: String = sqlx::query_scalar(
        "SELECT id FROM prediction_items WHERE event_version_id=?1 AND external_key='category'",
    )
    .bind(&original.version_id)
    .fetch_one(crate::db::pool())
    .await
    .unwrap();
    let option: String = sqlx::query_scalar(
        "SELECT id FROM custom_question_options WHERE item_id=?1 AND external_key='a'",
    )
    .bind(&item)
    .fetch_one(crate::db::pool())
    .await
    .unwrap();
    let vote = app
        .oneshot(post(
            "/api/custom/predictions",
            json!({"poolId":pool,"itemId":item,"optionId":option}),
        ))
        .await
        .unwrap();
    assert_eq!(vote.status(), axum::http::StatusCode::NO_CONTENT);
    crate::custom_questions::set_correct_option(&item, &option)
        .await
        .unwrap();
    let snapshot = || async {
        sqlx::query_as::<_,(String,String,String,String,i64,String)>("SELECT p.id,r.id,r.option_id,q.correct_option_id,b.total_points,pl.event_version_id FROM predictions p JOIN official_results r ON r.item_id=p.item_id JOIN custom_questions q ON q.item_id=p.item_id JOIN custom_prediction_score_breakdowns b ON b.pool_id=p.pool_id AND b.item_id=p.item_id AND b.user_id=p.user_id JOIN pools pl ON pl.id=p.pool_id WHERE p.pool_id=?1 AND p.item_id=?2 AND p.user_id=?3").bind(&pool).bind(&item).bind(actor).fetch_one(crate::db::pool()).await.unwrap()
    };
    let before = snapshot().await;
    assert!(before.4 > 0);
    let mut revision = small();
    revision["categories"][0]["options"][0]["name"] = json!("Obra renovada");
    let revised = import(actor, &revision).await;
    assert_ne!(original.version_id, revised.version_id);
    assert_eq!(before, snapshot().await);
    crate::custom_event_manifest::publish_working_revision(
        &original.event_id,
        Some(&revised.version_id),
        actor,
    )
    .await
    .unwrap();
    assert_eq!(before, snapshot().await);
    let new_item: String = sqlx::query_scalar(
        "SELECT id FROM prediction_items WHERE event_version_id=?1 AND external_key='category'",
    )
    .bind(&revised.version_id)
    .fetch_one(crate::db::pool())
    .await
    .unwrap();
    assert_ne!(item, new_item);
}
