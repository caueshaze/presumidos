use crate::{
    error::ServerFnError,
    models::ScoringJob,
    scoring::{recompute_breakdowns, recompute_custom_breakdowns},
};

#[cfg(feature = "server")]
pub(super) async fn create_scoring_job(
    db: &sqlx::SqlitePool,
    scope_type: &str,
    scope_id: Option<&str>,
    triggered_by: Option<&str>,
) -> Result<String, ServerFnError> {
    let job_id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO scoring_jobs (id, scope_type, scope_id, triggered_by, status, summary_json)
         VALUES (?1, ?2, ?3, ?4, 'running', '{}')",
    )
    .bind(&job_id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(triggered_by)
    .execute(db)
    .await
    .map_err(|e| crate::security::internal_error("create_scoring_job", e))?;
    Ok(job_id)
}

#[cfg(feature = "server")]
pub(super) async fn finish_scoring_job(
    db: &sqlx::SqlitePool,
    job_id: &str,
    status: &str,
    summary_json: serde_json::Value,
) -> Result<(), ServerFnError> {
    sqlx::query(
        "UPDATE scoring_jobs
         SET status = ?1, finished_at = datetime('now'), summary_json = ?2
         WHERE id = ?3",
    )
    .bind(status)
    .bind(summary_json.to_string())
    .bind(job_id)
    .execute(db)
    .await
    .map_err(|e| crate::security::internal_error("finish_scoring_job", e))?;
    Ok(())
}

#[cfg(feature = "server")]
pub async fn recalculate_custom_breakdowns() -> Result<(), ServerFnError> {
    recompute_custom_breakdowns(crate::db::pool()).await
}

#[cfg(feature = "server")]
pub async fn recalculate_match_breakdowns(
    match_id: &str,
    triggered_by: Option<&str>,
) -> Result<ScoringJob, ServerFnError> {
    let db = crate::db::pool();
    recompute_breakdowns(
        db,
        " AND pr.match_id = ?1",
        &[match_id.to_string()],
        "match",
        Some(match_id),
        triggered_by,
    )
    .await
}

#[cfg(feature = "server")]
pub async fn recalculate_all_breakdowns(
    triggered_by: Option<&str>,
) -> Result<ScoringJob, ServerFnError> {
    let db = crate::db::pool();
    sqlx::query("DELETE FROM prediction_score_breakdowns")
        .execute(db)
        .await
        .map_err(|e| crate::security::internal_error("recalculate_all_breakdowns_clear", e))?;
    let job = recompute_breakdowns(db, "", &[], "all", None, triggered_by).await?;
    recompute_custom_breakdowns(db).await?;
    Ok(job)
}

#[cfg(feature = "server")]
pub async fn recalculate_event_breakdowns(
    event_id: &str,
    triggered_by: Option<&str>,
) -> Result<ScoringJob, ServerFnError> {
    let db = crate::db::pool();
    let kind: Option<(String,)> = sqlx::query_as("SELECT kind FROM events WHERE id = ?1")
        .bind(event_id)
        .fetch_optional(db)
        .await
        .map_err(|e| crate::security::internal_error("recalculate_event_lookup", e))?;
    let Some((kind,)) = kind else {
        return Err(crate::security::public_error("Edicao nao encontrada."));
    };
    if kind == "football" {
        return recompute_breakdowns(
            db,
            " AND pi.event_id = ?1",
            &[event_id.to_string()],
            "event",
            Some(event_id),
            triggered_by,
        )
        .await;
    }

    let job_id = create_scoring_job(db, "event", Some(event_id), triggered_by).await?;
    recompute_event_custom_breakdowns(db, event_id).await?;
    let summary = serde_json::json!({ "eventId": event_id, "kind": kind });
    finish_scoring_job(db, &job_id, "completed", summary.clone()).await?;
    Ok(ScoringJob {
        id: job_id,
        scope_type: "event".to_string(),
        scope_id: Some(event_id.to_string()),
        triggered_by: triggered_by.map(str::to_string),
        status: "completed".to_string(),
        started_at: chrono::Utc::now().to_rfc3339(),
        finished_at: Some(chrono::Utc::now().to_rfc3339()),
        summary_json: summary.to_string(),
    })
}

#[cfg(feature = "server")]
async fn recompute_event_custom_breakdowns(
    db: &sqlx::SqlitePool,
    event_id: &str,
) -> Result<(), ServerFnError> {
    let mut tx = db
        .begin()
        .await
        .map_err(|e| crate::security::internal_error("event_custom_scoring_begin", e))?;
    sqlx::query("DELETE FROM custom_prediction_score_breakdowns WHERE item_id IN (SELECT id FROM prediction_items WHERE event_id = ?1)")
        .bind(event_id).execute(&mut *tx).await
        .map_err(|e| crate::security::internal_error("event_custom_scoring_clear", e))?;
    sqlx::query(
        "INSERT INTO custom_prediction_score_breakdowns (id,pool_id,user_id,item_id,correct_points,incorrect_points,total_points,eligible,eligibility_reason)
         SELECT lower(hex(randomblob(16))), p.pool_id,p.user_id,p.item_id,
           CASE WHEN v.option_id=q.correct_option_id THEN c.correct_points ELSE 0 END,
           CASE WHEN v.option_id=q.correct_option_id THEN 0 ELSE c.incorrect_points END,
           CASE WHEN v.option_id=q.correct_option_id THEN c.correct_points ELSE c.incorrect_points END,
           CASE WHEN datetime(pi.lock_at) >= datetime(pm.joined_at) THEN 1 ELSE 0 END,
           CASE WHEN datetime(pi.lock_at) >= datetime(pm.joined_at) THEN 'eligible' ELSE 'joined_after_lock' END
         FROM predictions p JOIN custom_prediction_values v ON v.prediction_id=p.id
         JOIN custom_questions q ON q.item_id=p.item_id JOIN prediction_items pi ON pi.id=p.item_id
         JOIN custom_pool_item_scoring c ON c.pool_id=p.pool_id AND c.item_id=p.item_id
         JOIN pool_members pm ON pm.pool_id=p.pool_id AND pm.user_id=p.user_id
         WHERE pi.event_id = ?1 AND q.correct_option_id IS NOT NULL",
    ).bind(event_id).execute(&mut *tx).await
        .map_err(|e| crate::security::internal_error("event_custom_scoring_insert", e))?;
    sqlx::query("DELETE FROM numeric_prediction_score_breakdowns WHERE item_id IN (SELECT id FROM prediction_items WHERE event_id = ?1)")
        .bind(event_id).execute(&mut *tx).await
        .map_err(|e| crate::security::internal_error("event_numeric_scoring_clear", e))?;
    sqlx::query(
        "INSERT INTO numeric_prediction_score_breakdowns (id,pool_id,user_id,item_id,predicted_value_scaled,official_value_scaled,difference_scaled,outcome,exact_points,tolerance_scaled,within_tolerance_points,incorrect_points,total_points,eligible,eligibility_reason)
         SELECT lower(hex(randomblob(16))),p.pool_id,p.user_id,p.item_id,v.value_scaled,q.result_value_scaled,abs(v.value_scaled-q.result_value_scaled),
           CASE WHEN v.value_scaled=q.result_value_scaled THEN 'exact' WHEN abs(v.value_scaled-q.result_value_scaled)<=c.tolerance_scaled THEN 'within_tolerance' ELSE 'incorrect' END,
           c.exact_points,c.tolerance_scaled,c.within_tolerance_points,c.incorrect_points,
           CASE WHEN v.value_scaled=q.result_value_scaled THEN c.exact_points WHEN abs(v.value_scaled-q.result_value_scaled)<=c.tolerance_scaled THEN c.within_tolerance_points ELSE c.incorrect_points END,
           CASE WHEN datetime(pi.lock_at)>=datetime(pm.joined_at) THEN 1 ELSE 0 END,
           CASE WHEN datetime(pi.lock_at)>=datetime(pm.joined_at) THEN 'eligible' ELSE 'joined_after_lock' END
         FROM predictions p JOIN numeric_prediction_values v ON v.prediction_id=p.id
         JOIN numeric_questions q ON q.item_id=p.item_id JOIN prediction_items pi ON pi.id=p.item_id
         JOIN numeric_pool_item_scoring c ON c.pool_id=p.pool_id AND c.item_id=p.item_id
         JOIN pool_members pm ON pm.pool_id=p.pool_id AND pm.user_id=p.user_id
         WHERE pi.event_id = ?1 AND q.result_value_scaled IS NOT NULL",
    ).bind(event_id).execute(&mut *tx).await
        .map_err(|e| crate::security::internal_error("event_numeric_scoring_insert", e))?;
    sqlx::query("DELETE FROM multiple_choice_prediction_score_breakdowns WHERE item_id IN (SELECT id FROM prediction_items WHERE event_id = ?1)")
        .bind(event_id).execute(&mut *tx).await
        .map_err(|e| crate::security::internal_error("event_mc_scoring_clear", e))?;
    sqlx::query(
        "INSERT INTO multiple_choice_prediction_score_breakdowns (id,pool_id,user_id,item_id,outcome,selected_count,correct_count,intersection_count,exact_points,partial_points,incorrect_points,total_points,eligible,eligibility_reason)
         SELECT lower(hex(randomblob(16))),p.pool_id,p.user_id,p.item_id,
           CASE WHEN COUNT(sel.option_id)=(SELECT COUNT(*) FROM multiple_choice_results all_res WHERE all_res.item_id=p.item_id) AND COUNT(sel.option_id)=SUM(CASE WHEN res.option_id IS NOT NULL THEN 1 ELSE 0 END) THEN 'exact'
                WHEN COUNT(sel.option_id)>0 AND COUNT(sel.option_id)=SUM(CASE WHEN res.option_id IS NOT NULL THEN 1 ELSE 0 END) THEN 'partial' ELSE 'incorrect' END,
           COUNT(sel.option_id),(SELECT COUNT(*) FROM multiple_choice_results all_res WHERE all_res.item_id=p.item_id),SUM(CASE WHEN res.option_id IS NOT NULL THEN 1 ELSE 0 END),
           c.exact_points,c.partial_points,c.incorrect_points,
           CASE WHEN COUNT(sel.option_id)=(SELECT COUNT(*) FROM multiple_choice_results all_res WHERE all_res.item_id=p.item_id) AND COUNT(sel.option_id)=SUM(CASE WHEN res.option_id IS NOT NULL THEN 1 ELSE 0 END) THEN c.exact_points
                WHEN COUNT(sel.option_id)>0 AND COUNT(sel.option_id)=SUM(CASE WHEN res.option_id IS NOT NULL THEN 1 ELSE 0 END) THEN c.partial_points ELSE c.incorrect_points END,
           CASE WHEN datetime(pi.lock_at)>=datetime(pm.joined_at) THEN 1 ELSE 0 END,
           CASE WHEN datetime(pi.lock_at)>=datetime(pm.joined_at) THEN 'eligible' ELSE 'joined_after_lock' END
         FROM predictions p JOIN multiple_choice_prediction_options sel ON sel.prediction_id=p.id
         JOIN prediction_items pi ON pi.id=p.item_id JOIN multiple_choice_pool_item_scoring c ON c.pool_id=p.pool_id AND c.item_id=p.item_id
         JOIN pool_members pm ON pm.pool_id=p.pool_id AND pm.user_id=p.user_id
         LEFT JOIN multiple_choice_results res ON res.item_id=p.item_id AND res.option_id=sel.option_id
         WHERE pi.event_id = ?1 AND EXISTS(SELECT 1 FROM multiple_choice_results r WHERE r.item_id=p.item_id)
         GROUP BY p.id,c.pool_id,c.item_id",
    ).bind(event_id).execute(&mut *tx).await
        .map_err(|e| crate::security::internal_error("event_mc_scoring_insert", e))?;
    tx.commit()
        .await
        .map_err(|e| crate::security::internal_error("event_custom_scoring_commit", e))?;
    Ok(())
}

#[cfg(feature = "server")]
pub async fn recalculate_pool_user_breakdowns(
    pool_id: &str,
    user_id: &str,
    triggered_by: Option<&str>,
) -> Result<ScoringJob, ServerFnError> {
    let db = crate::db::pool();
    recompute_breakdowns(
        db,
        " AND pm.pool_id = ?1 AND pm.user_id = ?2",
        &[pool_id.to_string(), user_id.to_string()],
        "pool_user",
        Some(pool_id),
        triggered_by,
    )
    .await
}
