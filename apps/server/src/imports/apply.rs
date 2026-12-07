use super::*;
use crate::{custom_event_manifest as manifest, error::ServerFnError};
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyRequest {
    pub plan_id: String,
    pub state_token: String,
    #[serde(default)]
    pub confirm_sync: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReport {
    pub plan_id: String,
    pub event_id: String,
    pub version_id: String,
    pub category_count: usize,
    pub option_count: usize,
    pub artist_count: usize,
    pub changes: Vec<PlanChange>,
}

async fn artist_writes(
    tx: &mut Transaction<'_, Sqlite>,
    artists: &[ArtistWrite],
) -> Result<(), ServerFnError> {
    for write in artists {
        let a = &write.artist;
        let asset_id: Option<String> = if let Some(asset) = &a.image_asset {
            Some(
                sqlx::query_scalar("SELECT id FROM assets WHERE sha256=?1")
                    .bind(&asset.sha256)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(|e| crate::security::internal_error("bulk_artist_asset", e))?,
            )
        } else {
            None
        };
        if write.create {
            sqlx::query("INSERT INTO catalog_entities(id,name,kind,external_reference,image_url,image_asset_id) VALUES(?1,?2,?3,?4,?5,?6)").bind(&a.id).bind(&a.name).bind(&a.kind).bind(&a.external_reference).bind(&a.image_url).bind(asset_id).execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_artist_create",e))?;
        } else if write.update {
            sqlx::query("UPDATE catalog_entities SET name=?2,kind=?3,external_reference=?4,image_url=?5,image_asset_id=?6,updated_at=datetime('now') WHERE id=?1").bind(&a.id).bind(&a.name).bind(&a.kind).bind(&a.external_reference).bind(&a.image_url).bind(asset_id).execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_artist_update",e))?;
        }
        sqlx::query("INSERT INTO import_entity_keys(external_key,entity_id) VALUES(?1,?2) ON CONFLICT(external_key) DO NOTHING").bind(&write.key).bind(&a.id).execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_artist_alias",e))?;
    }
    Ok(())
}
async fn working_version(
    tx: &mut Transaction<'_, Sqlite>,
    plan: &PreparedPlan,
    actor: &str,
) -> Result<(String, String, manifest::CustomEventManifest), ServerFnError> {
    let target = if let Some(id) = &plan.target_event_id {
        id.clone()
    } else {
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO events(id,name,slug,kind,status,created_by,starts_at,ends_at,description,cover_url,external_url,pool_creation_enabled) VALUES(?1,?2,?3,'custom','draft',?4,?5,?6,?7,?8,?9,1)")
            .bind(&id).bind(&plan.projection.manifest.name).bind(&plan.slug).bind(actor).bind(&plan.projection.manifest.starts_at).bind(&plan.projection.manifest.ends_at).bind(&plan.projection.manifest.description).bind(&plan.projection.manifest.cover_url).bind(&plan.projection.manifest.external_url).execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_event_create",e))?;
        id
    };
    let working:Option<(String,)>=sqlx::query_as("SELECT id FROM event_versions WHERE event_id=?1 AND state='working' ORDER BY version_number DESC LIMIT 1").bind(&target).fetch_optional(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_working_find",e))?;
    if let Some((version,)) = working {
        let current = current_event(&mut **tx, &target).await?;
        return Ok((target, version, current));
    }
    let previous = if plan.target_event_id.is_some() {
        Some(current_event(&mut **tx, &target).await?)
    } else {
        None
    };
    let next: (i64,) = sqlx::query_as(
        "SELECT COALESCE(MAX(version_number),0)+1 FROM event_versions WHERE event_id=?1",
    )
    .bind(&target)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| crate::security::internal_error("bulk_version_number", e))?;
    let version = uuid::Uuid::new_v4().to_string();
    let base = if let Some(m) = &previous {
        if m.items.is_empty() {
            manifest::draft_fingerprint(&m.slug)
        } else {
            manifest::fingerprint(m).map_err(crate::security::public_error)?
        }
    } else {
        manifest::draft_fingerprint(&plan.slug)
    };
    let current = previous.unwrap_or_else(|| manifest::CustomEventManifest {
        schema_version: 4,
        name: plan.projection.manifest.name.clone(),
        slug: plan.slug.clone(),
        kind: "custom".into(),
        description: None,
        starts_at: None,
        ends_at: None,
        cover_url: None,
        cover_asset: None,
        external_url: None,
        artists: Vec::new(),
        items: Vec::new(),
    });
    let cover: Option<String> = if let Some(asset) = &current.cover_asset {
        Some(
            sqlx::query_scalar("SELECT id FROM assets WHERE sha256=?1")
                .bind(&asset.sha256)
                .fetch_one(&mut **tx)
                .await
                .map_err(|e| crate::security::internal_error("bulk_copy_cover", e))?,
        )
    } else {
        None
    };
    sqlx::query("INSERT INTO event_versions(id,event_id,version_number,state,is_current_published,name,description,cover_url,cover_asset_id,external_url,fingerprint,base_fingerprint,created_by) VALUES(?1,?2,?3,'working',0,?4,?5,?6,?7,?8,?9,?9,?10)")
        .bind(&version).bind(&target).bind(next.0).bind(&current.name).bind(&current.description).bind(&current.cover_url).bind(cover).bind(&current.external_url).bind(&base).bind(actor).execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_working_create",e))?;
    if !current.items.is_empty() {
        manifest::insert_items(tx, &target, &version, &current).await?;
    }
    Ok((target, version, current))
}

pub async fn apply(request: ApplyRequest, actor: &str) -> Result<ApplyReport, ServerFnError> {
    crate::security::validate_uuid("Plano", &request.plan_id)?;
    let mut tx = crate::db::pool()
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|e| crate::security::internal_error("bulk_apply_begin", e))?;
    let row:Option<(String,String,String,Option<String>,String,String,String)>=sqlx::query_as("SELECT payload_json,decisions_json,mode,target_event_id,event_key,target_slug,state_token FROM import_plans WHERE id=?1 AND actor_user_id=?2 AND consumed_at IS NULL AND datetime(expires_at)>datetime('now')")
        .bind(&request.plan_id).bind(actor).fetch_optional(&mut *tx).await.map_err(|e|crate::security::internal_error("bulk_apply_plan",e))?;
    let Some((payload, decisions, mode, event_id, key, slug, expected)) = row else {
        return Err(crate::security::public_error(
            "Plano inexistente, expirado ou já utilizado.",
        ));
    };
    if mode == "sync" && !request.confirm_sync {
        return Err(crate::security::public_error(
            "Confirme separadamente a sincronização.",
        ));
    }
    if expected != request.state_token {
        return Err(crate::security::public_error("Token de plano inválido."));
    }
    let actual = state_token(
        &mut tx,
        event_id.as_deref(),
        &key,
        &slug,
        &payload,
        &decisions,
        &mode,
    )
    .await?;
    if actual != expected {
        return Err(crate::security::public_error(
            "O destino mudou desde a prévia; valide novamente.",
        ));
    }
    let plan: PreparedPlan = serde_json::from_str(&payload)
        .map_err(|e| crate::security::internal_error("bulk_plan_decode", e))?;
    let source_json = serde_json::to_string(&plan.source)
        .map_err(|e| crate::security::internal_error("bulk_source_encode", e))?;
    parse_and_validate(&source_json, &Limits::default()).map_err(crate::security::public_error)?;
    let projected_json = serde_json::to_string(&plan.projection.manifest)
        .map_err(|e| crate::security::internal_error("bulk_projection_encode", e))?;
    manifest::parse_and_validate(&projected_json).map_err(crate::security::public_error)?;
    let unchanged = if let Some(id) = &plan.target_event_id {
        let current = current_event(&mut tx, id).await?;
        !current.items.is_empty()
            && manifest::fingerprint(&current).map_err(crate::security::public_error)?
                == manifest::fingerprint(&plan.projection.manifest)
                    .map_err(crate::security::public_error)?
    } else {
        false
    };
    artist_writes(&mut tx, &plan.artist_writes).await?;
    let (event, version) = if unchanged {
        let id = plan
            .target_event_id
            .as_ref()
            .expect("unchanged event exists");
        let version: String = sqlx::query_scalar("SELECT COALESCE((SELECT id FROM event_versions WHERE event_id=?1 AND state='working' ORDER BY version_number DESC LIMIT 1),current_published_version_id) FROM events WHERE id=?1")
            .bind(id).fetch_one(&mut *tx).await.map_err(|e| crate::security::internal_error("bulk_existing_version", e))?;
        (id.clone(), version)
    } else {
        let (event, version, current) = working_version(&mut tx, &plan, actor).await?;
        reconcile(
            &mut tx,
            &event,
            &version,
            &current,
            &plan.projection.manifest,
        )
        .await?;
        (event, version)
    };
    sqlx::query("INSERT INTO import_event_keys(external_key,event_id) VALUES(?1,?2) ON CONFLICT(external_key) DO NOTHING").bind(&key).bind(&event).execute(&mut *tx).await.map_err(|e|crate::security::internal_error("bulk_event_alias",e))?;
    for category in &plan.source.categories {
        sqlx::query("INSERT INTO import_category_keys(event_id,external_key,item_key) VALUES(?1,?2,?2) ON CONFLICT(event_id,external_key) DO NOTHING").bind(&event).bind(&category.key).execute(&mut *tx).await.map_err(|e|crate::security::internal_error("bulk_category_alias",e))?;
        if let Field::Value(options) = &category.options {
            for option in options {
                sqlx::query("INSERT INTO import_option_keys(event_id,category_key,external_key,option_key) VALUES(?1,?2,?3,?3) ON CONFLICT(event_id,category_key,external_key) DO NOTHING").bind(&event).bind(&category.key).bind(&option.key).execute(&mut *tx).await.map_err(|e|crate::security::internal_error("bulk_option_alias",e))?;
            }
        }
    }
    let report = ApplyReport {
        plan_id: request.plan_id.clone(),
        event_id: event.clone(),
        version_id: version,
        category_count: plan.projection.manifest.items.len(),
        option_count: plan
            .projection
            .manifest
            .items
            .iter()
            .map(|i| i.options.len())
            .sum(),
        artist_count: plan.artist_writes.len(),
        changes: plan.projection.changes,
    };
    let report_json = serde_json::to_string(&report)
        .map_err(|e| crate::security::internal_error("bulk_report_encode", e))?;
    sqlx::query("UPDATE import_plans SET consumed_at=datetime('now'),report_json=?2 WHERE id=?1 AND consumed_at IS NULL").bind(&request.plan_id).bind(report_json).execute(&mut *tx).await.map_err(|e|crate::security::internal_error("bulk_plan_consume",e))?;
    sqlx::query("INSERT INTO audit_logs(id,actor_user_id,action,target_type,target_id,ip_address,details_json) VALUES(?1,?2,'bulk_event_imported','event',?3,NULL,?4)")
        .bind(uuid::Uuid::new_v4().to_string()).bind(actor).bind(&event).bind(serde_json::json!({"planId":request.plan_id,"mode":mode,"categoryCount":report.category_count,"optionCount":report.option_count}).to_string()).execute(&mut *tx).await.map_err(|e|crate::security::internal_error("bulk_audit",e))?;
    tx.commit()
        .await
        .map_err(|e| crate::security::internal_error("bulk_apply_commit", e))?;
    Ok(report)
}
