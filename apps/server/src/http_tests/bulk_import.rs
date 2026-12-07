use super::*;

#[tokio::test]
async fn bulk_import_http_permissions_errors_and_report() {
    let base = test_server().await;
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let admin_id = seed_user(
        &format!("bulk-http-{suffix}"),
        &format!("bulk-http-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let other_id = seed_user(
        &format!("bulk-other-{suffix}"),
        &format!("bulk-other-{suffix}@example.test"),
        "Senha-forte-123",
        true,
    )
    .await;
    let user_id = seed_user(
        &format!("bulk-user-{suffix}"),
        &format!("bulk-user-{suffix}@example.test"),
        "Senha-forte-123",
        false,
    )
    .await;
    let (token, csrf) = seed_session(&admin_id).await;
    let (other_token, other_csrf) = seed_session(&other_id).await;
    let (user_token, user_csrf) = seed_session(&user_id).await;
    let admin = client_with_session(base, &token);
    let other = client_with_session(base, &other_token);
    let user = client_with_session(base, &user_token);
    let preview_url = format!("{base}/api/admin/events/bulk-import/preview");
    let apply_url = format!("{base}/api/admin/events/bulk-import/apply");
    let content = json!({"format":"presumidos.bulk-import","schemaVersion":1,
        "event":{"key":format!("http-{suffix}"),"name":"Evento HTTP","lockAt":"2099-01-01T00:00:00Z","revealAt":"2099-01-02T00:00:00Z"},
        "categories":[{"key":"category","name":"Categoria","options":[{"key":"a","name":"A"},{"key":"b","name":"B"}]}]}).to_string();
    let body = json!({"content":content,"mode":"merge"});
    let denied = user
        .post(&preview_url)
        .header("X-CSRF-Token", &user_csrf)
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), 403);
    assert!(denied.json::<serde_json::Value>().await.unwrap()["error"].is_string());
    let no_csrf = admin.post(&preview_url).json(&body).send().await.unwrap();
    assert!(!no_csrf.status().is_success());
    assert!(no_csrf.json::<serde_json::Value>().await.unwrap()["error"].is_string());
    let malformed = admin
        .post(&preview_url)
        .header("X-CSRF-Token", &csrf)
        .header("Content-Type", "application/json")
        .body("{")
        .send()
        .await
        .unwrap();
    assert_eq!(malformed.status(), 400);
    assert!(malformed.json::<serde_json::Value>().await.unwrap()["error"].is_string());
    let invalid = admin
        .post(&preview_url)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({"content":"{","mode":"merge"}))
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), 400);
    assert!(invalid.json::<serde_json::Value>().await.unwrap()["error"].is_string());
    let response = admin
        .post(&preview_url)
        .header("X-CSRF-Token", &csrf)
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let preview: serde_json::Value = response.json().await.unwrap();
    assert!(preview["currentManifest"].is_null());
    assert_eq!(preview["projectedManifest"]["items"][0]["options"].as_array().unwrap().len(), 2);
    assert!(preview["artistWrites"].as_array().unwrap().is_empty());
    let plan = preview["planId"].as_str().unwrap();
    let apply_body = json!({"planId":plan,"stateToken":preview["stateToken"]});
    let report_url = format!("{base}/api/admin/events/bulk-import/{plan}/report");
    assert_eq!(admin.get(&report_url).send().await.unwrap().status(), 404);
    let needs_reauth = admin
        .post(&apply_url)
        .header("X-CSRF-Token", &csrf)
        .json(&apply_body)
        .send()
        .await
        .unwrap();
    assert_eq!(needs_reauth.status(), 403);
    assert_eq!(
        needs_reauth.json::<serde_json::Value>().await.unwrap()["error"],
        "SECURITY:ADMIN_REAUTH_REQUIRED"
    );
    sqlx::query("UPDATE sessions SET admin_reauthed_at=datetime('now') WHERE token IN (?1,?2)")
        .bind(&token)
        .bind(&other_token)
        .execute(crate::db::pool())
        .await
        .unwrap();
    let no_apply_csrf = admin
        .post(&apply_url)
        .json(&apply_body)
        .send()
        .await
        .unwrap();
    assert!(!no_apply_csrf.status().is_success());
    assert!(no_apply_csrf.json::<serde_json::Value>().await.unwrap()["error"].is_string());
    let oversized = admin
        .post(&apply_url)
        .header("X-CSRF-Token", &csrf)
        .header("Content-Type", "application/json")
        .body(" ".repeat(9000))
        .send()
        .await
        .unwrap();
    assert_eq!(oversized.status(), 413);
    assert!(oversized.json::<serde_json::Value>().await.unwrap()["error"].is_string());
    let stolen = other
        .post(&apply_url)
        .header("X-CSRF-Token", &other_csrf)
        .json(&apply_body)
        .send()
        .await
        .unwrap();
    assert!(!stolen.status().is_success());
    let response = admin
        .post(&apply_url)
        .header("X-CSRF-Token", &csrf)
        .json(&apply_body)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let result: serde_json::Value = response.json().await.unwrap();
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["planId"], plan);
    assert_eq!(
        admin
            .get(&report_url)
            .send()
            .await
            .unwrap()
            .json::<serde_json::Value>()
            .await
            .unwrap(),
        result
    );
    assert_eq!(other.get(&report_url).send().await.unwrap().status(), 404);
    let reused = admin
        .post(&apply_url)
        .header("X-CSRF-Token", &csrf)
        .json(&apply_body)
        .send()
        .await
        .unwrap();
    assert_eq!(reused.status(), 400);
    assert!(reused.json::<serde_json::Value>().await.unwrap()["error"].is_string());
}
