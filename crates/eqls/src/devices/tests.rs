use crate::testing::*;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use time::OffsetDateTime;

#[tokio::test]
async fn device_logs_land_dedupe_and_read_back_in_order() {
    let Some((app, _pool, _db)) = live_app().await else {
        return;
    };

    let post =
        |body: String| layout_write("POST", "/api/v1/device-logs", Some("s3cret"), &body.clone());
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let first = format!(
        r#"{{"device":"phone","session":"s1","seq":0,"dropped":0,"at":{now},
        "lines":["{now} INFO  eqld eqld starting","{now} WARN  eqld skin held"]}}"#
    );
    let (status, accepted) = json_of(&app, post(first.clone())).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(accepted["stored"], 1);

    let (status, again) = json_of(&app, post(first)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(again["stored"], 0, "a retried batch is not stored twice");

    let second = format!(
        r#"{{"device":"phone","session":"s1","seq":1,"dropped":3,"at":{},
        "lines":["{} INFO  eqld exported"]}}"#,
        now + 100,
        now + 100
    );
    assert_eq!(json_of(&app, post(second)).await.0, StatusCode::ACCEPTED);

    let other = format!(
        r#"{{"device":"desktop","session":"s9","seq":0,"at":{},
        "lines":["{} INFO  eqld hello"]}}"#,
        now + 200,
        now + 200
    );
    assert_eq!(json_of(&app, post(other)).await.0, StatusCode::ACCEPTED);

    let read = |uri: &str| {
        Request::builder()
            .uri(uri.to_string())
            .header("authorization", "Bearer s3cret")
            .body(Body::empty())
            .unwrap()
    };

    let (status, devices) = json_of(&app, read("/api/v1/devices")).await;
    assert_eq!(status, StatusCode::OK);
    let devices = devices.as_array().unwrap().clone();
    assert_eq!(devices.len(), 2);
    let phone = devices
        .iter()
        .find(|row| row["device"] == "phone")
        .expect("the phone is listed");
    assert_eq!(phone["sessions"], 1);
    assert_eq!(phone["lines"], 3);

    let (status, sessions) = json_of(&app, read("/api/v1/devices/phone/sessions")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sessions[0]["session"], "s1");
    assert_eq!(sessions[0]["lines"], 3);
    assert_eq!(sessions[0]["dropped"], 3);

    let (status, log) = json_of(&app, read("/api/v1/devices/phone/sessions/s1")).await;
    assert_eq!(status, StatusCode::OK);
    let lines = log["lines"].as_array().unwrap().clone();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].as_str().unwrap().contains("eqld starting"));
    assert_eq!(
        lines[2].as_str().unwrap(),
        format!("{} INFO  eqld exported", now + 100),
        "batches concatenate in sequence order"
    );

    assert_eq!(
        status_of_request(&app, read("/api/v1/devices/phone/sessions/nope")).await,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn device_logs_need_the_machine_token_and_refuse_empty_uploads() {
    for request in [
        layout_write("POST", "/api/v1/device-logs", None, "{}"),
        Request::builder()
            .uri("/api/v1/devices")
            .body(Body::empty())
            .unwrap(),
    ] {
        assert_eq!(status_of(request).await, StatusCode::UNAUTHORIZED);
    }

    let empty = r#"{"device":"phone","session":"s1","seq":0,"lines":[]}"#;
    assert_eq!(
        status_of(layout_write(
            "POST",
            "/api/v1/device-logs",
            Some("s3cret"),
            empty
        ))
        .await,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let nameless = r#"{"device":" ","session":"s1","seq":0,"lines":["x"]}"#;
    assert_eq!(
        status_of(layout_write(
            "POST",
            "/api/v1/device-logs",
            Some("s3cret"),
            nameless
        ))
        .await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}
