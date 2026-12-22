use crate::characters::service::loadout_key;
use crate::events::service::newest_identity;
use crate::testing::*;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use eql_core::api::LogBatch;

const WHO: &str = r#"{
    "character": "Morveus",
    "server": "erudin",
    "events": [
        {"at": 1785958164, "kind": "who", "level": 15, "classes": ["WAR", "DRU", "NEC"], "race": "Dark Elf"},
        {"at": 1785962763, "kind": "who", "level": 16, "classes": ["WAR", "DRU", "NEC"], "race": "Dark Elf"}
    ]
}"#;

#[test]
fn the_newest_who_in_a_batch_wins() {
    let batch: LogBatch = serde_json::from_str(WHO).unwrap();
    let who = newest_identity(&batch.events).unwrap();
    assert_eq!(who.at.unix_timestamp(), 1_785_962_763);
    assert_eq!(who.level, 16);
    assert_eq!(who.classes, ["WAR", "DRU", "NEC"]);
    assert_eq!(who.race.as_deref(), Some("Dark Elf"));
    assert_eq!(
        newest_identity(&serde_json::from_str::<LogBatch>(BATCH).unwrap().events),
        None
    );
}

#[tokio::test]
async fn a_who_row_names_the_character_and_never_goes_backwards() {
    let Some((app, _pool, _db)) = live_app().await else {
        return;
    };

    let identity = || {
        Request::builder()
            .uri("/api/v1/characters/erudin/morveus")
            .body(Body::empty())
            .unwrap()
    };
    assert_eq!(json_of(&app, identity()).await.0, StatusCode::NOT_FOUND);

    assert_eq!(
        json_of(&app, post_events("s3cret", WHO)).await.0,
        StatusCode::CREATED
    );
    let (status, view) = json_of(&app, identity()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["name"], "Morveus");
    assert_eq!(view["level"], 16);
    assert_eq!(view["race"], "Dark Elf");
    assert_eq!(view["classes"], serde_json::json!(["WAR", "DRU", "NEC"]));
    assert_eq!(view["identity_at"], "2026-08-05T20:46:03Z");

    let older = r#"{"character":"Morveus","server":"erudin","events":[
        {"at": 1785958164, "kind": "who", "level": 15, "classes": ["WAR"]}
    ]}"#;
    json_of(&app, post_events("s3cret", older)).await;
    let (_, view) = json_of(&app, identity()).await;
    assert_eq!(view["level"], 16, "a replayed older row is ignored");

    let newer = r#"{"character":"Morveus","server":"erudin","events":[
        {"at": 1785999999, "kind": "who", "level": 17, "classes": ["WAR", "DRU"]}
    ]}"#;
    json_of(&app, post_events("s3cret", newer)).await;
    let (_, view) = json_of(&app, identity()).await;
    assert_eq!(view["level"], 17);
    assert_eq!(view["classes"], serde_json::json!(["WAR", "DRU"]));
    assert_eq!(view["race"], serde_json::Value::Null, "anonymity clears it");
}

#[tokio::test]
async fn a_character_who_never_ran_who_reads_as_unknown() {
    let Some((app, _pool, _db)) = live_app().await else {
        return;
    };
    json_of(&app, post_events("s3cret", BATCH)).await;
    let (status, view) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/characters/erudin/Dorsk")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["level"], serde_json::Value::Null);
    assert_eq!(view["race"], serde_json::Value::Null);
    assert_eq!(view["classes"], serde_json::json!([]));
    assert_eq!(view["identity_at"], serde_json::Value::Null);
}

#[test]
fn a_loadout_is_its_class_set_however_it_is_written() {
    let key = |raw| loadout_key(raw).unwrap();
    assert_eq!(key("SHD/DRU/ENC"), "DRU/ENC/SHD");
    assert_eq!(key("shd-dru-enc"), "DRU/ENC/SHD");
    assert_eq!(key("enc, dru ,shd"), "DRU/ENC/SHD");
    assert_eq!(key("shd"), "SHD");
    assert_eq!(loadout_key(""), None);
    assert_eq!(loadout_key("///"), None);
}

#[tokio::test]
async fn each_class_combination_keeps_its_own_profile() {
    let Some((app, _pool, _db)) = live_app().await else {
        return;
    };

    // The dump lands before the /who that explains it; attribution catches up.
    assert_eq!(
        json_of(&app, post_dump(T1 + 5, "Ogre Warhammer")).await.0,
        StatusCode::CREATED
    );
    json_of(&app, post_who(T1, ["SHD", "SHM", "MNK"])).await;

    json_of(&app, post_who(T2, ["SHD", "DRU", "ENC"])).await;
    json_of(&app, post_dump(T2 + 5, "Gnarled Staff")).await;
    json_of(&app, post_who(T3, ["SHD", "DRU", "WIZ"])).await;
    json_of(&app, post_dump(T3 + 5, "Wand of Allure")).await;

    let (status, view) = json_of(&app, get("/api/v1/characters/erudin/Dorsk")).await;
    assert_eq!(status, StatusCode::OK);
    let loadouts = view["loadouts"].as_array().unwrap();
    assert_eq!(loadouts.len(), 3);
    assert_eq!(loadouts[0]["key"], "DRU/SHD/WIZ");
    assert_eq!(loadouts[0]["snapshot_count"], 1);
    assert_eq!(loadouts[2]["key"], "MNK/SHD/SHM");
    assert_eq!(loadouts[2]["snapshot_count"], 1);

    let weapon =
        |body: &serde_json::Value| body["entries"][0]["name"].as_str().unwrap().to_string();

    let (status, oldest) = json_of(
        &app,
        get("/api/v1/characters/erudin/Dorsk/inventory?loadout=shd-shm-mnk"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(weapon(&oldest), "Ogre Warhammer");
    assert_eq!(oldest["loadout"], "MNK/SHD/SHM");

    let (_, middle) = json_of(
        &app,
        get("/api/v1/characters/erudin/Dorsk/inventory?loadout=DRU/ENC/SHD"),
    )
    .await;
    assert_eq!(weapon(&middle), "Gnarled Staff");

    let (_, newest) = json_of(&app, get("/api/v1/characters/erudin/Dorsk/inventory")).await;
    assert_eq!(weapon(&newest), "Wand of Allure");
    assert_eq!(newest["loadout"], "DRU/SHD/WIZ");

    let (_, gear) = json_of(
        &app,
        get("/api/v1/characters/erudin/Dorsk/stats?loadout=shd-shm-mnk"),
    )
    .await;
    assert_eq!(gear["loadout"], "MNK/SHD/SHM");
    assert_eq!(gear["equipped"][0]["name"], "Ogre Warhammer");
    assert_eq!(gear["race"], "Ogre");
    assert_eq!(gear["classes"][0], "SHD", "who order, primary first");
    assert_eq!(gear["base"]["str"], 140, "Ogre 130 + SHD 10");
    assert_eq!(gear["base"]["int"], 70);
    assert_eq!(gear["base"]["cha"], 42);

    assert_eq!(
        status_of_request(
            &app,
            get("/api/v1/characters/erudin/Dorsk/inventory?loadout=war-clr-pal")
        )
        .await,
        StatusCode::NOT_FOUND
    );
}
