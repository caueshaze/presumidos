use super::*;

#[tokio::test]
async fn checklist_manifest_reimport_and_invalid_json_are_atomic() {
    test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let admin = seed_user(
        &format!("checklist-{suffix}"),
        &format!("checklist-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let artist = uuid::Uuid::new_v4().to_string();
    let slug = format!("checklist-{suffix}");
    let mut manifest = json!({
        "schemaVersion": 3, "name":"Checklist", "slug":slug, "kind":"custom",
        "artists":[{"id":artist,"name":"Artista","externalReference":null,"imageUrl":null}],
        "items":[{"externalKey":"category","kind":"single_choice","title":"Categoria",
            "lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-01T00:00:00Z",
            "options":[{"externalKey":"a","label":"A","artistIds":[artist]}, {"externalKey":"b","label":"B"}]}]
    });
    let content = manifest.to_string();
    let preview = crate::custom_event_manifest::preview(&content)
        .await
        .unwrap();
    let first =
        crate::custom_event_manifest::apply_admin(&content, &preview.base_fingerprint, &admin)
            .await
            .unwrap();
    let event = first.event_id.unwrap();
    let ids_before: Vec<(String, String)> = sqlx::query_as("SELECT pi.id,o.id FROM prediction_items pi JOIN custom_question_options o ON o.item_id=pi.id WHERE pi.event_id=?1 ORDER BY o.sort_order")
        .bind(&event).fetch_all(crate::db::pool()).await.unwrap();
    let preview_again = crate::custom_event_manifest::preview(&content)
        .await
        .unwrap();
    assert_eq!(
        preview_again.action,
        crate::custom_event_manifest::ImportAction::NoChange
    );
    let repeated = crate::custom_event_manifest::apply_admin(
        &content,
        &preview_again.base_fingerprint,
        &admin,
    )
    .await
    .unwrap();
    assert_eq!(
        repeated.action,
        crate::custom_event_manifest::ImportAction::NoChange
    );
    let ids_after: Vec<(String, String)> = sqlx::query_as("SELECT pi.id,o.id FROM prediction_items pi JOIN custom_question_options o ON o.item_id=pi.id WHERE pi.event_id=?1 ORDER BY o.sort_order")
        .bind(&event).fetch_all(crate::db::pool()).await.unwrap();
    assert_eq!(ids_before, ids_after);
    let counts: (i64,i64,i64) = sqlx::query_as("SELECT (SELECT COUNT(*) FROM catalog_entities WHERE id=?1),(SELECT COUNT(*) FROM events WHERE slug=?2),(SELECT COUNT(*) FROM option_entities WHERE entity_id=?1)")
        .bind(&artist).bind(&slug).fetch_one(crate::db::pool()).await.unwrap();
    assert_eq!(counts, (1, 1, 1));

    let bogus_artist = uuid::Uuid::new_v4().to_string();
    manifest["artists"][0]["id"] = json!(bogus_artist);
    manifest["items"][0]["options"][0]["artistIds"] = json!([bogus_artist]);
    manifest["items"][0]["options"][1]["externalKey"] = json!("a");
    assert!(crate::custom_event_manifest::apply_admin(
        &manifest.to_string(),
        &preview_again.base_fingerprint,
        &admin
    )
    .await
    .is_err());
    assert!(crate::custom_event_manifest::apply_admin(
        "{ invalid",
        &preview_again.base_fingerprint,
        &admin
    )
    .await
    .is_err());
    let (event_count, inserted): (i64,i64) = sqlx::query_as("SELECT (SELECT COUNT(*) FROM events WHERE slug=?1),(SELECT COUNT(*) FROM catalog_entities WHERE id=?2)")
        .bind(&slug).bind(&bogus_artist).fetch_one(crate::db::pool()).await.unwrap();
    assert_eq!((event_count, inserted), (1, 0));
    let final_ids: Vec<(String,String)> = sqlx::query_as("SELECT pi.id,o.id FROM prediction_items pi JOIN custom_question_options o ON o.item_id=pi.id WHERE pi.event_id=?1 ORDER BY o.sort_order")
        .bind(&event).fetch_all(crate::db::pool()).await.unwrap();
    assert_eq!(ids_before, final_ids);
}

#[tokio::test]
async fn checklist_catalogue_updates_preserve_prediction_result_and_score() {
    use tower::ServiceExt;
    test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let admin = seed_user(
        &format!("check-score-{suffix}"),
        &format!("check-score-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let (token, csrf) = seed_session(&admin).await;
    let app = axum::Router::new()
        .nest("/api", crate::api::router())
        .layer(axum::middleware::from_fn(crate::api::context_middleware));
    let artist = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                "/api/admin/artists".into(),
                json!({"name":"Artista"}),
            ))
            .await
            .unwrap(),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (event, item, option, _) = create_builder_event(app.clone(), &token, &csrf).await;
    let linked = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            format!("/api/admin/events/{event}/items/{item}/options/{option}/artists"),
            json!({"artistIds":[artist]}),
        ))
        .await
        .unwrap();
    assert_eq!(linked.status(), StatusCode::NO_CONTENT);
    crate::custom_event_manifest::publish_working_revision(&event, None, &admin)
        .await
        .unwrap();
    let pool = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                "/api/pools".into(),
                json!({"name":"Pontuação estável","eventId":event}),
            ))
            .await
            .unwrap(),
    )
    .await;
    let pool_id = pool["id"].as_str().unwrap();
    let vote = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            "/api/custom/predictions".into(),
            json!({"poolId":pool_id,"itemId":item,"optionId":option}),
        ))
        .await
        .unwrap();
    assert_eq!(vote.status(), StatusCode::NO_CONTENT);
    crate::custom_questions::set_correct_option(&item, &option)
        .await
        .unwrap();
    let snapshot = || async {
        sqlx::query_as::<_,(String,String,String,String,i64)>("SELECT p.id,r.id,r.option_id,q.correct_option_id,b.total_points FROM predictions p JOIN official_results r ON r.item_id=p.item_id JOIN custom_questions q ON q.item_id=p.item_id JOIN custom_prediction_score_breakdowns b ON b.pool_id=p.pool_id AND b.item_id=p.item_id AND b.user_id=p.user_id WHERE p.pool_id=?1 AND p.item_id=?2 AND p.user_id=?3")
            .bind(pool_id).bind(&item).bind(&admin).fetch_one(crate::db::pool()).await.unwrap()
    };
    let before = snapshot().await;
    assert_eq!(before.2, option);
    assert_eq!(before.3, option);
    assert!(before.4 > 0);
    let updated = app
        .oneshot(json_request(
            &token,
            &csrf,
            format!("/api/admin/artists/{artist}/update"),
            json!({"name":"Nome novo","imageUrl":"https://example.test/new.webp"}),
        ))
        .await
        .unwrap();
    assert_eq!(updated.status(), StatusCode::NO_CONTENT);
    assert_eq!(before, snapshot().await);
}
