//! The characters' assets in a scan (ADR 0037): whose are read, what is said, what they cost, and
//! the deals that carry them, over the local test server, which stands in for ESI and for EVE's
//! token endpoint.

use super::*;
use crate::esi::test_server::{Assets, asset_json};
use crate::sso::{ASSETS_SCOPE, Character, Endpoints, Saved, Session, SsoConfig, TokenFile};

/// The station of system 1, a source of the queries here.
const AT: i64 = 60_000_001;

/// A login of character `id`, `Pilot <id>`, with the refresh token `refresh-<id>`, holding the
/// assets scope where `scoped`.
fn session(
    market: &TestMarket,
    dir: &std::path::Path,
    id: u64,
    scoped: bool,
) -> Arc<Session<TokenFile>> {
    let scopes = scoped.then(|| vec![ASSETS_SCOPE.to_string()]);
    Arc::new(Session::new(
        SsoConfig {
            client_id: "0123456789abcdef".to_string(),
            port: 8642,
        },
        Endpoints {
            authorize: "https://sso.invalid/v2/oauth/authorize/".to_string(),
            token: format!("{}/v2/oauth/token", market.server.base),
        },
        TokenFile::in_dir(dir),
        Saved {
            refresh_token: format!("refresh-{id}"),
            character: Some(Character {
                id,
                name: format!("Pilot {id}"),
            }),
            scopes,
        },
        crate::sso::client(false),
    ))
}

/// The test market, where system 1 also bids 12 for item 1, and character 7, whose refresh token
/// the token endpoint takes, holds 30 of item 1 at the station of system 1, in its item hangar.
async fn holding() -> TestMarket {
    let market = TestMarket::start().await;
    market.change(|state| {
        state
            .orders
            .push((1, order(31, Side::Buy, 1, 1, 12.0, 100)));
        state
            .access
            .insert("refresh-7".to_string(), "access-7".to_string());
        let record = asset_json(1, 1, 30, (AT, "station"), "Hangar", false);
        state
            .assets
            .push(Assets::new(7, "access-7", vec![vec![record]]));
    });
    market
}

fn engine_on(market: &TestMarket, dir: &std::path::Path, logins: Logins) -> Engine {
    let client = Arc::new(EsiClient::new(EsiConfig {
        base_url: market.server.base.clone(),
        cache_dir: Some(dir.to_path_buf()),
        // The stand-in is served over plain HTTP.
        bearer_https_only: false,
        ..EsiConfig::default()
    }));
    Engine::new(statics(), client, dir).with_logins(logins)
}

/// From system 1 to system 4, with assets, and contracts where `contracts`.
fn with_assets(contracts: bool) -> Query {
    Query {
        from: Place::System(1).into(),
        to: Place::System(4).into(),
        assets: true,
        contracts,
        ..Query::default()
    }
}

async fn scan(engine: &Engine, query: &Query) -> Loaded {
    let plan = engine.plan(query, false).unwrap();
    engine
        .load(query.clone(), plan, Freshness::Cached, |_| ())
        .await
        .unwrap()
}

fn searching(market: bool) -> Params {
    Params {
        market,
        assets: true,
        ..params()
    }
}

fn of(deals: &[Deal], character: Option<u64>) -> Vec<&Deal> {
    (deals.iter())
        .filter(|deal| deal.character() == character)
        .collect()
}

#[tokio::test]
async fn with_assets_alone_the_deals_carry_the_assets_valued_at_the_best_bid_where_they_are() {
    let market = holding().await;
    let dir = scratch_dir("engine_assets_alone");
    let engine = engine_on(
        &market,
        &dir,
        Logins::Open(vec![session(&market, &dir, 7, true)]),
    );
    let tokens = engine.asset_tokens();
    let loaded = scan(&engine, &with_assets(false)).await;
    let read = loaded.assets.as_ref().unwrap();
    assert_eq!(read.no_login, None);
    assert!(read.warnings().is_empty(), "{:?}", read.warnings());
    assert_eq!((read.units, read.places, read.elsewhere), (30, 1, 0));
    // The plan fetches region 1's sell orders and region 2's buy orders; region 1's buy orders are
    // fetched for the asset.
    assert_eq!(read.regions, 1);
    let asked = market.targets(0);
    assert!(
        asked
            .iter()
            .any(|target| target.starts_with("/markets/1/orders/")
                && target.contains("order_type=buy")),
        "{asked:?}"
    );
    assert!(
        asked
            .iter()
            .any(|target| target.starts_with("/characters/7/assets/"))
    );
    assert!(
        read.text()
            .contains("read for 1 of 1 character, 30 units at 1 place")
    );
    // Its tokens are counted as the order requests' are: one page answered 200.
    let spent = engine.asset_tokens().since(tokens);
    assert_eq!((spent.tokens, spent.responses), (2, 1));
    let found = engine.search(&loaded, &searching(false), TAKEN).deals;
    assert_eq!(found.len(), 1, "{found:#?}");
    let deal = &found[0];
    assert!(deal.lines.is_empty() && deal.lots.is_empty());
    let assets = deal.assets.as_ref().unwrap();
    assert_eq!((assets.character, assets.name.as_str()), (7, "Pilot 7"));
    let line = &assets.lines[0];
    assert_eq!((line.type_id, line.units, line.held), (1, 30, 30));
    assert_eq!(line.value, 12.0, "the bid of system 1, at no tax");
    assert_eq!(deal.profit, 30.0 * (20.0 - 12.0));
    // The report lists them with the character and the cost at the source.
    let options = crate::options::Options {
        query: loaded.query.clone(),
        params: searching(false),
    };
    let found = engine.search(&loaded, &options.params, TAKEN);
    let names = engine.names.lock().unwrap();
    let text = crate::report::Report {
        found: &found,
        options: &options,
        books: &loaded.books,
        statics: &engine.statics,
        graph: &engine.graph,
        names: &names,
        now: TAKEN,
    }
    .text();
    assert!(text.contains("Assets of Pilot 7"), "{text}");
    assert!(text.contains("cost 360"), "{text}");
    let row = text.lines().find(|line| line.contains(" T1 ")).unwrap();
    for part in ["30", "12.00", "20.00"] {
        assert!(row.contains(part), "{row}");
    }
}

#[tokio::test]
async fn with_the_market_alone_no_assets_are_read_and_with_all_three_each_has_its_deals() {
    let market = holding().await;
    market.change(|state| {
        state.contracts.push((
            1,
            crate::esi::test_market::contract_json(5, AT, 5.0, unix_now() - 100),
        ));
        state
            .items
            .insert(5, crate::esi::test_market::items_json(&[(2, 1)]));
        // System 4 bids for 130 of item 1: the market's 100 at 10 first, then the asset's 30 at 12.
        let (_, bid) = (state.orders.iter_mut())
            .find(|(_, order)| order.order_id == 21)
            .unwrap();
        bid.volume_remain = 130;
    });
    let dir = scratch_dir("engine_assets_three");
    let engine = engine_on(
        &market,
        &dir,
        Logins::Open(vec![session(&market, &dir, 7, true)]),
    );
    // The market alone: no asset is asked for, and no deal carries one.
    let query = Query {
        assets: false,
        ..with_assets(false)
    };
    let loaded = scan(&engine, &query).await;
    assert!(loaded.assets.is_none());
    assert!(
        !market
            .targets(0)
            .iter()
            .any(|target| target.contains("/assets/"))
    );
    let found = engine.search(&loaded, &params(), TAKEN).deals;
    assert!(found.iter().all(|deal| deal.assets.is_none()));
    // Asked to carry assets without a scan that read them, the search has none to carry.
    let found = engine.search(&loaded, &searching(true), TAKEN).deals;
    assert!(found.iter().all(|deal| deal.assets.is_none()));
    // All three: the deal without assets buys the market's goods and the contract, and the
    // character's carries its assets as well.
    let loaded = scan(&engine, &with_assets(true)).await;
    let found = engine.search(&loaded, &searching(true), TAKEN).deals;
    let plain = of(&found, None);
    assert_eq!(plain.len(), 1, "{found:#?}");
    assert!(!plain[0].lines.is_empty() && !plain[0].lots.is_empty());
    let own = of(&found, Some(7));
    assert_eq!(own.len(), 1, "{found:#?}");
    assert!(!own[0].lines.is_empty() && !own[0].lots.is_empty());
    assert_eq!(own[0].assets.as_ref().unwrap().lines[0].units, 30);
    assert_eq!(own[0].lines[0].units, 100, "the market's, cheaper, first");
}

#[tokio::test]
async fn a_characters_deal_is_not_listed_where_cheaper_sell_orders_fill_the_bids_first() {
    // System 4 bids for 80 of item 1, and system 1 sells 100 at 10: the asset, at 12, is not
    // reached.
    let market = holding().await;
    let dir = scratch_dir("engine_assets_unreached");
    let engine = engine_on(
        &market,
        &dir,
        Logins::Open(vec![session(&market, &dir, 7, true)]),
    );
    let loaded = scan(&engine, &with_assets(false)).await;
    let found = engine.search(&loaded, &searching(true), TAKEN).deals;
    assert!(!found.is_empty());
    assert!(found.iter().all(|deal| deal.assets.is_none()), "{found:#?}");
    // Without the market, the asset is the only source, and is carried.
    let found = engine.search(&loaded, &searching(false), TAKEN).deals;
    assert_eq!(of(&found, Some(7)).len(), 1);
}

#[tokio::test]
async fn a_character_without_the_scope_is_skipped_and_one_whose_refresh_fails_is_said() {
    let market = holding().await;
    let dir = scratch_dir("engine_assets_skipped");
    // Character 8 lacks the scope; the token endpoint refuses character 9's refresh token.
    let sessions = vec![
        session(&market, &dir, 8, false),
        session(&market, &dir, 9, true),
        session(&market, &dir, 7, true),
    ];
    let engine = engine_on(&market, &dir, Logins::Open(sessions));
    let loaded = scan(&engine, &with_assets(false)).await;
    let read = loaded.assets.as_ref().unwrap();
    let warnings = read.warnings();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].starts_with("the assets of Pilot 8 were not read: "));
    assert!(warnings[0].contains("--login"), "{}", warnings[0]);
    assert!(warnings[0].contains(ASSETS_SCOPE), "{}", warnings[0]);
    assert!(warnings[1].starts_with("the assets of Pilot 9 were not read: "));
    assert!(
        read.text().contains("read for 1 of 3 characters"),
        "{}",
        read.text()
    );
    // Nothing of character 8's was asked for, and the scan went on with character 7's.
    let asked = market.targets(0);
    assert!(
        !asked
            .iter()
            .any(|target| target.starts_with("/characters/8/"))
    );
    assert!(
        !asked
            .iter()
            .any(|target| target.starts_with("/characters/9/"))
    );
    let found = engine.search(&loaded, &searching(false), TAKEN).deals;
    assert_eq!(of(&found, Some(7)).len(), 1);
}

#[tokio::test]
async fn with_no_character_logged_in_the_scan_says_so_and_goes_on_with_the_market() {
    let market = holding().await;
    let dir = scratch_dir("engine_assets_no_login");
    for logins in [
        Logins::None,
        Logins::Open(Vec::new()),
        Logins::Saved(Arc::new(crate::sso::SavedLogins::new(crate::Paths {
            data: dir.join("data"),
            config: dir.join("config"),
            cache: dir.join("cache"),
        }))),
    ] {
        let engine = engine_on(&market, &dir, logins);
        let loaded = scan(&engine, &with_assets(false)).await;
        let read = loaded.assets.as_ref().unwrap();
        assert_eq!(read.no_login.as_deref(), Some(NO_CHARACTER));
        assert_eq!(read.warnings(), [NO_CHARACTER]);
        assert!(NO_CHARACTER.starts_with("no character is logged in"));
        let found = engine.search(&loaded, &searching(true), TAKEN).deals;
        assert!(!found.is_empty());
        assert!(found.iter().all(|deal| deal.assets.is_none()));
    }
    assert!(
        !market
            .targets(0)
            .iter()
            .any(|target| target.contains("/assets/"))
    );
}

#[tokio::test]
async fn a_structures_assets_count_only_with_structures_and_an_order_there() {
    let market = holding().await;
    // 10 units at a structure with an order in system 1, and 5 at one without.
    let traded = crate::esi::markets::FIRST_STRUCTURE_ID + 1;
    let quiet = traded + 1;
    market.change(|state| {
        for (id, at, units) in [(2, traded, 10), (3, quiet, 5)] {
            let record = asset_json(id, 2, units, (at, "item"), "Hangar", false);
            state.assets[0].pages[0].push(record);
        }
        let mut sell = order(41, Side::Sell, 2, 1, 50.0, 1);
        sell.location_id = traded;
        state.orders.push((1, sell));
    });
    let dir = scratch_dir("engine_assets_structures");
    let engine = engine_on(
        &market,
        &dir,
        Logins::Open(vec![session(&market, &dir, 7, true)]),
    );
    // Without --structures, both are left out.
    let loaded = scan(&engine, &with_assets(false)).await;
    let read = loaded.assets.as_ref().unwrap();
    assert_eq!((read.units, read.at_structures), (30, 15));
    assert!(
        read.text().contains("15 units at structures left out"),
        "{}",
        read.text()
    );
    // With it, those at the structure with an order count; the other's system is not known.
    let structures = Query {
        structures: true,
        ..with_assets(false)
    };
    let loaded = scan(&engine, &structures).await;
    let read = loaded.assets.as_ref().unwrap();
    assert_eq!((read.units, read.at_structures, read.places), (40, 5, 2));
    let held = &loaded.snapshot.assets[&traded];
    assert_eq!((held.system, held.units[&(7, 2)]), (1, 10));
}

#[tokio::test]
async fn a_recheck_fetches_the_bids_that_value_the_assets_and_counts_their_age() {
    let market = holding().await;
    let dir = scratch_dir("engine_assets_recheck");
    let engine = engine_on(
        &market,
        &dir,
        Logins::Open(vec![session(&market, &dir, 7, true)]),
    );
    let loaded = scan(&engine, &with_assets(false)).await;
    let deal = engine.search(&loaded, &searching(false), TAKEN).deals[0].clone();
    assert_eq!(deal.character(), Some(7));
    let listings = engine.listings(&deal, &searching(false));
    assert!(listings.contains(&(1, Side::Buy, 1)), "{listings:?}");
    // System 1 now bids 14, and region 1's listings are 204 s older than region 2's.
    market.change(|state| {
        let (_, bid) = (state.orders.iter_mut())
            .find(|(_, order)| order.order_id == 31)
            .unwrap();
        bid.price = 14.0;
        state.modified = Some(TAKEN + 1000);
        state.older.push("/markets/1/");
    });
    let engine = Arc::new(engine);
    let data = Arc::new(RwLock::new(loaded));
    let found = engine
        .recheck(&data, &searching(false), &deal, |_| ())
        .await
        .unwrap();
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    let again = found.deal.unwrap();
    assert_eq!(again.character(), Some(7));
    assert_eq!(again.assets.as_ref().unwrap().lines[0].value, 14.0);
    assert_eq!(again.as_of, Some(TAKEN + 1000 - 204));
}

/// What the character's page answers from now on.
fn hold(market: &TestMarket, quantity: Option<i64>) {
    market.change(|state| {
        let records = quantity
            .map(|quantity| asset_json(1, 1, quantity, (AT, "station"), "Hangar", false))
            .into_iter()
            .collect();
        state.assets[0].pages = vec![records];
    });
}

/// A scan with character 7's 30 units, and the deal it finds.
async fn scanned(name: &str) -> (TestMarket, Arc<Engine>, Arc<RwLock<Loaded>>, Deal) {
    let market = holding().await;
    let dir = scratch_dir(name);
    let engine = engine_on(
        &market,
        &dir,
        Logins::Open(vec![session(&market, &dir, 7, true)]),
    );
    let loaded = scan(&engine, &with_assets(false)).await;
    let deal = engine.search(&loaded, &searching(false), TAKEN).deals[0].clone();
    assert_eq!(deal.assets.as_ref().unwrap().lines[0].units, 30);
    (
        market,
        Arc::new(engine),
        Arc::new(RwLock::new(loaded)),
        deal,
    )
}

#[tokio::test]
async fn a_recheck_reads_the_characters_assets_again_and_a_deal_with_fewer_carries_fewer() {
    let (market, engine, data, deal) = scanned("engine_assets_recheck_fewer").await;
    let before = market.targets(0).len();
    hold(&market, Some(10));
    let found = engine
        .recheck(&data, &searching(false), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.assets_problem, None);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    let asked = market.targets(0);
    let asked = asked[before..]
        .iter()
        .filter(|target| target.starts_with("/characters/7/assets/"))
        .count();
    assert_eq!(asked, 1, "the assets are asked for again, once");
    let again = found.deal.unwrap();
    let line = &again.assets.as_ref().unwrap().lines[0];
    assert_eq!((line.units, line.held), (10, 10));
    // What the scan holds is replaced too, so a search in memory finds the same.
    let held = data.read().unwrap();
    assert_eq!(held.snapshot.assets[&AT].units[&(7, 1)], 10);
    drop(held);
    let changes = crate::deals::change::asset_changes(&deal, Some(&again));
    assert_eq!(changes.len(), 1);
    let units = |figures: Option<crate::deals::change::AssetFigures>| figures.map(|it| it.units);
    assert_eq!(
        (units(changes[0].before), units(changes[0].after)),
        (Some(30), Some(10))
    );
}

#[tokio::test]
async fn a_recheck_of_assets_that_are_gone_finds_the_deal_without_them() {
    let (market, engine, data, deal) = scanned("engine_assets_recheck_gone").await;
    hold(&market, None);
    let found = engine
        .recheck(&data, &searching(false), &deal, |_| ())
        .await
        .unwrap();
    assert_eq!(found.assets_problem, None);
    // No place is left that holds any, and no deal of the character is left.
    assert!(data.read().unwrap().snapshot.assets.is_empty());
    assert!(found.deal.is_none_or(|again| again.assets.is_none()));
}

#[tokio::test]
async fn assets_that_cannot_be_read_again_are_said_and_the_deal_keeps_what_the_scan_read() {
    let (market, engine, data, deal) = scanned("engine_assets_recheck_failed").await;
    market.change(|state| state.assets[0].failing = vec![(1, 500)]);
    let found = engine
        .recheck(&data, &searching(false), &deal, |_| ())
        .await
        .unwrap();
    let said = found.assets_problem.unwrap();
    assert!(
        said.starts_with("The assets of Pilot 7 could not be read again: "),
        "{said}"
    );
    assert!(found.problems.is_empty(), "the listings are not blamed");
    let again = found.deal.unwrap();
    assert_eq!(again.assets.as_ref().unwrap().lines[0].units, 30);
    assert_eq!(data.read().unwrap().snapshot.assets[&AT].units[&(7, 1)], 30);
}

#[tokio::test]
async fn assets_read_again_with_a_page_missing_are_no_read_and_the_scans_stay() {
    let market = holding().await;
    // Three pages, a type on each, all at the station of the sources.
    market.change(|state| {
        let page = |id: i32, units| {
            let record = asset_json(id.into(), id, units, (AT, "station"), "Hangar", false);
            vec![record]
        };
        state.assets[0].pages = vec![page(1, 30), page(2, 10), page(3, 5)];
    });
    let dir = scratch_dir("engine_assets_recheck_partial");
    let engine = engine_on(
        &market,
        &dir,
        Logins::Open(vec![session(&market, &dir, 7, true)]),
    );
    let loaded = scan(&engine, &with_assets(false)).await;
    assert_eq!(loaded.assets.as_ref().unwrap().pages_of("Pilot 7"), Some(3));
    let deal = engine.search(&loaded, &searching(false), TAKEN).deals[0].clone();
    let (engine, data) = (Arc::new(engine), Arc::new(RwLock::new(loaded)));
    // Page 2 of 3 answers 403: the types on it would be dropped if what arrived replaced them.
    market.change(|state| state.assets[0].failing = vec![(2, 403)]);
    let found = engine
        .recheck(&data, &searching(false), &deal, |_| ())
        .await
        .unwrap();
    let said = found.assets_problem.unwrap();
    assert!(
        said.starts_with("The assets of Pilot 7 could not be read again: page 2 of 3 failed: "),
        "{said}"
    );
    assert!(found.problems.is_empty(), "the listings are not blamed");
    let units = data.read().unwrap().snapshot.assets[&AT].units.clone();
    let kept = BTreeMap::from([((7, 1), 30), ((7, 2), 10), ((7, 3), 5)]);
    assert_eq!(units, kept, "every type the scan read is still held");
    let again = found.deal.unwrap();
    assert_eq!(again.assets.as_ref().unwrap().lines[0].units, 30);
    assert!(crate::deals::change::asset_changes(&deal, Some(&again)).is_empty());
}

#[tokio::test]
async fn a_recheck_that_replaced_no_listing_leaves_the_assets_in_memory_as_they_were() {
    let (market, engine, data, deal) = scanned("engine_assets_recheck_nothing").await;
    // The assets are now 10, and every listing fails.
    hold(&market, Some(10));
    market.change(|state| state.refused.push("/orders/"));
    let found = engine
        .recheck(&data, &searching(false), &deal, |_| ())
        .await
        .unwrap();
    assert!(!found.replaced);
    assert_eq!(data.read().unwrap().snapshot.assets[&AT].units[&(7, 1)], 30);
}

#[test]
fn replacing_a_characters_assets_leaves_the_other_characters_where_they_are() {
    use crate::market::snapshot::HeldAt;
    let engine = Engine::new(
        statics(),
        Arc::new(EsiClient::new(EsiConfig::default())),
        &scratch_dir("engine_assets_replace"),
    );
    let mut snapshot = Snapshot::new(&[], false, &engine.statics);
    let units = BTreeMap::from([((7, 1), 30), ((8, 1), 5)]);
    snapshot.assets.insert(AT, HeldAt { system: 1, units });
    let resolved = crate::market::assets::Resolved::default();
    let read = crate::engine::assets::Read::new(7, "Pilot 7", resolved);
    engine.replace_assets(&mut snapshot, read, &[0], None);
    assert_eq!(snapshot.assets[&AT].units, BTreeMap::from([((8, 1), 5)]));
}

/// A scan that read `read` characters of `total`, with the counts of what was kept.
fn counted_scan(total: usize, read: usize, counts: [u64; 5]) -> AssetScan {
    let [units, places, elsewhere, at_structures, regions] = counts;
    let character = |at: usize| match at < read {
        true => (format!("Pilot {at}"), Ok(CharacterRead::default())),
        false => (format!("Pilot {at}"), Err("refused".to_string())),
    };
    AssetScan {
        characters: (0..total).map(character).collect(),
        places: places as usize,
        units,
        elsewhere,
        at_structures,
        regions: regions as usize,
        ..AssetScan::default()
    }
}

#[test]
fn the_scans_summary_line_agrees_with_every_count_of_0_1_and_several() {
    let text = |total, read, counts| counted_scan(total, read, counts).text();
    // The characters, with the units and the places that follow.
    assert_eq!(
        text(0, 0, [0; 5]),
        "Assets: read for 0 of 0 characters, 0 units at 0 places at the sources"
    );
    assert_eq!(
        text(1, 1, [1, 1, 0, 0, 0]),
        "Assets: read for 1 of 1 character, 1 unit at 1 place at the sources"
    );
    assert_eq!(
        text(3, 2, [1_234, 2, 0, 0, 0]),
        "Assets: read for 2 of 3 characters, 1,234 units at 2 places at the sources"
    );
    assert_eq!(
        text(2, 0, [0, 0, 0, 0, 0]),
        "Assets: read for 0 of 2 characters, 0 units at 0 places at the sources"
    );
    // The units kept elsewhere, and those at structures, are left out of the line at 0.
    let tail = " at the sources";
    let head = "Assets: read for 1 of 1 character, 5 units at 1 place";
    assert_eq!(
        text(1, 1, [5, 1, 1, 0, 0]),
        format!("{head}{tail}, 1 unit elsewhere")
    );
    assert_eq!(
        text(1, 1, [5, 1, 2_000, 0, 0]),
        format!("{head}{tail}, 2,000 units elsewhere")
    );
    assert_eq!(
        text(1, 1, [5, 1, 0, 1, 0]),
        format!("{head}{tail}, 1 unit at structures left out")
    );
    assert_eq!(
        text(1, 1, [5, 1, 0, 15, 0]),
        format!("{head}{tail}, 15 units at structures left out")
    );
    // The regions whose buy orders were fetched to value them.
    assert_eq!(
        text(1, 1, [5, 1, 0, 0, 1]),
        format!("{head}{tail}, the buy orders of 1 more region fetched to value them")
    );
    assert_eq!(
        text(1, 1, [5, 1, 0, 0, 3]),
        format!("{head}{tail}, the buy orders of 3 more regions fetched to value them")
    );
    assert_eq!(
        text(1, 1, [5, 1, 1, 1, 2]),
        format!(
            "{head}{tail}, 1 unit elsewhere, 1 unit at structures left out, the buy orders of \
             2 more regions fetched to value them"
        )
    );
}

#[test]
fn the_lines_of_a_scan_are_its_summary_then_a_warning_for_each_thing_that_failed() {
    let none = AssetScan {
        no_login: Some(NO_CHARACTER.to_string()),
        ..AssetScan::default()
    };
    assert_eq!(
        none.lines(),
        [
            "Assets: none were read".to_string(),
            format!("warning: {NO_CHARACTER}"),
        ]
    );
    let two = counted_scan(2, 1, [30, 1, 0, 0, 0]);
    assert_eq!(
        two.lines(),
        [
            "Assets: read for 1 of 2 characters, 30 units at 1 place at the sources",
            "warning: the assets of Pilot 1 were not read: refused",
        ]
    );
    let all = counted_scan(1, 1, [30, 1, 0, 0, 0]);
    assert_eq!(all.lines().len(), 1);
    let mut paged = counted_scan(1, 1, [30, 1, 0, 0, 0]);
    paged.characters[0].1.as_mut().unwrap().problems = vec!["page 2: refused".to_string()];
    assert_eq!(
        paged.warnings(),
        ["the assets of Pilot 0: page 2: refused".to_string()]
    );
}

/// A line of the assets of type `type_id`, `units` carried of `held`, at `value` a unit.
fn asset_line(type_id: i32, units: u64, held: u64, value: f64) -> crate::deals::AssetLine {
    let price = 20.0;
    crate::deals::AssetLine {
        type_id,
        held,
        units,
        value,
        cost: value * units as f64,
        sale: price * units as f64,
        profit: (price - value) * units as f64,
        volume: units as f64 * 0.5,
        lowest_bid: price,
        bids: Vec::new(),
        flags: crate::deals::flags::Flags::default(),
    }
}

/// The report of the deal `scanned` finds, with its assets replaced by `lines`, from the line that
/// starts the assets to the one before the next deal's or the end.
async fn report_of(name: &str, lines: Vec<crate::deals::AssetLine>) -> String {
    let (_market, engine, data, mut deal) = scanned(name).await;
    deal.assets.as_mut().unwrap().lines = lines;
    let held = data.read().unwrap();
    let options = crate::options::Options {
        query: held.query.clone(),
        params: searching(false),
    };
    let mut found = engine.search(&held, &options.params, TAKEN);
    found.deals = vec![deal];
    let names = engine.names.lock().unwrap();
    let text = crate::report::Report {
        found: &found,
        options: &options,
        books: &held.books,
        statics: &engine.statics,
        graph: &engine.graph,
        names: &names,
        now: TAKEN,
    }
    .text();
    let at = text.find("   Assets of").expect("the assets are listed");
    let block = &text[at..];
    block[..block.find("\n\n").unwrap_or(block.len())].to_string() + "\n"
}

#[tokio::test]
async fn the_reports_asset_block_shows_the_units_held_only_where_they_differ() {
    // Several types: all of a type carried, and a part of the type carried, of 1,200 held.
    let lines = vec![
        asset_line(1, 650, 650, 12.5),
        asset_line(2, 3, 1_200, 0.0),
        asset_line(3, 1, 1, 7.25),
    ];
    let block = report_of("report_assets_block", lines).await;
    let expected = [
        "   Assets of Pilot 7, from their hangar at the source: cost 8.13k at the best bid \
         there after tax, not paid",
        "         units  item cost at source   sell down to   profit        m3  flags",
        "           650  T1            12.50          20.00    4.88k     325.0  ",
        "    3 of 1,200  T2             0.00          20.00    60.00       1.5  ",
        "             1  T3             7.25          20.00    12.75       0.5  ",
        "",
    ]
    .join("\n");
    assert_eq!(block, expected, "{block}");
}

#[tokio::test]
async fn the_reports_count_of_assets_beyond_the_listed_ones_agrees_with_it() {
    // Ten are listed, and the rest counted: 10 and 11 and 13 types.
    let line = |at: i32| asset_line(1 + at % 3, 1, 1, 1.0);
    for (count, said) in [
        (10, None),
        (11, Some("   and 1 more asset with a profit of 19.00")),
        (13, Some("   and 3 more assets with a profit of 57.00")),
    ] {
        let lines: Vec<_> = (0..count).map(line).collect();
        let block = report_of("report_assets_more", lines).await;
        let last = block.lines().last().unwrap();
        match said {
            Some(said) => assert_eq!(last, said, "{block}"),
            None => assert!(!block.contains("more asset"), "{block}"),
        }
    }
}

#[tokio::test]
async fn the_scan_reports_what_was_read_as_one_step() {
    let market = holding().await;
    let dir = scratch_dir("engine_assets_step");
    let sessions = vec![
        session(&market, &dir, 9, true),
        session(&market, &dir, 7, true),
    ];
    let engine = engine_on(&market, &dir, Logins::Open(sessions));
    let query = with_assets(false);
    let plan = engine.plan(&query, false).unwrap();
    let mut steps = Vec::new();
    let loaded = engine
        .load(query, plan, Freshness::Cached, |step| steps.push(step))
        .await
        .unwrap();
    let said: Vec<&AssetScan> = steps
        .iter()
        .filter_map(|step| match step {
            Step::Assets(scan) => Some(scan),
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        [loaded.assets.as_ref().unwrap()],
        "one step, the whole scan"
    );
}
