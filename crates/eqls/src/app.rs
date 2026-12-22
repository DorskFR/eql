use crate::{
    characters, devices,
    error::AppError,
    events, fights, harvest,
    icons::{self, cache::IconCache},
    inventory, items, layouts,
};
use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::{from_fn_with_state, Next},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use eql_core::clock::SharedClock;
use sqlx::PgPool;
use std::{
    path::PathBuf,
    sync::{Arc, RwLock},
};
use time::OffsetDateTime;
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub machine_token: Arc<str>,
    pub hmm_endpoint: Option<Arc<str>>,
    clock: SharedClock,
    pub icons: Arc<RwLock<IconCache>>,
}

#[derive(Debug, thiserror::Error)]
#[error("EQLS_MACHINE_TOKEN is blank; refusing to serve machine endpoints without a token")]
pub struct BlankMachineToken;

/// A blank token would match a request that sends no Authorization header.
pub fn machine_token(raw: &str) -> Result<Arc<str>, BlankMachineToken> {
    if raw.trim().is_empty() {
        return Err(BlankMachineToken);
    }
    Ok(Arc::from(raw))
}

impl AppState {
    pub fn new(pool: PgPool, machine_token: Arc<str>, clock: SharedClock) -> Self {
        Self {
            pool,
            machine_token,
            hmm_endpoint: None,
            clock,
            icons: Arc::default(),
        }
    }

    pub fn now(&self) -> OffsetDateTime {
        OffsetDateTime::from(self.clock.now())
    }

    pub fn with_hmm_endpoint(mut self, endpoint: Option<String>) -> Self {
        self.hmm_endpoint = endpoint
            .map(|e| e.trim().to_owned())
            .filter(|e| !e.is_empty())
            .map(Arc::from);
        self
    }
}

pub fn router(state: AppState, web_dist: PathBuf) -> Router {
    let machine = Router::new()
        .merge(inventory::router::machine())
        .merge(events::router::machine())
        .merge(harvest::router::machine())
        .merge(fights::router::machine())
        .merge(icons::router::machine())
        .merge(layouts::router::machine())
        .merge(devices::router::machine())
        .layer(from_fn_with_state(state.clone(), require_machine_token));

    let api = Router::new()
        .route("/api/v1/version", get(version))
        .route("/api/v1/ui-config", get(ui_config))
        .merge(characters::router::public())
        .merge(inventory::router::public())
        .merge(events::router::public())
        .merge(harvest::router::public())
        .merge(fights::router::public())
        .merge(icons::router::public())
        .merge(items::router::public())
        .merge(layouts::router::public())
        .merge(machine);

    let index = web_dist.join("index.html");
    let web = ServeDir::new(web_dist).fallback(ServeFile::new(index));

    Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/version", get(version))
        .merge(api)
        .fallback_service(web)
        .with_state(state)
}

async fn healthz() -> &'static str {
    "ok"
}

async fn version() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "version": env!("CARGO_PKG_VERSION") }))
}

async fn ui_config(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "hmmEndpoint": state.hmm_endpoint.as_deref() }))
}

async fn readyz(State(state): State<AppState>) -> Response {
    match sqlx::query("select 1").fetch_one(&state.pool).await {
        Ok(_) => (StatusCode::OK, "ready").into_response(),
        Err(err) => {
            tracing::warn!(%err, "readiness probe failed");
            (StatusCode::SERVICE_UNAVAILABLE, "database unavailable").into_response()
        }
    }
}

async fn require_machine_token(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let presented = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default();
    if presented.is_empty()
        || state.machine_token.trim().is_empty()
        || !constant_time_eq(presented.as_bytes(), state.machine_token.as_bytes())
    {
        return Err(AppError::Unauthorized);
    }
    Ok(next.run(request).await)
}

/// Compares in time independent of *where* the first difference falls; the
/// length of the presented token is still observable.
fn constant_time_eq(presented: &[u8], expected: &[u8]) -> bool {
    if presented.len() != expected.len() {
        return false;
    }
    presented
        .iter()
        .zip(expected)
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use eql_core::clock;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn healthz_needs_no_database_and_no_token() {
        let response = test_app()
            .oneshot(
                Request::builder()
                    .uri("/healthz")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(&body[..], b"ok");
    }

    #[tokio::test]
    async fn version_is_served_at_root_and_under_api() {
        let expected = serde_json::json!({ "version": env!("CARGO_PKG_VERSION") });
        assert_eq!(get_json(test_app(), "/version").await, expected);
        assert_eq!(get_json(test_app(), "/api/v1/version").await, expected);
    }

    #[tokio::test]
    async fn ui_config_hides_hmm_unless_configured() {
        assert_eq!(
            get_json(test_app(), "/api/v1/ui-config").await,
            serde_json::json!({ "hmmEndpoint": null })
        );
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://nobody:nobody@127.0.0.1:1/nothing")
            .unwrap();
        for (raw, expected) in [
            (Some("  "), serde_json::Value::Null),
            (
                Some("https://feedback.example"),
                "https://feedback.example".into(),
            ),
        ] {
            let state = AppState::new(pool.clone(), Arc::from("s3cret"), clock::system())
                .with_hmm_endpoint(raw.map(str::to_owned));
            let app = router(state, PathBuf::from("web/build"));
            assert_eq!(
                get_json(app, "/api/v1/ui-config").await,
                serde_json::json!({ "hmmEndpoint": expected })
            );
        }
    }

    #[test]
    fn a_blank_machine_token_is_refused_at_startup() {
        for blank in ["", " ", "\t\n"] {
            assert!(machine_token(blank).is_err(), "{blank:?}");
        }
        assert_eq!(&*machine_token("s3cret").unwrap(), "s3cret");
    }

    #[tokio::test]
    async fn a_blank_machine_token_lets_no_request_through() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(250))
            .connect_lazy("postgres://nobody:nobody@127.0.0.1:1/nothing")
            .unwrap();
        for blank in ["", " "] {
            let app = router(
                AppState::new(pool.clone(), Arc::from(blank), clock::system()),
                PathBuf::from("web/build"),
            );
            for authorization in [None, Some("Bearer "), Some("Bearer  ")] {
                let mut request = Request::builder()
                    .uri("/api/v1/devices")
                    .header("content-type", "application/json");
                if let Some(value) = authorization {
                    request = request.header("authorization", value);
                }
                let status = app
                    .clone()
                    .oneshot(request.body(Body::empty()).unwrap())
                    .await
                    .unwrap()
                    .status();
                assert_eq!(
                    status,
                    StatusCode::UNAUTHORIZED,
                    "token {blank:?}, header {authorization:?}"
                );
            }
        }
    }

    #[tokio::test]
    async fn database_outage_is_service_unavailable() {
        let request = Request::builder()
            .uri("/api/v1/characters")
            .body(Body::empty())
            .unwrap();
        assert_eq!(status_of(request).await, StatusCode::SERVICE_UNAVAILABLE);
    }

    /// A bad route pattern only panics when the `Router` is assembled, so this
    /// keeps a route-syntax mistake from reaching `main`.
    #[tokio::test]
    async fn the_router_accepts_every_route_pattern() {
        let _ = test_app();
    }

    #[test]
    fn constant_time_eq_matches_only_identical_tokens() {
        assert!(constant_time_eq(b"s3cret", b"s3cret"));
        assert!(!constant_time_eq(b"s3crea", b"s3cret"));
        assert!(!constant_time_eq(b"", b"s3cret"));
        assert!(!constant_time_eq(b"s3cret-longer", b"s3cret"));
    }
}
