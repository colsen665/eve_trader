use super::*;
use crate::esi::cache::scratch_dir;
use crate::text_store::{MemoryTextStore, TextStore};
use std::sync::Arc;

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 24 * 3600;

fn paid(from: i32, to: i32, per_jump: f64, age: i64) -> Paid {
    Paid {
        from,
        to,
        from_system: from,
        to_system: to,
        structure: false,
        per_jump,
        at: NOW - age,
    }
}

fn item(type_id: i32, pairs: &[Paid]) -> Item {
    Item {
        type_id,
        pairs: pairs.to_vec(),
    }
}

/// Region 1 to 1, region 1 to 2, and region 3 to 3.
fn three(per_jump: f64) -> Vec<Paid> {
    vec![
        paid(1, 1, per_jump, 0),
        paid(1, 2, per_jump / 2.0, 0),
        paid(3, 3, per_jump / 4.0, 0),
    ]
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn a_class_is_the_whole_part_of_the_log_to_base_two() {
    assert_eq!(class(60_000.0), 15);
    assert_eq!(class(32_768.0), 15);
    assert_eq!(class(32_767.9), 14);
    assert_eq!(class(65_535.0), 15);
    assert_eq!(class(65_536.0), 16);
    assert_eq!(class(1.0), 0);
    assert_eq!(class(0.75), -1);
    assert_eq!(class_text(15), "32,768 to 65,535 m3");
    assert_eq!(class_text(0), "1 to 1 m3");
    assert_eq!(class_text(-1), "0.5 to under 1 m3");
}

#[test]
fn a_score_halves_every_seven_days() {
    let pair = paid(1, 1, 800.0, 0);
    assert_eq!(pair.worth(NOW), 800.0);
    assert!(close(pair.worth(NOW + 7 * DAY), 400.0));
    assert!(close(pair.worth(NOW + 14 * DAY), 200.0));
    assert!(close(pair.worth(NOW + 7 * DAY / 2), 800.0 / 2f64.sqrt()));
    // A time ahead of the clock does not raise it.
    assert_eq!(paid(1, 1, 800.0, -DAY).worth(NOW), 800.0);
}

#[test]
fn a_score_is_the_mean_of_three_pairs_and_a_missing_one_counts_as_nothing() {
    assert!(close(item(1, &three(400.0)).score(NOW), 700.0 / 3.0));
    assert!(close(item(1, &[paid(1, 1, 300.0, 0)]).score(NOW), 100.0));
    let mut four = three(400.0);
    four.insert(0, paid(5, 5, 1.0, 0));
    assert!(
        close(item(1, &four).score(NOW), 700.0 / 3.0),
        "the best three"
    );
    let old = item(1, &[paid(1, 1, 300.0, 7 * DAY)]);
    assert!(close(old.score(NOW), 50.0));
}

fn covering(regions: &'static [i32]) -> impl Fn(&Paid) -> bool {
    |paid: &Paid| regions.contains(&paid.from) && regions.contains(&paid.to)
}

#[test]
fn a_scan_replaces_the_pairs_it_covered_and_the_rest_keep_their_decayed_score() {
    let mut interest = Interest::default();
    let before = NOW - 7 * DAY;
    let then = |pairs: Vec<Paid>| -> Vec<Paid> {
        let at = |paid: Paid| Paid { at: before, ..paid };
        pairs.into_iter().map(at).collect()
    };
    interest.rescore(
        15,
        BTreeMap::from([(1, then(three(400.0))), (2, then(three(100.0)))]),
        covering(&[1, 2, 3]),
        before,
    );
    // Regions 1 and 2 again, a week later. Item 1 pays less there, and item 2 no longer does.
    let found = BTreeMap::from([(1, vec![paid(1, 1, 40.0, 0)])]);
    interest.rescore(15, found, covering(&[1, 2]), NOW);
    let top = interest.top(15, NOW);
    let pairs = |item: &Item| -> Vec<(i32, i32, f64, i64)> {
        let pairs = item.pairs.iter();
        pairs.map(|p| (p.from, p.to, p.per_jump, p.at)).collect()
    };
    assert_eq!(top.len(), 2);
    assert_eq!(top[0].type_id, 1);
    // Best first, by what is left: 50 of the older pair, and 40.
    assert_eq!(pairs(&top[0]), [(3, 3, 100.0, before), (1, 1, 40.0, NOW)]);
    assert!(close(top[0].score(NOW), (40.0 + 50.0) / 3.0));
    assert_eq!(pairs(&top[1]), [(3, 3, 25.0, before)]);
    // Covering region 3 too, item 2 drops out, and so does what item 1 had there.
    interest.rescore(15, BTreeMap::new(), covering(&[3]), NOW);
    let top = interest.top(15, NOW);
    assert_eq!(top.len(), 1);
    assert_eq!(pairs(&top[0]), [(1, 1, 40.0, NOW)]);
    assert_eq!(interest.types(15), BTreeSet::from([1]));
}

#[test]
fn a_pair_from_one_region_to_another_is_covered_only_with_both() {
    let mut interest = Interest::default();
    interest.rescore(15, BTreeMap::from([(1, three(400.0))]), |_| true, NOW);
    interest.rescore(15, BTreeMap::new(), covering(&[1]), NOW);
    let regions: Vec<(i32, i32)> = interest.top(15, NOW)[0]
        .pairs
        .iter()
        .map(|paid| (paid.from, paid.to))
        .collect();
    assert_eq!(regions, [(1, 2), (3, 3)]);
}

#[test]
fn classes_are_kept_apart() {
    let mut interest = Interest::default();
    interest.rescore(15, BTreeMap::from([(1, three(400.0))]), |_| true, NOW);
    interest.rescore(10, BTreeMap::from([(2, three(400.0))]), |_| true, NOW);
    interest.rescore(10, BTreeMap::new(), |_| true, NOW);
    assert!(interest.top(10, NOW).is_empty());
    assert_eq!(interest.types(15), BTreeSet::from([1]));
}

#[test]
fn only_the_best_hundred_items_and_the_best_three_pairs_of_each_are_kept() {
    let mut interest = Interest::default();
    let found: BTreeMap<i32, Vec<Paid>> = (0..150)
        .map(|type_id| {
            let pairs = (0..5).map(|n| paid(n, n, f64::from(type_id + 1 + n), 0));
            (type_id, pairs.collect())
        })
        .collect();
    interest.rescore(15, found, |_| true, NOW);
    let top = interest.top(15, NOW);
    assert_eq!(top.len(), TOP);
    assert_eq!(top[0].type_id, 149);
    assert_eq!(top[TOP - 1].type_id, 50);
    let best: Vec<i32> = top[0].pairs.iter().map(|paid| paid.from).collect();
    assert_eq!(best, [4, 3, 2]);
    // An item that was cut is not remembered, so a later scan that covers nothing brings it not back.
    interest.rescore(15, BTreeMap::new(), |_| false, NOW);
    assert_eq!(interest.top(15, NOW), top);
}

#[test]
fn an_older_item_falls_behind_a_newer_one_it_was_ahead_of() {
    let mut interest = Interest::default();
    let found = BTreeMap::from([(1, vec![paid(1, 1, 100.0, 14 * DAY)])]);
    interest.rescore(15, found, |_| true, NOW);
    let found = BTreeMap::from([(2, vec![paid(2, 2, 30.0, 0)])]);
    interest.rescore(15, found, covering(&[2]), NOW);
    let order: Vec<i32> = interest.top(15, NOW).iter().map(|it| it.type_id).collect();
    assert_eq!(order, [2, 1]);
}

fn write(dir: &Path, text: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(FILE), text).unwrap();
}

fn filled(dir: &Path) -> Interest {
    let mut interest = Interest::load(dir);
    interest.rescore(15, BTreeMap::from([(1, three(400.0))]), |_| true, NOW);
    interest
}

#[test]
fn what_is_saved_reads_back() {
    let dir = scratch_dir("interest_round_trip");
    let missing = Interest::load(&dir);
    assert_eq!(
        (missing.note.clone(), missing.top(15, NOW)),
        (None, Vec::new())
    );
    let interest = filled(&dir);
    assert!(interest.save().unwrap());
    let read = Interest::load(&dir);
    assert_eq!(read.note, None);
    assert_eq!(read.top(15, NOW), interest.top(15, NOW));
    let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
    assert!(text.contains("\"version\": 1"), "{text}");
    let files = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(files, 1, "no temporary file is left");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_damaged_or_older_file_gives_nothing_and_a_note_and_is_replaced() {
    let dir = scratch_dir("interest_damaged");
    for (text, says) in [
        ("", "damaged"),
        ("{", "damaged"),
        ("[]", "damaged"),
        (r#"{"version": 1}"#, "damaged"),
        (r#"{"version": 1, "classes": {"x": []}}"#, "damaged"),
        (r#"{"classes": {}}"#, "damaged"),
        (r#"{"version": 0, "classes": {}}"#, "older"),
    ] {
        write(&dir, text);
        let interest = filled(&dir);
        let note = interest.note.clone().unwrap_or_default();
        assert!(note.contains(says), "{text}: {note}");
        assert_eq!(interest.top(15, NOW).len(), 1, "{text}");
        assert!(interest.save().unwrap(), "{text}");
        assert_eq!(Interest::load(&dir).note, None, "{text}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_of_a_newer_version_is_left_as_it_is() {
    let dir = scratch_dir("interest_newer");
    let text = r#"{"version": 2, "classes": {"15": [{"type_id": 1, "kind": "new"}]}}"#;
    write(&dir, text);
    let interest = filled(&dir);
    assert!(interest.note.clone().unwrap().contains("newer"));
    assert!(!interest.save().unwrap());
    assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), text);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_that_cannot_be_read_is_left_as_it_is() {
    let dir = scratch_dir("interest_unreadable");
    std::fs::create_dir_all(dir.join(FILE)).unwrap();
    let interest = filled(&dir);
    assert!(interest.note.clone().unwrap().contains("cannot be read"));
    assert!(!interest.save().unwrap());
    assert!(dir.join(FILE).is_dir());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_that_cannot_be_written_is_an_error() {
    let dir = scratch_dir("interest_unwritable");
    let interest = filled(&dir);
    std::fs::create_dir_all(dir.join(FILE)).unwrap();
    assert!(interest.save().is_err());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pairs_without_a_profit_are_not_read() {
    let dir = scratch_dir("interest_invalid");
    write(
        &dir,
        r#"{"version": 1, "classes": {
            "15": [
                {"type_id": 1, "pairs": [{"from": 1, "to": 1, "from_system": 1, "to_system": 1, "structure": false,
                                          "per_jump": 0.0, "at": 5}]},
                {"type_id": 2, "pairs": [{"from": 1, "to": 1, "from_system": 1, "to_system": 1, "structure": false,
                                          "per_jump": -3.0, "at": 5},
                                         {"from": 2, "to": 2, "from_system": 2, "to_system": 2, "structure": false,
                                          "per_jump": 9.0, "at": 5}]}
            ],
            "9": [{"type_id": 3, "pairs": []}]
        }}"#,
    );
    let interest = Interest::load(&dir);
    assert_eq!(interest.note, None);
    assert_eq!(interest.types(15), BTreeSet::from([2]));
    assert_eq!(interest.top(15, NOW)[0].pairs.len(), 1);
    assert!(interest.types(9).is_empty());
    // What is not read is not written back either.
    assert!(interest.save().unwrap());
    let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
    assert!(!text.contains("\"9\"") && !text.contains("-3.0"), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}

fn books(keys: &[(i32, Side)]) -> BTreeSet<(i32, Side)> {
    keys.iter().copied().collect()
}

const EVERY: &[(i32, Side)] = &[
    (1, Side::Sell),
    (1, Side::Buy),
    (2, Side::Sell),
    (2, Side::Buy),
    (3, Side::Sell),
    (3, Side::Buy),
];

#[test]
fn each_item_is_fetched_where_it_was_bought_and_sold() {
    let items = [item(7, &[paid(1, 2, 5.0, 0), paid(3, 3, 1.0, 0)])];
    let refresh = plan(&items, false, &books(EVERY), |_, _| None);
    assert_eq!(
        refresh.listings,
        [
            (1, Side::Sell, 7),
            (2, Side::Buy, 7),
            (3, Side::Sell, 7),
            (3, Side::Buy, 7)
        ]
    );
    assert!(refresh.books.is_empty());
    assert_eq!(
        (refresh.items, refresh.elsewhere, refresh.requests()),
        (1, 0, 4)
    );
    // A bid filter that compares with the sell orders where it is sold asks for those too.
    let refresh = plan(&items, true, &books(EVERY), |_, _| None);
    assert!(refresh.listings.contains(&(2, Side::Sell, 7)));
    assert_eq!(refresh.listings.len(), 5, "region 3's sell orders once");
}

#[test]
fn only_the_books_that_may_be_fetched_are_asked_for() {
    let items = [
        item(7, &[paid(1, 2, 5.0, 0)]),
        item(8, &[paid(3, 3, 5.0, 0)]),
    ];
    let refresh = plan(&items, false, &books(&[(1, Side::Sell)]), |_, _| None);
    assert_eq!(refresh.listings, [(1, Side::Sell, 7)]);
    assert_eq!((refresh.items, refresh.elsewhere), (1, 1));
    let refresh = plan(&items, false, &BTreeSet::new(), |_, _| Some(1));
    assert!(refresh.is_empty());
    assert_eq!((refresh.items, refresh.elsewhere), (0, 2));
}

#[test]
fn a_whole_book_is_fetched_where_it_has_fewer_pages_than_listings() {
    let items: Vec<Item> = (1..=4)
        .map(|type_id| item(type_id, &[paid(1, 2, 5.0, 0)]))
        .collect();
    let pages = |pages: u32| move |region: i32, _| (region == 1).then_some(pages);
    let refresh = plan(&items, false, &books(EVERY), pages(3));
    assert_eq!(refresh.books, [(1, Side::Sell, 3)]);
    assert_eq!(refresh.listings.len(), 4, "region 2's pages are not known");
    assert!(refresh.listings.iter().all(|it| it.0 == 2));
    assert_eq!(refresh.requests(), 7);
    // A tie goes to the listings.
    let refresh = plan(&items, false, &books(EVERY), pages(4));
    assert!(refresh.books.is_empty());
    assert_eq!(refresh.requests(), 8);
}

fn memory() -> Arc<MemoryTextStore> {
    Arc::new(MemoryTextStore::default())
}

#[test]
fn what_is_kept_in_a_text_store_reads_back_under_the_file_name() {
    let store = memory();
    let missing = Interest::load_from(store.clone());
    assert_eq!(missing.note, None);
    assert!(missing.top(15, NOW).is_empty());
    let mut interest = Interest::load_from(store.clone());
    interest.rescore(15, BTreeMap::from([(1, three(400.0))]), |_| true, NOW);
    assert!(interest.save().unwrap());
    let text = store.get("interest.json").unwrap().unwrap();
    assert!(text.contains("\"version\": 1"), "{text}");
    let read = Interest::load_from(store);
    assert_eq!(read.note, None);
    assert_eq!(read.top(15, NOW), interest.top(15, NOW));
}

#[test]
fn a_damaged_text_in_a_store_gives_nothing_and_a_note_and_is_replaced() {
    for (text, says) in [
        ("", "damaged"),
        ("{", "damaged"),
        (r#"{"version": 0}"#, "older"),
    ] {
        let store = memory();
        store.set("interest.json", text).unwrap();
        let mut interest = Interest::load_from(store.clone());
        let note = interest.note.clone().unwrap_or_default();
        assert!(note.contains(says), "{text}: {note}");
        interest.rescore(15, BTreeMap::from([(1, three(400.0))]), |_| true, NOW);
        assert!(interest.save().unwrap(), "{text}");
        assert_eq!(Interest::load_from(store).note, None, "{text}");
    }
}

#[test]
fn a_text_of_a_newer_version_in_a_store_is_left_as_it_is() {
    let store = memory();
    let text = r#"{"version": 2, "classes": {}}"#;
    store.set("interest.json", text).unwrap();
    let interest = Interest::load_from(store.clone());
    assert!(interest.note.clone().unwrap().contains("newer"));
    assert!(!interest.save().unwrap());
    assert_eq!(store.get("interest.json").unwrap().as_deref(), Some(text));
}

#[test]
fn a_full_store_is_an_error_and_keeps_the_text_it_had() {
    let mut interest = Interest::load_from(memory());
    interest.rescore(15, BTreeMap::from([(1, three(400.0))]), |_| true, NOW);
    // Room for one item, as measured by saving it.
    let size = serde_json::to_string_pretty(&Stored {
        version: VERSION,
        classes: interest.classes.clone(),
    })
    .unwrap()
    .len();
    let store = Arc::new(MemoryTextStore::with_quota(size + 10));
    interest.store = Some(store.clone());
    assert!(interest.save().unwrap(), "fits");
    let kept = store.get("interest.json").unwrap();
    for type_id in 2..40 {
        interest.rescore(
            15,
            BTreeMap::from([(type_id, three(400.0))]),
            |_| false,
            NOW,
        );
    }
    let error = interest.save().unwrap_err();
    assert!(error.to_string().contains("full"), "{error}");
    assert_eq!(store.get("interest.json").unwrap(), kept);
}
