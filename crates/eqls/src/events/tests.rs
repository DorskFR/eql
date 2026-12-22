use crate::events::service::payload_of;
use crate::testing::*;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use eql_core::api::LogEventKind;

#[tokio::test]
async fn events_reject_a_missing_or_wrong_token() {
    let anonymous = Request::builder()
        .method("POST")
        .uri("/api/v1/events")
        .header("content-type", "application/json")
        .body(Body::from(BATCH))
        .unwrap();
    assert_eq!(status_of(anonymous).await, StatusCode::UNAUTHORIZED);
    assert_eq!(
        status_of(post_events("wrong", "not json at all")).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn events_reject_empty_batches_before_touching_the_database() {
    let empty = r#"{"character":"Dorsk","server":"erudin","events":[]}"#;
    assert_eq!(
        status_of(post_events("s3cret", empty)).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let nameless = r#"{"character":" ","server":"erudin","events":[{"at":1,"kind":"death"}]}"#;
    assert_eq!(
        status_of(post_events("s3cret", nameless)).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn an_unparsable_cursor_is_rejected() {
    let request = Request::builder()
        .uri("/api/v1/characters/erudin/Dorsk/events?before=yesterday")
        .body(Body::empty())
        .unwrap();
    assert_eq!(status_of(request).await, StatusCode::UNPROCESSABLE_ENTITY);
}

#[test]
fn payloads_drop_the_kind_tag_they_are_stored_beside() {
    let payload = payload_of(&LogEventKind::Loot {
        item: "Rusty Dagger".into(),
    });
    assert_eq!(payload, serde_json::json!({ "item": "Rusty Dagger" }));
    assert_eq!(
        payload_of(&LogEventKind::Death { killer: None }),
        serde_json::json!({})
    );
}

#[tokio::test]
async fn events_upsert_the_character_and_page_newest_first() {
    let Some((app, pool, _db)) = live_app().await else {
        return;
    };

    let (status, accepted) = json_of(&app, post_events("s3cret", BATCH)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(accepted["events"], 3);
    let character_id = accepted["character_id"].as_i64().unwrap();

    let page = |query: &str| {
        Request::builder()
            .uri(format!("/api/v1/characters/erudin/dorsk/events?{query}"))
            .body(Body::empty())
            .unwrap()
    };

    let (status, events) = json_of(&app, page("limit=10")).await;
    assert_eq!(status, StatusCode::OK);
    let events = events.as_array().unwrap().clone();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0]["kind"], "death");
    assert_eq!(events[0]["at"], "2026-07-21T21:15:25Z");
    assert_eq!(events[0]["payload"], serde_json::json!({}));
    assert_eq!(events[1]["kind"], "loot");
    assert_eq!(events[1]["payload"]["item"], "Rusty Dagger");
    assert_eq!(events[2]["kind"], "zone");
    assert_eq!(events[2]["payload"]["zone"], "East Commonlands");

    let (_, first_page) = json_of(&app, page("limit=1")).await;
    assert_eq!(first_page.as_array().unwrap().len(), 1);

    let (_, older) = json_of(&app, page("limit=10&before=2026-07-21T21:15:25Z")).await;
    let older = older.as_array().unwrap().clone();
    assert_eq!(older.len(), 2);
    assert_eq!(older[0]["kind"], "loot");
    assert!(older
        .iter()
        .all(|event| event["at"].as_str().unwrap() < "2026-07-21T21:15:25Z"));

    let (status, again) = json_of(&app, post_events("s3cret", BATCH)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(again["character_id"].as_i64().unwrap(), character_id);
    let characters: i64 = sqlx::query_scalar("select count(*) from characters")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(characters, 1);
    let stored: i64 = sqlx::query_scalar("select count(*) from log_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 6);

    let (_, unknown) = json_of(&app, {
        Request::builder()
            .uri("/api/v1/characters/erudin/Nobody/events")
            .body(Body::empty())
            .unwrap()
    })
    .await;
    assert_eq!(unknown.as_array().unwrap().len(), 0);
}
