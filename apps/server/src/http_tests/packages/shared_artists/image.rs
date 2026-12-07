use super::*;

#[tokio::test]
async fn shared_artist_image_access_and_fallback() {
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
        &format!("artist-image-{suffix}"),
        &format!("artist-image-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let outsider = seed_user(
        &format!("artist-outsider-{suffix}"),
        &format!("artist-outsider-{suffix}@example.test"),
        "Senha-forte-123",
        false,
    )
    .await;
    let (token, csrf) = seed_session(&admin).await;
    let (other_token, _) = seed_session(&outsider).await;
    let artist = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                "/api/admin/artists".into(),
                json!({"name":"Com imagem"}),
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
    let random = uuid::Uuid::new_v4();
    let image = package_smoke_master([
        random.as_bytes()[0],
        random.as_bytes()[1],
        random.as_bytes()[2],
    ]);
    let boundary = "shared-artist-boundary";
    let mut body = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"artist.webp\"\r\nContent-Type: image/webp\r\n\r\n").into_bytes();
    body.extend_from_slice(&image);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/admin/artists/{artist}/image"))
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .header(
            "Cookie",
            format!("{}={token}", crate::security::session_cookie_name()),
        )
        .header("X-CSRF-Token", &csrf)
        .extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 0))))
        .body(Body::from(body))
        .unwrap();
    let uploaded = response_json(app.clone().oneshot(request).await.unwrap()).await;
    let asset_id = uploaded["assetId"].as_str().unwrap();
    let asset_path = format!("/media/assets/{asset_id}/card");
    assert!(app
        .clone()
        .oneshot(get(&token, asset_path.clone()))
        .await
        .unwrap()
        .status()
        .is_success());
    assert!(!app
        .clone()
        .oneshot(get(&other_token, asset_path.clone()))
        .await
        .unwrap()
        .status()
        .is_success());
    let draft = response_json(
        app.clone()
            .oneshot(get(&token, format!("/api/custom/events/{event}/draft")))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        draft["items"][0]["options"][0]["artistImageUrl"],
        asset_path
    );
    crate::custom_event_manifest::publish_working_revision(&event, None, &admin)
        .await
        .unwrap();
    let public_request = Request::builder()
        .uri(&asset_path)
        .extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 0))))
        .body(Body::empty())
        .unwrap();
    assert!(app
        .clone()
        .oneshot(public_request)
        .await
        .unwrap()
        .status()
        .is_success());
    let pool = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                "/api/pools".into(),
                json!({"name":"Imagem no bolão","eventId":event}),
            ))
            .await
            .unwrap(),
    )
    .await;
    let pool_id = pool["id"].as_str().unwrap();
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
    assert_eq!(questions[0]["options"][0]["imageAssetUrl"], asset_path);
    let own_image: (Option<String>, Option<String>) =
        sqlx::query_as("SELECT image_url,image_asset_id FROM custom_question_options WHERE id=?1")
            .bind(&option)
            .fetch_one(crate::db::pool())
            .await
            .unwrap();
    assert_eq!(own_image, (None, None));
    let asset_hash: (String,) = sqlx::query_as("SELECT sha256 FROM assets WHERE id=?1")
        .bind(asset_id)
        .fetch_one(crate::db::pool())
        .await
        .unwrap();
    assert!(!crate::assets::remove_unreferenced_asset(&asset_hash.0)
        .await
        .unwrap());
}
