use super::client::*;
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::Instant,
};

const MAX_BATCH: usize = 25;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TmdbSearchBody {
    entity_ids: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TmdbSearchResult {
    entity_id: String,
    entity_name: String,
    candidates: Vec<TmdbCandidate>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TmdbCandidate {
    key: String,
    resource_type: String,
    resource_id: i64,
    image_url: Option<String>,
    original_name: String,
    localized_name: String,
    year: Option<String>,
    detail: Option<String>,
}

struct SearchCacheEntry {
    fetched_at: Instant,
    candidates: Vec<TmdbCandidate>,
}

static SEARCH_CACHE: OnceLock<Mutex<HashMap<String, SearchCacheEntry>>> = OnceLock::new();

async fn search_kind(
    client: &reqwest::Client,
    bearer: &str,
    entity_id: &str,
    name: &str,
    kind: &str,
    config: &ImageConfig,
) -> Result<Vec<TmdbCandidate>, ServerFnError> {
    let kinds: &[&str] = match kind {
        "movie" => &["movie"],
        "series" => &["tv"],
        "person" => &["person"],
        "special" => &["movie", "tv"],
        _ => return Ok(vec![]),
    };
    let mut out = Vec::new();
    for resource_type in kinds {
        let endpoint = match *resource_type {
            "movie" => "search/movie",
            "tv" => "search/tv",
            _ => "search/person",
        };
        let mut url = reqwest::Url::parse(&format!("{TMDB_API}/{endpoint}")).unwrap();
        url.query_pairs_mut()
            .append_pair("query", name)
            .append_pair("language", "pt-BR")
            .append_pair("include_adult", "false");
        let data = tmdb_get(client, bearer, url).await?;
        if let Some(results) = data.get("results").and_then(Value::as_array) {
            for result in results.iter().take(8) {
                let Some(id) = result
                    .get("id")
                    .and_then(Value::as_i64)
                    .filter(|id| *id > 0)
                else {
                    continue;
                };
                let original = match *resource_type {
                    "movie" => result.get("original_title"),
                    "tv" => result.get("original_name"),
                    _ => result.get("name"),
                }
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
                let localized = match *resource_type {
                    "movie" => result.get("title"),
                    "tv" => result.get("name"),
                    _ => result.get("name"),
                }
                .and_then(Value::as_str)
                .unwrap_or(&original)
                .to_owned();
                if original.is_empty() && localized.is_empty() {
                    continue;
                }
                let date = match *resource_type {
                    "movie" => result.get("release_date"),
                    "tv" => result.get("first_air_date"),
                    _ => None,
                }
                .and_then(Value::as_str);
                let photo = if *resource_type == "person" {
                    result.get("profile_path")
                } else {
                    result.get("poster_path")
                }
                .and_then(Value::as_str);
                let size = if *resource_type == "person" {
                    choose_size(&config.profile_sizes, "w185")
                } else {
                    choose_size(&config.poster_sizes, "w342")
                };
                let image = image_url(&config.secure_base_url, size, photo);
                let detail = if *resource_type == "person" {
                    result
                        .get("known_for_department")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                } else {
                    result
                        .get("overview")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(|s| s.chars().take(220).collect())
                };
                let key = uuid::Uuid::new_v4().to_string();
                let mut cache = candidates().lock().unwrap();
                cache.retain(|_, candidate| candidate.expires > Instant::now());
                if cache.len() > 2000 {
                    cache.clear();
                }
                cache.insert(
                    key.clone(),
                    CachedCandidate {
                        entity_id: entity_id.into(),
                        resource_type: (*resource_type).into(),
                        resource_id: id,
                        image_url: image.clone(),
                        expires: Instant::now() + CACHE_TTL,
                    },
                );
                out.push(TmdbCandidate {
                    key,
                    resource_type: (*resource_type).into(),
                    resource_id: id,
                    image_url: image,
                    original_name: original,
                    localized_name: localized,
                    year: year(date),
                    detail,
                });
            }
        }
    }
    Ok(out)
}

pub(crate) async fn admin_tmdb_search(
    headers: HeaderMap,
    Json(body): Json<TmdbSearchBody>,
) -> ApiResult<impl IntoResponse> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    if token().is_none() {
        return Err(crate::security::public_error(
            "A integração TMDB não está configurada no servidor.",
        )
        .into());
    }
    if body.entity_ids.is_empty() || body.entity_ids.len() > MAX_BATCH {
        return Err(
            crate::security::public_error("Selecione entre 1 e 25 entidades por busca.").into(),
        );
    }
    let mut unique = std::collections::HashSet::new();
    let mut entities = Vec::new();
    for id in body.entity_ids {
        crate::security::validate_uuid("Entidade", &id)?;
        if !unique.insert(id.clone()) {
            continue;
        }
        let entity: Option<(String, String)> =
            sqlx::query_as("SELECT name,kind FROM catalog_entities WHERE id=?1")
                .bind(&id)
                .fetch_optional(crate::db::pool())
                .await
                .map_err(|e| crate::security::internal_error("tmdb_entity_read", e))?;
        if let Some((name, kind)) = entity {
            if !["person", "movie", "series", "special"].contains(&kind.as_str()) {
                return Err(crate::security::public_error(
                    "O TMDB oferece busca para pessoas, filmes, séries e especiais.",
                )
                .into());
            }
            entities.push((id, name, kind));
        }
    }
    if entities.is_empty() {
        return Err(crate::security::public_error("Entidades não encontradas.").into());
    }
    let bearer = token().unwrap();
    let client = http_client()?;
    let config = image_config(&client, &bearer).await?;
    let mut results = Vec::new();
    for (entity_id, entity_name, kind) in entities {
        let cache_key = format!("{}:{}:{}", entity_id, kind, entity_name.to_lowercase());
        let cached = SEARCH_CACHE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap()
            .get(&cache_key)
            .filter(|entry| entry.fetched_at.elapsed() < CACHE_TTL)
            .map(|entry| entry.candidates.clone());
        let candidates = match cached {
            Some(found) => found,
            None => {
                let found =
                    search_kind(&client, &bearer, &entity_id, &entity_name, &kind, &config).await?;
                let mut cache = SEARCH_CACHE
                    .get_or_init(|| Mutex::new(HashMap::new()))
                    .lock()
                    .unwrap();
                cache.retain(|_, entry| entry.fetched_at.elapsed() < CACHE_TTL);
                if cache.len() > 500 {
                    cache.clear();
                }
                cache.insert(
                    cache_key,
                    SearchCacheEntry {
                        fetched_at: Instant::now(),
                        candidates: found.clone(),
                    },
                );
                found
            }
        };
        results.push(TmdbSearchResult {
            entity_id,
            entity_name,
            candidates,
        });
    }
    Ok(Json(results))
}
