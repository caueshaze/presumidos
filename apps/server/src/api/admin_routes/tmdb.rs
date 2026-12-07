mod client;
mod search;

pub(crate) use search::admin_tmdb_search;

use super::super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const TMDB_API: &str = "https://api.themoviedb.org/3";
const CACHE_TTL: Duration = Duration::from_secs(15 * 60);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TmdbStatus {
    configured: bool,
}

#[derive(Clone)]
struct CachedCandidate {
    entity_id: String,
    resource_type: String,
    resource_id: i64,
    image_url: Option<String>,
    expires: Instant,
}

static CANDIDATES: OnceLock<Mutex<HashMap<String, CachedCandidate>>> = OnceLock::new();

fn candidates() -> &'static Mutex<HashMap<String, CachedCandidate>> {
    CANDIDATES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn token() -> Option<String> {
    std::env::var("TMDB_READ_ACCESS_TOKEN")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

pub(crate) async fn admin_tmdb_status() -> ApiResult<impl IntoResponse> {
    crate::auth::require_admin("").await?;
    Ok(Json(TmdbStatus {
        configured: token().is_some(),
    }))
}

fn candidate_matches_entity(kind: &str, resource_type: &str) -> bool {
    match kind {
        "movie" => resource_type == "movie",
        "series" => resource_type == "tv",
        "person" => resource_type == "person",
        "special" => ["movie", "tv"].contains(&resource_type),
        _ => false,
    }
}

fn year(date: Option<&str>) -> Option<String> {
    let year = date?.get(..4)?;
    year.parse::<u16>()
        .ok()
        .filter(|n| *n >= 1000)
        .map(|_| year.to_owned())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TmdbApplyBody {
    entity_id: String,
    candidate_key: String,
    #[serde(default)]
    replace_image: bool,
}

pub(crate) async fn admin_tmdb_apply(
    headers: HeaderMap,
    Json(body): Json<TmdbApplyBody>,
) -> ApiResult<impl IntoResponse> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    crate::security::validate_uuid("Entidade", &body.entity_id)?;
    let candidate = candidates()
        .lock()
        .unwrap()
        .get(&body.candidate_key)
        .cloned()
        .filter(|c| c.expires > Instant::now() && c.entity_id == body.entity_id)
        .ok_or_else(|| {
            crate::security::public_error("Correspondência expirada. Faça a busca novamente.")
        })?;
    let db = crate::db::pool();
    let mut tx = db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|e| crate::security::internal_error("tmdb_apply_begin", e))?;
    let row: Option<(String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT kind,image_url,image_asset_id FROM catalog_entities WHERE id=?1")
            .bind(&body.entity_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| crate::security::internal_error("tmdb_apply_entity", e))?;
    let Some((kind, image_url, image_asset_id)) = row else {
        return Err(crate::security::public_error("Entidade não encontrada.").into());
    };
    if !candidate_matches_entity(&kind, &candidate.resource_type) {
        return Err(crate::security::public_error(
            "O tipo da correspondência não corresponde à entidade.",
        )
        .into());
    }
    if candidate.image_url.is_none() {
        return Err(crate::security::public_error(
            "A correspondência não possui imagem disponível.",
        )
        .into());
    }
    if !body.replace_image && (image_url.is_some() || image_asset_id.is_some()) {
        return Err(crate::security::public_error(
            "A entidade já possui imagem. Confirme a substituição para continuar.",
        )
        .into());
    }
    let duplicate: (i64,) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM catalog_entity_tmdb_refs WHERE resource_type=?1 AND resource_id=?2 AND entity_id<>?3)")
        .bind(&candidate.resource_type).bind(candidate.resource_id).bind(&body.entity_id).fetch_one(&mut *tx).await
        .map_err(|e| crate::security::internal_error("tmdb_reference_check", e))?;
    if duplicate.0 != 0 {
        return Err(crate::security::public_error(
            "Esta correspondência TMDB já está vinculada a outra entidade.",
        )
        .into());
    }
    sqlx::query("INSERT INTO catalog_entity_tmdb_refs(entity_id,resource_type,resource_id) VALUES(?1,?2,?3) ON CONFLICT(entity_id) DO UPDATE SET resource_type=excluded.resource_type,resource_id=excluded.resource_id,updated_at=datetime('now')")
        .bind(&body.entity_id).bind(&candidate.resource_type).bind(candidate.resource_id).execute(&mut *tx).await
        .map_err(|e| crate::security::internal_error("tmdb_reference_save", e))?;
    let changed = sqlx::query("UPDATE catalog_entities SET image_url=?2,image_asset_id=NULL,updated_at=datetime('now') WHERE id=?1 AND (?3=1 OR (image_url IS NULL AND image_asset_id IS NULL))")
        .bind(&body.entity_id).bind(candidate.image_url.as_deref()).bind(body.replace_image as i64).execute(&mut *tx).await
        .map_err(|e| crate::security::internal_error("tmdb_image_apply", e))?;
    if changed.rows_affected() == 0 {
        return Err(crate::security::public_error("A imagem da entidade mudou durante a confirmação. Atualize o catálogo e revise novamente.").into());
    }
    tx.commit()
        .await
        .map_err(|e| crate::security::internal_error("tmdb_apply_commit", e))?;
    crate::security::append_audit_log(db, Some(&session.user_id), "catalog_entity_tmdb_applied", "catalog_entity", Some(&body.entity_id), Some(&crate::security::client_ip(&headers)), json!({"resourceType":candidate.resource_type,"resourceId":candidate.resource_id,"replacedImage":body.replace_image})).await?;
    Ok(Json(json!({"applied":true})))
}

#[cfg(test)]
mod tests {
    use super::client::{choose_size, image_url};
    use super::*;

    #[test]
    fn image_urls_only_accept_tmdb_paths_and_configured_sizes() {
        assert_eq!(
            image_url(
                "https://image.tmdb.org/t/p/",
                Some("w342".into()),
                Some("/abc.jpg")
            ),
            Some("https://image.tmdb.org/t/p/w342/abc.jpg".into())
        );
        assert_eq!(
            image_url(
                "https://image.tmdb.org/t/p/",
                Some("w342".into()),
                Some("https://evil.test/a.jpg")
            ),
            None
        );
        assert_eq!(
            image_url(
                "https://image.tmdb.org/t/p/",
                Some("w342".into()),
                Some("/../secret.jpg")
            ),
            None
        );
        assert_eq!(
            choose_size(&["w185".into(), "original".into()], "w342"),
            Some("w185".into())
        );
    }

    #[test]
    fn resource_types_must_match_entity_kinds() {
        assert!(candidate_matches_entity("movie", "movie"));
        assert!(candidate_matches_entity("series", "tv"));
        assert!(candidate_matches_entity("person", "person"));
        assert!(candidate_matches_entity("special", "movie"));
        assert!(candidate_matches_entity("special", "tv"));
        assert!(!candidate_matches_entity("movie", "tv"));
        assert!(!candidate_matches_entity("group", "person"));
    }

    #[test]
    fn dates_produce_year_only_when_valid() {
        assert_eq!(year(Some("2001-12-04")), Some("2001".into()));
        assert_eq!(year(Some("0000-01-01")), None);
        assert_eq!(year(None), None);
    }

    #[tokio::test]
    async fn apply_preserves_existing_image_until_explicit_replacement_and_audits() {
        let base = crate::http_tests::test_server().await;
        let suffix = uuid::Uuid::new_v4().simple().to_string();
        let admin = crate::http_tests::seed_user(
            &format!("tmdb-admin-{suffix}"),
            &format!("tmdb-admin-{suffix}@example.test"),
            "Senha-forte-123",
            true,
        )
        .await;
        let (session, csrf) = crate::http_tests::seed_session(&admin).await;
        let entity_id = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO catalog_entities(id,name,kind,external_reference,image_url) VALUES(?1,'Filme','movie','imdb:preservar','https://example.test/current.jpg')")
            .bind(&entity_id).execute(crate::db::pool()).await.unwrap();
        let candidate_key = uuid::Uuid::new_v4().to_string();
        candidates().lock().unwrap().insert(candidate_key.clone(), CachedCandidate {
            entity_id: entity_id.clone(), resource_type: "movie".into(), resource_id: 12345,
            image_url: Some("https://image.tmdb.org/t/p/w342/poster.jpg".into()), expires: Instant::now() + CACHE_TTL,
        });
        let client = crate::http_tests::client_with_session(base, &session);
        let endpoint = format!("{base}/api/admin/catalog-entities/tmdb/apply");
        let rejected = client.post(&endpoint).header("x-csrf-token", &csrf).json(&serde_json::json!({
            "entityId":entity_id,"candidateKey":candidate_key,"replaceImage":false
        })).send().await.unwrap();
        assert_eq!(rejected.status(), reqwest::StatusCode::BAD_REQUEST);
        let preserved: (Option<String>,) = sqlx::query_as("SELECT image_url FROM catalog_entities WHERE id=?1")
            .bind(&entity_id).fetch_one(crate::db::pool()).await.unwrap();
        assert_eq!(preserved.0.as_deref(), Some("https://example.test/current.jpg"));

        let applied = client.post(&endpoint).header("x-csrf-token", &csrf).json(&serde_json::json!({
            "entityId":entity_id,"candidateKey":candidate_key,"replaceImage":true
        })).send().await.unwrap();
        assert_eq!(applied.status(), reqwest::StatusCode::OK);
        let saved: (String, Option<String>, Option<String>, i64) = sqlx::query_as(
            "SELECT e.image_url,e.external_reference,r.resource_type,r.resource_id FROM catalog_entities e JOIN catalog_entity_tmdb_refs r ON r.entity_id=e.id WHERE e.id=?1"
        ).bind(&entity_id).fetch_one(crate::db::pool()).await.unwrap();
        assert_eq!(saved.0, "https://image.tmdb.org/t/p/w342/poster.jpg");
        assert_eq!(saved.1.as_deref(), Some("imdb:preservar"));
        assert_eq!(saved.2.as_deref(), Some("movie"));
        assert_eq!(saved.3, 12345);
        let audit: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM audit_logs WHERE action='catalog_entity_tmdb_applied' AND target_id=?1")
            .bind(&entity_id).fetch_one(crate::db::pool()).await.unwrap();
        assert_eq!(audit.0, 1);
    }
}
