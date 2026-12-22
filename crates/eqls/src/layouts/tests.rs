use crate::skin;
use crate::testing::*;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use tower::ServiceExt;

const SIMPLE_LAYOUT: &str = r#"{"screen_w":3840,"screen_h":2160,
    "layout":{"PlayerWindow":[420,1290,660,320],"MainChat":[420,1830,1480,310]}}"#;

#[tokio::test]
async fn layout_writes_need_the_machine_token() {
    for request in [
        layout_write("PUT", "/api/v1/layouts/mine", None, SIMPLE_LAYOUT),
        layout_write("PUT", "/api/v1/layouts/mine", Some("wrong"), SIMPLE_LAYOUT),
        layout_write("DELETE", "/api/v1/layouts/mine", None, ""),
        layout_write("POST", "/api/v1/layouts/mine/clone-default", None, ""),
    ] {
        assert_eq!(status_of(request).await, StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn layout_reads_are_public_and_the_window_list_needs_no_database() {
    let request = Request::builder()
        .uri("/api/v1/layouts")
        .body(Body::empty())
        .unwrap();
    assert_eq!(status_of(request).await, StatusCode::SERVICE_UNAVAILABLE);

    let app = test_app();
    let (status, windows) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/layout-windows")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let windows = windows.as_array().unwrap().clone();
    assert_eq!(windows.len(), 13);
    assert!(windows.contains(&serde_json::json!("MainChat")));

    let (status, presets) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/layout-presets")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    for name in ["default", "light-16x9", "light-16x10"] {
        assert!(
            presets
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(name)),
            "{presets:?}"
        );
    }
}

#[tokio::test]
async fn a_bad_screen_size_is_rejected_before_the_database() {
    let body = r#"{"screen_w":0,"screen_h":2160,"layout":{}}"#;
    let request = layout_write("PUT", "/api/v1/layouts/mine", Some("s3cret"), body);
    assert_eq!(status_of(request).await, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn layouts_round_trip_and_produce_a_downloadable_bundle() {
    let Some((app, _pool, _db)) = live_app().await else {
        return;
    };
    let (status, cloned) = json_of(
        &app,
        layout_write(
            "POST",
            "/api/v1/layouts/dorskui/clone-default",
            Some("s3cret"),
            "",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cloned["layout"].as_object().unwrap().len(), 13);
    assert_eq!(cloned["problems"].as_array().unwrap().len(), 0);
    assert_eq!(cloned["screen_w"], 3840);

    let overlapping = r#"{"screen_w":3840,"screen_h":2160,
        "layout":{"PlayerWindow":[0,0,900,400],"GroupWindow":[100,100,900,400],
                  "MainChat":[3000,2000,2000,500]}}"#;
    let (status, stored) = json_of(
        &app,
        layout_write(
            "PUT",
            "/api/v1/layouts/dorskui",
            Some("s3cret"),
            overlapping,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let problems = stored["problems"].as_array().unwrap().clone();
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems
        .iter()
        .any(|p| p.as_str().unwrap().contains("offscreen")));
    assert!(problems
        .iter()
        .any(|p| p.as_str().unwrap().contains("overlaps")));

    let (status, fetched) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/layouts/dorskui")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        fetched["layout"]["PlayerWindow"],
        serde_json::json!([0, 0, 900, 400])
    );
    assert_eq!(fetched["problems"].as_array().unwrap().len(), 2);

    let (status, listed) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/layouts")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["windows"], 3);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/layouts/dorskui/bundle?skin=My%20Skin")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "application/zip");
    assert_eq!(
        response.headers()["content-disposition"],
        "attachment; filename=\"my_skin.zip\""
    );
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    let names: Vec<String> = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    assert!(names
        .iter()
        .any(|name| name == "uifiles/my_skin/EQUI_PlayerWindow.xml"));
    assert!(names.iter().any(|name| name == skin::INI_NAME));

    let (status, light) = json_of(
        &app,
        layout_write(
            "POST",
            "/api/v1/layouts/light%401600x900/clone/light-16x9",
            Some("s3cret"),
            "",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(light["screen_w"], 1600);
    assert_eq!(light["screen_h"], 900);
    assert_eq!(light["problems"].as_array().unwrap().len(), 0);
    assert_eq!(light["layout"]["BuffWindow"][1], 0, "buffs sit at the top");
    assert!(light["style"]["hidden"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!("EQMainWnd")));
    assert!(light["style"]["bare"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!("MainChat")));

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/layouts/light%401600x900/bundle")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK, "the light bundle builds");

    let missing_preset = app
        .clone()
        .oneshot(layout_write(
            "POST",
            "/api/v1/layouts/nope/clone/no-such-preset",
            Some("s3cret"),
            "",
        ))
        .await
        .unwrap();
    assert_eq!(missing_preset.status(), StatusCode::NOT_FOUND);

    let unknown = r#"{"screen_w":3840,"screen_h":2160,"layout":{"BankWindow":[0,0,10,10]}}"#;
    let (status, error) = json_of(
        &app,
        layout_write("PUT", "/api/v1/layouts/bad", Some("s3cret"), unknown),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "storing is permissive");
    assert_eq!(error["problems"].as_array().unwrap().len(), 0);
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/layouts/bad/bundle")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let deleted = app
        .clone()
        .oneshot(layout_write(
            "DELETE",
            "/api/v1/layouts/bad",
            Some("s3cret"),
            "",
        ))
        .await
        .unwrap();
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let missing = app
        .clone()
        .oneshot(layout_write(
            "DELETE",
            "/api/v1/layouts/bad",
            Some("s3cret"),
            "",
        ))
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}
