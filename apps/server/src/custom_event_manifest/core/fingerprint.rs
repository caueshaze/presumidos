use super::*;
use sha2::{Digest, Sha256};

pub fn canonical_json(m: &CustomEventManifest) -> Result<String, String> {
    let mut normalized = parse_and_validate(
        &serde_json::to_string(m).map_err(|e| format!("falha ao canonicalizar: {e}"))?,
    )?;
    normalized.schema_version = canonical_schema_version(&normalized);
    let mut json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("falha ao serializar manifesto: {e}"))?;
    json.push('\n');
    Ok(json)
}

pub fn canonical_schema_version(normalized: &CustomEventManifest) -> u32 {
    if normalized.artists.is_empty()
        && normalized
            .items
            .iter()
            .flat_map(|item| &item.options)
            .all(|option| option.artist_ids.is_empty())
    {
        2
    } else {
        if normalized
            .items
            .iter()
            .flat_map(|item| &item.options)
            .flat_map(option_participants)
            .any(|p| !p.roles.is_empty())
        {
            4
        } else {
            3
        }
    }
}

pub fn fingerprint(m: &CustomEventManifest) -> Result<String, String> {
    // The shared catalogue is mutable outside an event revision. Only the
    // ordered artist identities belong to the event's structural fingerprint.
    let canonical = canonical_json(m)?;
    let mut value: serde_json::Value =
        serde_json::from_str(&canonical).map_err(|e| e.to_string())?;
    if let Some(object) = value.as_object_mut() {
        object.remove("artists");
    }
    if m.artists.is_empty() {
        return Ok(hex::encode(Sha256::digest(canonical.as_bytes())));
    }
    let mut json = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    json.push('\n');
    Ok(hex::encode(Sha256::digest(json.as_bytes())))
}

pub(crate) fn counts(m: &CustomEventManifest) -> (usize, usize, usize) {
    let options = m.items.iter().map(|i| i.options.len()).sum();
    let links = m
        .items
        .iter()
        .flat_map(|i| i.options.iter())
        .map(|o| o.links.len())
        .sum();
    (m.items.len(), options, links)
}
pub(crate) fn absent_fingerprint(slug: &str) -> String {
    hex::encode(Sha256::digest(format!("absent:{slug}").as_bytes()))
}

pub fn draft_fingerprint(slug: &str) -> String {
    hex::encode(Sha256::digest(format!("draft:{slug}").as_bytes()))
}
#[cfg(test)]
pub(crate) fn projection(m: &CustomEventManifest) -> CustomEventManifest {
    let mut v = m.clone();
    v.name.clear();
    v.description = None;
    v.cover_url = None;
    v.external_url = None;
    v.cover_asset = None;
    for i in &mut v.items {
        for o in &mut i.options {
            o.image_url = None;
            o.image_asset = None;
            o.links.clear();
        }
    }
    v
}
pub(crate) fn change_kind<T>(old: &Option<T>, new: &Option<T>) -> String {
    match (old.is_some(), new.is_some()) {
        (false, true) => "adicionado".into(),
        (true, false) => "removido".into(),
        _ => "alterado".into(),
    }
}
