use super::*;
use tower::ServiceExt;

#[tokio::test]
async fn roles_survive_legacy_reorder_and_published_revisions() {
    test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let admin = seed_user(
        &format!("roles-{suffix}"),
        &format!("roles-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let (token, csrf) = seed_session(&admin).await;
    let outsider = seed_user(
        &format!("roles-outsider-{suffix}"),
        &format!("roles-outsider-{suffix}@example.test"),
        "Senha-forte-123",
        false,
    )
    .await;
    let (outsider_token, outsider_csrf) = seed_session(&outsider).await;
    let app = axum::Router::new()
        .nest("/api", crate::api::router())
        .layer(axum::middleware::from_fn(crate::api::context_middleware));
    let create = |name: &str| {
        json_request(
            &token,
            &csrf,
            "/api/admin/artists".into(),
            json!({"name":name}),
        )
    };
    let a = response_json(app.clone().oneshot(create("Artista A")).await.unwrap()).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let b = response_json(app.clone().oneshot(create("Artista B")).await.unwrap()).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (event, item, option, _) = create_builder_event(app.clone(), &token, &csrf).await;
    let path = format!("/api/admin/events/{event}/items/{item}/options/{option}/artists");
    let denied = app
        .clone()
        .oneshot(json_request(
            &outsider_token,
            &outsider_csrf,
            path.clone(),
            json!({"artists":[{"artistId":a,"roles":["primary"]}]}),
        ))
        .await
        .unwrap();
    assert!(!denied.status().is_success());
    let linked = app.clone().oneshot(json_request(&token,&csrf,path.clone(),json!({"artists":[{"artistId":a,"roles":["composer","primary"]},{"artistId":b,"roles":["featured"]}]}))).await.unwrap();
    assert_eq!(linked.status(), StatusCode::NO_CONTENT);
    let bad = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            path.clone(),
            json!({"artists":[{"artistId":a,"roles":["invented"]}]}),
        ))
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    let draft = response_json(
        app.clone()
            .oneshot(get(&token, format!("/api/custom/events/{event}/draft")))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        draft["items"][0]["options"][0]["artists"][0]["roles"],
        json!(["primary", "composer"])
    );
    let (source, json) = crate::custom_event_manifest::export_for_working_event(&event)
        .await
        .unwrap();
    let exported: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(exported["schemaVersion"], 4);
    assert_eq!(
        exported["items"][0]["options"][0]["artists"][1]["roles"],
        json!(["featured"])
    );
    let source_fp = crate::custom_event_manifest::fingerprint(&source).unwrap();
    crate::custom_event_manifest::publish_working_revision(&event, None, &admin)
        .await
        .unwrap();
    let mut legacy = exported.clone();
    legacy["schemaVersion"] = json!(3);
    let old_option = legacy["items"][0]["options"][0].as_object_mut().unwrap();
    old_option.remove("artists");
    old_option.insert("artistIds".into(), json!([a, b]));
    let preview = crate::custom_event_manifest::preview(&legacy.to_string())
        .await
        .unwrap();
    assert_eq!(
        preview.action,
        crate::custom_event_manifest::ImportAction::SafeUpdate
    );
    assert!(preview.safe_changes.iter().any(
        |change| change.path.contains("artists") && change.change.contains("papéis removidos")
    ));
    let version: (String,) =
        sqlx::query_as("SELECT current_published_version_id FROM events WHERE id=?1")
            .bind(&event)
            .fetch_one(crate::db::pool())
            .await
            .unwrap();
    let pool = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                "/api/pools".into(),
                json!({"name":"Pool créditos","eventId":event}),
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
    let before: (String,String,i64) = sqlx::query_as("SELECT p.id,r.id,b.total_points FROM predictions p JOIN official_results r ON r.item_id=p.item_id JOIN custom_prediction_score_breakdowns b ON b.pool_id=p.pool_id AND b.item_id=p.item_id AND b.user_id=p.user_id WHERE p.pool_id=?1 AND p.item_id=?2").bind(pool_id).bind(&item).fetch_one(crate::db::pool()).await.unwrap();
    let list = response_json(
        app.clone()
            .oneshot(get(
                &token,
                format!("/api/custom/questions?poolId={pool_id}"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        list[0]["options"][0]["artists"][0]["roles"],
        json!(["primary", "composer"])
    );
    let working = crate::custom_event_manifest::ensure_working_revision(&event, &admin)
        .await
        .unwrap();
    let (item2,option2): (String,String) = sqlx::query_as("SELECT pi.id,o.id FROM prediction_items pi JOIN custom_question_options o ON o.item_id=pi.id WHERE pi.event_version_id=?1 AND pi.title='Escolha' AND o.label='A'").bind(&working).fetch_one(crate::db::pool()).await.unwrap();
    let reordered = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            format!("/api/admin/events/{event}/items/{item2}/options/{option2}/artists"),
            json!({"artistIds":[b,a]}),
        ))
        .await
        .unwrap();
    assert_eq!(reordered.status(), StatusCode::NO_CONTENT);
    let draft = response_json(
        app.clone()
            .oneshot(get(&token, format!("/api/custom/events/{event}/draft")))
            .await
            .unwrap(),
    )
    .await;
    let credits = &draft["items"][0]["options"][0]["artists"];
    assert_eq!(credits[0]["artistId"], b);
    assert_eq!(credits[0]["roles"], json!(["featured"]));
    assert_eq!(credits[1]["artistId"], a);
    assert_eq!(credits[1]["roles"], json!(["primary", "composer"]));
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM option_entities WHERE option_id=?1")
        .bind(&option2)
        .fetch_one(crate::db::pool())
        .await
        .unwrap();
    assert_eq!(count.0, 2);
    let c = response_json(app.clone().oneshot(create("Artista C")).await.unwrap()).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let replaced = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            format!("/api/admin/events/{event}/items/{item2}/options/{option2}/artists"),
            json!({"artistIds":[a,c]}),
        ))
        .await
        .unwrap();
    assert_eq!(replaced.status(), StatusCode::NO_CONTENT);
    let draft = response_json(
        app.clone()
            .oneshot(get(&token, format!("/api/custom/events/{event}/draft")))
            .await
            .unwrap(),
    )
    .await;
    let credits = &draft["items"][0]["options"][0]["artists"];
    assert_eq!(credits[0]["artistId"], a);
    assert_eq!(credits[0]["roles"], json!(["primary", "composer"]));
    assert_eq!(credits[1]["artistId"], c);
    assert_eq!(credits[1]["roles"], json!([]));
    assert_eq!(credits.as_array().unwrap().len(), 2);
    let changed_roles = app.clone().oneshot(json_request(&token,&csrf,format!("/api/admin/events/{event}/items/{item2}/options/{option2}/artists"),json!({"artists":[{"artistId":a,"roles":["producer","primary"]},{"artistId":c,"roles":[]}]}))).await.unwrap();
    assert_eq!(changed_roles.status(), StatusCode::NO_CONTENT);
    crate::custom_event_manifest::publish_working_revision(&event, None, &admin)
        .await
        .unwrap();
    let historical = response_json(
        app.clone()
            .oneshot(get(
                &token,
                format!("/api/custom/questions?poolId={pool_id}"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        historical[0]["options"][0]["artists"][0]["roles"],
        json!(["primary", "composer"])
    );
    let after: (String,String,i64) = sqlx::query_as("SELECT p.id,r.id,b.total_points FROM predictions p JOIN official_results r ON r.item_id=p.item_id JOIN custom_prediction_score_breakdowns b ON b.pool_id=p.pool_id AND b.item_id=p.item_id AND b.user_id=p.user_id WHERE p.pool_id=?1 AND p.item_id=?2").bind(pool_id).bind(&item).fetch_one(crate::db::pool()).await.unwrap();
    assert_eq!(before, after);
    crate::custom_event_manifest::restore_published_version(&event, &version.0, &admin)
        .await
        .unwrap();
    let restored = crate::custom_event_manifest::export_for_working_event(&event)
        .await
        .unwrap()
        .0;
    assert_eq!(
        crate::custom_event_manifest::fingerprint(&restored).unwrap(),
        source_fp
    );
    assert_eq!(
        crate::custom_event_manifest::option_participants(&restored.items[0].options[0])[0].roles,
        vec!["primary", "composer"]
    );
}
