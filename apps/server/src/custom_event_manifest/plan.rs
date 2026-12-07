use super::*;
use crate::error::ServerFnError;
use sqlx::SqliteConnection;

pub(crate) async fn artist_plan(
    conn: &mut SqliteConnection,
    m: &CustomEventManifest,
) -> Result<(Vec<ManifestDiffEntry>, Vec<ManifestDiffEntry>), ServerFnError> {
    let mut additions = Vec::new();
    let mut conflicts = Vec::new();
    for artist in &m.artists {
        let row: Option<(String,String,Option<String>,Option<String>,Option<String>)> = sqlx::query_as("SELECT a.name,a.kind,a.external_reference,a.image_url,s.sha256 FROM catalog_entities a LEFT JOIN assets s ON s.id=a.image_asset_id WHERE a.id=?1")
            .bind(&artist.id).fetch_optional(&mut *conn).await.map_err(|e| crate::security::internal_error("manifest_artist_plan", e))?;
        match row {
            None => additions.push(ManifestDiffEntry {
                category: "safe".into(),
                path: format!("Artista '{}'", artist.name),
                change: "será criado".into(),
            }),
            Some((name, kind, external, url, sha))
                if name != artist.name
                    || kind != artist.kind
                    || external != artist.external_reference
                    || url != artist.image_url
                    || sha.as_deref() != artist.image_asset.as_ref().map(|a| a.sha256.as_str()) =>
            {
                conflicts.push(ManifestDiffEntry {
                    category: "blocked".into(),
                    path: format!("Entidade '{}' ({})", artist.name, artist.id),
                    change: "cadastro global divergente".into(),
                })
            }
            _ => {}
        }
    }
    Ok((additions, conflicts))
}
#[cfg(feature = "server")]

pub async fn export_for_event(
    event_id: &str,
) -> Result<(CustomEventManifest, String), ServerFnError> {
    crate::security::validate_uuid("Evento", event_id)?;
    let m = load_manifest(crate::db::pool(), event_id).await?;
    let json = canonical_json(&m).map_err(crate::security::public_error)?;
    Ok((m, json))
}

#[cfg(feature = "server")]
pub async fn export_for_working_event(
    event_id: &str,
) -> Result<(CustomEventManifest, String), ServerFnError> {
    crate::security::validate_uuid("Evento", event_id)?;
    let db = crate::db::pool();
    let version: Option<(String,)> = sqlx::query_as(
        "SELECT id FROM event_versions WHERE event_id=?1 AND state='working' ORDER BY version_number DESC LIMIT 1",
    )
    .bind(event_id)
    .fetch_optional(db)
    .await
    .map_err(|e| crate::security::internal_error("manifest_export_working_version", e))?;
    let m = if let Some((version_id,)) = version {
        let mut conn = db.acquire().await.map_err(|e| {
            crate::security::internal_error("manifest_export_working_connection", e)
        })?;
        load_manifest_conn(&mut conn, event_id, Some(&version_id)).await?
    } else {
        load_manifest(db, event_id).await?
    };
    let json = canonical_json(&m).map_err(crate::security::public_error)?;
    Ok((m, json))
}

#[cfg(feature = "server")]
pub(crate) async fn resolve_plan(m: &CustomEventManifest) -> Result<ResolvedPlan, ServerFnError> {
    crate::assets::ensure_manifest_assets(m).await?;
    resolve_plan_inner(m).await
}

#[cfg(feature = "server")]
pub(crate) async fn resolve_plan_inner(
    m: &CustomEventManifest,
) -> Result<ResolvedPlan, ServerFnError> {
    let db = crate::db::pool();
    let mut conn = db
        .acquire()
        .await
        .map_err(|e| crate::security::internal_error("manifest_artist_connection", e))?;
    let (artist_additions, artist_conflicts) = artist_plan(&mut conn, m).await?;
    drop(conn);
    let row: Option<(String, String, String)> =
        sqlx::query_as("SELECT id,kind,status FROM events WHERE slug=?1")
            .bind(&m.slug)
            .fetch_optional(db)
            .await
            .map_err(|e| crate::security::internal_error("manifest_plan_lookup", e))?;
    let (item_count, option_count, link_count) = counts(m);
    let schema_version = canonical_schema_version(m);
    let mf = fingerprint(m).map_err(crate::security::public_error)?;
    let Some((id, kind, _status)) = row else {
        return Ok(ResolvedPlan {
            preview: ManifestPreview {
                action: if artist_conflicts.is_empty() {
                    ImportAction::Create
                } else {
                    ImportAction::Conflict
                },
                name: m.name.clone(),
                slug: m.slug.clone(),
                schema_version,
                item_count,
                option_count,
                link_count,
                manifest_fingerprint: mf,
                base_fingerprint: absent_fingerprint(&m.slug),
                safe_changes: artist_additions,
                blocked_changes: artist_conflicts,
            },
        });
    };
    if kind != "custom" {
        return Ok(ResolvedPlan {
            preview: ManifestPreview {
                action: ImportAction::Conflict,
                name: m.name.clone(),
                slug: m.slug.clone(),
                schema_version,
                item_count,
                option_count,
                link_count,
                manifest_fingerprint: mf,
                base_fingerprint: absent_fingerprint(&m.slug),
                safe_changes: Vec::new(),
                blocked_changes: vec![ManifestDiffEntry {
                    category: "blocked".into(),
                    path: "Event.slug".into(),
                    change: "já pertence a outro tipo de evento".into(),
                }],
            },
        });
    }
    let current = load_manifest(db, &id).await?;
    let base = fingerprint(&current).map_err(crate::security::public_error)?;
    let mut changes = safe_diff(&current, m);
    changes.extend(artist_additions);
    let structural = structural_diff(&current, m);
    let mut blocked: Vec<_> = structural
        .iter()
        .filter(|entry| entry.path == "Event.slug")
        .cloned()
        .collect();
    blocked.extend(artist_conflicts);
    for mut entry in structural {
        if entry.path != "Event.slug" {
            entry.category = "revision".into();
            changes.push(entry);
        }
    }
    let action = if !blocked.is_empty() {
        ImportAction::Conflict
    } else if current == *m {
        ImportAction::NoChange
    } else {
        ImportAction::SafeUpdate
    };
    Ok(ResolvedPlan {
        preview: ManifestPreview {
            action,
            name: m.name.clone(),
            slug: m.slug.clone(),
            schema_version,
            item_count,
            option_count,
            link_count,
            manifest_fingerprint: mf,
            base_fingerprint: base,
            safe_changes: changes,
            blocked_changes: blocked,
        },
    })
}

#[cfg(feature = "server")]
pub async fn preview(bytes: &str) -> Result<ManifestPreview, ServerFnError> {
    let mut m = parse_and_validate(bytes).map_err(crate::security::public_error)?;
    m.schema_version = CURRENT_SCHEMA_VERSION;
    Ok(resolve_plan(&m).await?.preview)
}

#[cfg(feature = "server")]
pub(crate) async fn preview_manifest(
    m: &CustomEventManifest,
    available_assets: &std::collections::HashSet<String>,
) -> Result<ManifestPreview, ServerFnError> {
    crate::assets::ensure_manifest_assets_available(m, available_assets).await?;
    Ok(resolve_plan_without_asset_check(m).await?.preview)
}
