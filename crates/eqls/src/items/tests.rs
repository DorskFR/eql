use crate::items::resource::fold_name;
use crate::items::service::name_candidates;
use crate::items::service::resolve_item;
use crate::items::service::upgrade_suffix;
use crate::items::service::{MAX_ITEM_KEY_BYTES, MAX_PEELS};
use crate::testing::*;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use std::collections::HashMap;

#[test]
fn upgrade_suffix_strips_only_trailing_plus_digits() {
    assert_eq!(upgrade_suffix("Bronze Helm +5"), Some(("Bronze Helm", 5)));
    assert_eq!(
        upgrade_suffix("Drop of Crystallized Flame +12"),
        Some(("Drop of Crystallized Flame", 12))
    );
    assert_eq!(upgrade_suffix("Bronze Helm"), None);
    assert_eq!(upgrade_suffix("Bronze Helm +"), None);
    assert_eq!(upgrade_suffix("Bronze Helm +5a"), None);
    assert_eq!(upgrade_suffix("Bronze Helm+5"), None);
    assert_eq!(upgrade_suffix(" +5"), None);
}

#[test]
fn name_candidates_peel_decorations_until_the_base_name() {
    let folded = |name: &str| -> Vec<(String, Option<u32>)> { name_candidates(name) };
    assert_eq!(
        folded("Backpack*"),
        vec![("backpack*".into(), None), ("backpack".into(), None)]
    );
    assert_eq!(
        folded("Savant's Cap (Exaltation)"),
        vec![
            ("savant's cap (exaltation)".into(), None),
            ("savant's cap".into(), None)
        ]
    );
    assert_eq!(
        folded("Gossamer Cap (Exaltation) +2"),
        vec![
            ("gossamer cap (exaltation) +2".into(), None),
            ("gossamer cap (exaltation)".into(), Some(2)),
            ("gossamer cap".into(), Some(2)),
        ],
        "the upgrade level survives further peeling"
    );
    assert_eq!(folded("Bone Chips"), vec![("bone chips".into(), None)]);
    assert_eq!(folded("*"), vec![("*".into(), None)]);
}

#[test]
fn name_candidates_are_bounded_however_long_the_decoration() {
    for decoration in ["*", " +1", " (x)"] {
        let name = format!("a{}", decoration.repeat(10_000));
        assert_eq!(name_candidates(&name).len(), MAX_PEELS + 1, "{decoration}");
    }
}

#[tokio::test]
async fn an_overlong_item_key_is_not_found_before_the_database() {
    let key = format!("a{}", "*".repeat(MAX_ITEM_KEY_BYTES));
    let request = Request::builder()
        .uri(format!("/api/v1/items/{key}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(status_of(request).await, StatusCode::NOT_FOUND);
}

#[test]
fn resolve_item_matches_starred_and_parenthesised_names() {
    let mut items = HashMap::new();
    items.insert("backpack".to_string(), item_named(1, "Backpack"));
    items.insert(fold_name("Savant's Cap"), item_named(2, "Savant's Cap"));

    let (item, upgrade) = resolve_item(&items, "Backpack*");
    assert_eq!(item.unwrap().id, 1);
    assert_eq!(upgrade, None);

    let (item, upgrade) = resolve_item(&items, "Savant's Cap (Exaltation) +3");
    assert_eq!(item.unwrap().id, 2);
    assert_eq!(upgrade, Some(3));
}

#[test]
fn resolve_item_prefers_exact_then_falls_back_to_base_name() {
    let mut items = HashMap::new();
    items.insert("bronze helm".to_string(), item_named(1, "Bronze Helm"));
    items.insert(
        "bronze helm +5".to_string(),
        item_named(2, "Bronze Helm +5"),
    );

    let (item, upgrade) = resolve_item(&items, "Bronze Helm +5");
    assert_eq!(item.unwrap().id, 2, "exact match wins");
    assert_eq!(upgrade, None);

    let (item, upgrade) = resolve_item(&items, "Bronze Helm +3");
    assert_eq!(item.unwrap().id, 1, "falls back to the base item");
    assert_eq!(upgrade, Some(3));

    let (item, upgrade) = resolve_item(&items, "Cloth Cap +2");
    assert!(item.is_none());
    assert_eq!(upgrade, None);
}

#[tokio::test]
async fn reparse_rewrites_stats_from_the_stored_wikitext() {
    let Some((app, pool, _db)) = live_app().await else {
        return;
    };
    let wikitext =
        "{{Itempage|itemname = Bronze Helm|lucy_img_ID = 550|statsblock = \nAC: 14<br>\n}}";
    sqlx::query(
        "insert into items (name, stats, wikitext) values ('Reparse Probe', '{}'::jsonb, $1) \
         on conflict (name) do update set stats = '{}'::jsonb, wikitext = excluded.wikitext",
    )
    .bind(wikitext)
    .execute(&pool)
    .await
    .unwrap();

    let summary = crate::scrape::reparse(&pool).await.unwrap();
    assert!(summary.upserted >= 1);

    let (status, item) = json_of(
        &app,
        Request::builder()
            .uri("/api/v1/items/Reparse%20Probe")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(item["stats"]["icon"], 550);
    assert_eq!(item["stats"]["ac"], 14);
}
