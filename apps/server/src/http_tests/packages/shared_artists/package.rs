use super::*;

#[tokio::test]
#[ignore = "usa processos isolados e dois bancos SQLite"]
async fn shared_artist_package_across_databases() {
    if let Ok(stage) = std::env::var("ARTIST_PACKAGE_STAGE") {
        let root = PathBuf::from(std::env::var("ARTIST_PACKAGE_ROOT").unwrap());
        let (db, assets) = (
            root.join(format!("{stage}.db")),
            root.join(format!("{stage}-assets")),
        );
        package_smoke_env(&db, &assets);
        crate::db::init().await;
        let actor = seed_user(
            &format!("artist-{stage}"),
            &format!("artist-{stage}@example.test"),
            "Senha-forte-123",
            true,
        )
        .await;
        let image = package_smoke_master([40, 70, 90]);
        let hash = hex::encode(sha2::Sha256::digest(&image));
        let asset_id = if stage == "dest-fresh" {
            None
        } else {
            Some(
                crate::assets::ingest_package_master(&image, &hash, &actor)
                    .await
                    .unwrap(),
            )
        };
        if stage == "source" {
            let asset_id = asset_id.unwrap();
            fs::write(root.join("source-id"), &asset_id).unwrap();
            let artist = uuid::Uuid::new_v4().to_string();
            let content = json!({"schemaVersion":4,"name":"Grammy","slug":"artist-transfer","kind":"custom",
                "artists":[{"id":artist,"name":"Artista","externalReference":"ref-1","imageAsset":{"kind":"asset","sha256":hash,"mediaType":"image/webp"}}],
                "items":[{"externalKey":"album","kind":"single_choice","title":"Álbum","lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-01T00:00:00Z",
                "options":[{"externalKey":"a","label":"Álbum A","artists":[{"artistId":artist,"roles":["primary","composer"]}]},{"externalKey":"b","label":"Álbum B"}]}]}).to_string();
            let preview = crate::custom_event_manifest::preview(&content)
                .await
                .unwrap();
            let applied = crate::custom_event_manifest::apply_admin(
                &content,
                &preview.base_fingerprint,
                &actor,
            )
            .await
            .unwrap();
            let package = crate::event_package::export(&applied.event_id.unwrap())
                .await
                .unwrap();
            let parsed = crate::event_package::parse(&package).unwrap();
            assert_eq!(parsed.assets.len(), 1);
            assert!(parsed.assets.contains_key(&hash));
            fs::write(root.join("artist.zip"), package).unwrap();
        } else {
            let package = fs::read(root.join("artist.zip")).unwrap();
            if let Some(id) = &asset_id {
                assert_ne!(*id, fs::read_to_string(root.join("source-id")).unwrap());
                let imported = crate::event_package::parse(&package).unwrap();
                let artist = &imported.manifest.artists[0];
                sqlx::query("INSERT INTO catalog_entities(id,name,external_reference,image_asset_id) VALUES(?1,?2,?3,?4)")
                    .bind(&artist.id).bind(&artist.name).bind(&artist.external_reference).bind(id).execute(crate::db::pool()).await.unwrap();
            }
            let preview = crate::event_package::preview(&package).await.unwrap();
            assert_eq!(
                preview.manifest.action,
                crate::custom_event_manifest::ImportAction::Create
            );
            assert_eq!(
                preview.existing_asset_count,
                usize::from(asset_id.is_some())
            );
            if asset_id.is_none() {
                assert!(preview
                    .manifest
                    .safe_changes
                    .iter()
                    .any(|c| c.path.contains("Artista")));
            }
            let applied =
                crate::event_package::apply(&package, &preview.manifest.base_fingerprint, &actor)
                    .await
                    .unwrap();
            let event = applied.result.event_id.unwrap();
            let preview = crate::event_package::preview(&package).await.unwrap();
            assert_eq!(
                preview.manifest.action,
                crate::custom_event_manifest::ImportAction::NoChange
            );
            let repeated =
                crate::event_package::apply(&package, &preview.manifest.base_fingerprint, &actor)
                    .await
                    .unwrap();
            assert_eq!(
                repeated.result.action,
                crate::custom_event_manifest::ImportAction::NoChange
            );
            let role_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM option_entity_roles r JOIN custom_question_options o ON o.id=r.option_id JOIN prediction_items p ON p.id=o.item_id WHERE p.event_id=?1")
                .bind(&event).fetch_one(crate::db::pool()).await.unwrap();
            assert_eq!(role_count.0, 2);
            let export =
                crate::event_package::parse(&crate::event_package::export(&event).await.unwrap())
                    .unwrap();
            let artist = &export.manifest.artists[0];
            assert_eq!(
                crate::custom_event_manifest::option_participants(
                    &export.manifest.items[0].options[0]
                )[0]
                .roles,
                vec!["primary", "composer"]
            );
            assert_eq!(artist.image_asset.as_ref().unwrap().sha256, hash);
            let stored: (String,) =
                sqlx::query_as("SELECT image_asset_id FROM catalog_entities WHERE id=?1")
                    .bind(&artist.id)
                    .fetch_one(crate::db::pool())
                    .await
                    .unwrap();
            assert_ne!(
                stored.0,
                fs::read_to_string(root.join("source-id")).unwrap()
            );
            if let Some(id) = &asset_id {
                assert_eq!(&stored.0, id);
            }
            sqlx::query("UPDATE catalog_entities SET name='Divergente' WHERE id=?1")
                .bind(&artist.id)
                .execute(crate::db::pool())
                .await
                .unwrap();
            let conflict = crate::event_package::preview(&package).await.unwrap();
            assert_eq!(
                conflict.manifest.action,
                crate::custom_event_manifest::ImportAction::Conflict
            );
            assert!(crate::event_package::apply(
                &package,
                &conflict.manifest.base_fingerprint,
                &actor
            )
            .await
            .is_err());
            let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM catalog_entities")
                .fetch_one(crate::db::pool())
                .await
                .unwrap();
            assert_eq!(count.0, 1);
        }
        return;
    }
    let root = std::env::temp_dir().join(format!("artist-transfer-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    for stage in ["source", "dest-existing", "dest-fresh"] {
        let status = Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("http_tests::packages::shared_artists::package::shared_artist_package_across_databases")
            .arg("--ignored")
            .arg("--nocapture")
            .env("ARTIST_PACKAGE_ROOT", &root)
            .env("ARTIST_PACKAGE_STAGE", stage)
            .status()
            .unwrap();
        assert!(status.success(), "stage {stage} failed");
    }
    fs::remove_dir_all(root).unwrap();
}
