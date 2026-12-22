use crate::fights::service::fight_meta;
use crate::testing::*;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};

fn post_fights(token: Option<&str>, body: &str) -> Request<Body> {
    let mut request = Request::builder()
        .method("POST")
        .uri("/api/v1/fights")
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    request.body(Body::from(body.to_string())).unwrap()
}

fn fights_body(fights: &str) -> String {
    format!(r#"{{"character":"Dorsk","server":"erudin","fights":{fights}}}"#)
}

fn fights_fixture() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/fights/eql_fights_Dorsk_erudin.json");
    std::fs::read_to_string(path).expect("fixture is committed")
}

#[tokio::test]
async fn fight_writes_need_the_machine_token() {
    let body = fights_body(r#"[{"start_wall":1785931338.0}]"#);
    assert_eq!(
        status_of(post_fights(None, &body)).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        status_of(post_fights(Some("wrong"), &body)).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn fights_validate_before_touching_the_database() {
    let cases = [
        fights_body("[]"),
        fights_body(r#"[{"span":12}]"#),
        fights_body(r#"[{"start_wall":"yesterday"}]"#),
        fights_body(r#"[{"start_wall":1.0e30}]"#),
        r#"{"character":" ","server":"erudin","fights":[{"start_wall":1.0}]}"#.to_string(),
    ];
    for body in cases {
        assert_eq!(
            status_of(post_fights(Some("s3cret"), &body)).await,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}"
        );
    }
}

/// eqld batches its first upload of a long log's history to stay under this.
#[tokio::test]
async fn a_fights_body_over_two_megabytes_is_refused_unread() {
    let batch = |bytes: usize| {
        let fight = r#"{"start_wall":"x"},"#;
        let mut fights = fight.repeat(bytes / fight.len());
        fights.pop();
        fights_body(&format!("[{fights}]"))
    };
    assert_eq!(
        status_of(post_fights(Some("s3cret"), &batch(1024 * 1024))).await,
        StatusCode::UNPROCESSABLE_ENTITY,
        "eqld's 1 MiB batch is read"
    );
    assert_eq!(
        status_of(post_fights(Some("s3cret"), &batch(3 * 1024 * 1024))).await,
        StatusCode::PAYLOAD_TOO_LARGE
    );
}

#[tokio::test]
async fn an_unparsable_fight_cursor_is_rejected() {
    let request = Request::builder()
        .uri("/api/v1/characters/erudin/Dorsk/fights?before=yesterday")
        .body(Body::empty())
        .unwrap();
    assert_eq!(status_of(request).await, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn fights_accumulate_dedupe_and_page_newest_first() {
    let Some((app, pool, _db)) = live_app().await else {
        return;
    };

    let (status, accepted) = json_of(
        &app,
        post_fights(Some("s3cret"), &fights_body(&fights_fixture())),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(accepted["received"], 13);
    assert_eq!(accepted["stored"], 13);

    let (status, again) = json_of(
        &app,
        post_fights(Some("s3cret"), &fights_body(&fights_fixture())),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(again["received"], 13);
    assert_eq!(again["stored"], 0, "re-posting the same fights is a no-op");

    let stored: i64 = sqlx::query_scalar("select count(*) from fights")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 13);

    let page = |query: &str| {
        Request::builder()
            .uri(format!("/api/v1/characters/erudin/dorsk/fights?{query}"))
            .body(Body::empty())
            .unwrap()
    };

    let (status, fights) = json_of(&app, page("limit=200")).await;
    assert_eq!(status, StatusCode::OK);
    let fights = fights.as_array().unwrap().clone();
    assert_eq!(fights.len(), 13);
    assert_eq!(fights[0]["start_wall"], 1785960884.0);
    assert_eq!(fights[0]["started_at"], "2026-08-05T20:14:44Z");
    assert_eq!(fights[0]["fight"]["zone"], "The Greater Faydark");
    assert_eq!(fights[0]["fight"]["kills"], 5);
    assert_eq!(fights[0]["fight"]["abilities_dmg"]["Icestrike"]["hits"], 11);
    assert!(
        fights
            .windows(2)
            .all(|pair| pair[0]["start_wall"].as_f64() > pair[1]["start_wall"].as_f64()),
        "newest first"
    );

    let (_, first) = json_of(&app, page("limit=2")).await;
    assert_eq!(first.as_array().unwrap().len(), 2);

    let (_, older) = json_of(&app, page("limit=200&before=2026-08-05T20:14:44Z")).await;
    let older = older.as_array().unwrap().clone();
    assert_eq!(older.len(), 12);
    assert_eq!(older[0]["start_wall"], 1785960439.0);

    let sparse = r#"[{"start_wall":1785931338.5,"span":0,"active_secs":0,"enemies":[],
                      "dmg_out_you":0,"dmg_in_you":0,"heal_out":0,"kills":0,"deaths":0}]"#;
    let (status, accepted) = json_of(&app, post_fights(Some("s3cret"), &fights_body(sparse))).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(accepted["stored"], 1, "a fight with no zone still stores");

    let (_, listed) = json_of(&app, page("limit=200")).await;
    assert_eq!(listed.as_array().unwrap().len(), 14);

    let characters: i64 = sqlx::query_scalar("select count(*) from characters")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(characters, 1);

    let (status, unknown) = json_of(&app, {
        Request::builder()
            .uri("/api/v1/characters/erudin/Nobody/fights")
            .body(Body::empty())
            .unwrap()
    })
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unknown.as_array().unwrap().len(), 0);
}

#[test]
fn fight_meta_reads_the_columns_it_needs_and_tolerates_the_rest() {
    let (meta, at) = fight_meta(&serde_json::json!({
        "start_wall": 1785931338.0,
        "zone": "Najena 4 (Refined)",
        "enemies": ["a greater skeleton"],
        "dmg_out_you": 7654,
        "kills": 5,
        "unheard_of_field": {"a": 1}
    }))
    .unwrap();
    assert_eq!(meta.zone.as_deref(), Some("Najena 4 (Refined)"));
    assert_eq!(meta.enemies, ["a greater skeleton"]);
    assert_eq!(meta.dmg_out_you, 7654);
    assert_eq!(meta.kills, 5);
    assert_eq!(meta.deaths, 0);
    assert_eq!(at.unix_timestamp(), 1785931338);

    let bare = fight_meta(&serde_json::json!({ "start_wall": 1.0 })).unwrap();
    assert_eq!(bare.0.zone, None);
    assert!(bare.0.enemies.is_empty());

    assert!(fight_meta(&serde_json::json!({})).is_err());
    assert!(fight_meta(&serde_json::json!([])).is_err());
    assert!(fight_meta(&serde_json::json!({ "start_wall": 1e30 })).is_err());
}
