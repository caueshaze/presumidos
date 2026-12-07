use super::*;

#[tokio::test]
async fn admin_edition_isolation_and_scoped_recalculation() {
    let base = test_server().await;
    let suffix = uuid::Uuid::new_v4();
    let admin = seed_user(
        &format!("ed-admin-{suffix}"),
        &format!("ed-admin-{suffix}@test"),
        "senha-correta-123",
        true,
    )
    .await;
    let (token, csrf) = seed_session(&admin).await;
    let client = client_with_session(base, &token);
    let db = crate::db::pool();
    sqlx::query("UPDATE sessions SET admin_reauthed_at=datetime('now') WHERE token=?1")
        .bind(&token)
        .execute(db)
        .await
        .unwrap();

    let world_cup_id = crate::events::world_cup_2026_event_id(db).await.unwrap();
    let (_, custom_pool_id) = insert_custom_event_pool(&admin, "Bolao Custom").await;
    let (custom_event_id,): (String,) = sqlx::query_as("SELECT event_id FROM pools WHERE id=?1")
        .bind(&custom_pool_id)
        .fetch_one(db)
        .await
        .unwrap();

    let created = client
        .post(format!("{base}/api/admin/matches"))
        .header("X-CSRF-Token", &csrf)
        .json(&serde_json::json!({
            "eventId": world_cup_id,
            "homeTeam": "BRASIL",
            "awayTeam": "FRANCA",
            "phase": "Final",
            "kickoff": "2026-07-19T18:00:00Z"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), reqwest::StatusCode::OK);
    let created_match: crate::models::MatchRecord = created.json().await.unwrap();

    let rejected_create = client
        .post(format!("{base}/api/admin/matches"))
        .header("X-CSRF-Token", &csrf)
        .json(&serde_json::json!({
            "eventId": custom_event_id,
            "homeTeam": "BRASIL",
            "awayTeam": "FRANCA",
            "phase": "Final",
            "kickoff": "2026-07-19T18:00:00Z"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(rejected_create.status(), reqwest::StatusCode::BAD_REQUEST);

    let wc_matches: Vec<crate::models::AdminMatchRecord> = client
        .get(format!("{base}/api/admin/matches?eventId={world_cup_id}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(wc_matches.iter().any(|m| m.match_record.id == created_match.id));

    let custom_matches: Vec<crate::models::AdminMatchRecord> = client
        .get(format!("{base}/api/admin/matches?eventId={custom_event_id}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(custom_matches.is_empty());

    let mismatch = client
        .post(format!("{base}/api/admin/matches/{}/result", created_match.id))
        .header("X-CSRF-Token", &csrf)
        .json(&serde_json::json!({
            "eventId": custom_event_id,
            "homeScore": 2,
            "awayScore": 1,
            "knockout": { "wentToPenalties": false }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(mismatch.status(), reqwest::StatusCode::BAD_REQUEST);

    let custom_pools: Vec<crate::models::PoolSummary> = client
        .get(format!("{base}/api/admin/pools?eventId={custom_event_id}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(custom_pools.len(), 1);
    assert_eq!(custom_pools[0].id, custom_pool_id);

    let wc_pools: Vec<crate::models::PoolSummary> = client
        .get(format!("{base}/api/admin/pools?eventId={world_cup_id}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(wc_pools.iter().all(|p| p.id != custom_pool_id));

    let custom_preds = client
        .get(format!("{base}/api/admin/events/{custom_event_id}/custom-predictions"))
        .send()
        .await
        .unwrap();
    assert_eq!(custom_preds.status(), reqwest::StatusCode::OK);

    for eid in [&custom_event_id, &world_cup_id] {
        let recalc = client
            .post(format!("{base}/api/admin/events/{eid}/recalculate"))
            .header("X-CSRF-Token", &csrf)
            .send()
            .await
            .unwrap();
        assert_eq!(recalc.status(), reqwest::StatusCode::OK);
        let job: crate::models::ScoringJob = recalc.json().await.unwrap();
        assert_eq!(job.scope_type, "event");
        assert_eq!(job.scope_id.as_deref(), Some(eid.as_str()));
    }

    let overview: crate::models::AdminOverview = client
        .get(format!("{base}/api/admin/overview"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(overview.total_events >= 2);

    let set_theme = client
        .post(format!("{base}/api/admin/events/{custom_event_id}/theme"))
        .header("X-CSRF-Token", &csrf)
        .json(&serde_json::json!({ "themeKey": "grammy" }))
        .send()
        .await
        .unwrap();
    assert_eq!(set_theme.status(), reqwest::StatusCode::NO_CONTENT);

    let invalid_theme = client
        .post(format!("{base}/api/admin/events/{custom_event_id}/theme"))
        .header("X-CSRF-Token", &csrf)
        .json(&serde_json::json!({ "themeKey": "invalid theme!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(invalid_theme.status(), reqwest::StatusCode::BAD_REQUEST);

    let pools_after: Vec<crate::models::PoolSummary> = client
        .get(format!("{base}/api/admin/pools?eventId={custom_event_id}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(pools_after[0].event.theme_key.as_deref(), Some("grammy"));
}
