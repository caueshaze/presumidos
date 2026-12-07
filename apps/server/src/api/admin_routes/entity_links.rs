use super::super::*;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OptionArtistsBody {
    artist_ids: Option<Vec<String>>,
    entity_ids: Option<Vec<String>>,
    artists: Option<Vec<crate::custom_event_manifest::OptionArtist>>,
    entities: Option<Vec<crate::custom_event_manifest::OptionArtist>>,
    #[serde(default)]
    visual_entity_id: Option<String>,
}

pub(crate) async fn admin_option_artists(
    Path((event_id, item_id, option_id)): Path<(String, String, String)>,
    headers: HeaderMap,
    Json(body): Json<OptionArtistsBody>,
) -> ApiResult<StatusCode> {
    let session = crate::auth::require_admin("").await?;
    crate::security::require_csrf(&session.csrf_token, &csrf_header(&headers))?;
    for (kind, id) in [
        ("Evento", &event_id),
        ("Pergunta", &item_id),
        ("Opção", &option_id),
    ] {
        crate::security::validate_uuid(kind, id)?;
    }
    let sources = usize::from(body.artist_ids.is_some())
        + usize::from(body.entity_ids.is_some())
        + usize::from(body.artists.is_some())
        + usize::from(body.entities.is_some());
    if sources != 1 {
        return Err(crate::security::public_error(
            "Informe exatamente um entre entityIds, entities, artistIds ou artists.",
        )
        .into());
    }
    let ids_only = body.entity_ids.or(body.artist_ids);
    let legacy = ids_only.is_some();
    let mut participants = body.entities.or(body.artists).unwrap_or_else(|| {
        ids_only
            .unwrap_or_default()
            .into_iter()
            .map(|artist_id| crate::custom_event_manifest::OptionArtist {
                artist_id,
                roles: Vec::new(),
            })
            .collect()
    });
    if participants.len() > 100 {
        return Err(crate::security::public_error("Limite de entidades atingido.").into());
    }
    let mut unique = HashSet::new();
    for participant in &participants {
        let id = &participant.artist_id;
        crate::security::validate_uuid("Entidade", id)?;
        if !unique.insert(id.clone()) {
            return Err(crate::security::public_error("Entidade duplicada.").into());
        }
        let mut seen = HashSet::new();
        for role in &participant.roles {
            if !crate::custom_event_manifest::ARTIST_ROLES.contains(&role.as_str())
                || !seen.insert(role)
            {
                return Err(crate::security::public_error("Papel inválido ou duplicado.").into());
            }
        }
    }
    let visual_entity_id = body
        .visual_entity_id
        .map(|v| v.trim().to_lowercase())
        .filter(|v| !v.is_empty());
    if let Some(ref vid) = visual_entity_id {
        crate::security::validate_uuid("Entidade visual", vid)?;
        if !unique.contains(vid) {
            return Err(crate::security::public_error(
                "Entidade visual principal deve estar vinculada à opção.",
            )
            .into());
        }
    }
    let db = crate::db::pool();
    let mut tx = db
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|e| crate::security::internal_error("option_artists_begin", e))?;
    let exists: (i64,) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM custom_question_options o JOIN prediction_items p ON p.id=o.item_id JOIN event_versions v ON v.id=p.event_version_id WHERE o.id=?1 AND p.id=?2 AND v.event_id=?3 AND v.state='working')")
        .bind(&option_id).bind(&item_id).bind(&event_id).fetch_one(&mut *tx).await.map_err(|e| crate::security::internal_error("option_artists_access", e))?;
    if exists.0 == 0 {
        return Err(
            crate::security::public_error("Opção da revisão de trabalho não encontrada.").into(),
        );
    }
    for participant in &mut participants {
        let id = &participant.artist_id;
        let exists: (i64,) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM catalog_entities WHERE id=?1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| crate::security::internal_error("option_artist_find", e))?;
        if exists.0 == 0 {
            return Err(crate::security::public_error("Entidade não encontrada.").into());
        }
        if legacy {
            participant.roles = sqlx::query_scalar(
                "SELECT role FROM option_entity_roles WHERE option_id=?1 AND entity_id=?2",
            )
            .bind(&option_id)
            .bind(id)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| crate::security::internal_error("option_artist_roles_lookup", e))?;
        }
    }
    sqlx::query("UPDATE custom_question_options SET visual_entity_id=?2,updated_at=datetime('now') WHERE id=?1")
        .bind(&option_id)
        .bind(&visual_entity_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| crate::security::internal_error("option_visual_entity_update", e))?;
    sqlx::query("DELETE FROM option_entities WHERE option_id=?1")
        .bind(&option_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| crate::security::internal_error("option_artists_clear", e))?;
    for (order, participant) in participants.iter().enumerate() {
        sqlx::query("INSERT INTO option_entities(option_id,entity_id,sort_order) VALUES(?1,?2,?3)")
            .bind(&option_id)
            .bind(&participant.artist_id)
            .bind(order as i64)
            .execute(&mut *tx)
            .await
            .map_err(|e| crate::security::internal_error("option_artist_insert", e))?;
        for role in &participant.roles {
            sqlx::query(
                "INSERT INTO option_entity_roles(option_id,entity_id,role) VALUES(?1,?2,?3)",
            )
            .bind(&option_id)
            .bind(&participant.artist_id)
            .bind(role)
            .execute(&mut *tx)
            .await
            .map_err(|e| crate::security::internal_error("option_artist_role_insert", e))?;
        }
    }
    tx.commit()
        .await
        .map_err(|e| crate::security::internal_error("option_artists_commit", e))?;
    crate::security::append_audit_log(
        db,
        Some(&session.user_id),
        "option_entities_updated",
        "event",
        Some(&event_id),
        None,
        json!({"optionId":option_id,"entities":participants,"visualEntityId":visual_entity_id}),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
