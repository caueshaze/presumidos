use super::*;
use std::collections::HashSet;

pub(super) fn validate_representation(raw: &serde_json::Value) -> Result<(), String> {
    let schema_version = raw.get("schemaVersion").and_then(|v| v.as_u64()).unwrap_or(1);
    if raw.get("artists").is_some() && raw.get("entities").is_some() {
        return Err("O manifesto não pode combinar artists e entities.".into());
    }
    if schema_version < 5 && raw.get("entities").is_some() {
        return Err("entities exige schemaVersion 5.".into());
    }
    for option in raw
        .get("items")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .flat_map(|item| item.get("options").and_then(|v| v.as_array()).into_iter().flatten())
    {
        let count = usize::from(option.get("artistIds").is_some())
            + usize::from(option.get("artists").is_some())
            + usize::from(option.get("entities").is_some());
        if count > 1 {
            return Err("Uma opção não pode combinar artistIds, artists e entities.".into());
        }
        if schema_version < 5 && option.get("entities").is_some() {
            return Err("entities na opção exige schemaVersion 5.".into());
        }
    }
    Ok(())
}

pub(super) fn normalize_artists(artists: &mut Vec<ManifestArtist>) {
    for artist in artists.iter_mut() {
        artist.id = artist.id.trim().to_lowercase();
        artist.name = artist.name.trim().to_string();
        let kind = artist.kind.trim().to_lowercase();
        artist.kind = if kind.is_empty() { "person".into() } else { kind };
        artist.external_reference = artist
            .external_reference
            .take()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        artist.image_url = artist
            .image_url
            .take()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        if let Some(asset) = &mut artist.image_asset {
            asset.kind = asset.kind.trim().to_string();
            asset.sha256 = asset.sha256.trim().to_lowercase();
            asset.media_type = asset.media_type.trim().to_lowercase();
        }
    }
    artists.sort_by(|a, b| a.id.cmp(&b.id));
}

pub(super) fn validate_artists(m: &mut CustomEventManifest) -> Result<(), String> {
    if m.schema_version < 3
        && (!m.artists.is_empty()
            || m.items.iter().flat_map(|i| &i.options).any(|o| {
                !o.artist_ids.is_empty() || o.artists.as_ref().is_some_and(|v| !v.is_empty())
            }))
    {
        return Err("Entidades exigem schemaVersion 3.".into());
    }
    if m.artists.len() > 10000 {
        return Err("Limite de entidades excedido.".into());
    }
    let mut ids = HashSet::new();
    for artist in &mut m.artists {
        let valid_id =
            uuid::Uuid::parse_str(&artist.id).is_ok_and(|id| id.to_string() == artist.id);
        if !valid_id
            || artist.name.is_empty()
            || artist.name.len() > 240
            || !ENTITY_KINDS.contains(&artist.kind.as_str())
            || !ids.insert(artist.id.clone())
            || artist
                .external_reference
                .as_ref()
                .is_some_and(|s| s.len() > 500)
        {
            return Err("Entidade inválida ou identificador duplicado.".into());
        }
        if m.schema_version < 5 && artist.kind != "person" {
            return Err("Tipos de entidade exigem schemaVersion 5.".into());
        }
        artist.image_url = validate_optional_http_url(artist.image_url.take(), "artist.imageUrl")?;
        if artist.image_url.is_some() && artist.image_asset.is_some() {
            return Err("Entidade deve ter apenas uma imagem padrão.".into());
        }
        if let Some(asset) = &artist.image_asset {
            super::validate::validate_asset_reference(asset, "artist.imageAsset")?;
        }
    }
    let mut referenced = HashSet::new();
    for (ii, item) in m.items.iter_mut().enumerate() {
        item.group = item.group.take().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        if let Some(group) = &item.group {
            if m.schema_version < 5 {
                return Err("Grupo de categoria exige schemaVersion 5.".into());
            }
            if group.len() > 120 || group.chars().any(char::is_control) {
                return Err(format!("items[{ii}].group inválido ou longo demais"));
            }
        }
        for (oi, option) in item.options.iter_mut().enumerate() {
            if m.schema_version < 4 && option.artists.is_some() {
                return Err("Papéis exigem schemaVersion 4.".into());
            }
            option.visual_entity_id = option
                .visual_entity_id
                .take()
                .map(|v| v.trim().to_lowercase())
                .filter(|v| !v.is_empty());
            if m.schema_version < 5 && option.visual_entity_id.is_some() {
                return Err("Entidade visual principal exige schemaVersion 5.".into());
            }
            let participants = option_participants(option);
            if participants.len() > 100 {
                return Err(format!(
                    "items[{ii}].options[{oi}] excede o limite de entidades"
                ));
            }
            let mut seen = HashSet::new();
            for participant in participants {
                let id = &participant.artist_id;
                if !ids.contains(id) || !seen.insert(id.clone()) {
                    return Err(format!(
                        "items[{ii}].options[{oi}] contém entidade ausente ou duplicada"
                    ));
                }
                referenced.insert(id.clone());
                let mut roles = HashSet::new();
                for role in &participant.roles {
                    if !ARTIST_ROLES.contains(&role.as_str()) || !roles.insert(role) {
                        return Err(format!(
                            "items[{ii}].options[{oi}] contém papel inválido ou duplicado"
                        ));
                    }
                    if m.schema_version < 5 && !LEGACY_ARTIST_ROLES.contains(&role.as_str()) {
                        return Err("Papéis work, actor e writer exigem schemaVersion 5.".into());
                    }
                }
            }
            if let Some(visual_id) = &option.visual_entity_id {
                if !seen.contains(visual_id) {
                    return Err(format!(
                        "items[{ii}].options[{oi}].visualEntityId deve estar vinculada à opção"
                    ));
                }
            }
        }
    }
    if referenced.len() != ids.len() {
        return Err("Manifesto contém entidade sem vínculo com uma opção.".into());
    }
    Ok(())
}

pub(crate) fn option_participants(option: &CustomEventManifestOption) -> Vec<OptionArtist> {
    option.artists.clone().unwrap_or_else(|| {
        option
            .artist_ids
            .iter()
            .map(|id| OptionArtist {
                artist_id: id.clone(),
                roles: Vec::new(),
            })
            .collect()
    })
}

pub(super) fn normalize_option_artists(m: &mut CustomEventManifest) {
    let has_roles = m
        .items
        .iter()
        .flat_map(|item| &item.options)
        .flat_map(option_participants)
        .any(|p| !p.roles.is_empty());
    for option in m.items.iter_mut().flat_map(|item| &mut item.options) {
        let mut participants = option_participants(option);
        for participant in &mut participants {
            participant.roles.sort_by_key(|role| {
                ARTIST_ROLES
                    .iter()
                    .position(|allowed| *allowed == role)
                    .unwrap_or(usize::MAX)
            });
        }
        if has_roles && !participants.is_empty() {
            option.artist_ids.clear();
            option.artists = Some(participants);
        } else {
            option.artist_ids = participants.into_iter().map(|p| p.artist_id).collect();
            option.artists = None;
        }
    }
}
