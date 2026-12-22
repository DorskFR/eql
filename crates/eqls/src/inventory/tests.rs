use crate::bis;
use crate::testing::*;
use crate::wiki::ItemStats;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use eql_core::clock;
use sqlx::types::Json as SqlJson;
use std::sync::Arc;

#[tokio::test]
async fn ingest_rejects_missing_token() {
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/inventory")
        .header("content-type", "application/json")
        .body(Body::from(
            r#"{"character":"Dorsk","server":"erudin","entries":[]}"#,
        ))
        .unwrap();
    assert_eq!(status_of(request).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn ingest_rejects_wrong_token_before_parsing_body() {
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/inventory")
        .header("authorization", "Bearer wrong")
        .header("content-type", "application/json")
        .body(Body::from("not json at all"))
        .unwrap();
    assert_eq!(status_of(request).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn ingest_rejects_empty_entries() {
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/inventory")
        .header("authorization", "Bearer s3cret")
        .header("content-type", "application/json")
        .body(Body::from(
            r#"{"character":"Dorsk","server":"erudin","entries":[]}"#,
        ))
        .unwrap();
    assert_eq!(status_of(request).await, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn an_upload_without_a_capture_time_is_stamped_by_the_clock() {
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_767_225_600);
    let Some((app, _pool, _db)) = live_app_at(Arc::new(clock::FakeClock::at(at))).await else {
        return;
    };
    let upload = layout_write(
        "POST",
        "/api/v1/inventory",
        Some("s3cret"),
        r#"{"character":"Dorsk","server":"erudin","entries":[
            {"location":"Primary","name":"Rusty Dagger","id":1,"count":1,"slots":0}]}"#,
    );
    let (status, accepted) = json_of(&app, upload).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(accepted["captured_at"], "2026-01-01T00:00:00Z");
}

#[tokio::test]
async fn upgraded_items_scale_stats_by_merge_tier() {
    let Some((app, pool, _db)) = live_app().await else {
        return;
    };
    let stats_json = |name: &str, ac, hp, mana| {
        serde_json::to_value(ItemStats {
            name: name.to_string(),
            ac: Some(ac),
            hp: Some(hp),
            mana: Some(mana),
            ..Default::default()
        })
        .unwrap()
    };
    for (name, ac, hp, mana) in [("Bronze Helm", 14, 20, 10), ("Mithril Earring", 2, 15, 15)] {
        sqlx::query(
            "insert into items (name, stats, wikitext) values ($1, $2, '') \
             on conflict (name) do update set stats = excluded.stats",
        )
        .bind(name)
        .bind(SqlJson(stats_json(name, ac, hp, mana)))
        .execute(&pool)
        .await
        .unwrap();
    }

    let upload = r#"{"character":"Dorsk","server":"erudin","entries":[
        {"location":"Head","name":"Bronze Helm +5","id":4201,"count":1,"slots":10},
        {"location":"Ear","name":"Mithril Earring +2","id":10041,"count":1,"slots":10},
        {"location":"Ear","name":"Unknown Bauble +1","id":9,"count":1,"slots":10},
        {"location":"Neck","name":"Empty","id":0,"count":0,"slots":0}]}"#;
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/inventory")
        .header("authorization", "Bearer s3cret")
        .header("content-type", "application/json")
        .body(Body::from(upload))
        .unwrap();
    let (status, _) = json_of(&app, request).await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, inventory) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/characters/erudin/Dorsk/inventory")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let entries = inventory["entries"].as_array().unwrap();
    assert_eq!(entries[0]["name"], "Bronze Helm +5", "display name kept");
    assert_eq!(entries[0]["item"]["name"], "Bronze Helm");
    assert_eq!(entries[0]["upgrade"], 5);
    assert_eq!(entries[0]["item"]["stats"]["ac"], 21, "14 * 1.5 = 21");
    assert_eq!(entries[0]["item"]["stats"]["hp"], 30);
    assert_eq!(entries[0]["item"]["stats"]["mana"], 15);
    assert_eq!(entries[1]["item"]["name"], "Mithril Earring");
    assert_eq!(entries[1]["upgrade"], 2);
    assert_eq!(
        entries[1]["item"]["stats"]["ac"], 4,
        "minimum +1 per tier beats the 10%"
    );
    assert_eq!(entries[1]["item"]["stats"]["hp"], 18);
    assert_eq!(entries[1]["item"]["stats"]["mana"], 18);
    assert!(entries[2]["item"].is_null());
    assert!(entries[2]["upgrade"].is_null());

    let (status, stats) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/characters/erudin/Dorsk/stats")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stats["stats"]["ac"], 25);
    assert_eq!(stats["stats"]["hp"], 48);
    assert_eq!(stats["stats"]["mana"], 33);
    assert_eq!(stats["stats"]["known_items"], 2);
    assert_eq!(stats["stats"]["unknown_items"], 1);
    assert!(
        stats.get("base").is_none(),
        "no /who yet, so race is unknown and base attributes are absent"
    );
}

#[tokio::test]
async fn bis_ranks_usable_items_and_item_lookup_scales_merge_tiers() {
    let Some((app, pool, _db)) = live_app().await else {
        return;
    };
    let seed = |name: &str, slots: &[&str], ac: i64, era: Option<&str>| {
        serde_json::to_value(ItemStats {
            name: name.to_string(),
            slots: slots.iter().map(|s| (*s).to_string()).collect(),
            ac: Some(ac),
            era: era.map(str::to_string),
            ..Default::default()
        })
        .unwrap()
    };
    for (name, slots, ac, era) in [
        ("Iron Shield", &["SECONDARY"] as &[&str], 10, None),
        ("Tower of Power", &["SECONDARY"], 50, None),
        ("Fancy Hat", &["HEAD"], 7, None),
        ("Outlander Claymore", &["SECONDARY"], 99, Some("Velious")),
        (
            "The Tenderizer (Weapon)",
            &["SECONDARY"],
            4,
            Some("Classic"),
        ),
        ("Djarns Amethyst Ring", &["FINGER"], 2, None),
    ] {
        sqlx::query(
            "insert into items (name, stats, wikitext) values ($1, $2, '') \
             on conflict (name) do update set stats = excluded.stats",
        )
        .bind(name)
        .bind(SqlJson(seed(name, slots, ac, era)))
        .execute(&pool)
        .await
        .unwrap();
    }

    let upload = r#"{"character":"Bisk","server":"erudin","entries":[
        {"location":"Any Slot","name":"Iron Shield","id":1,"count":1,"slots":0},
        {"location":"Any Slot","name":"Iron Shield","id":1,"count":1,"slots":0},
        {"location":"Secondary","name":"The Tenderizer +9","id":2,"count":1,"slots":0},
        {"location":"Fingers","name":"Djarn's Amethyst Ring","id":3,"count":1,"slots":0}]}"#;
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/inventory")
        .header("authorization", "Bearer s3cret")
        .header("content-type", "application/json")
        .body(Body::from(upload))
        .unwrap();
    assert_eq!(json_of(&app, request).await.0, StatusCode::CREATED);

    let (status, bis) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/characters/erudin/Bisk/bis")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let slots = bis.as_array().unwrap();
    assert_eq!(slots.len(), bis::SLOTS.len());
    let of = |label: &str| {
        slots
            .iter()
            .find(|slot| slot["slot"] == label)
            .unwrap_or_else(|| panic!("{label} slot present"))["candidates"]
            .as_array()
            .unwrap()
            .clone()
    };
    let secondary: Vec<_> = of("Secondary")
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(secondary[..2], ["Tower of Power", "Iron Shield"]);
    assert!(
        !secondary.contains(&"Outlander Claymore".to_string()),
        "expansion-era items stay out of BiS: {secondary:?}"
    );
    assert!(secondary.contains(&"The Tenderizer (Weapon)".to_string()));
    let focus: Vec<_> = of("Focus")
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    assert!(
        focus.contains(&"Tower of Power".to_string()) && focus.contains(&"Fancy Hat".to_string()),
        "Any Slot sockets consider every equippable item: {focus:?}"
    );
    assert_eq!(of("Head")[0]["name"], "Fancy Hat");

    let (status, item) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/items/Iron%20Shield%20+2")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(item["name"], "Iron Shield");
    assert_eq!(item["upgrade"], 2);
    assert_eq!(item["stats"]["ac"], 12);

    let (status, inventory) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/characters/erudin/Bisk/inventory")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tenderizer = inventory["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["location"] == "Secondary")
        .expect("Secondary entry present");
    assert_eq!(
        tenderizer["item"]["name"], "The Tenderizer (Weapon)",
        "a dump name without the wiki's disambiguation suffix still joins"
    );
    assert_eq!(tenderizer["upgrade"], 9);
    assert_eq!(tenderizer["item"]["stats"]["ac"], 13, "4 scaled by +9");

    let (status, item) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/items/The%20Tenderizer%20+9")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(item["name"], "The Tenderizer (Weapon)");
    assert_eq!(item["upgrade"], 9);
    assert_eq!(item["stats"]["ac"], 13);

    let ring = inventory["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["location"] == "Fingers")
        .expect("Fingers entry present");
    assert_eq!(
        ring["item"]["name"], "Djarns Amethyst Ring",
        "an apostrophe in the dump joins a quoteless wiki title"
    );

    let (status, item) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/items/Djarn's%20Amethyst%20Ring")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(item["name"], "Djarns Amethyst Ring");
}

#[tokio::test]
async fn the_item_dump_fills_icons_the_wiki_has_no_page_for() {
    let Some((app, pool, _db)) = live_app().await else {
        return;
    };
    let path = std::env::temp_dir().join(format!("eqls-item-dump-test-{}.sql", std::process::id()));
    std::fs::write(&path, crate::itemdump::SAMPLE).unwrap();
    let load = |path: &std::path::Path| vec!["--file".to_string(), path.display().to_string()];
    let summary = crate::itemdump::run(&pool, &load(&path)).await.unwrap();
    assert_eq!(summary.rows, 8);
    assert_eq!(summary.loaded, 5);
    assert_eq!(summary.skipped, 3);
    assert_eq!(
        crate::itemdump::run(&pool, &load(&path)).await.unwrap(),
        summary,
        "re-running the loader is idempotent"
    );
    std::fs::remove_file(&path).unwrap();

    for (name, icon) in [("Spirit Reaver", Some(576)), ("Cloth Cap", None)] {
        sqlx::query(
            "insert into items (name, stats, wikitext) values ($1, $2, '') \
             on conflict (name) do update set stats = excluded.stats",
        )
        .bind(name)
        .bind(SqlJson(
            serde_json::to_value(ItemStats {
                name: name.to_string(),
                icon,
                ac: Some(4),
                ..Default::default()
            })
            .unwrap(),
        ))
        .execute(&pool)
        .await
        .unwrap();
    }

    let upload = r#"{"character":"Dorsk","server":"erudin","entries":[
        {"location":"Waist","name":"Small Bronze Girdle +2","id":3256,"count":1,"slots":10},
        {"location":"Primary","name":"Spirit Reaver","id":2578,"count":1,"slots":10},
        {"location":"Head","name":"Cloth Cap*","id":1001,"count":1,"slots":10},
        {"location":"Feet","name":"Nothing Knows This","id":7,"count":1,"slots":10},
        {"location":"Neck","name":"Empty","id":0,"count":0,"slots":0}]}"#;
    let (status, _) = json_of(
        &app,
        Request::builder()
            .method("POST")
            .uri("/api/v1/inventory")
            .header("authorization", "Bearer s3cret")
            .header("content-type", "application/json")
            .body(Body::from(upload))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, inventory) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/characters/erudin/Dorsk/inventory")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let entries = inventory["entries"].as_array().unwrap();

    assert_eq!(entries[0]["item"]["stats"]["icon"], 549, "no wiki page");
    assert_eq!(entries[0]["item"]["name"], "Small Bronze Girdle");
    assert_eq!(entries[0]["item"]["game_id"], 3256);
    assert_eq!(entries[0]["upgrade"], 2, "the decoration still peels");
    assert_eq!(entries[1]["item"]["stats"]["icon"], 576, "the wiki wins");
    assert_eq!(entries[1]["item"]["stats"]["ac"], 4);
    assert_eq!(
        entries[2]["item"]["stats"]["icon"], 639,
        "a wiki page with no icon takes the dump's"
    );
    assert_eq!(entries[2]["item"]["stats"]["ac"], 4, "wiki stats survive");
    assert!(
        entries[3]["item"].is_null(),
        "unknown to both stays unknown"
    );
    assert!(entries[4]["item"].is_null());

    let (_, stats) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/characters/erudin/Dorsk/stats")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(stats["stats"]["ac"], 8);
    assert_eq!(stats["stats"]["known_items"], 2);
    assert_eq!(
        stats["stats"]["unknown_items"], 2,
        "an icon alone is not knowing the item"
    );
}
