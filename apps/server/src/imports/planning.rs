use super::*;
use crate::custom_event_manifest::{
    self as manifest, CustomEventManifest, CustomEventManifestItem, CustomEventManifestOption,
    ManifestArtist, OptionArtist,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportMode {
    Merge,
    CreateOnly,
    Sync,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanChange {
    pub kind: String,
    pub path: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Projection {
    pub manifest: CustomEventManifest,
    pub changes: Vec<PlanChange>,
}

mod categories;
use categories::{categories, image, new_name, update_name};

pub fn project(
    source: &BulkImport,
    current: Option<CustomEventManifest>,
    slug: &str,
    resolved: &HashMap<String, ManifestArtist>,
    mode: ImportMode,
) -> Result<Projection, String> {
    let source = &adapt_v1_to_v2(source);
    let is_new = current.is_none();
    let mut event = match current {
        Some(m) => m,
        None => CustomEventManifest {
            schema_version: manifest::CURRENT_SCHEMA_VERSION,
            name: new_name(&source.event.name, "event.name")?,
            slug: slug.into(),
            kind: "custom".into(),
            description: None,
            starts_at: None,
            ends_at: None,
            cover_url: None,
            cover_asset: None,
            external_url: None,
            artists: Vec::new(),
            items: Vec::new(),
        },
    };
    let mut changes = Vec::new();
    if is_new || mode != ImportMode::CreateOnly {
        update_name(&mut event.name, &source.event.name);
        match &source.event.description {
            Field::Missing => {}
            Field::Null => event.description = None,
            Field::Value(v) => event.description = Some(v.clone()),
        }
        image(
            &mut event.cover_url,
            &mut event.cover_asset,
            &source.event.image_url,
        );
    }
    categories(source, &mut event, resolved, mode, &mut changes)?;
    let mut artists: HashMap<String, ManifestArtist> = event
        .artists
        .into_iter()
        .map(|a| (a.id.clone(), a))
        .collect();
    for artist in resolved.values() {
        artists.insert(artist.id.clone(), artist.clone());
    }
    let referenced: HashSet<String> = event
        .items
        .iter()
        .flat_map(|i| &i.options)
        .flat_map(manifest::option_participants)
        .map(|a| a.artist_id)
        .collect();
    event.artists = artists
        .into_values()
        .filter(|a| referenced.contains(&a.id))
        .collect();
    event.artists.sort_by(|a, b| a.id.cmp(&b.id));
    event.schema_version = manifest::CURRENT_SCHEMA_VERSION;
    let event =
        manifest::parse_and_validate(&serde_json::to_string(&event).map_err(|e| e.to_string())?)?;
    Ok(Projection {
        manifest: event,
        changes,
    })
}
