use super::super::*;
use axum::extract::rejection::JsonRejection;
use std::sync::OnceLock;
use tokio::sync::Semaphore;

fn admin_error(error: ServerFnError) -> ApiError {
    let mut error = ApiError::from(error);
    if error.message.starts_with("Apenas administradores") {
        error.status = StatusCode::FORBIDDEN;
    }
    error
}

fn json_body<T>(body: Result<Json<T>, JsonRejection>) -> ApiResult<T> {
    body.map(|Json(value)| value).map_err(|error| ApiError {
        status: error.status(),
        message: "Corpo JSON inválido ou acima do limite permitido.".into(),
    })
}

pub(crate) async fn admin_bulk_preview(
    headers: HeaderMap,
    body: Result<Json<crate::imports::PreviewRequest>, JsonRejection>,
) -> ApiResult<impl IntoResponse> {
    let session = crate::auth::require_admin("").await.map_err(admin_error)?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    let body = json_body(body)?;
    static VALIDATORS: OnceLock<Semaphore> = OnceLock::new();
    let _permit = VALIDATORS
        .get_or_init(|| Semaphore::new(2))
        .try_acquire()
        .map_err(|_| ApiError {
            status: StatusCode::TOO_MANY_REQUESTS,
            message: "Há muitas validações em andamento. Tente novamente.".into(),
        })?;
    let limit = crate::imports::Limits::default().duration;
    let preview = tokio::time::timeout(limit, crate::imports::preview(body, &session.user_id))
        .await
        .map_err(|_| ApiError {
            status: StatusCode::REQUEST_TIMEOUT,
            message: "O tempo limite de validação foi excedido.".into(),
        })??;
    Ok(Json(preview))
}

pub(crate) async fn admin_bulk_apply(
    headers: HeaderMap,
    body: Result<Json<crate::imports::ApplyRequest>, JsonRejection>,
) -> ApiResult<impl IntoResponse> {
    let session = crate::auth::require_recent_admin("")
        .await
        .map_err(admin_error)?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    let body = json_body(body)?;
    Ok(Json(crate::imports::apply(body, &session.user_id).await?))
}

pub(crate) async fn admin_bulk_report(Path(plan_id): Path<String>) -> ApiResult<impl IntoResponse> {
    let session = crate::auth::require_admin("").await.map_err(admin_error)?;
    crate::security::validate_uuid("Plano", &plan_id)?;
    let report: Option<String> = sqlx::query_scalar("SELECT report_json FROM import_plans WHERE id=?1 AND actor_user_id=?2 AND consumed_at IS NOT NULL AND report_json IS NOT NULL")
        .bind(plan_id).bind(&session.user_id).fetch_optional(crate::db::pool()).await
        .map_err(|e| crate::security::internal_error("bulk_report_lookup", e))?;
    let report = report.ok_or_else(|| ApiError {
        status: StatusCode::NOT_FOUND,
        message: "Relatório não encontrado.".into(),
    })?;
    let report: crate::imports::ApplyReport = serde_json::from_str(&report)
        .map_err(|e| crate::security::internal_error("bulk_report_decode", e))?;
    Ok(Json(report))
}
