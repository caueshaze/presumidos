use super::*;
use sha2::{Digest, Sha256};

pub fn canonical_json(m: &CustomEventManifest) -> Result<String, String> {
    let mut normalized = parse_and_validate(
        &serde_json::to_string(m).map_err(|e| format!("falha ao canonicalizar: {e}"))?,
    )?;
    normalized.schema_version = canonical_schema_version(&normalized);
    let mut json = if normalized.schema_version == CURRENT_SCHEMA_VERSION {
        let mut value = serde_json::to_value(&normalized)
            .map_err(|e| format!("falha ao serializar manifesto: {e}"))?;
        to_v5_json(&mut value, &normalized);
        serde_json::to_string_pretty(&value)
            .map_err(|e| format!("falha ao serializar manifesto: {e}"))?
    } else {
        serde_json::to_string_pretty(&normalized)
            .map_err(|e| format!("falha ao serializar manifesto: {e}"))?
    };
    json.push('\n');
    Ok(json)
}

fn to_v5_json(value: &mut serde_json::Value, m: &CustomEventManifest) {
    let Some(root) = value.as_object_mut() else {
        return;
    };
    if let Some(serde_json::Value::Array(entities)) = root.remove("artists") {
        let with_kinds = entities
            .into_iter()
            .zip(m.artists.iter())
            .map(|(mut entry, source)| {
                if let Some(obj) = entry.as_object_mut() {
                    obj.insert("kind".into(), serde_json::json!(source.kind));
                }
                entry
            })
            .collect();
        root.insert("entities".into(), serde_json::Value::Array(with_kinds));
    }
    if let Some(serde_json::Value::Array(items)) = root.get_mut("items") {
        for item in items {
            let Some(options) = item.get_mut("options").and_then(|v| v.as_array_mut()) else {
                continue;
            };
            for option in options {
                let Some(obj) = option.as_object_mut() else {
                    continue;
                };
                if let Some(serde_json::Value::Array(entries)) = obj.remove("artists") {
                    let mapped = entries
                        .into_iter()
                        .map(|mut entry| {
                            if let Some(e) = entry.as_object_mut() {
                                if let Some(id) = e.remove("artistId") {
                                    e.insert("entityId".into(), id);
                                }
                            }
                            entry
                        })
                        .collect();
                    obj.insert("entities".into(), serde_json::Value::Array(mapped));
                } else if let Some(serde_json::Value::Array(ids)) = obj.remove("artistIds") {
                    let mapped = ids
                        .into_iter()
                        .map(|id| serde_json::json!({ "entityId": id, "roles": [] }))
                        .collect();
                    obj.insert("entities".into(), serde_json::Value::Array(mapped));
                }
            }
        }
    }
}

fn uses_v5_features(m: &CustomEventManifest) -> bool {
    m.artists.iter().any(|a| !a.kind.is_empty() && a.kind != "person")
        || m.items.iter().any(|item| {
            item.group.is_some()
                || item.options.iter().any(|option| {
                    option.visual_entity_id.is_some()
                        || option_participants(option).iter().any(|p| {
                            p.roles
                                .iter()
                                .any(|r| !LEGACY_ARTIST_ROLES.contains(&r.as_str()))
                        })
                })
        })
}

pub fn canonical_schema_version(normalized: &CustomEventManifest) -> u32 {
    if uses_v5_features(normalized) {
        return CURRENT_SCHEMA_VERSION;
    }
    if normalized.artists.is_empty()
        && normalized
            .items
            .iter()
            .flat_map(|item| &item.options)
            .all(|option| option.artist_ids.is_empty())
    {
        2
    } else if normalized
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

pub fn fingerprint(m: &CustomEventManifest) -> Result<String, String> {
    // The shared catalogue is mutable outside an event revision. Only the
    // ordered entity identities belong to the event's structural fingerprint.
    let canonical = canonical_json(m)?;
    let mut value: serde_json::Value =
        serde_json::from_str(&canonical).map_err(|e| e.to_string())?;
    if let Some(object) = value.as_object_mut() {
        object.remove("artists");
        object.remove("entities");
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
