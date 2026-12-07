use super::super::*;

pub(crate) async fn admin_overview() -> ApiResult<impl IntoResponse> {
    Ok(Json(crate::admin::admin_overview(String::new()).await?))
}

pub(crate) async fn admin_events() -> ApiResult<impl IntoResponse> {
    Ok(Json(crate::admin::list_events_admin(String::new()).await?))
}

pub(crate) async fn admin_event_delete(
    Path(event_id): Path<String>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    crate::custom_events::delete_admin(String::new(), event_id, csrf_header(&headers)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn admin_event_availability(
    Path(event_id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<EventAvailabilityBody>,
) -> ApiResult<StatusCode> {
    crate::admin::set_pool_creation_enabled(
        String::new(),
        event_id,
        body.enabled,
        csrf_header(&headers),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn admin_event_version_publish(
    Path((event_id, version_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    let session = crate::auth::require_recent_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    crate::custom_event_manifest::publish_working_revision(
        &event_id,
        Some(&version_id),
        &session.user_id,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn admin_event_version_restore(
    Path((event_id, version_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let session = crate::auth::require_recent_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    Ok(Json(
        crate::custom_event_manifest::restore_published_version(
            &event_id,
            &version_id,
            &session.user_id,
        )
        .await?,
    ))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AdminEventThemeBody {
    #[serde(default)]
    pub(crate) theme_key: Option<String>,
}

pub(crate) async fn admin_event_theme(
    Path(event_id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<AdminEventThemeBody>,
) -> ApiResult<StatusCode> {
    let session = crate::auth::require_recent_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    crate::security::validate_uuid("Edicao", &event_id)?;
    let theme_key = crate::custom_events::normalize_theme_key(body.theme_key)?;
    let db = crate::db::pool();
    let res = sqlx::query("UPDATE events SET theme_key = ?2, updated_at = datetime('now') WHERE id = ?1")
        .bind(&event_id)
        .bind(&theme_key)
        .execute(db)
        .await
        .map_err(|e| crate::security::internal_error("admin_event_theme", e))?;
    if res.rows_affected() == 0 {
        return Err(crate::security::public_error("Edicao nao encontrada.").into());
    }
    crate::security::append_audit_log(
        db,
        Some(&session.user_id),
        "event_theme_updated",
        "event",
        Some(&event_id),
        Some(&crate::security::client_ip(&headers)),
        serde_json::json!({ "theme_key": theme_key }),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
