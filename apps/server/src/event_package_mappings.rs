use crate::{custom_event_manifest::CustomEventManifest, error::ServerFnError};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageMappings {
    pub format: String,
    pub schema_version: u32,
    pub events: Vec<String>,
    #[serde(default, alias = "entities")]
    pub artists: Vec<ArtistMapping>,
    pub categories: Vec<CategoryMapping>,
    pub options: Vec<OptionMapping>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtistMapping {
    pub external_key: String,
    #[serde(alias = "entityId")]
    pub artist_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CategoryMapping {
    pub external_key: String,
    pub item_key: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OptionMapping {
    pub category_key: String,
    pub external_key: String,
    pub option_key: String,
}

fn invalid() -> ServerFnError {
    crate::security::public_error(
        "Mapeamentos do pacote inválidos ou inconsistentes com o manifesto.",
    )
}
fn key(s: &str) -> bool {
    !s.is_empty() && s.len() <= 120 && s == s.trim() && !s.chars().any(char::is_control)
}

impl PackageMappings {
    pub fn validate(&self, m: &CustomEventManifest) -> Result<(), ServerFnError> {
        if self.format != "presumidos.import-mappings"
            || self.schema_version != 1
            || self.events.len() > 10000
            || self.artists.len() > 10000
            || self.categories.len() > 100
            || self.options.len() > 10000
        {
            return Err(invalid());
        }
        let mut events = HashSet::new();
        for e in &self.events {
            if !key(e) || !events.insert(e) {
                return Err(invalid());
            }
        }
        let manifest_artists: HashSet<&str> = m.artists.iter().map(|a| a.id.as_str()).collect();
        let mut artists = HashSet::new();
        for a in &self.artists {
            if !key(&a.external_key)
                || !artists.insert(&a.external_key)
                || !manifest_artists.contains(a.artist_id.as_str())
            {
                return Err(invalid());
            }
        }
        let mut categories = HashSet::new();
        let mut logical = HashSet::new();
        for c in &self.categories {
            if !key(&c.external_key)
                || !key(&c.item_key)
                || !categories.insert(&c.external_key)
                || !logical.insert(&c.item_key)
                || !m.items.iter().any(|i| i.external_key == c.item_key)
            {
                return Err(invalid());
            }
        }
        let mut options = HashSet::new();
        let mut logical_options = HashSet::new();
        for o in &self.options {
            if !key(&o.category_key)
                || !key(&o.external_key)
                || !key(&o.option_key)
                || !options.insert((&o.category_key, &o.external_key))
                || !logical_options.insert((&o.category_key, &o.option_key))
            {
                return Err(invalid());
            }
            let category = self
                .categories
                .iter()
                .find(|c| c.external_key == o.category_key)
                .ok_or_else(invalid)?;
            if !m.items.iter().any(|i| {
                i.external_key == category.item_key
                    && i.options.iter().any(|v| v.external_key == o.option_key)
            }) {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

pub async fn export(
    conn: &mut SqliteConnection,
    event_id: &str,
    manifest: &CustomEventManifest,
) -> Result<PackageMappings, ServerFnError> {
    let err = |e| crate::security::internal_error("package_mapping_export", e);
    let events = sqlx::query_scalar(
        "SELECT external_key FROM import_event_keys WHERE event_id=?1 ORDER BY external_key",
    )
    .bind(event_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(err)?;
    let artists: Vec<(String, String)> = sqlx::query_as(
        "SELECT k.external_key,k.entity_id FROM import_entity_keys k ORDER BY k.external_key",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(err)?;
    let categories: Vec<(String,String)> = sqlx::query_as("SELECT external_key,item_key FROM import_category_keys WHERE event_id=?1 ORDER BY external_key").bind(event_id).fetch_all(&mut *conn).await.map_err(err)?;
    let options: Vec<(String,String,String)> = sqlx::query_as("SELECT category_key,external_key,option_key FROM import_option_keys WHERE event_id=?1 ORDER BY category_key,external_key").bind(event_id).fetch_all(&mut *conn).await.map_err(err)?;
    let artist_ids: HashSet<&str> = manifest.artists.iter().map(|a| a.id.as_str()).collect();
    let artists = artists
        .into_iter()
        .filter(|(_, id)| artist_ids.contains(id.as_str()))
        .map(|(external_key, artist_id)| ArtistMapping {
            external_key,
            artist_id,
        })
        .collect();
    let categories: Vec<_> = categories
        .into_iter()
        .filter(|(_, item)| manifest.items.iter().any(|i| &i.external_key == item))
        .map(|(external_key, item_key)| CategoryMapping {
            external_key,
            item_key,
        })
        .collect();
    let options = options
        .into_iter()
        .filter(|(category, _, option)| {
            categories
                .iter()
                .find(|c| &c.external_key == category)
                .is_some_and(|c| {
                    manifest.items.iter().any(|i| {
                        i.external_key == c.item_key
                            && i.options.iter().any(|o| &o.external_key == option)
                    })
                })
        })
        .map(|(category_key, external_key, option_key)| OptionMapping {
            category_key,
            external_key,
            option_key,
        })
        .collect();
    let mappings = PackageMappings {
        format: "presumidos.import-mappings".into(),
        schema_version: 1,
        events,
        artists,
        categories,
        options,
    };
    mappings.validate(manifest)?;
    Ok(mappings)
}

pub async fn conflicts(
    conn: &mut SqliteConnection,
    m: &PackageMappings,
    target: Option<&str>,
) -> Result<Vec<String>, ServerFnError> {
    let err = |e| crate::security::internal_error("package_mapping_conflicts", e);
    let mut out = Vec::new();
    for k in &m.events {
        let existing: Option<String> =
            sqlx::query_scalar("SELECT event_id FROM import_event_keys WHERE external_key=?1")
                .bind(k)
                .fetch_optional(&mut *conn)
                .await
                .map_err(err)?;
        if existing.as_deref().is_some_and(|v| Some(v) != target) {
            out.push(format!(
                "Chave de evento '{k}' já vinculada a outro evento."
            ));
        }
    }
    for a in &m.artists {
        let existing: Option<String> =
            sqlx::query_scalar("SELECT entity_id FROM import_entity_keys WHERE external_key=?1")
                .bind(&a.external_key)
                .fetch_optional(&mut *conn)
                .await
                .map_err(err)?;
        if existing.is_some_and(|v| v != a.artist_id) {
            out.push(format!(
                "Chave de participante '{}' já vinculada a outro participante.",
                a.external_key
            ));
        }
    }
    if let Some(id) = target {
        for c in &m.categories {
            let rows: Vec<(String,String)> = sqlx::query_as("SELECT external_key,item_key FROM import_category_keys WHERE event_id=?1 AND (external_key=?2 OR item_key=?3)").bind(id).bind(&c.external_key).bind(&c.item_key).fetch_all(&mut *conn).await.map_err(err)?;
            if rows
                .iter()
                .any(|r| r.0 != c.external_key || r.1 != c.item_key)
            {
                out.push(format!(
                    "Mapeamento de categoria '{}' divergente.",
                    c.external_key
                ));
            }
        }
        for o in &m.options {
            let rows: Vec<(String,String)> = sqlx::query_as("SELECT external_key,option_key FROM import_option_keys WHERE event_id=?1 AND category_key=?2 AND (external_key=?3 OR option_key=?4)").bind(id).bind(&o.category_key).bind(&o.external_key).bind(&o.option_key).fetch_all(&mut *conn).await.map_err(err)?;
            if rows
                .iter()
                .any(|r| r.0 != o.external_key || r.1 != o.option_key)
            {
                out.push(format!(
                    "Mapeamento de opção '{}/{}' divergente.",
                    o.category_key, o.external_key
                ));
            }
        }
    }
    Ok(out)
}

pub async fn insert(
    conn: &mut SqliteConnection,
    m: &PackageMappings,
    event_id: &str,
) -> Result<(), ServerFnError> {
    let err = |e| crate::security::internal_error("package_mapping_insert", e);
    for k in &m.events {
        sqlx::query("INSERT INTO import_event_keys(external_key,event_id) VALUES(?1,?2) ON CONFLICT DO NOTHING").bind(k).bind(event_id).execute(&mut *conn).await.map_err(err)?;
    }
    for a in &m.artists {
        sqlx::query("INSERT INTO import_entity_keys(external_key,entity_id) VALUES(?1,?2) ON CONFLICT DO NOTHING").bind(&a.external_key).bind(&a.artist_id).execute(&mut *conn).await.map_err(err)?;
    }
    for c in &m.categories {
        sqlx::query("INSERT INTO import_category_keys(event_id,external_key,item_key) VALUES(?1,?2,?3) ON CONFLICT DO NOTHING").bind(event_id).bind(&c.external_key).bind(&c.item_key).execute(&mut *conn).await.map_err(err)?;
    }
    for o in &m.options {
        sqlx::query("INSERT INTO import_option_keys(event_id,category_key,external_key,option_key) VALUES(?1,?2,?3,?4) ON CONFLICT DO NOTHING").bind(event_id).bind(&o.category_key).bind(&o.external_key).bind(&o.option_key).execute(&mut *conn).await.map_err(err)?;
    }
    Ok(())
}
