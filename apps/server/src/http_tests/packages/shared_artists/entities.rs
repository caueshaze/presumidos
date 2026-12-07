use super::*;
use tower::ServiceExt;

#[tokio::test]
async fn catalog_entities_kinds_visual_hierarchy_and_builder_groups() {
    test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let admin = seed_user(
        &format!("entity-admin-{suffix}"),
        &format!("entity-admin-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let (token, csrf) = seed_session(&admin).await;
    let app = axum::Router::new()
        .nest("/api", crate::api::router())
        .layer(axum::middleware::from_fn(crate::api::context_middleware));

    // All 10 kinds are accepted by the catalog API; invalid kind is rejected.
    let bad = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            "/api/admin/catalog-entities".into(),
            json!({"name": "Inválido", "kind": "book"}),
        ))
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    let mut ids_by_kind = std::collections::HashMap::new();
    for kind in crate::custom_event_manifest::ENTITY_KINDS {
        let image = match kind {
            "person" => Some("https://example.test/person.webp"),
            "movie" => Some("https://example.test/movie.webp"),
            _ => None,
        };
        let created = response_json(
            app.clone()
                .oneshot(json_request(
                    &token,
                    &csrf,
                    "/api/admin/catalog-entities".into(),
                    json!({"name": format!("Ent-{kind}-{suffix}"), "kind": kind, "imageUrl": image}),
                ))
                .await
                .unwrap(),
        )
        .await;
        ids_by_kind.insert(kind, created["id"].as_str().unwrap().to_string());
    }

    let filtered = response_json(
        app.clone()
            .oneshot(get(
                &token,
                format!("/api/admin/catalog-entities?kind=movie&q=Ent-movie-{suffix}"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(filtered.as_array().unwrap().len(), 1);
    assert_eq!(filtered[0]["kind"], "movie");

    // Create event + categorized item with group and two options.
    let event = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                "/api/custom/events".into(),
                json!({"name": format!("Globo {suffix}")}),
            ))
            .await
            .unwrap(),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let item = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                format!("/api/custom/events/{event}/items"),
                json!({"title":"Melhor Atriz","group":"Cinema — Drama","lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-02T00:00:00Z"}),
            ))
            .await
            .unwrap(),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let opt_a = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                format!("/api/custom/events/{event}/items/{item}/options"),
                json!({"label": "Indicada A"}),
            ))
            .await
            .unwrap(),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let _opt_b = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                format!("/api/custom/events/{event}/items/{item}/options"),
                json!({"label": "Indicada B"}),
            ))
            .await
            .unwrap(),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_string();

    let person_id = ids_by_kind["person"].clone();
    let movie_id = ids_by_kind["movie"].clone();
    // visualEntityId must be among linked entities.
    let invalid_visual = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            format!("/api/admin/events/{event}/items/{item}/options/{opt_a}/entities"),
            json!({"entities":[{"entityId":person_id,"roles":["actor"]}],"visualEntityId":movie_id}),
        ))
        .await
        .unwrap();
    assert_eq!(invalid_visual.status(), StatusCode::BAD_REQUEST);

    // Link person (sort 0) + movie (sort 1) with movie as visualEntityId.
    let linked = app
        .clone()
        .oneshot(json_request(
            &token,
            &csrf,
            format!("/api/admin/events/{event}/items/{item}/options/{opt_a}/entities"),
            json!({
                "entities": [
                    {"entityId": person_id, "roles": ["actor"]},
                    {"entityId": movie_id, "roles": ["work"]}
                ],
                "visualEntityId": movie_id
            }),
        ))
        .await
        .unwrap();
    assert_eq!(linked.status(), StatusCode::NO_CONTENT);

    // Usage counts are reported on catalog-entities.
    let catalog = response_json(
        app.clone()
            .oneshot(get(
                &token,
                format!("/api/admin/catalog-entities?kind=movie&q=Ent-movie-{suffix}"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(catalog[0]["usageCount"], 1);
    assert_eq!(catalog[0]["eventCount"], 1);

    // Publish and create pool -> visualEntityId image wins over sort_order 0 entity.
    crate::custom_event_manifest::publish_working_revision(&event, None, &admin)
        .await
        .unwrap();
    let pool_id = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                "/api/pools".into(),
                json!({"name": "Bolão Globo", "eventId": event}),
            ))
            .await
            .unwrap(),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_string();

    let questions = response_json(
        app.clone()
            .oneshot(get(&token, format!("/api/custom/questions?poolId={pool_id}")))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(questions[0]["group"], "Cinema — Drama");
    assert_eq!(questions[0]["options"][0]["visualEntityId"], movie_id);
    assert_eq!(
        questions[0]["options"][0]["imageUrl"],
        "https://example.test/movie.webp"
    );
    assert_eq!(questions[0]["options"][0]["artists"][0]["kind"], "person");
    assert_eq!(
        questions[0]["options"][0]["artists"][1]["roles"],
        json!(["work"])
    );
}
