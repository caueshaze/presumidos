use super::super::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Artist {
    id: String,
    name: String,
    external_reference: Option<String>,
    image_url: Option<String>,
    image_asset_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtistBody {
    name: String,
    external_reference: Option<String>,
    image_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OptionArtistsBody {
    artist_ids: Option<Vec<String>>,
    artists: Option<Vec<crate::custom_event_manifest::OptionArtist>>,
}

fn normalize_artist(
    body: ArtistBody,
) -> Result<(String, Option<String>, Option<String>), ServerFnError> {
    let name = crate::security::normalize_required_text("Nome do artista", body.name, 1, 240)?;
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
    Ok((name, external, url))
}

pub(crate) async fn admin_artists() -> ApiResult<impl IntoResponse> {
    crate::auth::require_admin("").await?;
    let artists = sqlx::query_as::<_, Artist>("SELECT id,name,external_reference,image_url,image_asset_id FROM artists ORDER BY name COLLATE NOCASE,id")
        .fetch_all(crate::db::pool()).await.map_err(|e| crate::security::internal_error("artist_list", e))?;
    Ok(Json(artists))
}

pub(crate) async fn admin_artist_create(
    headers: HeaderMap,
    Json(body): Json<ArtistBody>,
) -> ApiResult<impl IntoResponse> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    let (name, external, url) = normalize_artist(body)?;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO artists(id,name,external_reference,image_url) VALUES(?1,?2,?3,?4)")
        .bind(&id)
        .bind(&name)
        .bind(&external)
        .bind(&url)
        .execute(crate::db::pool())
        .await
        .map_err(|e| crate::security::internal_error("artist_create", e))?;
    crate::security::append_audit_log(
        crate::db::pool(),
        Some(&session.user_id),
        "artist_created",
        "artist",
        Some(&id),
        None,
        json!({"name":name}),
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
    crate::security::validate_uuid("Artista", &id)?;
    let (name, external, url) = normalize_artist(body)?;
    let result = sqlx::query("UPDATE artists SET name=?2,external_reference=?3,image_url=?4,image_asset_id=CASE WHEN ?4 IS NOT NULL THEN NULL ELSE image_asset_id END,updated_at=datetime('now') WHERE id=?1")
        .bind(&id).bind(name).bind(external).bind(url).execute(crate::db::pool()).await.map_err(|e| crate::security::internal_error("artist_update", e))?;
    if result.rows_affected() == 0 {
        return Err(crate::security::public_error("Artista não encontrado.").into());
    }
    crate::security::append_audit_log(
        crate::db::pool(),
        Some(&session.user_id),
        "artist_updated",
        "artist",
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
    crate::security::validate_uuid("Artista", &id)?;
    let result = sqlx::query("DELETE FROM artists WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM option_artists WHERE artist_id=?1)")
        .bind(&id).execute(crate::db::pool()).await.map_err(|e| crate::security::internal_error("artist_delete", e))?;
    if result.rows_affected() == 0 {
        return Err(crate::security::public_error(
            "Artista não encontrado ou vinculado a indicações.",
        )
        .into());
    }
    crate::security::append_audit_log(
        crate::db::pool(),
        Some(&session.user_id),
        "artist_deleted",
        "artist",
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
    crate::security::validate_uuid("Artista", &id)?;
    let result = sqlx::query("UPDATE artists SET image_asset_id=NULL,image_url=NULL,updated_at=datetime('now') WHERE id=?1")
        .bind(&id).execute(crate::db::pool()).await.map_err(|e| crate::security::internal_error("artist_image_remove", e))?;
    if result.rows_affected() == 0 {
        return Err(crate::security::public_error("Artista não encontrado.").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn admin_option_artists(
    Path((event_id, item_id, option_id)): Path<(String, String, String)>,
    headers: HeaderMap,
    Json(body): Json<OptionArtistsBody>,
) -> ApiResult<StatusCode> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    for (kind, id) in [
        ("Evento", &event_id),
        ("Pergunta", &item_id),
        ("Opção", &option_id),
    ] {
        crate::security::validate_uuid(kind, id)?;
    }
    if body.artist_ids.is_some() == body.artists.is_some() {
        return Err(crate::security::public_error("Informe artistIds ou artists.").into());
    }
    let legacy = body.artist_ids.is_some();
    let mut participants = body.artists.unwrap_or_else(|| {
        body.artist_ids
            .unwrap_or_default()
            .into_iter()
            .map(|artist_id| crate::custom_event_manifest::OptionArtist {
                artist_id,
                roles: Vec::new(),
            })
            .collect()
    });
    if participants.len() > 100 {
        return Err(crate::security::public_error("Limite de artistas atingido.").into());
    }
    let mut unique = HashSet::new();
    for participant in &participants {
        let id = &participant.artist_id;
        crate::security::validate_uuid("Artista", id)?;
        if !unique.insert(id) {
            return Err(crate::security::public_error("Artista duplicado.").into());
        }
        let mut seen = HashSet::new();
        for role in &participant.roles {
            if !crate::custom_event_manifest::ARTIST_ROLES.contains(&role.as_str())
                || !seen.insert(role)
            {
                return Err(crate::security::public_error("Papel inválido ou duplicado.").into());
            }
        }
    }
    let db = crate::db::pool();
    let mut tx = db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|e| crate::security::internal_error("option_artists_begin", e))?;
    let exists: (i64,) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM custom_question_options o JOIN prediction_items p ON p.id=o.item_id JOIN event_versions v ON v.id=p.event_version_id WHERE o.id=?1 AND p.id=?2 AND v.event_id=?3 AND v.state='working')")
        .bind(&option_id).bind(&item_id).bind(&event_id).fetch_one(&mut *tx).await.map_err(|e| crate::security::internal_error("option_artists_access", e))?;
    if exists.0 == 0 {
        return Err(
            crate::security::public_error("Opção da revisão de trabalho não encontrada.").into(),
        );
    }
    for participant in &mut participants {
        let id = &participant.artist_id;
        let exists: (i64,) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM artists WHERE id=?1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| crate::security::internal_error("option_artist_find", e))?;
        if exists.0 == 0 {
            return Err(crate::security::public_error("Artista não encontrado.").into());
        }
        if legacy {
            participant.roles = sqlx::query_scalar(
                "SELECT role FROM option_artist_roles WHERE option_id=?1 AND artist_id=?2",
            )
            .bind(&option_id)
            .bind(id)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| crate::security::internal_error("option_artist_roles_lookup", e))?;
        }
    }
    sqlx::query("DELETE FROM option_artists WHERE option_id=?1")
        .bind(&option_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| crate::security::internal_error("option_artists_clear", e))?;
    for (order, participant) in participants.iter().enumerate() {
        sqlx::query("INSERT INTO option_artists(option_id,artist_id,sort_order) VALUES(?1,?2,?3)")
            .bind(&option_id)
            .bind(&participant.artist_id)
            .bind(order as i64)
            .execute(&mut *tx)
            .await
            .map_err(|e| crate::security::internal_error("option_artist_insert", e))?;
        for role in &participant.roles {
            sqlx::query(
                "INSERT INTO option_artist_roles(option_id,artist_id,role) VALUES(?1,?2,?3)",
            )
            .bind(&option_id)
            .bind(&participant.artist_id)
            .bind(role)
            .execute(&mut *tx)
            .await
            .map_err(|e| crate::security::internal_error("option_artist_role_insert", e))?;
        }
    }
    tx.commit()
        .await
        .map_err(|e| crate::security::internal_error("option_artists_commit", e))?;
    crate::security::append_audit_log(
        db,
        Some(&session.user_id),
        "option_artists_updated",
        "event",
        Some(&event_id),
        None,
        json!({"optionId":option_id,"artists":participants}),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
