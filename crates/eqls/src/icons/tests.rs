use crate::icons::cache::IconCache;
use crate::testing::*;
use axum::body::Bytes;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use tower::ServiceExt;

fn put_sheet(sheet: u32, token: Option<&str>, dds: Vec<u8>) -> Request<Body> {
    let mut request = Request::builder()
        .method("PUT")
        .uri(format!("/api/v1/icons/sheets/{sheet}"))
        .header("content-type", "application/octet-stream");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    request.body(Body::from(dds)).unwrap()
}

#[test]
fn an_icon_read_from_before_an_upload_is_not_cached_after_it() {
    let mut cache = IconCache::default();
    let before_upload = cache.generation();
    cache.invalidate(&[624]);
    cache.insert_loaded(624, Bytes::from_static(b"old"), before_upload);
    assert_eq!(cache.get(624), None, "the replaced png must not come back");

    let after_upload = cache.generation();
    cache.insert_loaded(624, Bytes::from_static(b"new"), after_upload);
    assert_eq!(cache.get(624), Some(Bytes::from_static(b"new")));
}

#[tokio::test]
async fn icon_sheet_uploads_need_the_machine_token() {
    let dds = crate::icons::sheet::dxt5_sheet(&[]);
    assert_eq!(
        status_of(put_sheet(1, None, dds.clone())).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        status_of(put_sheet(1, Some("wrong"), dds)).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn undecodable_sheets_are_rejected_before_the_database() {
    assert_eq!(
        status_of(put_sheet(1, Some("s3cret"), b"not a dds".to_vec())).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        status_of(put_sheet(
            0,
            Some("s3cret"),
            crate::icons::sheet::dxt5_sheet(&[])
        ))
        .await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        status_of(put_sheet(
            1,
            Some("s3cret"),
            crate::icons::sheet::bgra_header(0x8000_0000, 0x8000_0000)
        ))
        .await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn icon_reads_reject_bad_names_and_ids_without_a_query() {
    let get = |path: &str| {
        Request::builder()
            .uri(format!("/api/v1/icons/{path}"))
            .body(Body::empty())
            .unwrap()
    };
    for path in ["624", "624.jpg", "notanicon.png", "499.png", "14144.png"] {
        assert_eq!(status_of(get(path)).await, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(
        status_of(get("624.png")).await,
        StatusCode::SERVICE_UNAVAILABLE,
        "an in-range id does reach the database"
    );
}

#[tokio::test]
async fn icon_sheets_upsert_and_serve_cropped_pngs() {
    let Some((app, pool, _db)) = live_app().await else {
        return;
    };

    let (status, accepted) = json_of(
        &app,
        put_sheet(
            4,
            Some("s3cret"),
            crate::icons::sheet::dxt5_sheet(&[(2, 4)]),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(accepted["sheet"], 4);
    assert_eq!(accepted["icons"], 35);

    let stored: i64 = sqlx::query_scalar("select count(*) from item_icons")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 35);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/icons/608.png")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "image/png");
    assert_eq!(
        response.headers()["cache-control"],
        "public, max-age=31536000, immutable"
    );
    assert_eq!(response.headers()["etag"], "\"icon-608\"");
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let png = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).unwrap();
    assert_eq!(png.width(), 40);
    assert_eq!(png.height(), 40);

    assert_eq!(
        status_of_on(&app, "/api/v1/icons/624.png").await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        status_of_on(&app, "/api/v1/icons/500.png").await,
        StatusCode::NOT_FOUND
    );

    let (_, again) = json_of(
        &app,
        put_sheet(4, Some("s3cret"), crate::icons::sheet::bgra_sheet(&[])),
    )
    .await;
    assert_eq!(again["icons"], 36);
    assert_eq!(
        status_of_on(&app, "/api/v1/icons/624.png").await,
        StatusCode::OK
    );
}
