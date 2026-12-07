use super::*;
use serde_json::json;

fn v2_doc() -> serde_json::Value {
    json!({
        "format": "presumidos.bulk-import",
        "schemaVersion": 2,
        "event": {
            "key": "globo-ouro-2027",
            "name": "Globo de Ouro 2027",
            "lockAt": "2099-01-10T20:00:00Z",
            "revealAt": "2099-01-10T20:00:00Z"
        },
        "entities": [
            { "key": "fernanda", "name": "Fernanda Torres", "kind": "person", "imageUrl": "https://example.test/fernanda.webp" },
            { "key": "ainda-estou-aqui", "name": "Ainda Estou Aqui", "kind": "movie", "imageUrl": "https://example.test/filme.webp" },
            { "key": "ruptura", "name": "Ruptura", "kind": "series", "imageUrl": "https://example.test/serie.webp" },
            { "key": "flamengo", "name": "Flamengo", "kind": "team" }
        ],
        "categories": [
            {
                "key": "melhor-atriz-drama",
                "name": "Melhor Atriz — Drama",
                "group": "Cinema",
                "options": [
                    {
                        "key": "fernanda-torres",
                        "name": "Fernanda Torres — Ainda Estou Aqui",
                        "visualEntityKey": "ainda-estou-aqui",
                        "entities": [
                            { "key": "fernanda", "roles": ["actor"] },
                            { "key": "ainda-estou-aqui", "roles": ["work"] }
                        ]
                    },
                    { "key": "outra", "name": "Outra Atriz" }
                ]
            },
            {
                "key": "melhor-serie-drama",
                "name": "Melhor Série — Drama",
                "group": "Televisão",
                "options": [
                    {
                        "key": "ruptura",
                        "name": "Ruptura",
                        "entities": [
                            { "key": "ruptura", "roles": ["work", "writer"] },
                            { "key": "flamengo", "roles": ["other"] }
                        ]
                    },
                    { "key": "outra-serie", "name": "Outra Série" }
                ]
            }
        ]
    })
}

#[test]
fn parses_v2_bulk_import_and_rejects_invalid_variants() {
    let limits = Limits::default();
    let parsed = parse_and_validate(&v2_doc().to_string(), &limits).unwrap();
    assert_eq!(parsed.schema_version, 2);
    assert_eq!(parsed.entities.len(), 4);

    let mut mixed = v2_doc();
    mixed["artists"] = json!([{ "key": "x", "name": "X" }]);
    assert!(parse_and_validate(&mixed.to_string(), &limits).is_err());

    let mut bad_kind = v2_doc();
    bad_kind["entities"][0]["kind"] = json!("book");
    assert!(parse_and_validate(&bad_kind.to_string(), &limits).is_err());

    let mut bad_visual = v2_doc();
    bad_visual["categories"][0]["options"][0]["visualEntityKey"] = json!("ruptura");
    assert!(parse_and_validate(&bad_visual.to_string(), &limits).is_err());

    let mut v1_with_v2_fields = json!({
        "format": "presumidos.bulk-import",
        "schemaVersion": 1,
        "event": { "key": "e", "name": "E", "lockAt": "2099-01-01T00:00:00Z", "revealAt": "2099-01-01T00:00:00Z" },
        "entities": [{ "key": "a", "name": "A" }],
        "categories": [{ "key": "c", "name": "C", "options": [{ "key": "o1", "name": "O1" }] }]
    });
    assert!(parse_and_validate(&v1_with_v2_fields.to_string(), &limits).is_err());
    v1_with_v2_fields.as_object_mut().unwrap().remove("entities");
    v1_with_v2_fields["artists"] = json!([{ "key": "a", "name": "A", "kind": "artist" }]);
    v1_with_v2_fields["categories"][0]["options"][0]["artists"] = json!([{ "key": "a", "roles": ["primary"] }]);
    let v1 = parse_and_validate(&v1_with_v2_fields.to_string(), &limits).unwrap();
    let adapted = adapt_v1_to_v2(&v1);
    assert_eq!(adapted.schema_version, 2);
    assert_eq!(adapted.entities[0].kind, Field::Value("person".into()));
    assert!(matches!(adapted.categories[0].options, Field::Value(ref opts) if matches!(opts[0].entities, Field::Value(_))));
}

#[tokio::test]
async fn v2_import_persists_kinds_groups_visual_entity_and_exports_manifest_v5() {
    crate::http_tests::test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let actor = crate::http_tests::seed_user(
        &format!("v2-import-{suffix}"),
        &format!("v2-import-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let mut doc = v2_doc();
    doc["event"]["key"] = json!(format!("globo-{suffix}"));
    for ent in doc["entities"].as_array_mut().unwrap() {
        ent["key"] = json!(format!("{}-{suffix}", ent["key"].as_str().unwrap()));
    }
    doc["categories"][0]["options"][0]["visualEntityKey"] = json!(format!("ainda-estou-aqui-{suffix}"));
    for cat in doc["categories"].as_array_mut().unwrap() {
        for opt in cat["options"].as_array_mut().unwrap() {
            if let Some(arr) = opt.get_mut("entities").and_then(|v| v.as_array_mut()) {
                for entry in arr {
                    entry["key"] = json!(format!("{}-{suffix}", entry["key"].as_str().unwrap()));
                }
            }
        }
    }

    let prev = preview(
        PreviewRequest {
            content: doc.to_string(),
            mode: ImportMode::Merge,
            decisions: Decisions::default(),
        },
        &actor,
    )
    .await
    .unwrap();
    assert!(prev.conflicts.is_empty(), "{:?}", prev.conflicts);
    assert!(prev.warnings.is_empty(), "{:?}", prev.warnings);

    let report = apply(
        ApplyRequest {
            plan_id: prev.plan_id.unwrap(),
            state_token: prev.state_token.unwrap(),
            confirm_sync: false,
        },
        &actor,
    )
    .await
    .unwrap();

    let (group, visual_kind): (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT pi.category_group, ce.kind
         FROM prediction_items pi
         JOIN custom_question_options o ON o.item_id=pi.id
         LEFT JOIN catalog_entities ce ON ce.id=o.visual_entity_id
         WHERE pi.event_version_id=?1 AND pi.external_key='melhor-atriz-drama' AND o.external_key='fernanda-torres'",
    )
    .bind(&report.version_id)
    .fetch_one(crate::db::pool())
    .await
    .unwrap();
    assert_eq!(group.as_deref(), Some("Cinema"));
    assert_eq!(visual_kind.as_deref(), Some("movie"));

    let (manifest, json_str) =
        crate::custom_event_manifest::export_for_working_event(&report.event_id)
            .await
            .unwrap();
    let exported: serde_json::Value = serde_json::from_str(&json_str).unwrap();
    assert_eq!(exported["schemaVersion"], 5);
    assert!(exported["entities"].is_array());
    assert!(exported.get("artists").is_none());
    assert_eq!(exported["items"][0]["group"], "Cinema");
    assert!(exported["items"][0]["options"][0]["visualEntityId"].is_string());
    assert_eq!(exported["items"][0]["options"][0]["entities"][0]["roles"], json!(["actor"]));
    let reparsed = crate::custom_event_manifest::parse_and_validate(&json_str).unwrap();
    assert_eq!(
        crate::custom_event_manifest::fingerprint(&manifest).unwrap(),
        crate::custom_event_manifest::fingerprint(&reparsed).unwrap()
    );
}
