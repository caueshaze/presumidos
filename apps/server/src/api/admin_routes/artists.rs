use super::super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Artist {
    id: String,
    name: String,
    kind: String,
    external_reference: Option<String>,
    image_url: Option<String>,
    image_asset_id: Option<String>,
    usage_count: i64,
    event_count: i64,
    tmdb_resource_type: Option<String>,
    tmdb_resource_id: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CatalogFilter {
    kind: Option<String>,
    q: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtistBody {
    name: String,
    #[serde(default)]
    kind: Option<String>,
    external_reference: Option<String>,
    image_url: Option<String>,
}

fn normalize_kind(kind: Option<String>) -> Result<String, ServerFnError> {
    let Some(raw) = kind.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) else {
        return Ok("person".into());
    };
    if raw == "artist" {
        return Ok("person".into());
    }
    if crate::custom_event_manifest::ENTITY_KINDS.contains(&raw.as_str()) {
        return Ok(raw);
    }
    Err(crate::security::public_error("Tipo de entidade inválido."))
}

fn normalize_artist(
    body: ArtistBody,
) -> Result<(String, String, Option<String>, Option<String>), ServerFnError> {
    let name = crate::security::normalize_required_text("Nome da entidade", body.name, 1, 240)?;
    let kind = normalize_kind(body.kind)?;
    let external = body
        .external_reference
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if external.as_ref().is_some_and(|s| s.len() > 500) {
        return Err(crate::security::public_error(
            "Referência externa muito longa.",
        ));
    }
    let url =
        crate::custom_event_manifest::validate_optional_http_url(body.image_url, "URL da imagem")
            .map_err(crate::security::public_error)?;
    Ok((name, kind, external, url))
}

pub(crate) async fn admin_artists(Query(filter): Query<CatalogFilter>) -> ApiResult<impl IntoResponse> {
    crate::auth::require_admin("").await?;
    let kind = filter
        .kind
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .map(|s| if s == "artist" { "person".into() } else { s });
    if let Some(ref k) = kind {
        if !crate::custom_event_manifest::ENTITY_KINDS.contains(&k.as_str()) {
            return Err(crate::security::public_error("Tipo de entidade inválido.").into());
        }
    }
    let mut entities = sqlx::query_as::<_, Artist>(
        "SELECT e.id, e.name, e.kind, e.external_reference, e.image_url, e.image_asset_id,
                (SELECT COUNT(*) FROM option_entities oe WHERE oe.entity_id = e.id) AS usage_count,
                (SELECT COUNT(DISTINCT pi.event_id)
                 FROM option_entities oe
                 JOIN custom_question_options o ON o.id = oe.option_id
                 JOIN prediction_items pi ON pi.id = o.item_id
                 WHERE oe.entity_id = e.id) AS event_count,
                tr.resource_type AS tmdb_resource_type, tr.resource_id AS tmdb_resource_id
         FROM catalog_entities e
         LEFT JOIN catalog_entity_tmdb_refs tr ON tr.entity_id=e.id
         WHERE (?1 IS NULL OR e.kind = ?1)
         ORDER BY e.name COLLATE NOCASE, e.id",
    )
    .bind(&kind)
    .fetch_all(crate::db::pool())
    .await
    .map_err(|e| crate::security::internal_error("artist_list", e))?;
    if let Some(q) = filter.q.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
        entities.retain(|e| {
            e.name.to_lowercase().contains(&q)
                || e.external_reference
                    .as_ref()
                    .is_some_and(|r| r.to_lowercase().contains(&q))
        });
    }
    Ok(Json(entities))
}

pub(crate) async fn admin_artist_create(
    headers: HeaderMap,
    Json(body): Json<ArtistBody>,
) -> ApiResult<impl IntoResponse> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    let (name, kind, external, url) = normalize_artist(body)?;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO catalog_entities(id,name,kind,external_reference,image_url) VALUES(?1,?2,?3,?4,?5)")
        .bind(&id)
        .bind(&name)
        .bind(&kind)
        .bind(&external)
        .bind(&url)
        .execute(crate::db::pool())
        .await
        .map_err(|e| crate::security::internal_error("artist_create", e))?;
    crate::security::append_audit_log(
        crate::db::pool(),
        Some(&session.user_id),
        "catalog_entity_created",
        "catalog_entity",
        Some(&id),
        None,
        json!({"name":name,"kind":kind}),
    )
    .await?;
    Ok(Json(json!({"id":id})))
}

pub(crate) async fn admin_artist_update(
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<ArtistBody>,
) -> ApiResult<StatusCode> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    crate::security::validate_uuid("Entidade", &id)?;
    let (name, kind, external, url) = normalize_artist(body)?;
    let result = sqlx::query("UPDATE catalog_entities SET name=?2,kind=?3,external_reference=?4,image_url=?5,image_asset_id=CASE WHEN ?5 IS NOT NULL THEN NULL ELSE image_asset_id END,updated_at=datetime('now') WHERE id=?1")
        .bind(&id).bind(name).bind(kind).bind(external).bind(url).execute(crate::db::pool()).await.map_err(|e| crate::security::internal_error("artist_update", e))?;
    if result.rows_affected() == 0 {
        return Err(crate::security::public_error("Entidade não encontrada.").into());
    }
    crate::security::append_audit_log(
        crate::db::pool(),
        Some(&session.user_id),
        "catalog_entity_updated",
        "catalog_entity",
        Some(&id),
        None,
        json!({}),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn admin_artist_delete(
    Path(id): Path<String>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    crate::security::validate_uuid("Entidade", &id)?;
    let result = sqlx::query("DELETE FROM catalog_entities WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM option_entities WHERE entity_id=?1) AND NOT EXISTS(SELECT 1 FROM custom_question_options WHERE visual_entity_id=?1)")
        .bind(&id).execute(crate::db::pool()).await.map_err(|e| crate::security::internal_error("artist_delete", e))?;
    if result.rows_affected() == 0 {
        return Err(crate::security::public_error(
            "Entidade não encontrada ou vinculada a indicações.",
        )
        .into());
    }
    crate::security::append_audit_log(
        crate::db::pool(),
        Some(&session.user_id),
        "catalog_entity_deleted",
        "catalog_entity",
        Some(&id),
        None,
        json!({}),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn admin_artist_image_upload(
    Path(id): Path<String>,
    headers: HeaderMap,
    multipart: Multipart,
) -> ApiResult<impl IntoResponse> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    let bytes = multipart_bytes(multipart).await?;
    Ok(Json(
        crate::assets::upload_artist_image(&id, bytes, &session.user_id).await?,
    ))
}

pub(crate) async fn admin_artist_image_remove(
    Path(id): Path<String>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    crate::security::validate_uuid("Entidade", &id)?;
    let result = sqlx::query("UPDATE catalog_entities SET image_asset_id=NULL,image_url=NULL,updated_at=datetime('now') WHERE id=?1")
        .bind(&id).execute(crate::db::pool()).await.map_err(|e| crate::security::internal_error("artist_image_remove", e))?;
    if result.rows_affected() == 0 {
        return Err(crate::security::public_error("Entidade não encontrada.").into());
    }
    Ok(StatusCode::NO_CONTENT)
}
