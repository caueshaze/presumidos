use super::*;
use serde_json::Value;

#[derive(Clone)]
pub(super) struct ImageConfig {
    pub(super) fetched_at: Instant,
    pub(super) secure_base_url: String,
    pub(super) poster_sizes: Vec<String>,
    pub(super) profile_sizes: Vec<String>,
}

static CONFIG: OnceLock<tokio::sync::Mutex<Option<ImageConfig>>> = OnceLock::new();
static LIMITER: OnceLock<tokio::sync::Semaphore> = OnceLock::new();

pub(super) fn http_client() -> Result<reqwest::Client, ServerFnError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("Presumidos/1.0 (TMDB catalog enrichment)")
        .build()
        .map_err(|e| crate::security::internal_error("tmdb_client", e))
}

pub(super) async fn tmdb_get(
    client: &reqwest::Client,
    bearer: &str,
    url: reqwest::Url,
) -> Result<Value, ServerFnError> {
    let permit = LIMITER
        .get_or_init(|| tokio::sync::Semaphore::new(4))
        .acquire()
        .await
        .map_err(|e| crate::security::internal_error("tmdb_limiter", e))?;
    let mut attempt = 0;
    loop {
        let response = client
            .get(url.clone())
            .bearer_auth(bearer)
            .send()
            .await
            .map_err(|e| {
                crate::security::public_error(if e.is_timeout() {
                    "A busca no TMDB expirou."
                } else {
                    "Não foi possível consultar o TMDB."
                })
            })?;
        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS && attempt < 2 {
            let wait = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(1)
                .min(4);
            attempt += 1;
            drop(response);
            tokio::time::sleep(Duration::from_secs(wait)).await;
            continue;
        }
        drop(permit);
        if !response.status().is_success() {
            return Err(crate::security::public_error(
                if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                    "O TMDB limitou as consultas. Aguarde e tente novamente."
                } else if response.status().as_u16() == 401 || response.status().as_u16() == 403 {
                    "A autenticação do TMDB foi recusada. Verifique a configuração no servidor."
                } else {
                    "O TMDB não conseguiu concluir a consulta."
                },
            ));
        }
        return response
            .json()
            .await
            .map_err(|_| crate::security::public_error("O TMDB retornou uma resposta inválida."));
    }
}

pub(super) async fn image_config(
    client: &reqwest::Client,
    bearer: &str,
) -> Result<ImageConfig, ServerFnError> {
    let cache = CONFIG.get_or_init(|| tokio::sync::Mutex::new(None));
    if let Some(config) = cache.lock().await.as_ref() {
        if config.fetched_at.elapsed() < Duration::from_secs(12 * 60 * 60) {
            return Ok(config.clone());
        }
    }
    let url = reqwest::Url::parse(&format!("{TMDB_API}/configuration")).unwrap();
    let data = tmdb_get(client, bearer, url).await?;
    let images = data
        .get("images")
        .ok_or_else(|| crate::security::public_error("Configuração de imagens TMDB inválida."))?;
    let base = images
        .get("base_url")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let secure = images
        .get("secure_base_url")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let poster = image_sizes(images, "poster_sizes");
    let profile = image_sizes(images, "profile_sizes");
    if !(base.starts_with("https://image.tmdb.org/") || base.starts_with("http://image.tmdb.org/"))
        || !secure.starts_with("https://image.tmdb.org/")
    {
        return Err(crate::security::public_error(
            "Base de imagens TMDB inválida.",
        ));
    }
    let config = ImageConfig {
        fetched_at: Instant::now(),
        secure_base_url: secure,
        poster_sizes: poster,
        profile_sizes: profile,
    };
    *cache.lock().await = Some(config.clone());
    Ok(config)
}

pub(super) fn image_sizes(images: &Value, key: &str) -> Vec<String> {
    images
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

pub(super) fn choose_size(sizes: &[String], preferred: &str) -> Option<String> {
    if sizes.iter().any(|s| s == preferred) {
        return Some(preferred.into());
    }
    ["w500", "w342", "w185", "original"]
        .iter()
        .find(|s| sizes.iter().any(|v| v == **s))
        .map(|s| (*s).to_owned())
}

pub(super) fn image_url(base: &str, size: Option<String>, path: Option<&str>) -> Option<String> {
    let path = path?.strip_prefix('/')?;
    if path.is_empty() || path.contains("..") || path.contains(['?', '#', ':', '\\']) {
        return None;
    }
    Some(format!("{base}{}/{path}", size?))
}
