use super::*;
use crate::custom_event_manifest::{AssetReference, ManifestArtist};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDecision {
    pub action: String,
    #[serde(alias = "entityId")]
    pub artist_id: Option<String>,
    pub on_conflict: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Decisions {
    pub event_id: Option<String>,
    #[serde(default, alias = "entities")]
    pub artists: HashMap<String, ArtistDecision>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistWrite {
    pub key: String,
    pub artist: ManifestArtist,
    pub create: bool,
    pub update: bool,
}
#[derive(Default)]
pub struct IdentityPlan {
    pub artists: HashMap<String, ManifestArtist>,
    pub writes: Vec<ArtistWrite>,
    pub warnings: Vec<String>,
    pub conflicts: Vec<String>,
}

pub async fn resolve_artists(
    conn: &mut SqliteConnection,
    source: &BulkImport,
    mode: ImportMode,
    decisions: &Decisions,
) -> Result<IdentityPlan, crate::error::ServerFnError> {
    let source = adapt_v1_to_v2(source);
    let rows:Vec<(String,String,String,Option<String>,Option<String>,Option<String>,Option<String>)>=sqlx::query_as("SELECT a.id,a.name,a.kind,a.external_reference,a.image_url,s.sha256,s.media_type FROM catalog_entities a LEFT JOIN assets s ON s.id=a.image_asset_id ORDER BY a.id").fetch_all(&mut *conn).await.map_err(|e|crate::security::internal_error("bulk_catalogue",e))?;
    let catalog: HashMap<String, ManifestArtist> = rows
        .into_iter()
        .map(|(id, name, kind, external_reference, image_url, sha, media)| {
            let asset = sha.zip(media).map(|(sha256, media_type)| AssetReference {
                kind: "asset".into(),
                sha256,
                media_type,
            });
            (
                id.clone(),
                ManifestArtist {
                    id,
                    name,
                    kind,
                    external_reference,
                    image_url,
                    image_asset: asset,
                },
            )
        })
        .collect();
    let aliases: HashMap<String, String> = sqlx::query_as::<_, (String, String)>(
        "SELECT external_key,entity_id FROM import_entity_keys ORDER BY external_key",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|e| crate::security::internal_error("bulk_artist_aliases", e))?
    .into_iter()
    .collect();
    let referenced: HashSet<String> = source
        .categories
        .iter()
        .filter_map(|c| {
            if let Field::Value(options) = &c.options {
                Some(options)
            } else {
                None
            }
        })
        .flatten()
        .filter_map(|o| {
            if let Field::Value(entities) = &o.entities {
                Some(entities)
            } else {
                None
            }
        })
        .flatten()
        .map(|entity| entity.key.clone())
        .collect();
    let mut plan = IdentityPlan::default();
    for unused in source
        .entities
        .iter()
        .filter(|a| !referenced.contains(&a.key))
    {
        plan.warnings
            .push(format!("Entidade '{}' não usada será ignorada.", unused.key));
    }
    let mut keys: Vec<_> = referenced.into_iter().collect();
    keys.sort();
    for key in keys {
        let input = source.entities.iter().find(|a| a.key == key);
        let decision = decisions.artists.get(&key);
        let mapped = aliases.get(&key);
        let selected = if let Some(id) = mapped {
            if decision
                .and_then(|d| d.artist_id.as_ref())
                .is_some_and(|chosen| chosen != id)
            {
                plan.conflicts
                    .push(format!("Chave '{key}' já está vinculada a outra entidade."));
                continue;
            }
            Some(id.clone())
        } else if let Some(d) = decision.filter(|d| d.action == "link") {
            d.artist_id.clone()
        } else {
            None
        };
        if let Some(id) = selected {
            let Some(current) = catalog.get(&id) else {
                plan.conflicts
                    .push(format!("Entidade da chave '{key}' não existe."));
                continue;
            };
            let mut next = current.clone();
            if let Some(input) = input {
                if let Field::Value(name) = &input.name {
                    next.name = name.trim().to_string();
                }
                if let Field::Value(kind) = &input.kind {
                    next.kind = kind.trim().to_lowercase();
                }
                match &input.image_url {
                    Field::Missing => {}
                    Field::Null => {
                        next.image_url = None;
                        next.image_asset = None;
                    }
                    Field::Value(url) => {
                        next.image_url = Some(url.trim().to_string());
                        next.image_asset = None;
                    }
                }
            }
            let different = next != *current;
            let accept = decision.is_some_and(|d| {
                d.action == "accept" || d.on_conflict.as_deref() == Some("accept")
            });
            if different && mode == ImportMode::CreateOnly {
                plan.warnings
                    .push(format!("Diferenças da entidade '{key}' serão ignoradas."));
                next = current.clone();
            } else if different
                && !accept
                && !decision
                    .is_some_and(|d| d.action == "keep" || d.on_conflict.as_deref() == Some("keep"))
            {
                plan.conflicts.push(format!(
                    "Entidade '{key}' possui dados divergentes; escolha manter ou aceitar."
                ));
                continue;
            } else if different && !accept {
                next = current.clone();
            }
            if plan
                .writes
                .iter()
                .any(|w| w.artist.id == id && w.artist != next)
            {
                plan.conflicts.push(format!(
                    "Chaves de importação associadas à entidade '{id}' solicitam dados diferentes."
                ));
                continue;
            }
            plan.writes.push(ArtistWrite {
                key: key.clone(),
                artist: next.clone(),
                create: false,
                update: different && accept && mode != ImportMode::CreateOnly,
            });
            plan.artists.insert(key, next);
        } else {
            let Some(input) = input else {
                plan.conflicts.push(format!(
                    "Entidade '{key}' não está no catálogo nem no arquivo."
                ));
                continue;
            };
            let Field::Value(name) = &input.name else {
                plan.conflicts
                    .push(format!("Entidade nova '{key}' exige nome."));
                continue;
            };
            let kind = match &input.kind {
                Field::Value(v) => v.trim().to_lowercase(),
                _ => "person".into(),
            };
            let similar = catalog
                .values()
                .any(|a| a.kind == kind && a.name.to_lowercase() == name.trim().to_lowercase());
            if similar && decision.is_none() {
                plan.conflicts.push(format!(
                    "Entidade '{key}' tem nome semelhante; escolha vincular ou criar."
                ));
                continue;
            }
            if similar {
                plan.warnings
                    .push(format!("Entidade '{key}' pode ser duplicada."));
            }
            if decision.is_some_and(|d| d.action != "create") {
                plan.conflicts
                    .push(format!("Decisão inválida para entidade '{key}'."));
                continue;
            }
            let image_url = match &input.image_url {
                Field::Value(v) => Some(v.trim().to_string()),
                _ => None,
            };
            let artist = ManifestArtist {
                id: uuid::Uuid::new_v4().to_string(),
                name: name.trim().to_string(),
                kind,
                external_reference: None,
                image_url,
                image_asset: None,
            };
            plan.writes.push(ArtistWrite {
                key: key.clone(),
                artist: artist.clone(),
                create: true,
                update: false,
            });
            plan.artists.insert(key, artist);
        }
    }
    Ok(plan)
}
