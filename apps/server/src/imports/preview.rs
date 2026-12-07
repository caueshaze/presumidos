use super::*;
use crate::{custom_event_manifest as manifest, error::ServerFnError};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRequest {
    pub content: String,
    pub mode: ImportMode,
    #[serde(default)]
    pub decisions: Decisions,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedPlan {
    pub source: BulkImport,
    pub target_event_id: Option<String>,
    pub slug: String,
    pub projection: Projection,
    pub artist_writes: Vec<ArtistWrite>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkPreview {
    pub plan_id: Option<String>,
    pub state_token: Option<String>,
    pub event_id: Option<String>,
    pub category_count: usize,
    pub option_count: usize,
    pub artist_count: usize,
    pub changes: Vec<PlanChange>,
    pub warnings: Vec<String>,
    pub conflicts: Vec<String>,
    pub current_manifest: Option<manifest::CustomEventManifest>,
    pub projected_manifest: Option<manifest::CustomEventManifest>,
    pub artist_writes: Vec<ArtistWrite>,
}

pub fn mode_name(mode: ImportMode) -> &'static str {
    match mode {
        ImportMode::Merge => "merge",
        ImportMode::CreateOnly => "create_only",
        ImportMode::Sync => "sync",
    }
}

async fn event_target(
    conn: &mut SqliteConnection,
    source: &BulkImport,
    decisions: &Decisions,
) -> Result<(Option<String>, String, Vec<String>), ServerFnError> {
    let slug = crate::custom_events::slugify(&source.event.key);
    let mapped: Option<String> =
        sqlx::query_scalar("SELECT event_id FROM import_event_keys WHERE external_key=?1")
            .bind(&source.event.key)
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| crate::security::internal_error("bulk_event_key", e))?;
    let by_slug: Option<String> = sqlx::query_scalar("SELECT id FROM events WHERE slug=?1")
        .bind(&slug)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| crate::security::internal_error("bulk_event_slug", e))?;
    let mut conflicts = Vec::new();
    if let (Some(mapped), Some(chosen)) = (&mapped, &decisions.event_id) {
        if mapped != chosen {
            conflicts.push("A chave do evento já está vinculada a outro evento.".into());
        }
    }
    let target = mapped.or_else(|| decisions.event_id.clone());
    if target.is_none() && by_slug.is_some() {
        conflicts.push(
            "Já existe evento com este slug; selecione-o explicitamente ou altere a chave.".into(),
        );
    }
    if let Some(id) = &target {
        let row: Option<(String, String, Option<String>)> =
            sqlx::query_as("SELECT slug,kind,archived_at FROM events WHERE id=?1")
                .bind(id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(|e| crate::security::internal_error("bulk_event_target", e))?;
        match row {
            Some((actual, kind, archived)) if kind == "custom" && archived.is_none() => {
                return Ok((target, actual, conflicts))
            }
            _ => conflicts
                .push("Evento selecionado não existe, não é customizado ou está arquivado.".into()),
        }
    }
    Ok((target, slug, conflicts))
}

pub async fn current_event(
    conn: &mut SqliteConnection,
    id: &str,
) -> Result<manifest::CustomEventManifest, ServerFnError> {
    let version:Option<(String,)>=sqlx::query_as("SELECT COALESCE((SELECT id FROM event_versions WHERE event_id=?1 AND state='working' ORDER BY version_number DESC LIMIT 1),current_published_version_id) FROM events WHERE id=?1").bind(id).fetch_optional(&mut *conn).await.map_err(|e|crate::security::internal_error("bulk_current_version",e))?;
    let version = version
        .map(|v| v.0)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| crate::security::public_error("Evento sem versão para importar."))?;
    let count: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM prediction_items WHERE event_version_id=?1")
            .bind(&version)
            .fetch_one(&mut *conn)
            .await
            .map_err(|e| crate::security::internal_error("bulk_current_count", e))?;
    if count.0 > 0 {
        return manifest::load_manifest_conn(conn, id, Some(&version)).await;
    }
    let row:(String,String,Option<String>,Option<String>,Option<String>,Option<String>,Option<String>,Option<String>,Option<String>,Option<String>)=sqlx::query_as("SELECT v.name,e.slug,v.description,e.starts_at,e.ends_at,v.cover_url,a.sha256,a.media_type,v.external_url,e.kind FROM event_versions v JOIN events e ON e.id=v.event_id LEFT JOIN assets a ON a.id=v.cover_asset_id WHERE v.id=?1 AND e.id=?2")
        .bind(&version).bind(id).fetch_one(&mut *conn).await.map_err(|e|crate::security::internal_error("bulk_empty_event",e))?;
    Ok(manifest::CustomEventManifest {
        schema_version: 4,
        name: row.0,
        slug: row.1,
        kind: row.9.unwrap_or_else(|| "custom".into()),
        description: row.2,
        starts_at: row.3,
        ends_at: row.4,
        cover_url: row.5,
        cover_asset: row
            .6
            .zip(row.7)
            .map(|(sha256, media_type)| manifest::AssetReference {
                kind: "asset".into(),
                sha256,
                media_type,
            }),
        external_url: row.8,
        artists: Vec::new(),
        items: Vec::new(),
    })
}

pub async fn preview(request: PreviewRequest, actor: &str) -> Result<BulkPreview, ServerFnError> {
    let source = parse_and_validate(&request.content, &Limits::default())
        .map_err(crate::security::public_error)?;
    let db = crate::db::pool();
    let mut tx = db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|e| crate::security::internal_error("bulk_preview_begin", e))?;
    let (event_id, slug, mut conflicts) =
        event_target(&mut tx, &source, &request.decisions).await?;
    let current = if let Some(id) = &event_id {
        Some(current_event(&mut tx, id).await?)
    } else {
        None
    };
    let resolved_source = resolve_option_keys(&mut tx, event_id.as_deref(), &source).await?;
    // Existing options are completely ignored in create-only mode, including
    // their supplied credits. Do not create or resolve unused artists for them.
    let mut identity_source = resolved_source.clone();
    if request.mode == ImportMode::CreateOnly {
        if let Some(existing) = &current {
            for category in &mut identity_source.categories {
                if let Some(item) = existing
                    .items
                    .iter()
                    .find(|i| i.external_key == category.key)
                {
                    if let Field::Value(options) = &mut category.options {
                        options
                            .retain(|o| !item.options.iter().any(|old| old.external_key == o.key));
                    }
                }
            }
        }
    }
    let identities =
        resolve_artists(&mut tx, &identity_source, request.mode, &request.decisions).await?;
    conflicts.extend(identities.conflicts);
    let mut warnings = identities.warnings;
    if request.mode == ImportMode::CreateOnly {
        if let Some(existing) = &current {
            for category in &resolved_source.categories {
                if let Some(item) = existing
                    .items
                    .iter()
                    .find(|i| i.external_key == category.key)
                {
                    if !matches!(category.name, Field::Missing)
                        || !matches!(category.lock_at, Field::Missing)
                        || !matches!(category.reveal_at, Field::Missing)
                    {
                        warnings.push(format!(
                            "Dados da categoria existente '{}' serão preservados.",
                            category.key
                        ));
                    }
                    if let Field::Value(options) = &category.options {
                        for option in options
                            .iter()
                            .filter(|o| item.options.iter().any(|old| old.external_key == o.key))
                        {
                            warnings.push(format!(
                                "Dados e participantes da opção existente '{}/{}' serão ignorados.",
                                category.key, option.key
                            ));
                        }
                    }
                }
            }
        }
    }
    if !matches!(source.event.year, Field::Missing) {
        warnings.push("event.year não será armazenado nesta versão.".into());
    }
    if source
        .artists
        .iter()
        .any(|a| !matches!(a.kind, Field::Missing))
    {
        warnings.push("artist.kind não será armazenado nesta versão.".into());
    }
    if source
        .categories
        .iter()
        .any(|c| !matches!(c.group, Field::Missing))
    {
        warnings.push("category.group não será armazenado nesta versão.".into());
    }
    let option_count = source
        .categories
        .iter()
        .map(|c| {
            if let Field::Value(v) = &c.options {
                v.len()
            } else {
                0
            }
        })
        .sum();
    let mut out = BulkPreview {
        plan_id: None,
        state_token: None,
        event_id: event_id.clone(),
        category_count: source.categories.len(),
        option_count,
        artist_count: identities.artists.len(),
        changes: Vec::new(),
        warnings,
        conflicts,
        current_manifest: current.clone(),
        projected_manifest: None,
        artist_writes: Vec::new(),
    };
    if !out.conflicts.is_empty() {
        tx.rollback().await.ok();
        return Ok(out);
    }
    let projection = project(
        &resolved_source,
        current,
        &slug,
        &identities.artists,
        request.mode,
    )
    .map_err(crate::security::public_error)?;
    out.changes = projection.changes.clone();
    out.projected_manifest = Some(projection.manifest.clone());
    out.artist_writes = identities.writes.clone();
    let prepared = PreparedPlan {
        source,
        target_event_id: event_id.clone(),
        slug: slug.clone(),
        projection,
        artist_writes: identities.writes,
    };
    let payload = serde_json::to_string(&prepared)
        .map_err(|e| crate::security::internal_error("bulk_preview_payload", e))?;
    let decisions = serde_json::to_string(&request.decisions)
        .map_err(|e| crate::security::internal_error("bulk_preview_decisions", e))?;
    let mode = mode_name(request.mode);
    let state = state_token(
        &mut tx,
        event_id.as_deref(),
        &prepared.source.event.key,
        &slug,
        &payload,
        &decisions,
        mode,
    )
    .await?;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO import_plans(id,actor_user_id,payload_json,decisions_json,mode,target_event_id,event_key,target_slug,state_token,expires_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,datetime('now','+30 minutes'))")
        .bind(&id).bind(actor).bind(&payload).bind(&decisions).bind(mode).bind(&event_id).bind(&prepared.source.event.key).bind(&slug).bind(&state).execute(&mut *tx).await.map_err(|e|crate::security::internal_error("bulk_plan_save",e))?;
    tx.commit()
        .await
        .map_err(|e| crate::security::internal_error("bulk_preview_commit", e))?;
    out.plan_id = Some(id);
    out.state_token = Some(state);
    Ok(out)
}
