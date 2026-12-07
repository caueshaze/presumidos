use crate::{custom_event_manifest as manifest, error::ServerFnError};
use sqlx::{Sqlite, Transaction};
use std::collections::HashSet;

/// Apply a validated projection to an existing working revision without replacing
/// retained item/option rows. The caller owns validation and the transaction.
pub async fn reconcile(
    tx: &mut Transaction<'_, Sqlite>,
    event_id: &str,
    version_id: &str,
    current: &manifest::CustomEventManifest,
    desired: &manifest::CustomEventManifest,
) -> Result<(), ServerFnError> {
    let editable: (i64,) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM event_versions v WHERE v.id=?1 AND v.event_id=?2 AND v.state='working' AND NOT EXISTS(SELECT 1 FROM pools p WHERE p.event_version_id=v.id))")
        .bind(version_id).bind(event_id).fetch_one(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_revision_access",e))?;
    if editable.0 == 0 {
        return Err(crate::security::public_error(
            "Revisão de trabalho indisponível ou vinculada a bolões.",
        ));
    }
    let keep: HashSet<&str> = desired
        .items
        .iter()
        .map(|i| i.external_key.as_str())
        .collect();
    for old in &current.items {
        if !keep.contains(old.external_key.as_str()) {
            sqlx::query(
                "DELETE FROM prediction_items WHERE event_version_id=?1 AND external_key=?2",
            )
            .bind(version_id)
            .bind(&old.external_key)
            .execute(&mut **tx)
            .await
            .map_err(|e| crate::security::internal_error("bulk_delete_item", e))?;
        }
    }
    for (order, item) in desired.items.iter().enumerate() {
        let old = current
            .items
            .iter()
            .find(|old| old.external_key == item.external_key);
        let item_id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM prediction_items WHERE event_version_id=?1 AND external_key=?2",
        )
        .bind(version_id)
        .bind(&item.external_key)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| crate::security::internal_error("bulk_item_lookup", e))?;
        let item_id = if let Some(id) = item_id {
            if old.is_some_and(|old| old.kind != item.kind) {
                return Err(crate::security::public_error(
                    "Tipo de pergunta incompatível.",
                ));
            }
            sqlx::query("UPDATE prediction_items SET title=?2,category_group=?3,description=?4,lock_at=?5,reveal_at=?6,sort_order=?7,tie_break_priority=?8,updated_at=datetime('now') WHERE id=?1")
                .bind(&id).bind(&item.title).bind(&item.group).bind(&item.description).bind(&item.lock_at).bind(&item.reveal_at).bind(order as i64).bind(item.tie_break_priority).execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_item_update",e))?;
            id
        } else {
            if item.kind != "single_choice" {
                return Err(crate::security::public_error(
                    "Pergunta nova deve ser de escolha única.",
                ));
            }
            let id = uuid::Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO prediction_items(id,event_id,event_version_id,external_key,kind,title,category_group,description,lock_at,reveal_at,sort_order,tie_break_priority,status) VALUES(?1,?2,?3,?4,'single_choice',?5,?6,?7,?8,?9,?10,?11,'open')")
                .bind(&id).bind(event_id).bind(version_id).bind(&item.external_key).bind(&item.title).bind(&item.group).bind(&item.description).bind(&item.lock_at).bind(&item.reveal_at).bind(order as i64).bind(item.tie_break_priority).execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_item_insert",e))?;
            sqlx::query("INSERT INTO custom_questions(item_id,points) VALUES(?1,1)")
                .bind(&id)
                .execute(&mut **tx)
                .await
                .map_err(|e| crate::security::internal_error("bulk_question_insert", e))?;
            id
        };
        if item.kind == "single_choice" || item.kind == "multiple_choice" {
            reconcile_options(tx, &item_id, old, item).await?;
        }
    }
    let asset_id: Option<String> = if let Some(asset) = &desired.cover_asset {
        Some(
            sqlx::query_scalar("SELECT id FROM assets WHERE sha256=?1")
                .bind(&asset.sha256)
                .fetch_one(&mut **tx)
                .await
                .map_err(|e| crate::security::internal_error("bulk_cover_asset", e))?,
        )
    } else {
        None
    };
    sqlx::query("UPDATE event_versions SET name=?2,description=?3,cover_url=?4,cover_asset_id=?5,external_url=?6,fingerprint=?7,updated_at=datetime('now') WHERE id=?1 AND state='working'")
        .bind(version_id).bind(&desired.name).bind(&desired.description).bind(&desired.cover_url).bind(asset_id).bind(&desired.external_url).bind(manifest::fingerprint(desired).map_err(crate::security::public_error)?)
        .execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_revision_update",e))?;
    Ok(())
}

async fn reconcile_options(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: &str,
    old: Option<&manifest::CustomEventManifestItem>,
    item: &manifest::CustomEventManifestItem,
) -> Result<(), ServerFnError> {
    let keep: HashSet<&str> = item
        .options
        .iter()
        .map(|o| o.external_key.as_str())
        .collect();
    if let Some(old) = old {
        for option in &old.options {
            if !keep.contains(option.external_key.as_str()) {
                sqlx::query(
                    "DELETE FROM custom_question_options WHERE item_id=?1 AND external_key=?2",
                )
                .bind(item_id)
                .bind(&option.external_key)
                .execute(&mut **tx)
                .await
                .map_err(|e| crate::security::internal_error("bulk_delete_option", e))?;
            }
        }
    }
    // Avoid unique sort-order collisions while rearranging an existing list.
    sqlx::query("UPDATE custom_question_options SET sort_order=-sort_order-1 WHERE item_id=?1")
        .bind(item_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| crate::security::internal_error("bulk_option_temp_order", e))?;
    for (order, option) in item.options.iter().enumerate() {
        let id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM custom_question_options WHERE item_id=?1 AND external_key=?2",
        )
        .bind(item_id)
        .bind(&option.external_key)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| crate::security::internal_error("bulk_option_lookup", e))?;
        if let Some(id) = id {
            let previous = old.and_then(|item| {
                item.options
                    .iter()
                    .find(|o| o.external_key == option.external_key)
            });
            if previous != Some(option) {
                replace_option_data(tx, &id, option).await?;
            }
            sqlx::query("UPDATE custom_question_options SET sort_order=?2 WHERE id=?1")
                .bind(&id)
                .bind(order as i64)
                .execute(&mut **tx)
                .await
                .map_err(|e| crate::security::internal_error("bulk_option_order", e))?;
        } else {
            manifest::insert_option(tx, item_id, option, order).await?;
        }
    }
    Ok(())
}

async fn replace_option_data(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    option: &manifest::CustomEventManifestOption,
) -> Result<(), ServerFnError> {
    let asset_id: Option<String> = if let Some(asset) = &option.image_asset {
        Some(
            sqlx::query_scalar("SELECT id FROM assets WHERE sha256=?1")
                .bind(&asset.sha256)
                .fetch_one(&mut **tx)
                .await
                .map_err(|e| crate::security::internal_error("bulk_option_asset", e))?,
        )
    } else {
        None
    };
    sqlx::query("UPDATE custom_question_options SET label=?2,image_url=?3,image_asset_id=?4,visual_entity_id=?5,updated_at=datetime('now') WHERE id=?1").bind(id).bind(&option.label).bind(&option.image_url).bind(asset_id).bind(&option.visual_entity_id).execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_option_update",e))?;
    sqlx::query("DELETE FROM option_entities WHERE option_id=?1")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(|e| crate::security::internal_error("bulk_artists_clear", e))?;
    for (order, artist) in manifest::option_participants(option).iter().enumerate() {
        sqlx::query("INSERT INTO option_entities(option_id,entity_id,sort_order) VALUES(?1,?2,?3)")
            .bind(id)
            .bind(&artist.artist_id)
            .bind(order as i64)
            .execute(&mut **tx)
            .await
            .map_err(|e| crate::security::internal_error("bulk_artist_link", e))?;
        for role in &artist.roles {
            sqlx::query(
                "INSERT INTO option_entity_roles(option_id,entity_id,role) VALUES(?1,?2,?3)",
            )
            .bind(id)
            .bind(&artist.artist_id)
            .bind(role)
            .execute(&mut **tx)
            .await
            .map_err(|e| crate::security::internal_error("bulk_artist_role", e))?;
        }
    }
    sqlx::query("DELETE FROM option_links WHERE option_id=?1")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(|e| crate::security::internal_error("bulk_links_clear", e))?;
    for (order, link) in option.links.iter().enumerate() {
        sqlx::query("INSERT INTO option_links(id,option_id,kind,label,url,sort_order) VALUES(?1,?2,?3,?4,?5,?6)").bind(uuid::Uuid::new_v4().to_string()).bind(id).bind(&link.kind).bind(&link.label).bind(&link.url).bind(order as i64).execute(&mut **tx).await.map_err(|e|crate::security::internal_error("bulk_link_insert",e))?;
    }
    Ok(())
}
