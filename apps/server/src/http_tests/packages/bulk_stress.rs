use super::*;
use crate::imports::{
    self, ApplyReport, ApplyRequest, BulkPreview, Decisions, ImportMode, PreviewRequest,
};
use std::time::Instant;

#[path = "bulk_stress/publication.rs"]
mod publication;
#[path = "bulk_stress/safety.rs"]
mod safety;
#[path = "bulk_stress/scale.rs"]
mod scale;

fn small() -> serde_json::Value {
    json!({"format":"presumidos.bulk-import","schemaVersion":1,"event":{"key":"stress-event","name":"Prêmios","lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-02T00:00:00Z"},"artists":[{"key":"artist-a","name":"Artista A"}],"categories":[{"key":"category","name":"Categoria","options":[{"key":"a","name":"Obra A","artists":[{"key":"artist-a","roles":["primary"]}]},{"key":"b","name":"Obra B"}]}]})
}
async fn make_plan(actor: &str, content: &serde_json::Value) -> BulkPreview {
    let result = imports::preview(
        PreviewRequest {
            content: content.to_string(),
            mode: ImportMode::Merge,
            decisions: Decisions::default(),
        },
        actor,
    )
    .await
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    result
}
fn request(plan: &BulkPreview) -> ApplyRequest {
    ApplyRequest {
        plan_id: plan.plan_id.clone().unwrap(),
        state_token: plan.state_token.clone().unwrap(),
        confirm_sync: false,
    }
}
async fn import(actor: &str, content: &serde_json::Value) -> ApplyReport {
    let plan = make_plan(actor, content).await;
    imports::apply(request(&plan), actor).await.unwrap()
}
async fn ids(event: &str, version: &str) -> (Vec<(String, String)>, Vec<(String, String, String)>) {
    let items = sqlx::query_as("SELECT external_key,id FROM prediction_items WHERE event_id=?1 AND event_version_id=?2 ORDER BY external_key").bind(event).bind(version).fetch_all(crate::db::pool()).await.unwrap();
    let options = sqlx::query_as("SELECT i.external_key,o.external_key,o.id FROM custom_question_options o JOIN prediction_items i ON i.id=o.item_id WHERE i.event_id=?1 AND i.event_version_id=?2 ORDER BY i.external_key,o.external_key").bind(event).bind(version).fetch_all(crate::db::pool()).await.unwrap();
    (items, options)
}
fn peak_rss_kib() -> Option<u64> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find(|line| line.starts_with("VmHWM:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "executa casos em processos e bancos SQLite isolados; chamado pelo script de CI"]
async fn bulk_import_concurrency_scale_and_history() {
    if let Ok(stage) = std::env::var("BULK_STRESS_STAGE") {
        let root = PathBuf::from(std::env::var("BULK_STRESS_ROOT").unwrap());
        package_smoke_env(
            &root.join(format!("{stage}.db")),
            &root.join(format!("{stage}-assets")),
        );
        crate::db::init().await;
        let first = seed_user(
            "stress-one",
            "stress-one@example.test",
            "Senha-forte-123",
            true,
        )
        .await;
        let second = seed_user(
            "stress-two",
            "stress-two@example.test",
            "Senha-forte-123",
            true,
        )
        .await;
        match stage.as_str() {
            "same_revision" | "same_key" | "catalog" | "rollback" => {
                safety::run(&stage, &first, &second).await
            }
            "reused" | "new" => scale::run(&stage, &first).await,
            "publication" => publication::run(&first).await,
            _ => panic!("cenário inválido"),
        }
        return;
    }
    let root =
        std::env::temp_dir().join(format!("presumidos-bulk-stress-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    for stage in [
        "same_revision",
        "same_key",
        "catalog",
        "rollback",
        "reused",
        "new",
        "publication",
    ] {
        let status = Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("http_tests::packages::bulk_stress::bulk_import_concurrency_scale_and_history")
            .arg("--ignored")
            .arg("--nocapture")
            .env("BULK_STRESS_ROOT", &root)
            .env("BULK_STRESS_STAGE", stage)
            .status()
            .unwrap();
        assert!(status.success(), "cenário {stage} falhou");
    }
    fs::remove_dir_all(root).unwrap();
}
