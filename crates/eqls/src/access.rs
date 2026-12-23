//! Who may call the routes that are not public: eqld with the upload key, and, for the routes
//! of the web page, a device the reverse proxy names in a header. Neither opens the other's
//! routes; only saving a layout takes both, because eqld sends the arrangement of the game back.

use crate::{app::AppState, error::AppError};
use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, Uri},
    middleware::Next,
    response::{IntoResponse, Response},
};

#[derive(Debug, thiserror::Error)]
pub enum DeviceAccessError {
    #[error("EQLS_DEVICE_HEADER {0:?} is not a header name")]
    Header(String),
    #[error(
        "EQLS_PUBLIC_URL must be set to the page's own http(s) address when EQLS_DEVICE_HEADER is"
    )]
    PublicUrl,
    #[error("EQLS_PAGE_DEVICES: {0:?} can never match, a header value has only visible ASCII characters; write it as the proxy sends it")]
    Device(String),
}

/// The header is only worth trusting behind a proxy that removes the client's own copy.
#[derive(Debug, PartialEq, Eq)]
pub struct DeviceAccess {
    header: HeaderName,
    devices: Vec<String>,
    origin: String,
}

impl std::fmt::Display for DeviceAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (count, header, origin) = (self.devices.len(), &self.header, &self.origin);
        write!(f, "{count} named in {header}, at {origin}")
    }
}

impl DeviceAccess {
    pub fn from_env(
        setting: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<Self>, DeviceAccessError> {
        Self::from_settings(
            setting("EQLS_DEVICE_HEADER").as_deref(),
            setting("EQLS_PAGE_DEVICES").as_deref(),
            setting("EQLS_PUBLIC_URL").as_deref(),
        )
    }

    /// `None` without a header name. `devices` has one per line, because a line break is the
    /// one separator no header value can contain. An empty list lets nobody in.
    fn from_settings(
        header: Option<&str>,
        devices: Option<&str>,
        public_url: Option<&str>,
    ) -> Result<Option<Self>, DeviceAccessError> {
        let Some(raw) = header.map(str::trim).filter(|h| !h.is_empty()) else {
            return Ok(None);
        };
        let header = raw
            .parse()
            .map_err(|_| DeviceAccessError::Header(raw.to_owned()))?;
        let origin = public_url
            .and_then(origin_of)
            .ok_or(DeviceAccessError::PublicUrl)?;
        let devices = devices
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(|d| {
                if d.bytes().all(|b| (0x20..0x7f).contains(&b)) {
                    Ok(d.to_owned())
                } else {
                    Err(DeviceAccessError::Device(d.to_owned()))
                }
            })
            .collect::<Result<_, _>>()?;
        Ok(Some(Self {
            header,
            devices,
            origin,
        }))
    }

    /// The address under which this device may change things, told only to a listed device, and
    /// only if its browser sends what [`require_page_device`] will ask for.
    pub fn edit_origin(&self, headers: &HeaderMap) -> Option<&str> {
        (self.admits(headers) && self.sent_by_the_page(&Method::GET, headers))
            .then_some(self.origin.as_str())
    }

    fn admits(&self, headers: &HeaderMap) -> bool {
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

/// As browsers write it in `Origin`: lower case, without the scheme's default port.
fn origin_of(url: &str) -> Option<String> {
    let uri: Uri = url.trim().parse().ok()?;
    let scheme = uri.scheme_str()?;
    let default_port = match scheme {
        "http" => ":80",
        "https" => ":443",
        _ => return None,
    };
    let authority = uri.authority()?.as_str().to_ascii_lowercase();
    let host = authority.strip_suffix(default_port).unwrap_or(&authority);
    (uri.path() == "/" && uri.query().is_none() && !host.contains('@') && !host.ends_with(':'))
        .then(|| format!("{scheme}://{host}"))
}

pub async fn require_upload_key(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let allowed = has_upload_key(&state, request.headers())
        .then_some(())
        .ok_or(AppError::Unauthorized);
    answer(allowed, request, next).await
}

pub async fn require_page_device(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    answer(may_use_the_page(&state, &request), request, next).await
}

pub async fn require_upload_key_or_page_device(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let allowed = if has_upload_key(&state, request.headers()) {
        Ok(())
    } else {
        may_use_the_page(&state, &request)
    };
    answer(allowed, request, next).await
}

async fn answer(allowed: Result<(), AppError>, request: Request, next: Next) -> Response {
    match allowed {
        Ok(()) => not_cached(next.run(request).await),
        Err(refusal) => not_cached(refusal),
    }
}

fn may_use_the_page(state: &AppState, request: &Request) -> Result<(), AppError> {
    let access = state
        .device_access
        .as_deref()
        .filter(|access| access.admits(request.headers()))
        .ok_or(AppError::DeviceNotListed)?;
    if access.sent_by_the_page(request.method(), request.headers()) {
        Ok(())
    } else {
        Err(AppError::ForeignOrigin)
    }
}

/// The answer depends on who asks, and a cache could keep it for somebody else.
fn not_cached(answer: impl IntoResponse) -> Response {
    let mut response = answer.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn has_upload_key(state: &AppState, headers: &HeaderMap) -> bool {
    let presented = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default();
    !presented.is_empty()
        && !state.upload_key.trim().is_empty()
        && constant_time_eq(presented.as_bytes(), state.upload_key.as_bytes())
}

/// Compares in time independent of *where* the first difference falls; the
/// length of the presented key is still observable.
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
    use tower::ServiceExt;

    const PAGE_ROUTES: [(&str, &str); 6] = [
        ("GET", "/api/v1/devices"),
        ("GET", "/api/v1/devices/pc/sessions"),
        ("GET", "/api/v1/devices/pc/sessions/one"),
        ("DELETE", "/api/v1/layouts/mine"),
        ("POST", "/api/v1/layouts/mine/clone-default"),
        ("POST", "/api/v1/layouts/mine/clone/default"),
    ];
    /// Open to the page and to eqld.
    const SAVE: (&str, &str) = ("PUT", "/api/v1/layouts/mine");
    const UPLOADS: [(&str, &str); 6] = [
        ("POST", "/api/v1/inventory"),
        ("POST", "/api/v1/events"),
        ("POST", "/api/v1/harvest"),
        ("POST", "/api/v1/fights"),
        ("PUT", "/api/v1/icons/sheets/1"),
        ("POST", "/api/v1/device-logs"),
    ];

    fn page_routes() -> impl Iterator<Item = (&'static str, &'static str)> {
        PAGE_ROUTES.into_iter().chain([SAVE])
    }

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
        app_with(Some("x-device"), "laptop\nZoe's phone, old\n")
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
    async fn a_listed_device_uses_the_page() {
        for device in ["laptop", "Zoe's phone, old"] {
            for (method, uri) in page_routes() {
                let headers = [("x-device", device), PAGE[1], PAGE[2]];
                let status = status_of_request(&page_app(), request(method, uri, &headers)).await;
                assert_eq!(status, LET_IN, "{method} {uri} {device}");
            }
        }
    }

    #[tokio::test]
    async fn without_the_setting_the_header_means_nothing() {
        for app in [
            test_app(),
            app_with(None, "laptop"),
            app_with(Some(" "), "laptop"),
        ] {
            for (method, uri) in page_routes() {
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
            (page_app(), &["Zoe's phone"]),
            (page_app(), &["old"]),
            (page_app(), &["laptop", "laptop"]),
            (page_app(), &["tablet", "laptop"]),
            (app_with(Some("x-device"), ""), &["laptop"]),
            (app_with(Some("x-device"), " \n \n"), &[""]),
        ] {
            for (method, uri) in page_routes() {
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
            for (method, uri) in page_routes() {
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
            for (method, uri) in page_routes() {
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
    async fn uploads_need_the_key_whatever_the_device() {
        for (method, uri) in UPLOADS {
            let status = status_of_request(&page_app(), request(method, uri, &PAGE)).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        }
    }

    #[tokio::test]
    async fn the_upload_key_opens_uploads_and_the_layout_save_but_no_other_page_route() {
        let key = [("authorization", "Bearer s3cret")];
        let wrong = [("authorization", "Bearer nope")];
        for app in [test_app(), page_app()] {
            for (method, uri) in UPLOADS.into_iter().chain([SAVE]) {
                let status = status_of_request(&app, request(method, uri, &wrong)).await;
                assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
                let status = status_of_request(&app, request(method, uri, &key)).await;
                assert_ne!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
            }
            for (method, uri) in PAGE_ROUTES {
                let status = status_of_request(&app, request(method, uri, &key)).await;
                assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
            }
        }
    }

    #[tokio::test]
    async fn the_page_learns_whether_it_may_change_things() {
        let may = serde_json::json!("https://eql.example");
        let none = serde_json::Value::Null;
        for (app, headers, expected) in [
            (page_app(), &PAGE[..2], &may),
            (test_app(), &PAGE[..2], &none),
            (page_app(), &PAGE[..1], &none),
            (page_app(), &PAGE[1..2], &none),
            (page_app(), &[("x-device", "tablet"), PAGE[1]], &none),
            (
                page_app(),
                &[PAGE[0], ("sec-fetch-site", "cross-site")],
                &none,
            ),
        ] {
            let (_, config) = json_of(&app, request("GET", "/api/v1/ui-config", headers)).await;
            assert_eq!(&config["editOrigin"], expected, "{headers:?}");
        }
    }

    #[tokio::test]
    async fn answers_that_depend_on_the_device_are_not_cached() {
        let foreign = [PAGE[0], ("sec-fetch-site", "cross-site")];
        for (routes, headers, expected) in [
            (&PAGE_ROUTES[..], &PAGE[..], LET_IN),
            (&PAGE_ROUTES[..], &[], StatusCode::UNAUTHORIZED),
            (&PAGE_ROUTES[..], &foreign[..], StatusCode::FORBIDDEN),
            (&UPLOADS[..], &PAGE[..], StatusCode::UNAUTHORIZED),
            (&[("GET", "/api/v1/ui-config")], &PAGE[..], StatusCode::OK),
        ] {
            for (method, uri) in routes {
                let request = request(method, uri, headers);
                let response = page_app().oneshot(request).await.unwrap();
                assert_eq!(response.status(), expected, "{method} {uri}");
                let caching = response.headers().get("cache-control");
                assert_eq!(caching.unwrap(), "no-store", "{method} {uri} {expected}");
            }
        }
    }

    fn settings(url: &str, devices: &str) -> Result<Option<DeviceAccess>, DeviceAccessError> {
        DeviceAccess::from_settings(Some("X-Device"), Some(devices), Some(url))
    }

    #[test]
    fn half_a_setup_is_refused_at_startup() {
        for url in [
            "",
            "eql.example",
            "ftp://eql.example",
            "https://eql.example/app",
            "https://eql.example/?a=b",
            "https://me@eql.example",
            "https://eql.example:",
        ] {
            let result = settings(url, "laptop");
            assert!(
                matches!(result, Err(DeviceAccessError::PublicUrl)),
                "{url:?}"
            );
        }
        for (header, url) in [
            ("x-device", None),
            ("x device", Some("https://eql.example")),
        ] {
            assert!(DeviceAccess::from_settings(Some(header), Some("laptop"), url).is_err());
        }
        for devices in ["laptop\nZoé", "lap\ttop"] {
            let result = settings("https://eql.example", devices);
            assert!(
                matches!(result, Err(DeviceAccessError::Device(_))),
                "{devices:?}"
            );
        }
    }

    #[test]
    fn the_origin_is_written_as_browsers_send_it() {
        for (url, origin) in [
            ("https://eql.example", "https://eql.example"),
            (" https://EQL.example/ ", "https://eql.example"),
            ("https://eql.example:443", "https://eql.example"),
            ("http://eql.example:80/", "http://eql.example"),
            ("http://eql.example:443", "http://eql.example:443"),
            ("https://eql.example:8443", "https://eql.example:8443"),
            ("http://[::1]:80", "http://[::1]"),
        ] {
            assert_eq!(settings(url, "").unwrap().unwrap().origin, origin, "{url}");
        }
    }

    #[test]
    fn the_settings_have_the_documented_names() {
        let docs = include_str!("../../../docs/development.md");
        let setting = |name: &str| {
            assert!(
                docs.contains(&format!("| `{name}` |")),
                "{name} is not documented"
            );
            Some(match name {
                "EQLS_DEVICE_HEADER" => "x-device".to_owned(),
                "EQLS_PAGE_DEVICES" => "laptop".to_owned(),
                _ => "https://eql.example".to_owned(),
            })
        };
        let access = DeviceAccess::from_env(setting).unwrap();
        assert_eq!(access, settings("https://eql.example", "laptop").unwrap());
        assert_eq!(DeviceAccess::from_env(|_| None).unwrap(), None);
    }

    #[test]
    fn constant_time_eq_matches_only_identical_keys() {
        assert!(constant_time_eq(b"s3cret", b"s3cret"));
        assert!(!constant_time_eq(b"s3crea", b"s3cret"));
        assert!(!constant_time_eq(b"", b"s3cret"));
        assert!(!constant_time_eq(b"s3cret-longer", b"s3cret"));
    }
}
