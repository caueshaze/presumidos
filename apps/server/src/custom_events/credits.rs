use crate::{error::ServerFnError, models::ArtistCredit};

pub(crate) async fn artist_credits(
    db: &sqlx::SqlitePool,
    option_id: &str,
) -> Result<Vec<ArtistCredit>, ServerFnError> {
    let rows: Vec<(String,String,Option<String>)> = sqlx::query_as("SELECT a.id,a.name,r.role FROM option_artists oa JOIN artists a ON a.id=oa.artist_id LEFT JOIN option_artist_roles r ON r.option_id=oa.option_id AND r.artist_id=oa.artist_id WHERE oa.option_id=?1 ORDER BY oa.sort_order, CASE r.role WHEN 'primary' THEN 0 WHEN 'featured' THEN 1 WHEN 'collaborator' THEN 2 WHEN 'composer' THEN 3 WHEN 'lyricist' THEN 4 WHEN 'producer' THEN 5 WHEN 'performer' THEN 6 WHEN 'director' THEN 7 WHEN 'creator' THEN 8 WHEN 'other' THEN 9 ELSE 10 END")
        .bind(option_id).fetch_all(db).await.map_err(|e| crate::security::internal_error("artist_credits",e))?;
    let mut credits: Vec<ArtistCredit> = Vec::new();
    for (artist_id, name, role) in rows {
        if credits.last().is_none_or(|c| c.artist_id != artist_id) {
            credits.push(ArtistCredit {
                artist_id,
                name,
                roles: Vec::new(),
            });
        }
        if let Some(role) = role {
            credits.last_mut().unwrap().roles.push(role);
        }
    }
    Ok(credits)
}
