use super::*;

pub(super) fn new_name(value: &Field<String>, path: &str) -> Result<String, String> {
    match value {
        Field::Value(s) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        _ => Err(format!("{path}: nome é obrigatório para novo registro.")),
    }
}
pub(super) fn update_name(target: &mut String, value: &Field<String>) {
    if let Field::Value(v) = value {
        *target = v.trim().to_string();
    }
}
pub(super) fn image(
    url: &mut Option<String>,
    asset: &mut Option<manifest::AssetReference>,
    value: &Field<String>,
) {
    match value {
        Field::Missing => {}
        Field::Null => {
            *url = None;
            *asset = None;
        }
        Field::Value(v) => {
            *url = Some(v.trim().to_string());
            *asset = None;
        }
    }
}
fn change(changes: &mut Vec<PlanChange>, kind: &str, path: String, action: &str) {
    changes.push(PlanChange {
        kind: kind.into(),
        path,
        action: action.into(),
    });
}
fn option_artists(
    o: &mut CustomEventManifestOption,
    credits: &Field<Vec<BulkCredit>>,
    visual_key: &Field<String>,
    resolved: &HashMap<String, ManifestArtist>,
) -> Result<(), String> {
    if let Field::Value(credits) = credits {
        let mut participants = Vec::with_capacity(credits.len());
        for credit in credits {
            let artist = resolved
                .get(&credit.key)
                .ok_or_else(|| format!("Entidade '{}' não resolvida.", credit.key))?;
            participants.push(OptionArtist {
                artist_id: artist.id.clone(),
                roles: credit.roles.clone(),
            });
        }
        o.artist_ids.clear();
        o.artists = Some(participants);
    }
    match visual_key {
        Field::Missing => {
            if let Some(vid) = &o.visual_entity_id {
                let kept = manifest::option_participants(o)
                    .iter()
                    .any(|p| &p.artist_id == vid);
                if !kept {
                    o.visual_entity_id = None;
                }
            }
        }
        Field::Null => o.visual_entity_id = None,
        Field::Value(key) => {
            let artist = resolved
                .get(key.trim())
                .ok_or_else(|| format!("Entidade visual '{}' não resolvida.", key))?;
            o.visual_entity_id = Some(artist.id.clone());
        }
    }
    Ok(())
}
fn new_option(
    input: &BulkOption,
    resolved: &HashMap<String, ManifestArtist>,
) -> Result<CustomEventManifestOption, String> {
    let mut result = CustomEventManifestOption {
        external_key: input.key.clone(),
        label: new_name(&input.name, "option.name")?,
        image_url: None,
        image_asset: None,
        visual_entity_id: None,
        artist_ids: Vec::new(),
        artists: None,
        links: Vec::new(),
    };
    image(
        &mut result.image_url,
        &mut result.image_asset,
        &input.image_url,
    );
    option_artists(&mut result, &input.entities, &input.visual_entity_key, resolved)?;
    Ok(result)
}
fn group_value(value: &Field<String>) -> Option<String> {
    match value {
        Field::Value(v) => Some(v.trim().to_string()).filter(|s| !s.is_empty()),
        _ => None,
    }
}
fn new_item(input: &BulkCategory, source: &BulkImport) -> Result<CustomEventManifestItem, String> {
    let lock = match &input.lock_at {
        Field::Value(v) => v.clone(),
        _ => source.event.lock_at.clone(),
    };
    let reveal = match &input.reveal_at {
        Field::Value(v) => v.clone(),
        _ => source.event.reveal_at.clone(),
    };
    Ok(CustomEventManifestItem {
        external_key: input.key.clone(),
        kind: "single_choice".into(),
        title: new_name(&input.name, "category.name")?,
        group: group_value(&input.group),
        description: None,
        lock_at: lock,
        reveal_at: reveal,
        tie_break_priority: None,
        options: Vec::new(),
        decimal_places: None,
        unit_label: None,
        min_value: None,
        max_value: None,
        min_selections: None,
        max_selections: None,
    })
}
pub(super) fn categories(
    source: &BulkImport,
    existing: &mut CustomEventManifest,
    resolved: &HashMap<String, ManifestArtist>,
    mode: ImportMode,
    changes: &mut Vec<PlanChange>,
) -> Result<(), String> {
    let old = std::mem::take(&mut existing.items);
    let present: HashSet<&str> = source.categories.iter().map(|c| c.key.as_str()).collect();
    let mut output = Vec::new();
    for c in &source.categories {
        let prior = old.iter().find(|item| item.external_key == c.key);
        let mut item = match prior {
            Some(item) => item.clone(),
            None => {
                change(changes, "category", c.key.clone(), "create");
                new_item(c, source)?
            }
        };
        if item.kind != "single_choice" {
            return Err(format!("Categoria '{}' não é escolha única.", c.key));
        }
        if prior.is_some() && mode != ImportMode::CreateOnly {
            update_name(&mut item.title, &c.name);
            match &c.group {
                Field::Missing => {}
                Field::Null => item.group = None,
                Field::Value(_) => item.group = group_value(&c.group),
            }
            if let Field::Value(v) = &c.lock_at {
                item.lock_at = v.clone();
            }
            if let Field::Value(v) = &c.reveal_at {
                item.reveal_at = v.clone();
            }
        }
        if mode == ImportMode::Sync && matches!(c.options, Field::Missing) {
            return Err(format!(
                "Categoria '{}' exige options no modo sincronizar.",
                c.key
            ));
        }
        if let Field::Value(options) = &c.options {
            let old_options = std::mem::take(&mut item.options);
            let requested: HashSet<&str> = options.iter().map(|o| o.key.as_str()).collect();
            let mut next = Vec::new();
            if mode == ImportMode::CreateOnly {
                next.extend(old_options.iter().cloned());
            }
            for o in options {
                let original = old_options.iter().find(|v| v.external_key == o.key);
                if original.is_some() && mode == ImportMode::CreateOnly {
                    continue;
                }
                let mut value = match original {
                    Some(o) => o.clone(),
                    None => {
                        change(changes, "option", format!("{}/{}", c.key, o.key), "create");
                        new_option(o, resolved)?
                    }
                };
                if original.is_some() {
                    update_name(&mut value.label, &o.name);
                    image(&mut value.image_url, &mut value.image_asset, &o.image_url);
                    option_artists(&mut value, &o.entities, &o.visual_entity_key, resolved)?;
                    if Some(&value) != original {
                        change(changes, "option", format!("{}/{}", c.key, o.key), "update");
                    }
                }
                next.push(value);
            }
            if mode == ImportMode::Merge {
                next.extend(
                    old_options
                        .iter()
                        .filter(|o| !requested.contains(o.external_key.as_str()))
                        .cloned(),
                );
            } else if mode == ImportMode::Sync {
                for o in old_options
                    .iter()
                    .filter(|o| !requested.contains(o.external_key.as_str()))
                {
                    change(
                        changes,
                        "option",
                        format!("{}/{}", c.key, o.external_key),
                        "remove",
                    );
                }
            }
            item.options = next;
        } else if prior.is_none() {
            return Err(format!("Categoria '{}' exige opções.", c.key));
        }
        if prior.is_some() && Some(&item) != prior {
            change(changes, "category", c.key.clone(), "update");
        }
        output.push(item);
    }
    if mode == ImportMode::CreateOnly {
        let imported: HashMap<String, CustomEventManifestItem> = output
            .into_iter()
            .map(|i| (i.external_key.clone(), i))
            .collect();
        let mut ordered: Vec<_> = old
            .iter()
            .map(|item| {
                imported
                    .get(&item.external_key)
                    .cloned()
                    .unwrap_or_else(|| item.clone())
            })
            .collect();
        ordered.extend(
            source
                .categories
                .iter()
                .filter(|c| !old.iter().any(|i| i.external_key == c.key))
                .filter_map(|c| imported.get(&c.key).cloned()),
        );
        existing.items = ordered;
    } else {
        if mode == ImportMode::Merge {
            output.extend(
                old.iter()
                    .filter(|i| !present.contains(i.external_key.as_str()))
                    .cloned(),
            );
        }
        if mode == ImportMode::Sync {
            for i in old
                .iter()
                .filter(|i| !present.contains(i.external_key.as_str()))
            {
                change(changes, "category", i.external_key.clone(), "remove");
            }
        }
        existing.items = output;
    }
    Ok(())
}
