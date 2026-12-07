use super::*;

pub async fn export(event_id: &str) -> Result<Vec<u8>, ServerFnError> {
    export_snapshot(event_id, false).await
}
pub async fn export_working(event_id: &str) -> Result<Vec<u8>, ServerFnError> {
    export_snapshot(event_id, true).await
}

async fn export_snapshot(event_id: &str, working: bool) -> Result<Vec<u8>, ServerFnError> {
    crate::security::validate_uuid("Evento", event_id)?;
    let mut tx = crate::db::pool()
        .begin()
        .await
        .map_err(|e| crate::security::internal_error("package_snapshot_begin", e))?;
    let version: Option<String> = if working {
        sqlx::query_scalar("SELECT id FROM event_versions WHERE event_id=?1 AND state='working' ORDER BY version_number DESC LIMIT 1")
            .bind(event_id).fetch_optional(&mut *tx).await.map_err(|e| crate::security::internal_error("package_snapshot_version", e))?
    } else {
        None
    };
    let manifest =
        crate::custom_event_manifest::load_manifest_conn(&mut tx, event_id, version.as_deref())
            .await?;
    let manifest_json = crate::custom_event_manifest::canonical_json(&manifest)
        .map_err(crate::security::public_error)?;
    let mappings = crate::event_package_mappings::export(&mut tx, event_id, &manifest).await?;
    tx.commit()
        .await
        .map_err(|e| crate::security::internal_error("package_snapshot_commit", e))?;
    export_manifest(manifest, manifest_json, mappings)
}

fn export_manifest(
    manifest: CustomEventManifest,
    manifest_json: String,
    mappings: crate::event_package_mappings::PackageMappings,
) -> Result<Vec<u8>, ServerFnError> {
    let mut hashes: Vec<_> = expected_hashes(&manifest).into_iter().collect();
    hashes.sort();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    writer
        .start_file("manifest.json", options)
        .map_err(|e| crate::security::internal_error("package_manifest_entry", e))?;
    writer
        .write_all(manifest_json.as_bytes())
        .map_err(|e| crate::security::internal_error("package_manifest_write", e))?;
    writer
        .start_file("import-mappings.json", options)
        .map_err(|e| crate::security::internal_error("package_mappings_entry", e))?;
    serde_json::to_writer(&mut writer, &mappings)
        .map_err(|e| crate::security::internal_error("package_mappings_write", e))?;
    for hash in hashes {
        let bytes = crate::assets::master_bytes_for_hash(&hash)?;
        if hex::encode(Sha256::digest(&bytes)) != hash {
            return Err(crate::security::public_error(
                "Hash do asset armazenado não confere.",
            ));
        }
        writer
            .start_file(format!("assets/{hash}.webp"), options)
            .map_err(|e| crate::security::internal_error("package_asset_entry", e))?;
        writer
            .write_all(&bytes)
            .map_err(|e| crate::security::internal_error("package_asset_write", e))?;
    }
    let output = writer
        .finish()
        .map_err(|e| crate::security::internal_error("package_finish", e))?;
    Ok(output.into_inner())
}
