//! Who may call the routes that are not public: eqld with the machine token, and, for the
//! routes of the web page only, a device the reverse proxy names in a header.

use crate::{app::AppState, error::AppError};
use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, HeaderName, Method, Uri},
    middleware::Next,
    response::Response,
};

#[derive(Debug, thiserror::Error)]
pub enum DeviceAccessError {
    #[error("EQLS_DEVICE_HEADER {0:?} is not a header name")]
    BadHeader(String),
    #[error(
        "EQLS_PUBLIC_URL must be set to the page's own http(s) address when EQLS_DEVICE_HEADER is"
    )]
    BadPublicUrl,
}

/// The header is only worth trusting behind a proxy that removes the client's own copy.
#[derive(Debug, PartialEq, Eq)]
pub struct DeviceAccess {
    header: HeaderName,
    devices: Vec<String>,
    origin: String,
}

impl DeviceAccess {
    /// `None` without a header name. An empty list of devices lets nobody in.
    pub fn from_settings(
        header: Option<&str>,
        devices: Option<&str>,
        public_url: Option<&str>,
    ) -> Result<Option<Self>, DeviceAccessError> {
        let Some(raw) = header.map(str::trim).filter(|h| !h.is_empty()) else {
            return Ok(None);
        };
        let header = raw
            .parse()
            .map_err(|_| DeviceAccessError::BadHeader(raw.to_owned()))?;
        let origin = public_url
            .and_then(origin_of)
            .ok_or(DeviceAccessError::BadPublicUrl)?;
        let devices = devices
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(str::to_owned)
            .collect();
        Ok(Some(Self {
            header,
            devices,
            origin,
        }))
    }

    pub fn admits(&self, headers: &HeaderMap) -> bool {
        let mut values = headers.get_all(&self.header).iter();
        let (Some(value), None) = (values.next(), values.next()) else {
            return false;
        };
        value
            .to_str()
            .is_ok_and(|name| self.devices.iter().any(|d| d == name))
    }

    /// The header comes with every request of the device, also with one another site triggers.
    fn sent_by_the_page(&self, method: &Method, headers: &HeaderMap) -> bool {
        let is = |name: HeaderName, expected: &str| {
            headers
                .get(name)
                .is_some_and(|v| v.as_bytes() == expected.as_bytes())
        };
        is(HeaderName::from_static("sec-fetch-site"), "same-origin")
            && (method.is_safe() || is(header::ORIGIN, &self.origin))
    }
}

fn origin_of(url: &str) -> Option<String> {
    let uri: Uri = url.trim().parse().ok()?;
    let scheme = uri.scheme_str().filter(|s| ["http", "https"].contains(s))?;
    let authority = uri.authority()?.as_str();
    (uri.path() == "/" && uri.query().is_none() && !authority.contains('@'))
        .then(|| format!("{scheme}://{}", authority.to_ascii_lowercase()))
}

pub async fn require_machine_token(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    if !has_machine_token(&state, request.headers()) {
        return Err(AppError::Unauthorized);
    }
    Ok(next.run(request).await)
}

pub async fn require_machine_token_or_device(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    if !has_machine_token(&state, request.headers()) {
        let access = state
            .device_access
            .as_deref()
            .filter(|access| access.admits(request.headers()))
            .ok_or(AppError::Unauthorized)?;
        if !access.sent_by_the_page(request.method(), request.headers()) {
            return Err(AppError::ForeignOrigin);
        }
    }
    Ok(next.run(request).await)
}

fn has_machine_token(state: &AppState, headers: &HeaderMap) -> bool {
    let presented = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default();
    !presented.is_empty()
        && !state.machine_token.trim().is_empty()
        && constant_time_eq(presented.as_bytes(), state.machine_token.as_bytes())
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
    use crate::{app::router, testing::*};
    use axum::{
        body::Body,
        http::{Request, StatusCode},
        Router,
    };
    use std::path::PathBuf;

    const PAGE_ROUTES: [(&str, &str); 7] = [
        ("GET", "/api/v1/devices"),
        ("GET", "/api/v1/devices/pc/sessions"),
        ("GET", "/api/v1/devices/pc/sessions/one"),
        ("PUT", "/api/v1/layouts/mine"),
        ("DELETE", "/api/v1/layouts/mine"),
        ("POST", "/api/v1/layouts/mine/clone-default"),
        ("POST", "/api/v1/layouts/mine/clone/default"),
    ];
    const UPLOADS: [(&str, &str); 6] = [
        ("POST", "/api/v1/inventory"),
        ("POST", "/api/v1/events"),
        ("POST", "/api/v1/harvest"),
        ("POST", "/api/v1/fights"),
        ("PUT", "/api/v1/icons/sheets/1"),
        ("POST", "/api/v1/device-logs"),
    ];

    fn app_with(header: Option<&str>, devices: &str) -> Router {
        let access =
            DeviceAccess::from_settings(header, Some(devices), Some("https://eql.example"))
                .unwrap();
        router(
            test_state().with_device_access(access),
            PathBuf::from("web/build"),
        )
    }

    fn page_app() -> Router {
        app_with(Some("x-device"), "laptop, Zoe's phone")
    }

    fn request(method: &str, uri: &str, headers: &[(&str, &str)]) -> Request<Body> {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let body = r#"{"screen_w":100,"screen_h":100,"layout":{}}"#;
        request.body(Body::from(body)).unwrap()
    }

    const PAGE: [(&str, &str); 3] = [
        ("x-device", "laptop"),
        ("sec-fetch-site", "same-origin"),
        ("origin", "https://eql.example"),
    ];

    /// The test app has no database, so a request that gets past the check answers 503.
    const LET_IN: StatusCode = StatusCode::SERVICE_UNAVAILABLE;

    #[tokio::test]
    async fn a_listed_device_uses_the_page_without_a_token() {
        for (method, uri) in PAGE_ROUTES {
            let status = status_of_request(&page_app(), request(method, uri, &PAGE)).await;
            assert_eq!(status, LET_IN, "{method} {uri}");
        }
    }

    #[tokio::test]
    async fn without_the_setting_the_header_means_nothing() {
        for app in [
            test_app(),
            app_with(None, "laptop"),
            app_with(Some(" "), "laptop"),
        ] {
            for (method, uri) in PAGE_ROUTES {
                let status = status_of_request(&app, request(method, uri, &PAGE)).await;
                assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
            }
        }
    }

    #[tokio::test]
    async fn only_listed_devices_are_let_in() {
        let sent = |names: &[&'static str]| {
            let mut headers: Vec<_> = names.iter().map(|n| ("x-device", *n)).collect();
            headers.extend(&PAGE[1..]);
            headers
        };
        for (app, names) in [
            (page_app(), &[][..]),
            (page_app(), &[""]),
            (page_app(), &["tablet"]),
            (page_app(), &["Laptop"]),
            (page_app(), &["laptop, Zoe's phone"]),
            (page_app(), &["laptop", "laptop"]),
            (page_app(), &["tablet", "laptop"]),
            (app_with(Some("x-device"), ""), &["laptop"]),
            (app_with(Some("x-device"), " , "), &[""]),
        ] {
            for (method, uri) in PAGE_ROUTES {
                let status = status_of_request(&app, request(method, uri, &sent(names))).await;
                assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri} {names:?}");
            }
        }
    }

    #[tokio::test]
    async fn requests_another_site_triggers_are_refused() {
        let device = PAGE[0];
        for site in [None, Some("cross-site"), Some("same-site"), Some("none")] {
            let mut headers = vec![device, PAGE[2]];
            headers.extend(site.map(|s| ("sec-fetch-site", s)));
            for (method, uri) in PAGE_ROUTES {
                let status = status_of_request(&page_app(), request(method, uri, &headers)).await;
                assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri} {site:?}");
            }
        }
        for origin in [
            None,
            Some("null"),
            Some("http://eql.example"),
            Some("https://eql.example.evil"),
        ] {
            let mut headers = vec![device, PAGE[1]];
            headers.extend(origin.map(|o| ("origin", o)));
            for (method, uri) in PAGE_ROUTES {
                let expected = if method == "GET" {
                    LET_IN
                } else {
                    StatusCode::FORBIDDEN
                };
                let status = status_of_request(&page_app(), request(method, uri, &headers)).await;
                assert_eq!(status, expected, "{method} {uri} {origin:?}");
            }
        }
    }

    #[tokio::test]
    async fn uploads_need_the_token_whatever_the_device() {
        for (method, uri) in UPLOADS {
            let status = status_of_request(&page_app(), request(method, uri, &PAGE)).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        }
    }

    #[tokio::test]
    async fn the_token_alone_works_with_and_without_the_setting() {
        for app in [test_app(), page_app()] {
            for (method, uri) in PAGE_ROUTES {
                let token = [("authorization", "Bearer s3cret")];
                let status = status_of_request(&app, request(method, uri, &token)).await;
                assert_eq!(status, LET_IN, "{method} {uri}");
                let wrong = [("authorization", "Bearer nope")];
                let status = status_of_request(&app, request(method, uri, &wrong)).await;
                assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
            }
        }
    }

    #[tokio::test]
    async fn the_page_learns_whether_this_device_needs_the_token() {
        for (app, headers, needed) in [
            (test_app(), &PAGE[..1], true),
            (page_app(), &PAGE[..1], false),
            (page_app(), &[], true),
            (page_app(), &[("x-device", "tablet")], true),
        ] {
            let (_, config) = json_of(&app, request("GET", "/api/v1/ui-config", headers)).await;
            assert_eq!(config["tokenNeeded"], needed, "{headers:?}");
        }
    }

    #[test]
    fn half_a_setup_is_refused_at_startup() {
        let from = |header, url| DeviceAccess::from_settings(Some(header), Some("laptop"), url);
        for url in [
            None,
            Some(""),
            Some("eql.example"),
            Some("ftp://eql.example"),
            Some("https://eql.example/app"),
            Some("https://eql.example/?a=b"),
            Some("https://me@eql.example"),
        ] {
            assert!(
                matches!(from("x-device", url), Err(DeviceAccessError::BadPublicUrl)),
                "{url:?}"
            );
        }
        assert!(matches!(
            from("x device", Some("https://eql.example")),
            Err(DeviceAccessError::BadHeader(_))
        ));
        for url in ["https://eql.example", " https://EQL.example/ "] {
            let access = from("X-Device", Some(url)).unwrap().unwrap();
            assert_eq!(access.origin, "https://eql.example");
        }
    }

    #[test]
    fn constant_time_eq_matches_only_identical_tokens() {
        assert!(constant_time_eq(b"s3cret", b"s3cret"));
        assert!(!constant_time_eq(b"s3crea", b"s3cret"));
        assert!(!constant_time_eq(b"", b"s3cret"));
        assert!(!constant_time_eq(b"s3cret-longer", b"s3cret"));
    }
}
