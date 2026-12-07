use super::*;

pub async fn run(stage: &str, actor: &str) {
    let number = 1000;
    let artists: Vec<_> = (0..number)
        .map(|i| json!({"key":format!("artist-{i:04}"),"name":format!("Artista {i:04}")}))
        .collect();
    if stage == "reused" {
        for i in 0..number {
            let id = uuid::Uuid::new_v4().to_string();
            sqlx::query("INSERT INTO catalog_entities(id,name) VALUES(?1,?2)")
                .bind(&id)
                .bind(format!("Artista {i:04}"))
                .execute(crate::db::pool())
                .await
                .unwrap();
            sqlx::query("INSERT INTO import_entity_keys(external_key,entity_id) VALUES(?1,?2)")
                .bind(format!("artist-{i:04}"))
                .bind(id)
                .execute(crate::db::pool())
                .await
                .unwrap();
        }
    }
    let categories: Vec<_> = (0..100).map(|i| {
        let options: Vec<_> = (0..10).map(|j| json!({"key":format!("option-{j:02}"),"name":format!("Obra {i:03}-{j:02}"),"artists":[{"key":format!("artist-{:04}",(i*10+j)%number),"roles":["primary","composer"]}]})).collect();
        json!({"key":format!("category-{i:03}"),"name":format!("Categoria {i:03}"),"options":options})
    }).collect();
    let data = json!({"format":"presumidos.bulk-import","schemaVersion":1,"event":{"key":format!("scale-{stage}"),"name":"Evento grande","lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-02T00:00:00Z"},"artists":artists,"categories":categories});
    let baseline = peak_rss_kib();
    let timer = Instant::now();
    let plan = make_plan(actor, &data).await;
    let preview = timer.elapsed();
    let preview_rss = peak_rss_kib();
    assert_eq!(
        (plan.category_count, plan.option_count, plan.artist_count),
        (100, 1000, number)
    );
    assert!(
        preview < std::time::Duration::from_secs(10),
        "prévia excedeu limite HTTP de 10s: {preview:?}"
    );
    let timer = Instant::now();
    let report = imports::apply(request(&plan), actor).await.unwrap();
    let apply = timer.elapsed();
    let apply_rss = peak_rss_kib();
    let before = ids(&report.event_id, &report.version_id).await;
    assert_eq!((before.0.len(), before.1.len()), (100, 1000));
    let timers = Instant::now();
    let again = import(actor, &data).await;
    let repeat = timers.elapsed();
    assert_eq!(report.event_id, again.event_id);
    assert_eq!(report.version_id, again.version_id);
    assert_eq!(before, ids(&again.event_id, &again.version_id).await);
    let counts:(i64,i64,i64)=sqlx::query_as("SELECT (SELECT COUNT(*) FROM catalog_entities),(SELECT COUNT(*) FROM option_entities),(SELECT COUNT(*) FROM option_entity_roles)").fetch_one(crate::db::pool()).await.unwrap();
    assert_eq!(counts, (number as i64, 1000, 2000));
    println!("BULK_SCALE profile={stage} categories=100 options=1000 artists={number} preview_ms={} apply_ms={} reimport_ms={} baseline_peak_rss_kib={:?} preview_peak_rss_kib={:?} apply_peak_rss_kib={:?}",preview.as_millis(),apply.as_millis(),repeat.as_millis(),baseline,preview_rss,apply_rss);
}
