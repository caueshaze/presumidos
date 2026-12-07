use crate::error::ServerFnError;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;

/// Captures catalog and target event state under the caller's transaction.
/// JSON array serialization gives each nullable field an unambiguous boundary.
pub async fn state_token(
    conn: &mut SqliteConnection,
    event_id: Option<&str>,
    event_key: &str,
    slug: &str,
    payload: &str,
    decisions: &str,
    mode: &str,
) -> Result<String, ServerFnError> {
    let mut digest = Sha256::new();
    for value in [
        payload,
        decisions,
        mode,
        event_key,
        slug,
        event_id.unwrap_or(""),
    ] {
        digest.update((value.len() as u64).to_be_bytes());
        digest.update(value.as_bytes());
    }
    let queries = [
        "SELECT json_array(a.id,a.name,a.kind,a.external_reference,a.image_url,a.image_asset_id,s.sha256) FROM catalog_entities a LEFT JOIN assets s ON s.id=a.image_asset_id ORDER BY a.id",
        "SELECT json_array(external_key,entity_id) FROM import_entity_keys ORDER BY external_key",
        "SELECT json_array(e.id,e.slug,e.kind,e.status,e.created_by,e.starts_at,e.ends_at,e.description,e.cover_url,e.cover_asset_id,e.external_url,e.pool_creation_enabled,e.current_published_version_id,e.archived_at) FROM events e WHERE e.id=?1 OR e.slug=?2 OR e.id=(SELECT event_id FROM import_event_keys WHERE external_key=?3) ORDER BY e.id",
        "SELECT json_array(external_key,event_id) FROM import_event_keys WHERE external_key=?3 OR event_id=?1 ORDER BY external_key",
        "SELECT json_array(COUNT(*)) FROM import_plans WHERE consumed_at IS NOT NULL AND (target_event_id=?1 OR target_slug=?2 OR event_key=?3)",
        "SELECT json_array(id,event_id,version_number,state,is_current_published,name,description,cover_url,cover_asset_id,external_url,fingerprint,base_fingerprint) FROM event_versions WHERE event_id=?1 ORDER BY id",
        "SELECT json_array(p.id,p.event_version_id,p.external_key,p.kind,p.title,p.category_group,p.description,p.lock_at,p.reveal_at,p.sort_order,p.tie_break_priority) FROM prediction_items p WHERE p.event_id=?1 ORDER BY p.id",
        "SELECT json_array(n.item_id,n.decimal_places,n.unit_label,n.min_value_scaled,n.max_value_scaled) FROM numeric_questions n JOIN prediction_items p ON p.id=n.item_id WHERE p.event_id=?1 ORDER BY n.item_id",
        "SELECT json_array(q.item_id,q.min_selections,q.max_selections) FROM multiple_choice_questions q JOIN prediction_items p ON p.id=q.item_id WHERE p.event_id=?1 ORDER BY q.item_id",
        "SELECT json_array(o.id,o.item_id,o.external_key,o.label,o.sort_order,o.image_url,o.image_asset_id,o.visual_entity_id,s.sha256) FROM custom_question_options o JOIN prediction_items p ON p.id=o.item_id LEFT JOIN assets s ON s.id=o.image_asset_id WHERE p.event_id=?1 ORDER BY o.id",
        "SELECT json_array(oa.option_id,oa.entity_id,oa.sort_order) FROM option_entities oa JOIN custom_question_options o ON o.id=oa.option_id JOIN prediction_items p ON p.id=o.item_id WHERE p.event_id=?1 ORDER BY oa.option_id,oa.sort_order",
        "SELECT json_array(r.option_id,r.entity_id,r.role) FROM option_entity_roles r JOIN custom_question_options o ON o.id=r.option_id JOIN prediction_items p ON p.id=o.item_id WHERE p.event_id=?1 ORDER BY r.option_id,r.entity_id,r.role",
        "SELECT json_array(l.option_id,l.kind,l.label,l.url,l.sort_order) FROM option_links l JOIN custom_question_options o ON o.id=l.option_id JOIN prediction_items p ON p.id=o.item_id WHERE p.event_id=?1 ORDER BY l.option_id,l.sort_order",
        "SELECT json_array(event_id,external_key,item_key) FROM import_category_keys WHERE event_id=?1 ORDER BY external_key",
        "SELECT json_array(event_id,category_key,external_key,option_key) FROM import_option_keys WHERE event_id=?1 ORDER BY category_key,external_key",
        "SELECT json_array(id,event_version_id) FROM pools WHERE event_id=?1 ORDER BY id",
    ];
    for (index, sql) in queries.iter().enumerate() {
        let mut query = sqlx::query_scalar::<_, String>(sql);
        if (2..=4).contains(&index) {
            query = query.bind(event_id).bind(slug).bind(event_key);
        } else if index >= 5 {
            query = query.bind(event_id);
        }
        let rows = query
            .fetch_all(&mut *conn)
            .await
            .map_err(|e| crate::security::internal_error("bulk_state_snapshot", e))?;
        digest.update((index as u64).to_be_bytes());
        for row in rows {
            digest.update((row.len() as u64).to_be_bytes());
            digest.update(row.as_bytes());
        }
    }
    Ok(hex::encode(digest.finalize()))
}
