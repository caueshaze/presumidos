use super::*;
#[tokio::test]
async fn shared_artists_catalog_revisions_and_manifest_flow() {
    test_server().await;
    let app = axum::Router::new()
        .nest("/api", crate::api::router())
        .route(
            "/media/assets/{asset_id}/{variant}",
            axum::routing::get(crate::api::media_asset),
        )
        .layer(axum::middleware::from_fn(crate::api::context_middleware));
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let admin = seed_user(
        &format!("artist-admin-{suffix}"),
        &format!("artist-admin-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let user = seed_user(
        &format!("artist-user-{suffix}"),
        &format!("artist-user-{suffix}@example.test"),
        "Senha-forte-123",
        false,
    )
    .await;
    let (token, csrf) = seed_session(&admin).await;
    let (user_token, user_csrf) = seed_session(&user).await;
    let denied = app
        .clone()
        .oneshot(json_request(
            &user_token,
            &user_csrf,
            "/api/admin/artists".into(),
            json!({"name":"Negado"}),
        ))
        .await
        .unwrap();
    assert!(!denied.status().is_success());
    let create = |name: &str, image: Option<&str>| {
        json_request(
            &token,
            &csrf,
            "/api/admin/artists".into(),
            json!({"name":name,"imageUrl":image,"externalReference":null}),
        )
    };
    let a = response_json(
        app.clone()
            .oneshot(create("Artista A", None))
            .await
            .unwrap(),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let b = response_json(
        app.clone()
            .oneshot(create("Artista B", Some("https://example.test/b.webp")))
            .await
            .unwrap(),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(uuid::Uuid::parse_str(&a).is_ok());
    let (event, item, option, _) = create_builder_event(app.clone(), &token, &csrf).await;
    let (event2, item2, option2, _) = create_builder_event(app.clone(), &token, &csrf).await;
    for (event_id, item_id, option_id, ids) in [
        (&event, &item, &option, vec![a.clone(), b.clone()]),
        (&event2, &item2, &option2, vec![a.clone()]),
    ] {
        let path =
            format!("/api/admin/events/{event_id}/items/{item_id}/options/{option_id}/artists");
        let response = app
            .clone()
            .oneshot(json_request(&token, &csrf, path, json!({"artistIds":ids})))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
    let own_option: (String,) =
        sqlx::query_as("SELECT id FROM custom_question_options WHERE item_id=?1 AND label='B'")
            .bind(&item)
            .fetch_one(crate::db::pool())
            .await
            .unwrap();
    let own_link = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            format!(
                "/api/admin/events/{event}/items/{item}/options/{}/artists",
                own_option.0
            ),
            json!({"artistIds":[a]}),
        ))
        .await
        .unwrap();
    assert_eq!(own_link.status(), StatusCode::NO_CONTENT);
    let own_image = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            format!(
                "/api/custom/events/{event}/items/{item}/options/{}/media",
                own_option.0
            ),
            json!({"imageUrl":"https://example.test/album.webp","links":[]}),
        ))
        .await
        .unwrap();
    assert_eq!(own_image.status(), StatusCode::NO_CONTENT);
    let draft = response_json(
        app.clone()
            .oneshot(get(&token, format!("/api/custom/events/{event}/draft")))
            .await
            .unwrap(),
    )
    .await;
    let o = &draft["items"][0]["options"][0];
    assert_eq!(o["artistIds"], json!([a, b]));
    assert_eq!(o["artistImageUrl"], "https://example.test/b.webp");
    let update = app.clone().oneshot(json_request(&token,&csrf,format!("/api/admin/artists/{a}/update"),json!({"name":"Novo nome","imageUrl":"https://example.test/a.webp","externalReference":null}))).await.unwrap();
    assert_eq!(update.status(), StatusCode::NO_CONTENT);
    let draft = response_json(
        app.clone()
            .oneshot(get(&token, format!("/api/custom/events/{event}/draft")))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        draft["items"][0]["options"][0]["artistImageUrl"],
        "https://example.test/a.webp"
    );
    assert_eq!(draft["items"][0]["options"][0]["label"], "A");
    let draft2 = response_json(
        app.clone()
            .oneshot(get(&token, format!("/api/custom/events/{event2}/draft")))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        draft2["items"][0]["options"][0]["artistImageUrl"],
        "https://example.test/a.webp"
    );
    let delete = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            format!("/api/admin/artists/{a}/delete"),
            json!({}),
        ))
        .await
        .unwrap();
    assert!(!delete.status().is_success());
    let (manifest, _) = crate::custom_event_manifest::export_for_working_event(&event)
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(
            &crate::custom_event_manifest::canonical_json(&manifest).unwrap()
        )
        .unwrap()["schemaVersion"],
        3
    );
    assert_eq!(
        manifest.items[0].options[0].artist_ids,
        vec![a.clone(), b.clone()]
    );
    let mut renamed_catalogue = manifest.clone();
    renamed_catalogue
        .artists
        .iter_mut()
        .find(|v| v.id == a)
        .unwrap()
        .name = "Outra representação".into();
    assert_eq!(
        crate::custom_event_manifest::fingerprint(&manifest).unwrap(),
        crate::custom_event_manifest::fingerprint(&renamed_catalogue).unwrap()
    );
    let preview =
        crate::custom_event_manifest::preview(&serde_json::to_string(&renamed_catalogue).unwrap())
            .await
            .unwrap();
    assert_eq!(
        preview.action,
        crate::custom_event_manifest::ImportAction::Conflict
    );
    let result = crate::custom_event_manifest::apply_admin(
        &serde_json::to_string(&renamed_catalogue).unwrap(),
        &preview.base_fingerprint,
        &admin,
    )
    .await;
    assert!(result.is_err());
    let name: (String,) = sqlx::query_as("SELECT name FROM catalog_entities WHERE id=?1")
        .bind(&a)
        .fetch_one(crate::db::pool())
        .await
        .unwrap();
    assert_eq!(name.0, "Novo nome");

    crate::custom_event_manifest::publish_working_revision(&event, None, &admin)
        .await
        .unwrap();
    let pool = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                "/api/pools".into(),
                json!({"name":"Artistas no bolão","eventId":event}),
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
    let changed = app.clone().oneshot(json_request(&token,&csrf,format!("/api/admin/artists/{a}/update"),json!({"name":"Nome atual","imageUrl":"https://example.test/atual.webp","externalReference":null}))).await.unwrap();
    assert_eq!(changed.status(), StatusCode::NO_CONTENT);
    let questions = response_json(
        app.clone()
            .oneshot(get(
                &token,
                format!("/api/custom/questions?poolId={pool_id}"),
            ))
            .await
            .unwrap(),
    )
    .await;
    let published_option = &questions[0]["options"][0];
    assert_eq!(
        published_option["imageUrl"],
        "https://example.test/atual.webp"
    );
    assert_eq!(
        questions[0]["options"][1]["imageUrl"],
        "https://example.test/album.webp"
    );
    assert_eq!(questions[0]["currentOptionId"], option);
    let source: (String,) =
        sqlx::query_as("SELECT current_published_version_id FROM events WHERE id=?1")
            .bind(&event)
            .fetch_one(crate::db::pool())
            .await
            .unwrap();
    let working = crate::custom_event_manifest::ensure_working_revision(&event, &admin)
        .await
        .unwrap();
    let new_option: (String,) = sqlx::query_as("SELECT o.id FROM custom_question_options o JOIN prediction_items i ON i.id=o.item_id WHERE i.event_version_id=?1 AND i.title='Escolha' AND o.label='A'").bind(&working).fetch_one(crate::db::pool()).await.unwrap();
    sqlx::query("DELETE FROM option_entities WHERE option_id=?1")
        .bind(&new_option.0)
        .execute(crate::db::pool())
        .await
        .unwrap();
    crate::custom_event_manifest::restore_published_version(&event, &source.0, &admin)
        .await
        .unwrap();
    let restored = crate::custom_event_manifest::export_for_working_event(&event)
        .await
        .unwrap()
        .0;
    assert_eq!(
        restored.items[0].options[0].artist_ids,
        vec![a.clone(), b.clone()]
    );
    assert_eq!(
        restored.artists.iter().find(|v| v.id == a).unwrap().name,
        "Nome atual"
    );
    assert_eq!(
        restored
            .artists
            .iter()
            .find(|v| v.id == a)
            .unwrap()
            .image_url
            .as_deref(),
        Some("https://example.test/atual.webp")
    );
}
