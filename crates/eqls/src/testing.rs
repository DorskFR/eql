//! What the tests of every domain share: the app without a database, and on a
//! throwaway one when EQLS_TEST_DATABASE_URL names a server.

use crate::{
    access::DeviceAccess,
    app::{router, AppState},
    items::data::ItemRecord,
};
use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use eql_core::clock::{self, SharedClock};
use http_body_util::BodyExt;
use sqlx::{
    postgres::{PgConnectOptions, PgConnection},
    Connection, PgPool,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
};
use time::OffsetDateTime;
use tower::ServiceExt;

pub fn test_state() -> AppState {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(250))
        .connect_lazy("postgres://nobody:nobody@127.0.0.1:1/nothing")
        .unwrap();
    AppState::new(pool, Arc::from("s3cret"), clock::system())
}

/// The one listed device is [`DEVICE`].
fn test_access() -> Option<DeviceAccess> {
    let setting = |name: &str| {
        Some(match name {
            "EQLS_DEVICE_HEADER" => "x-device".to_owned(),
            "EQLS_PAGE_DEVICES" => DEVICE.to_owned(),
            _ => "https://eql.example".to_owned(),
        })
    };
    DeviceAccess::from_env(setting).unwrap()
}

const DEVICE: &str = "laptop";

/// What the browser of the listed device sends from the page.
pub fn page_request(method: &str, uri: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header("x-device", DEVICE)
        .header("sec-fetch-site", "same-origin")
        .header("origin", "https://eql.example")
        .body(Body::from(body.to_owned()))
        .unwrap()
}

pub fn test_app() -> Router {
    router(test_state(), PathBuf::from("web/build"))
}

pub async fn status_of(request: Request<Body>) -> StatusCode {
    test_app().oneshot(request).await.unwrap().status()
}

pub async fn get_json(app: Router, uri: &str) -> serde_json::Value {
    let response = app
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

/// Each caller gets its own freshly migrated database on the server named by
/// `EQLS_TEST_DATABASE_URL`, dropped with the returned guard, so tests never
/// collide however they are parallelised. `None` only where somebody asked for it
/// with `EQLS_TEST_WITHOUT_DATABASE=1`: a test that did not run must not pass.
pub async fn live_app() -> Option<(Router, PgPool, TestDb)> {
    live_app_at(clock::system()).await
}

pub async fn live_app_at(clock: SharedClock) -> Option<(Router, PgPool, TestDb)> {
    let db = TestDb::create().await?;
    let app = router(
        AppState::new(db.pool.clone(), Arc::from("s3cret"), clock)
            .with_device_access(test_access()),
        PathBuf::from("web/build"),
    );
    Some((app, db.pool.clone(), db))
}

pub struct TestDb {
    server: PgConnectOptions,
    name: String,
    pub pool: PgPool,
}

impl TestDb {
    pub async fn create() -> Option<Self> {
        let Ok(url) = std::env::var("EQLS_TEST_DATABASE_URL") else {
            let skip = std::env::var("EQLS_TEST_WITHOUT_DATABASE").is_ok_and(|v| v == "1");
            assert!(
                skip,
                "this test needs Postgres: run scripts/with-test-db.sh cargo test, or set \
                 EQLS_TEST_DATABASE_URL; EQLS_TEST_WITHOUT_DATABASE=1 skips it"
            );
            return None;
        };
        let server: PgConnectOptions = url
            .parse()
            .expect("EQLS_TEST_DATABASE_URL is not a postgres url");
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "eqls_test_{}_{}_{}",
            std::process::id(),
            OffsetDateTime::now_utc().unix_timestamp(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let mut admin = PgConnection::connect_with(&server)
            .await
            .expect("EQLS_TEST_DATABASE_URL is set but unreachable");
        sqlx::query(sqlx::AssertSqlSafe(format!(r#"create database "{name}""#)))
            .execute(&mut admin)
            .await
            .unwrap();
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(4)
            .connect_with(server.clone().database(&name))
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        Some(Self { server, name, pool })
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        let server = self.server.clone();
        let name = self.name.clone();
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    if let Ok(mut admin) = PgConnection::connect_with(&server).await {
                        let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
                            r#"drop database "{name}" with (force)"#
                        )))
                        .execute(&mut admin)
                        .await;
                    }
                })
        })
        .join()
        .ok();
    }
}

pub async fn status_of_request(app: &Router, request: Request<Body>) -> StatusCode {
    app.clone().oneshot(request).await.unwrap().status()
}

pub async fn json_of(app: &Router, request: Request<Body>) -> (StatusCode, serde_json::Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or_default())
}

pub fn get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

pub fn key_request(method: &str, uri: &str, key: Option<&str>, body: &str) -> Request<Body> {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(key) = key {
        request = request.header("authorization", format!("Bearer {key}"));
    }
    request.body(Body::from(body.to_string())).unwrap()
}

pub async fn status_of_on(app: &Router, uri: &str) -> StatusCode {
    app.clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status()
}

pub fn post_who(at: i64, classes: [&str; 3]) -> Request<Body> {
    let classes = classes
        .iter()
        .map(|class| format!("{class:?}"))
        .collect::<Vec<_>>()
        .join(",");
    post_events(
        "s3cret",
        &format!(
            r#"{{"character":"Dorsk","server":"erudin","events":[
                {{"at":{at},"kind":"who","level":50,"classes":[{classes}],"race":"Ogre"}}]}}"#
        ),
    )
}

pub fn post_dump(at: i64, weapon: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/v1/inventory")
        .header("authorization", "Bearer s3cret")
        .header("content-type", "application/json")
        .body(Body::from(format!(
            r#"{{"character":"Dorsk","server":"erudin","captured_at":{at},"entries":[
                {{"location":"Primary","name":{weapon:?},"id":1,"count":1,"slots":0}}]}}"#
        )))
        .unwrap()
}

pub fn item_named(id: i64, name: &str) -> ItemRecord {
    ItemRecord {
        id,
        game_id: None,
        name: name.to_string(),
        stats: serde_json::json!({}),
        scraped_at: OffsetDateTime::UNIX_EPOCH,
        from_dump: false,
        upgrade: None,
    }
}

pub const BATCH: &str = r#"{
    "character": "Dorsk",
    "server": "erudin",
    "events": [
        {"at": 1784668523, "kind": "zone", "zone": "East Commonlands"},
        {"at": 1784668524, "kind": "loot", "item": "Rusty Dagger"},
        {"at": 1784668525, "kind": "death"}
    ]
}"#;

pub fn post_events(token: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/v1/events")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

pub const T1: i64 = 1_785_958_164;

pub const T2: i64 = T1 + 86_400;

pub const T3: i64 = T1 + 172_800;

pub fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/harvest")
        .join(name);
    std::fs::read_to_string(path).expect("fixture is committed")
}
