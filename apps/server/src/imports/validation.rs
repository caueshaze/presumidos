use super::schema::*;
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 32;
const MAX_ARTISTS: usize = 10_000;
const MAX_CREDITS: usize = 100;

#[derive(Debug, Clone)]
pub struct Limits {
    pub bytes: usize,
    pub depth: usize,
    pub artists: usize,
    pub credits: usize,
    pub key_bytes: usize,
    pub name_bytes: usize,
    pub url_bytes: usize,
    pub duration: Duration,
}
impl Default for Limits {
    fn default() -> Self {
        fn capped(key: &str, maximum: usize) -> usize {
            std::env::var(key)
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .filter(|v| *v > 0)
                .unwrap_or(maximum)
                .min(maximum)
        }
        Self {
            bytes: capped("PRESUMIDOS_BULK_MAX_BYTES", MAX_BYTES),
            depth: capped("PRESUMIDOS_BULK_MAX_DEPTH", MAX_DEPTH),
            artists: capped("PRESUMIDOS_BULK_MAX_ARTISTS", MAX_ARTISTS),
            credits: capped("PRESUMIDOS_BULK_MAX_CREDITS", MAX_CREDITS),
            key_bytes: capped("PRESUMIDOS_BULK_MAX_KEY_BYTES", 120),
            name_bytes: capped("PRESUMIDOS_BULK_MAX_NAME_BYTES", 240),
            url_bytes: capped("PRESUMIDOS_BULK_MAX_URL_BYTES", 2048),
            duration: Duration::from_millis(
                capped("PRESUMIDOS_BULK_MAX_VALIDATION_MS", 10_000) as u64
            ),
        }
    }
}

fn deadline(start: Instant, limits: &Limits) -> Result<(), String> {
    if start.elapsed() > limits.duration {
        Err("O tempo limite de validação foi excedido.".into())
    } else {
        Ok(())
    }
}
fn check_depth(bytes: &[u8], limits: &Limits, start: Instant) -> Result<(), String> {
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for (index, byte) in bytes.iter().enumerate() {
        if index % 4096 == 0 {
            deadline(start, limits)?;
        }
        if quoted {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                quoted = false;
            }
        } else {
            match *byte {
                b'"' => quoted = true,
                b'{' | b'[' => {
                    depth += 1;
                    if depth > limits.depth {
                        return Err("JSON excede a profundidade permitida.".into());
                    }
                }
                b'}' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    Ok(())
}
fn key(value: &str, field: &str, limits: &Limits) -> Result<(), String> {
    if value.trim().is_empty()
        || value != value.trim()
        || value.len() > limits.key_bytes
        || value.chars().any(char::is_control)
    {
        return Err(format!("{field}: chave inválida ou longa demais."));
    }
    Ok(())
}
fn name(value: &Field<String>, field: &str, max: usize) -> Result<(), String> {
    match value {
        Field::Missing => Ok(()),
        Field::Null => Err(format!("{field} não aceita null.")),
        Field::Value(s)
            if s.trim().is_empty() || s.len() > max || s.chars().any(char::is_control) =>
        {
            Err(format!("{field} inválido ou longo demais."))
        }
        Field::Value(_) => Ok(()),
    }
}
fn url(value: &Field<String>, field: &str, limits: &Limits) -> Result<(), String> {
    if let Field::Value(s) = value {
        if s.len() > limits.url_bytes || s.trim().is_empty() {
            return Err(format!("{field}: URL inválida."));
        }
        crate::custom_event_manifest::validate_optional_http_url(Some(s.clone()), field)?;
    }
    Ok(())
}
fn timing(lock: &str, reveal: &str) -> Result<(), String> {
    crate::custom_event_manifest::validate_single_choice_timing("categoria", "chave", lock, reveal)
}

pub fn parse_and_validate(input: &str, limits: &Limits) -> Result<BulkImport, String> {
    let start = Instant::now();
    if input.len() > limits.bytes {
        return Err("Arquivo excede o limite de tamanho.".into());
    }
    check_depth(input.as_bytes(), limits, start)?;
    let m: BulkImport =
        serde_json::from_str(input).map_err(|e| format!("JSON de importação inválido: {e}"))?;
    deadline(start, limits)?;
    if m.format != "presumidos.bulk-import" || !matches!(m.schema_version, 1 | 2) {
        return Err("Formato ou versão de importação não suportado.".into());
    }
    if m.schema_version == 1
        && (!m.entities.is_empty()
            || m.categories.iter().any(|c| {
                matches!(&c.options, Field::Value(opts) if opts.iter().any(|o| !matches!(o.entities, Field::Missing) || !matches!(o.visual_entity_key, Field::Missing)))
            }))
    {
        return Err("Campos 'entities' e 'visualEntityKey' exigem schemaVersion 2.".into());
    }
    if m.schema_version == 2
        && (!m.artists.is_empty()
            || m.categories.iter().any(|c| {
                matches!(&c.options, Field::Value(opts) if opts.iter().any(|o| !matches!(o.artists, Field::Missing)))
            }))
    {
        return Err("schemaVersion 2 utiliza 'entities' em vez de 'artists'.".into());
    }
    key(&m.event.key, "event.key", limits)?;
    name(&m.event.name, "event.name", limits.name_bytes.min(120))?;
    if matches!(m.event.year, Field::Null)
        || matches!(m.event.year,Field::Value(y) if !(1000..=9999).contains(&y))
    {
        return Err("event.year inválido.".into());
    }
    if let Field::Value(s) = &m.event.description {
        if s.len() > 1200 {
            return Err("event.description muito longa.".into());
        }
    }
    url(&m.event.image_url, "event.imageUrl", limits)?;
    timing(&m.event.lock_at, &m.event.reveal_at)?;
    let catalog = if m.schema_version == 2 { &m.entities } else { &m.artists };
    let cat_label = if m.schema_version == 2 { "entities" } else { "artists" };
    if catalog.len() > limits.artists || m.categories.is_empty() || m.categories.len() > 100 {
        return Err("Quantidade de entidades ou categorias fora do limite.".into());
    }
    let mut artist_keys = HashSet::new();
    for (i, a) in catalog.iter().enumerate() {
        deadline(start, limits)?;
        key(&a.key, &format!("{cat_label}[{i}].key"), limits)?;
        if !artist_keys.insert(&a.key) {
            return Err(format!("{cat_label}[{i}]: chave duplicada."));
        }
        name(&a.name, &format!("{cat_label}[{i}].name"), limits.name_bytes)?;
        match &a.kind {
            Field::Missing => {}
            Field::Null => return Err(format!("{cat_label}[{i}].kind não aceita null.")),
            Field::Value(kind) => {
                let norm = kind.trim().to_lowercase();
                let allowed = crate::custom_event_manifest::ENTITY_KINDS.contains(&norm.as_str())
                    || (m.schema_version == 1 && norm == "artist");
                if !allowed {
                    return Err(format!("{cat_label}[{i}].kind inválido."));
                }
            }
        }
        url(&a.image_url, &format!("{cat_label}[{i}].imageUrl"), limits)?;
    }
    let mut categories = HashSet::new();
    for (i, c) in m.categories.iter().enumerate() {
        deadline(start, limits)?;
        key(&c.key, &format!("categories[{i}].key"), limits)?;
        if !categories.insert(&c.key) {
            return Err(format!("categories[{i}]: chave duplicada."));
        }
        name(&c.name, &format!("categories[{i}].name"), limits.name_bytes)?;
        if let Field::Value(group) = &c.group {
            if group.trim().is_empty() || group.len() > 120 || group.chars().any(char::is_control) {
                return Err(format!("categories[{i}].group inválido ou longo demais."));
            }
        }
        let lock = match &c.lock_at {
            Field::Missing => &m.event.lock_at,
            Field::Value(v) => v,
            Field::Null => return Err(format!("categories[{i}].lockAt não aceita null.")),
        };
        let reveal = match &c.reveal_at {
            Field::Missing => &m.event.reveal_at,
            Field::Value(v) => v,
            Field::Null => return Err(format!("categories[{i}].revealAt não aceita null.")),
        };
        timing(lock, reveal)?;
        let options = match &c.options {
            Field::Missing => continue,
            Field::Null => return Err(format!("categories[{i}].options não aceita null.")),
            Field::Value(v) => v,
        };
        if options.is_empty() || options.len() > 100 {
            return Err(format!("categories[{i}].options fora do limite."));
        }
        let mut option_keys = HashSet::new();
        for (j, o) in options.iter().enumerate() {
            deadline(start, limits)?;
            key(&o.key, &format!("categories[{i}].options[{j}].key"), limits)?;
            if !option_keys.insert(&o.key) {
                return Err(format!("categories[{i}].options[{j}]: chave duplicada."));
            }
            name(
                &o.name,
                &format!("categories[{i}].options[{j}].name"),
                limits.name_bytes,
            )?;
            url(
                &o.image_url,
                &format!("categories[{i}].options[{j}].imageUrl"),
                limits,
            )?;
            let raw_credits = if m.schema_version == 2 { &o.entities } else { &o.artists };
            let credits = match raw_credits {
                Field::Missing => {
                    if matches!(o.visual_entity_key, Field::Value(_)) {
                        return Err(format!("categories[{i}].options[{j}].visualEntityKey exige entities."));
                    }
                    continue;
                }
                Field::Null => {
                    return Err(format!(
                        "categories[{i}].options[{j}].{cat_label} não aceita null."
                    ))
                }
                Field::Value(v) => v,
            };
            if credits.len() > limits.credits {
                return Err(format!(
                    "categories[{i}].options[{j}]: participantes demais."
                ));
            }
            let mut seen = HashSet::new();
            for credit in credits {
                key(&credit.key, &format!("{cat_label}.key"), limits)?;
                if !seen.insert(&credit.key) {
                    return Err("Participante duplicado na indicação.".into());
                }
                let mut roles = HashSet::new();
                for role in &credit.roles {
                    if !crate::custom_event_manifest::ARTIST_ROLES.contains(&role.as_str())
                        || !roles.insert(role)
                    {
                        return Err("Papel inválido ou duplicado.".into());
                    }
                }
            }
            if let Field::Value(vk) = &o.visual_entity_key {
                key(vk, &format!("categories[{i}].options[{j}].visualEntityKey"), limits)?;
                if !seen.contains(vk) {
                    return Err(format!("categories[{i}].options[{j}].visualEntityKey deve estar entre as entidades vinculadas."));
                }
            }
        }
    }
    Ok(m)
}
