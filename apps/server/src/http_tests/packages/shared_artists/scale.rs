use super::*;
use tower::ServiceExt;

#[tokio::test]
async fn shared_artists_support_one_hundred_categories() {
    test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let admin = seed_user(
        &format!("artist-scale-{suffix}"),
        &format!("artist-scale-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let artist = uuid::Uuid::new_v4().to_string();
    let items: Vec<_> = (0..100).map(|i| {
        let options: Vec<_> = (0..10).map(|n| json!({"externalKey":format!("nominee-{n}"),"label":format!("Indicado {n}"),"artistIds":[artist]})).collect();
        json!({"externalKey":format!("category-{i}"),"kind":"single_choice","title":format!("Categoria {i}"),"lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-01T00:00:00Z","options":options})
    }).collect();
    let manifest = json!({"schemaVersion":3,"name":"Cem categorias","slug":format!("artist-scale-{suffix}"),"kind":"custom","artists":[{"id":artist,"name":"Artista","imageUrl":"https://example.test/a.webp","externalReference":null}],"items":items}).to_string();
    let preview = crate::custom_event_manifest::preview(&manifest)
        .await
        .unwrap();
    assert_eq!((preview.item_count, preview.option_count), (100, 1000));
    let applied =
        crate::custom_event_manifest::apply_admin(&manifest, &preview.base_fingerprint, &admin)
            .await
            .unwrap();
    let event = applied.event_id.unwrap();
    let (export, _) = crate::custom_event_manifest::export_for_event(&event)
        .await
        .unwrap();
    assert_eq!(export.items.len(), 100);
    assert_eq!(export.artists.len(), 1);
    assert!(export.items.iter().all(|item| item.options.len() == 10
        && item
            .options
            .iter()
            .all(|option| option.artist_ids == vec![artist.clone()])));
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM option_entities WHERE entity_id=?1")
        .bind(&artist)
        .fetch_one(crate::db::pool())
        .await
        .unwrap();
    assert_eq!(count.0, 1000);
    let app = axum::Router::new()
        .nest("/api", crate::api::router())
        .layer(axum::middleware::from_fn(crate::api::context_middleware));
    let (token, csrf) = seed_session(&admin).await;
    let draft = response_json(
        app.clone()
            .oneshot(get(&token, format!("/api/custom/events/{event}/draft")))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(draft["items"].as_array().unwrap().len(), 100);
    assert_eq!(draft["items"][0]["options"].as_array().unwrap().len(), 10);
    assert_eq!(
        draft["items"][0]["options"][0]["artistImageUrl"],
        "https://example.test/a.webp"
    );
    crate::custom_event_manifest::publish_working_revision(&event, None, &admin)
        .await
        .unwrap();
    let pool = response_json(
        app.clone()
            .oneshot(json_request(
                &token,
                &csrf,
                "/api/pools".into(),
                json!({"name":"Escala de artistas","eventId":event}),
            ))
            .await
            .unwrap(),
    )
    .await;
    let pool_id = pool["id"].as_str().unwrap();
    let questions = response_json(
        app.oneshot(get(
            &token,
            format!("/api/custom/questions?poolId={pool_id}"),
        ))
        .await
        .unwrap(),
    )
    .await;
    let questions = questions.as_array().unwrap();
    assert_eq!(questions.len(), 100);
    assert_eq!(
        questions
            .iter()
            .map(|q| q["options"].as_array().unwrap().len())
            .sum::<usize>(),
        1000
    );
    assert_eq!(
        questions[0]["options"][0]["imageUrl"],
        "https://example.test/a.webp"
    );
}
