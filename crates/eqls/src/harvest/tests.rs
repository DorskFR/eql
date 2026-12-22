use crate::testing::*;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use eql_core::api::HARVEST_BODY_LIMIT;

fn post_harvest(token: Option<&str>, body: &str) -> Request<Body> {
    let mut request = Request::builder()
        .method("POST")
        .uri("/api/v1/harvest")
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    request.body(Body::from(body.to_string())).unwrap()
}

fn harvest_body(kind: &str, doc: &str) -> String {
    format!(
        r#"{{"character":"Dorsk","server":"erudin","kind":"{kind}",
             "captured_at":1754390000,"doc":{doc}}}"#
    )
}

#[tokio::test]
async fn harvest_writes_need_the_machine_token() {
    let body = harvest_body("atlas", "{}");
    assert_eq!(
        status_of(post_harvest(None, &body)).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        status_of(post_harvest(Some("wrong"), &body)).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn a_harvest_doc_as_large_as_eqld_ships_is_read_whole() {
    let blob = "a".repeat(eql_core::api::HARVEST_MAX_FILE_BYTES);
    let body = harvest_body("spellbook", &format!(r#"{{"blob":"{blob}"}}"#));
    assert_eq!(
        status_of(post_harvest(Some("s3cret"), &body)).await,
        StatusCode::UNPROCESSABLE_ENTITY,
        "the body reaches validation instead of the default 2 MiB limit"
    );

    let blob = "a".repeat(HARVEST_BODY_LIMIT);
    let body = harvest_body("atlas", &format!(r#"{{"blob":"{blob}"}}"#));
    assert_eq!(
        status_of(post_harvest(Some("s3cret"), &body)).await,
        StatusCode::PAYLOAD_TOO_LARGE
    );
}

#[tokio::test]
async fn harvest_validates_before_touching_the_database() {
    let cases = [
        harvest_body("spellbook", "{}"),
        harvest_body("atlas", "null"),
        r#"{"character":" ","server":"erudin","kind":"atlas","doc":{}}"#.to_string(),
    ];
    for body in cases {
        assert_eq!(
            status_of(post_harvest(Some("s3cret"), &body)).await,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}"
        );
    }
}

#[tokio::test]
async fn an_unknown_harvest_kind_is_rejected_on_read() {
    let request = Request::builder()
        .uri("/api/v1/characters/erudin/Dorsk/harvest/spellbook")
        .body(Body::empty())
        .unwrap();
    assert_eq!(status_of(request).await, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn harvest_docs_upsert_latest_wins_and_read_back_per_kind() {
    let Some((app, pool, _db)) = live_app().await else {
        return;
    };

    let read = |kind: &str| {
        Request::builder()
            .uri(format!("/api/v1/characters/erudin/dorsk/harvest/{kind}"))
            .body(Body::empty())
            .unwrap()
    };

    let (status, _) = json_of(&app, read("atlas")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    for (kind, file) in [
        ("atlas", "eql_atlas_Dorsk_erudin.json"),
        ("quest", "eql_quest_Dorsk_erudin.json"),
        ("alltime", "eql_alltime_Dorsk_erudin__WAR-CLR.json"),
    ] {
        let (status, accepted) = json_of(
            &app,
            post_harvest(Some("s3cret"), &harvest_body(kind, &fixture(file))),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{kind}");
        assert_eq!(accepted["kind"], kind);
    }

    let (status, atlas) = json_of(&app, read("atlas")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(atlas["character"], "Dorsk");
    assert_eq!(atlas["server"], "erudin");
    assert_eq!(atlas["captured_at"], "2025-08-05T10:33:20Z");
    assert_eq!(atlas["doc"]["totals"]["kills"], 137);
    assert_eq!(
        atlas["doc"]["zones"]["befallen"]["mobs"]["a skeleton"]["kills"],
        84
    );

    let (_, quest) = json_of(&app, read("quest")).await;
    assert_eq!(quest["doc"]["current"], "1042");
    let (_, alltime) = json_of(&app, read("alltime")).await;
    assert_eq!(alltime["doc"]["source_dmg"]["melee"], 4_120_334);

    let newer = r#"{"character":"Dorsk","server":"erudin","kind":"atlas",
                    "captured_at":1754400000,"doc":{"format":1,"totals":{"kills":999}}}"#;
    let (status, _) = json_of(&app, post_harvest(Some("s3cret"), newer)).await;
    assert_eq!(status, StatusCode::CREATED);

    let (_, replaced) = json_of(&app, read("atlas")).await;
    assert_eq!(replaced["doc"]["totals"]["kills"], 999);
    assert!(replaced["doc"]["zones"].is_null());
    assert_eq!(replaced["captured_at"], "2025-08-05T13:20:00Z");

    let rows: i64 = sqlx::query_scalar("select count(*) from harvest_docs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 3);
    let characters: i64 = sqlx::query_scalar("select count(*) from characters")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(characters, 1);

    let (status, _) = json_of(&app, {
        Request::builder()
            .uri("/api/v1/characters/erudin/Nobody/harvest/atlas")
            .body(Body::empty())
            .unwrap()
    })
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
