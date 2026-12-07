use super::*;

pub async fn preview(bytes: &[u8]) -> Result<PackagePreview, ServerFnError> {
    let package = parse(bytes)?;
    let mut plan = crate::custom_event_manifest::preview_manifest(
        &package.manifest,
        &package.assets.keys().cloned().collect::<HashSet<_>>(),
    )
    .await?;
    if let Some(mappings) = &package.mappings {
        let mut conn = crate::db::pool()
            .acquire()
            .await
            .map_err(|e| crate::security::internal_error("package_mapping_preview_conn", e))?;
        let target: Option<String> = sqlx::query_scalar("SELECT id FROM events WHERE slug=?1")
            .bind(&package.manifest.slug)
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| crate::security::internal_error("package_mapping_target", e))?;
        let conflicts =
            crate::event_package_mappings::conflicts(&mut conn, mappings, target.as_deref())
                .await?;
        if !conflicts.is_empty() {
            plan.action = ImportAction::Conflict;
            plan.blocked_changes
                .extend(conflicts.into_iter().map(|change| {
                    crate::custom_event_manifest::ManifestDiffEntry {
                        category: "blocked".into(),
                        path: "Mapeamentos externos".into(),
                        change,
                    }
                }));
        }
    }
    let mut existing = 0usize;
    for hash in expected_hashes(&package.manifest) {
        existing += crate::assets::has_complete_asset(&hash).await? as usize;
    }
    Ok(PackagePreview {
        manifest: plan,
        asset_count: package.assets.len(),
        existing_asset_count: existing,
        added_asset_count: package.assets.len().saturating_sub(existing),
    })
}
