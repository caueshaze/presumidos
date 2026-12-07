use super::*;
use crate::error::ServerFnError;
use sqlx::SqliteConnection;
use std::collections::{HashMap, HashSet};

/// Translate import keys into the logical keys stored on versioned rows.
pub async fn resolve_option_keys(
    conn: &mut SqliteConnection,
    event_id: Option<&str>,
    source: &BulkImport,
) -> Result<BulkImport, ServerFnError> {
    let Some(id) = event_id else {
        return Ok(source.clone());
    };
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT external_key,item_key FROM import_category_keys WHERE event_id=?1")
            .bind(id)
            .fetch_all(&mut *conn)
            .await
            .map_err(|e| crate::security::internal_error("bulk_category_mappings", e))?;
    let category_map: HashMap<_, _> = rows.into_iter().collect();
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT category_key,external_key,option_key FROM import_option_keys WHERE event_id=?1",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .map_err(|e| crate::security::internal_error("bulk_option_mappings", e))?;
    let option_map: HashMap<_, _> = rows.into_iter().map(|(c, k, v)| ((c, k), v)).collect();
    let mut output = source.clone();
    let mut categories = HashSet::new();
    for category in &mut output.categories {
        let external = category.key.clone();
        let logical = category_map
            .get(&external)
            .cloned()
            .unwrap_or_else(|| external.clone());
        if !category_map.contains_key(&external)
            && category_map
                .iter()
                .any(|(key, value)| key != &external && value == &logical)
        {
            return Err(crate::security::public_error(format!(
                "A categoria '{external}' já possui outra chave externa."
            )));
        }
        if !categories.insert(logical.clone()) {
            return Err(crate::security::public_error(
                "Chaves de categoria apontam para a mesma categoria.",
            ));
        }
        category.key = logical;
        if let Field::Value(options) = &mut category.options {
            let mut seen = HashSet::new();
            for option in options {
                let external_option = option.key.clone();
                let map_key = (external.clone(), external_option.clone());
                let logical = option_map
                    .get(&map_key)
                    .cloned()
                    .unwrap_or_else(|| external_option.clone());
                if !option_map.contains_key(&map_key)
                    && option_map.iter().any(|((cat, key), value)| {
                        cat == &external && key != &external_option && value == &logical
                    })
                {
                    return Err(crate::security::public_error(format!(
                        "A opção '{external}/{external_option}' já possui outra chave externa."
                    )));
                }
                if !seen.insert(logical.clone()) {
                    return Err(crate::security::public_error(
                        "Chaves de opção apontam para a mesma opção.",
                    ));
                }
                option.key = logical;
            }
        }
    }
    Ok(output)
}
