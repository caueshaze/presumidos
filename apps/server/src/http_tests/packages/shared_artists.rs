use super::*;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use std::net::SocketAddr;
use tower::ServiceExt;

fn get(token: &str, path: String) -> Request<Body> {
    Request::builder()
        .uri(path)
        .header(
            "Cookie",
            format!("{}={token}", crate::security::session_cookie_name()),
        )
        .extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 0))))
        .body(Body::empty())
        .unwrap()
}

#[path = "shared_artists/catalog.rs"]
mod catalog;
#[path = "shared_artists/checklist.rs"]
mod checklist;
#[path = "shared_artists/entities.rs"]
mod entities;
#[path = "shared_artists/image.rs"]
mod image;
#[path = "shared_artists/package.rs"]
mod package;
#[path = "shared_artists/roles.rs"]
mod roles;
#[path = "shared_artists/scale.rs"]
mod scale;
