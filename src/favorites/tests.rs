use super::*;
use crate::deals::flags::Flags;
use crate::deals::{Extra, Other};
use crate::esi::markets::Side;
use crate::graph::Graph;
use crate::graph::tests::world;
use crate::market::coverage::{Coverage, fetched_in_full};
use crate::market::query::{Ends, Place, Query};
use crate::market::snapshot::RegionBook;
use crate::static_data::StaticData;
use crate::text_store::MemoryTextStore;
use std::cell::Cell;

/// Systems 1 and 2 in region 10, 3 in region 20, 4 in region 30, in a line. Each has one station,
/// numbered 60,000,000 plus the system.
fn statics() -> StaticData {
    world(
        &[(1, 0.9, 10), (2, 0.9, 10), (3, 0.9, 20), (4, 0.9, 30)],
        &[(1, 2), (2, 3), (3, 4)],
    )
}

fn spot(system: i32) -> Spot {
    Spot {
        system,
        location: 60_000_000 + i64::from(system),
    }
}

fn structure(system: i32) -> Spot {
    Spot {
        system,
        location: crate::esi::markets::FIRST_STRUCTURE_ID + 7,
    }
}

fn deal(from: Spot, to: Spot, profit: f64) -> Deal {
    Deal {
        from,
        to,
        jumps: 2,
        cost: 100.0,
        sale: 100.0 + profit,
        profit,
        extra: Extra::default(),
        min_item_roi: 0.0,
        volume: 50.0,
        lines: Vec::new(),
        lots: Vec::new(),
        assets: None,
        as_of: Some(1000),
        flags: Flags::default(),
        own_tax: None,
        others: Vec::new(),
    }
}

fn favorite(from: i32, to: i32) -> Favorite {
    Favorite::from_deal(
        &deal(spot(from), spot(to), 10.0),
        format!("From {from}"),
        format!("To {to}"),
        5,
    )
}

fn book(region: i32, side: Side) -> RegionBook {
    RegionBook {
        region,
        side,
        orders: Vec::new(),
        as_of: None,
        pages: 1,
        failed: Vec::new(),
        mixed: false,
    }
}

/// The books a search from system 1 to system 3 needs, which is what it fetches.
fn books() -> Vec<RegionBook> {
    vec![
        book(10, Side::Sell),
        book(20, Side::Buy),
        book(20, Side::Sell),
    ]
}

/// What a search was given and fetched.
struct Search {
    world: StaticData,
    query: Query,
    books: Vec<RegionBook>,
}

fn search_of(from: Place, to: Place, books: &[RegionBook], structures: bool) -> Search {
    Search {
        world: statics(),
        query: Query {
            from: from.into(),
            to: to.into(),
            structures,
            ..Query::default()
        },
        books: books.to_vec(),
    }
}

/// The search from system 1 to system 3 with all its books.
fn coverage() -> Search {
    search_of(Place::System(1), Place::System(3), &books(), false)
}

/// Checks `favorites` against a search's `deals` by the engine's coverage rule, where nothing
/// outside the list has a deal.
fn run(favorites: &mut Favorites, search: &Search, deals: &[Deal], now: i64) -> bool {
    run_with(favorites, search, deals, now, |_, _| None)
}

fn run_with(
    favorites: &mut Favorites,
    search: &Search,
    deals: &[Deal],
    now: i64,
    deal_between: impl Fn(Spot, Spot) -> Option<Deal>,
) -> bool {
    let graph = Graph::new(&search.world);
    let ends = Ends::find(&search.query, &graph, &search.world);
    let books = fetched_in_full(&search.books);
    let mut coverage = Coverage::new(&graph, search.query.clone(), ends, books);
    favorites.check(
        deals,
        now,
        |from, to| coverage.covers(from, to),
        deal_between,
    )
}

#[test]
fn favorites_read_back_in_order_with_what_they_hold() {
    let store = MemoryTextStore::default();
    assert_eq!(load_from(&store), Kept::default(), "no file, no note");
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    favorites.mark(favorite(2, 4));
    favorites.mark(favorite(1, 2));
    favorites.0[1].gone = true;
    favorites.0[1].figures = Figures {
        profit: 1234.5,
        jumps: 7,
        volume: 99.25,
        seen: 1_700_000_000,
    };
    save_to(&store, &favorites).unwrap();
    let text = store.get("favorites.json").unwrap().unwrap();
    assert!(text.contains("\"gone\": true"), "{text}");
    let kept = load_from(&store);
    assert_eq!((&kept.favorites, kept.note), (&favorites, None));
    let order: Vec<_> = kept.favorites.iter().map(|it| it.to.system).collect();
    assert_eq!(order, [3, 4, 2]);
    // Saved again with one taken out and one moved, the file says so.
    favorites.remove(0);
    favorites.move_down(0);
    save_to(&store, &favorites).unwrap();
    assert_eq!(load_from(&store).favorites, favorites);
    save_to(&store, &Favorites::default()).unwrap();
    assert_eq!(load_from(&store), Kept::default(), "an empty list is none");
}

#[test]
fn a_damaged_file_gives_none_and_a_note() {
    let store = MemoryTextStore::default();
    for text in ["", "{", "[]", "4", "\"favorites\"", r#"{"favorites": 3}"#] {
        store.set("favorites.json", text).unwrap();
        let kept = load_from(&store);
        assert!(kept.favorites.is_empty(), "{text}");
        assert!(kept.note.unwrap().contains("not used"), "{text}");
    }
}

#[test]
fn an_entry_that_cannot_be_used_is_left_out_and_counted() {
    let store = MemoryTextStore::default();
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    save_to(&store, &favorites).unwrap();
    let text = store.get("favorites.json").unwrap().unwrap();
    let mut values: serde_json::Value = serde_json::from_str(&text).unwrap();
    let good = values["favorites"][0].clone();
    let mut no_figures = good.clone();
    no_figures.as_object_mut().unwrap().remove("figures");
    let mut wrong_type = good.clone();
    wrong_type["to"]["location"] = "Jita".into();
    let mut again = good.clone();
    again["figures"]["profit"] = 1.0.into();
    values["favorites"] = serde_json::json!([no_figures, good, 5, wrong_type, again]);
    store.set("favorites.json", &values.to_string()).unwrap();
    let kept = load_from(&store);
    assert_eq!(kept.favorites, favorites, "the first of a pair stays");
    let note = kept.note.unwrap();
    assert!(note.contains("3 could not be read"), "{note}");
    assert!(note.contains("1 repeated a pair"), "{note}");
}

#[test]
fn keys_of_another_version_are_tolerated() {
    let store = MemoryTextStore::default();
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    save_to(&store, &favorites).unwrap();
    let text = store.get("favorites.json").unwrap().unwrap();
    let mut values: serde_json::Value = serde_json::from_str(&text).unwrap();
    values["version"] = 2.into();
    values["favorites"][0]["note"] = "later".into();
    values["favorites"][0]["figures"]["trend"] = "up".into();
    store.set("favorites.json", &values.to_string()).unwrap();
    let kept = load_from(&store);
    assert_eq!((kept.favorites, kept.note), (favorites, None));
    // Names and the flag are optional: an older version may not have written them.
    store
        .set(
            "favorites.json",
            r#"{"favorites": [{"from": {"system": 1, "location": 5},
                "to": {"system": 3, "location": 6},
                "figures": {"profit": 2.5, "jumps": 1, "volume": 3.0, "seen": 9}}]}"#,
        )
        .unwrap();
    let kept = load_from(&store);
    let only = kept.favorites.first().unwrap();
    assert_eq!((only.gone, only.from_name.as_str()), (false, ""));
    assert_eq!(kept.note, None);
}

#[test]
fn a_store_that_refuses_the_write_is_an_error_and_keeps_what_it_had() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    let one = MemoryTextStore::default();
    save_to(&one, &favorites).unwrap();
    let size = one.get("favorites.json").unwrap().unwrap().len();
    let store = MemoryTextStore::with_quota(size + size / 2);
    save_to(&store, &favorites).unwrap();
    favorites.mark(favorite(1, 2));
    let error = save_to(&store, &favorites).unwrap_err();
    assert!(error.to_string().contains("full"), "{error}");
    assert_eq!(load_from(&store).favorites.len(), 1);
}

#[test]
fn marking_a_pair_twice_keeps_one() {
    let mut favorites = Favorites::default();
    assert!(favorites.mark(favorite(1, 3)));
    let mut changed = favorite(1, 3);
    changed.figures.profit = 99.0;
    assert!(!favorites.mark(changed), "the pair is there");
    assert_eq!(favorites.len(), 1);
    assert_eq!(
        favorites.first().unwrap().figures.profit,
        10.0,
        "kept as it was"
    );
    // The other way round is another pair.
    assert!(favorites.mark(favorite(3, 1)));
    assert_eq!(favorites.len(), 2);
}

#[test]
fn toggling_adds_at_the_end_and_removes_again() {
    let mut favorites = Favorites::default();
    assert_eq!(favorites.toggle(favorite(1, 3)), Marked::Added);
    assert_eq!(favorites.toggle(favorite(1, 2)), Marked::Added);
    let (from, to) = (spot(1).location, spot(3).location);
    assert!(favorites.contains(from, to));
    assert!(!favorites.contains(to, from));
    assert_eq!(favorites.toggle(favorite(1, 3)), Marked::Removed);
    assert!(!favorites.contains(from, to));
    assert_eq!(favorites.len(), 1);
    assert_eq!(favorites.toggle(favorite(1, 3)), Marked::Added);
    assert_eq!(favorites.position(from, to), Some(1), "at the end");
}

#[test]
fn a_favorite_is_removed_and_moved_by_its_index() {
    let mut favorites = Favorites::default();
    for to in [2, 3, 4] {
        favorites.mark(favorite(1, to));
    }
    let order =
        |favorites: &Favorites| -> Vec<i32> { favorites.iter().map(|it| it.to.system).collect() };
    assert_eq!(favorites.move_up(0), None, "the first stays first");
    assert_eq!(favorites.move_down(2), None, "the last stays last");
    assert_eq!(favorites.move_up(9), None);
    assert_eq!(favorites.move_down(9), None);
    assert_eq!(order(&favorites), [2, 3, 4]);
    assert_eq!(favorites.move_up(2), Some(1));
    assert_eq!(order(&favorites), [2, 4, 3]);
    assert_eq!(favorites.move_down(0), Some(1));
    assert_eq!(order(&favorites), [4, 2, 3]);
    assert!(favorites.remove(9).is_none());
    assert_eq!(favorites.remove(1).unwrap().to.system, 2);
    assert_eq!(order(&favorites), [4, 3]);
}

#[test]
fn a_covered_favorite_takes_the_figures_of_its_deal() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    let mut found = deal(spot(1), spot(3), 321.0);
    found.jumps = 4;
    found.volume = 12.5;
    found.as_of = Some(2000);
    let other = deal(spot(1), spot(2), 5.0);
    assert!(run(&mut favorites, &coverage(), &[other, found], 3000));
    let it = favorites.first().unwrap();
    assert_eq!(
        (it.figures.profit, it.figures.jumps, it.figures.volume),
        (321.0, 4, 12.5)
    );
    assert_eq!((it.figures.seen, it.gone), (2000, false));
    assert_eq!(it.figures.per_jump(), 321.0 / 4.0);
    assert_eq!(
        (it.from_name.as_str(), it.to_name.as_str()),
        ("From 1", "To 3"),
        "names are not part of the check"
    );
}

#[test]
fn a_deal_without_a_time_is_seen_at_the_time_of_the_search() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    let mut found = deal(spot(1), spot(3), 7.0);
    found.as_of = None;
    run(&mut favorites, &coverage(), &[found], 3000);
    assert_eq!(favorites.first().unwrap().figures.seen, 3000);
}

#[test]
fn a_covered_favorite_without_a_deal_is_gone_and_keeps_its_figures() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    let before = favorites.first().unwrap().figures;
    // Another pair is there, and so is the pair the other way round.
    let deals = [
        deal(spot(1), spot(2), 5.0),
        deal(spot(3), spot(1), 50.0),
        deal(spot(2), spot(3), 50.0),
    ];
    assert!(run(&mut favorites, &coverage(), &deals, 3000));
    let it = favorites.first().unwrap();
    assert!(it.gone);
    assert_eq!(it.figures, before);
    assert!(
        !run(&mut favorites, &coverage(), &deals, 4000),
        "nothing changed the second time, so nothing to save"
    );
    assert_eq!(favorites.first().unwrap().figures, before);
}

#[test]
fn a_gone_favorite_is_not_gone_when_its_deal_comes_back() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    run(&mut favorites, &coverage(), &[], 3000);
    assert!(favorites.first().unwrap().gone);
    let back = deal(spot(1), spot(3), 77.0);
    assert!(run(&mut favorites, &coverage(), &[back], 4000));
    let it = favorites.first().unwrap();
    assert_eq!((it.gone, it.figures.profit), (false, 77.0));
}

#[test]
fn a_search_that_does_not_cover_a_pair_leaves_it_alone() {
    let mut gone = favorite(1, 3);
    gone.gone = true;
    for (name, it, coverage) in [
        ("another source", favorite(2, 3), coverage()),
        ("another destination", favorite(1, 4), coverage()),
        (
            "the ends are searched the other way",
            favorite(1, 3),
            search_of(Place::System(3), Place::System(1), &books(), false),
        ),
        (
            "a region as From holds both systems of it, but not 3",
            favorite(1, 4),
            search_of(Place::Region(10), Place::Region(20), &books(), false),
        ),
        (
            "a station in a structure when structures are not searched",
            Favorite {
                from: structure(1),
                ..favorite(1, 3)
            },
            coverage(),
        ),
        (
            "a gone favorite stays gone",
            gone.clone(),
            search_of(Place::System(3), Place::System(1), &books(), false),
        ),
    ] {
        let mut favorites = Favorites::default();
        favorites.mark(it.clone());
        // A deal for the pair is there, so a covered favorite would take it.
        let deals = [deal(it.from, it.to, 999.0)];
        assert!(
            !run(&mut favorites, &coverage, &deals, 1),
            "{name}, with a deal"
        );
        assert_eq!(favorites.first(), Some(&it), "{name}, with a deal");
        // And with none, a covered one would be gone.
        assert!(!run(&mut favorites, &coverage, &[], 1), "{name}, with none");
        assert_eq!(favorites.first(), Some(&it), "{name}, with none");
    }
}

#[test]
fn a_book_that_is_missing_or_incomplete_leaves_the_pair_uncovered() {
    let mut half = books();
    half[0].failed = vec![(3, "timeout".to_string())];
    let mut none = books();
    none[1].failed = vec![(1, "timeout".to_string())];
    let lacking: Vec<RegionBook> = books()
        .into_iter()
        .filter(|it| it.side == Side::Sell)
        .collect();
    for (name, books) in [
        ("a page of the source book failed", half),
        ("the destination book is missing", none),
        ("the destination book was not fetched", lacking),
    ] {
        let coverage = search_of(Place::System(1), Place::System(3), &books, false);
        let mut favorites = Favorites::default();
        favorites.mark(favorite(1, 3));
        assert!(!run(&mut favorites, &coverage, &[], 1), "{name}");
        assert!(!favorites.first().unwrap().gone, "{name}");
    }
}

#[test]
fn the_sell_book_where_goods_land_is_not_needed() {
    // As for the items of interest (ADR 0015): the pair's two books are the source's sell orders
    // and the destination's buy orders.
    let books: Vec<RegionBook> = books().into_iter().take(2).collect();
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    let search = search_of(Place::System(1), Place::System(3), &books, false);
    assert!(run(&mut favorites, &search, &[], 1));
    assert!(favorites.first().unwrap().gone);
}

#[test]
fn a_structure_is_covered_when_the_search_includes_structures() {
    let mut it = favorite(1, 3);
    it.from = structure(1);
    let mut favorites = Favorites::default();
    favorites.mark(it.clone());
    let coverage = search_of(Place::System(1), Place::System(3), &books(), true);
    assert!(run(&mut favorites, &coverage, &[], 1));
    assert!(favorites.first().unwrap().gone);
    let found = deal(it.from, it.to, 8.0);
    run(&mut favorites, &coverage, &[found], 1);
    assert!(!favorites.first().unwrap().gone);
}

#[test]
fn systems_the_search_left_out_are_not_covered_even_when_typed() {
    // System 1 is at 0.9; a security range for sources that excludes it leaves it out of the ends
    // although From names it.
    let mut search = coverage();
    search.query.from_security = crate::market::query::parse_security("0.1..0.3").unwrap();
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    assert!(!run(&mut favorites, &search, &[], 1));
    assert!(!favorites.first().unwrap().gone);
}

#[test]
fn a_pair_farther_apart_than_the_jump_limit_is_not_covered() {
    // Both systems are ends of the search, each with a partner one jump away, but 1 to 3 is two.
    let mut search = search_of(Place::Any, Place::Any, &books(), false);
    search.books.push(book(10, Side::Buy));
    search.query.max_jumps = Some(1);
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    favorites.mark(favorite(1, 2));
    run(&mut favorites, &search, &[], 1);
    assert!(
        !favorites.first().unwrap().gone,
        "two jumps, so not covered"
    );
    assert!(favorites.get(1).unwrap().gone, "one jump, so covered");
}

#[test]
fn a_pair_joined_only_through_a_system_the_route_may_not_pass_is_not_covered() {
    // 1 and 3 are ends, each its own partner at no jumps, so both are in the ends; 2 is at 0.2 and
    // the route floor is 0.5.
    let mut search = search_of(Place::Any, Place::Any, &books(), false);
    search.world = world(
        &[(1, 0.9, 10), (2, 0.2, 10), (3, 0.9, 20)],
        &[(1, 2), (2, 3)],
    );
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    assert!(!run(&mut favorites, &search, &[], 1));
    assert!(!favorites.first().unwrap().gone);
    // With no floor the pair is covered.
    search.query.route_security = crate::market::query::parse_floor("any").unwrap();
    assert!(run(&mut favorites, &search, &[], 1));
    assert!(favorites.first().unwrap().gone);
}

#[test]
fn a_covered_favorite_outside_the_list_takes_the_deal_between_its_stations() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    favorites.mark(favorite(1, 3 + 1));
    favorites.0[0].gone = true;
    let asked = Cell::new(0);
    let mut below = deal(spot(1), spot(3), 55.0);
    below.as_of = Some(1800);
    let between = |from: Spot, to: Spot| {
        asked.set(asked.get() + 1);
        assert_eq!(
            (from, to),
            (spot(1), spot(3)),
            "only the covered pair is asked"
        );
        Some(below.clone())
    };
    let listed = [deal(spot(1), spot(2), 5.0)];
    assert!(run_with(&mut favorites, &coverage(), &listed, 9, between));
    let it = favorites.first().unwrap();
    assert_eq!(
        (it.gone, it.figures.profit, it.figures.seen),
        (false, 55.0, 1800)
    );
    assert_eq!(asked.get(), 1);
    assert!(!favorites.get(1).unwrap().gone, "not covered, so not asked");
}

#[test]
fn a_pair_in_the_list_is_not_asked_for() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    let listed = [deal(spot(1), spot(3), 8.0)];
    let never = |_: Spot, _: Spot| -> Option<Deal> { panic!("the list has the pair") };
    assert!(run_with(&mut favorites, &coverage(), &listed, 9, never));
    assert_eq!(favorites.first().unwrap().figures.profit, 8.0);
}

#[test]
fn a_covered_favorite_with_no_deal_in_the_list_or_between_is_gone() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    let before = favorites.first().unwrap().figures;
    assert!(run_with(&mut favorites, &coverage(), &[], 9, |_, _| None));
    let it = favorites.first().unwrap();
    assert_eq!((it.gone, it.figures), (true, before));
}

#[test]
fn a_delivery_place_of_a_merged_row_counts_as_a_deal() {
    let mut row = deal(spot(1), spot(2), 100.0);
    row.volume = 40.0;
    row.as_of = Some(1500);
    row.others = vec![Other {
        to: spot(3),
        jumps: 5,
        profit: 60.0,
        own_tax: None,
    }];
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    favorites.mark(favorite(1, 2));
    let everywhere: Vec<RegionBook> = [10, 20, 30]
        .into_iter()
        .flat_map(|region| [book(region, Side::Sell), book(region, Side::Buy)])
        .collect();
    assert!(run(
        &mut favorites,
        &search_of(Place::System(1), Place::Any, &everywhere, false),
        &[row.clone()],
        9
    ));
    let it = favorites.first().unwrap();
    assert!(!it.gone);
    assert_eq!(
        it.figures,
        Figures {
            profit: 60.0,
            jumps: 5,
            volume: 40.0,
            seen: 1500
        }
    );
    // The row's own pair is the row's figures.
    assert_eq!(favorites.get(1).unwrap().figures.profit, 100.0);
    // A row of its own for the pair wins over an `Other` of another row.
    let own = deal(spot(1), spot(3), 7.0);
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    run(&mut favorites, &coverage(), &[row, own], 9);
    assert_eq!(favorites.first().unwrap().figures.profit, 7.0);
}

#[test]
fn a_deal_from_another_source_does_not_match_through_its_others() {
    let mut row = deal(spot(2), spot(1), 100.0);
    row.others = vec![Other {
        to: spot(3),
        jumps: 5,
        profit: 60.0,
        own_tax: None,
    }];
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    run(&mut favorites, &coverage(), &[row], 9);
    assert!(favorites.first().unwrap().gone);
}

#[test]
fn names_are_replaced_only_by_names_that_are_known() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    let known = |spot: Spot| (spot.system == 3).then(|| "Station Three".to_string());
    assert!(favorites.rename(known));
    let it = favorites.first().unwrap();
    assert_eq!(
        (it.from_name.as_str(), it.to_name.as_str()),
        ("From 1", "Station Three")
    );
    assert!(!favorites.rename(known), "the same name is no change");
    assert!(!favorites.rename(|_| None));
}

#[test]
fn findings_are_applied_by_pair_to_the_list_as_it_is_when_they_arrive() {
    let mut favorites = Favorites::default();
    favorites.mark(favorite(1, 3));
    favorites.mark(favorite(2, 4));
    let figures = Figures {
        profit: 99.0,
        jumps: 3,
        volume: 7.0,
        seen: 8,
    };
    let finding = |from: i64, to: i64, figures| Finding {
        from: 60_000_000 + from,
        to: 60_000_000 + to,
        figures,
    };
    // A pair that is not a favorite any more is skipped.
    let found = [finding(2, 4, Some(figures)), finding(1, 4, Some(figures))];
    assert!(favorites.apply(&found));
    assert_eq!(favorites.len(), 2);
    assert_eq!(favorites.get(1).unwrap().figures, figures);
    assert_eq!(favorites.first(), Some(&favorite(1, 3)));
    assert!(!favorites.apply(&found), "the same is no change");
    // None makes it gone and keeps the figures; one marked again meanwhile is found as it is.
    assert!(favorites.apply(&[finding(2, 4, None)]));
    let gone = favorites.get(1).unwrap();
    assert!(gone.gone && gone.figures == figures);
    favorites.remove(1);
    favorites.mark(favorite(2, 4));
    assert!(favorites.apply(&[finding(2, 4, None)]));
    assert!(!favorites.apply(&[]));
}

#[test]
fn findings_take_the_list_first_and_leave_out_pairs_that_were_not_covered() {
    let listed = deal(spot(1), spot(3), 40.0);
    let between = deal(spot(2), spot(4), 25.0);
    let pairs = [
        (spot(1), spot(3)),
        (spot(2), spot(4)),
        (spot(1), spot(4)),
        (spot(2), spot(3)),
    ];
    // Covered with a deal that the list has, one that it does not, not covered, covered with none.
    let answers = vec![
        Some(Some(deal(spot(1), spot(3), 1.0))),
        Some(Some(between.clone())),
        None,
        Some(None),
    ];
    let found = findings(&pairs, [&listed].into_iter(), 9, &answers);
    let figures = |deal: &Deal| Some(Figures::of(deal, 9));
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].figures, figures(&listed), "the list comes first");
    assert_eq!(found[1].figures, figures(&between));
    assert_eq!((found[2].from, found[2].to), (60_000_002, 60_000_003));
    assert_eq!(found[2].figures, None);
}
