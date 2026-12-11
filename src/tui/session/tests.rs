use super::*;
use crate::deals::{Deal, Spot};
use crate::esi::cache::scratch_dir;
use crate::esi::markets::Side;
use crate::esi::test_market::{TAKEN, TestMarket, order, statics, traded_statics};
use crate::favorites::{Favorite, Favorites};
use crate::graph::tests::named_world;
use crate::interest::{Interest, Paid};
use crate::market::fetch::Progress;
use crate::options::Field;
use crate::presets;
use crate::static_data::StaticData;
use crate::text_store::FileStore;
use crate::tui::app::{Listing, Overlay};
use crate::tui::keys::KeyCode;
use crate::tui::test_support::{clipboard, control, key, letter};
use crate::tui::{act, order};
use crate::{EsiClient, EsiConfig};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::mpsc;

/// The view without a terminal, on a market of its own.
struct View {
    app: App,
    session: Session,
    receiver: UnboundedReceiver<Message>,
    market: TestMarket,
    dir: PathBuf,
    /// Every step that was reported.
    steps: Vec<Step>,
    /// What was written to the terminal beside the frames.
    out: Vec<u8>,
}

impl View {
    async fn new(name: &str) -> Self {
        Self::with_statics(name, statics()).await
    }

    async fn with_statics(name: &str, statics: StaticData) -> Self {
        Self::with_logins(name, statics, |_, _| crate::engine::Logins::None).await
    }

    /// The same, reading the assets of the characters `logins` makes.
    async fn with_logins(
        name: &str,
        statics: StaticData,
        logins: impl FnOnce(&TestMarket, &std::path::Path) -> crate::engine::Logins,
    ) -> Self {
        let dir = scratch_dir(&format!("session_{name}"));
        let market = TestMarket::start().await;
        let (sender, receiver) = mpsc::unbounded_channel();
        let client = EsiClient::new(EsiConfig {
            base_url: market.server.base.clone(),
            cache_dir: Some(dir.join("cache")),
            // A server error or a dropped connection is sent again once, at once.
            retries: 1,
            bearer_https_only: false,
            ..EsiConfig::default()
        });
        let logins = logins(&market, &dir);
        let engine = Engine::new(statics, Arc::new(client), &dir.join("data")).with_logins(logins);
        let engine = Arc::new(engine);
        Self {
            app: App::new(Settings::default()),
            session: Session::new(engine, dir.join("config"), sender),
            receiver,
            market,
            dir,
            steps: Vec::new(),
            out: Vec::new(),
        }
    }

    fn press(&mut self, code: KeyCode) {
        let action = self.app.on_key(key(code));
        act(&mut self.out, &mut self.app, &mut self.session, action);
    }

    fn type_text(&mut self, text: &str) {
        for it in text.chars() {
            let action = self.app.on_key(letter(it));
            self.session.perform(&mut self.app, action);
        }
    }

    /// Types into a field of the open form.
    fn fill(&mut self, field: Field, text: &str) {
        let form = self.app.form.as_mut().expect("a form is open");
        form.focus = field;
        form.clear();
        self.type_text(text);
    }

    /// Takes in what jobs report until `done`.
    async fn until(&mut self, done: impl Fn(&App) -> bool) {
        for _ in 0..2000 {
            self.session.receive(&mut self.app, &mut self.receiver);
            self.steps.extend(self.app.scan.step.clone());
            if done(&self.app) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("it took too long: {:?} {:?}", self.app.job, self.app.status);
    }

    async fn idle(&mut self) {
        self.until(|app| app.job.is_none()).await;
    }

    /// Takes in what jobs report until the fetch of station names, which runs beside them, is
    /// done. Until then a favorite and the statuses made from it say its stations by system and
    /// ID, and later by name, so what a test reads of them depends on which came first.
    async fn named(&mut self) {
        for _ in 0..2000 {
            self.session.receive(&mut self.app, &mut self.receiver);
            if !self.session.naming {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("the names took too long: {:?}", self.app.status);
    }

    /// A view with the deals from system 1 to system 4 on screen.
    async fn with_deals(name: &str) -> Self {
        Self::with_deals_in(Self::new(name).await).await
    }

    /// The same for a view made already.
    async fn with_deals_in(mut view: Self) -> Self {
        view.fill(Field::From, "S1");
        view.fill(Field::To, "S4");
        view.fill(Field::Cargo, "1000");
        view.fill(Field::MinProfit, "0");
        view.press(KeyCode::Enter);
        view.idle().await;
        // The names of the stations come after the deals.
        view.until(|app| {
            app.selected_row()
                .is_some_and(|it| it.from.starts_with("Station"))
        })
        .await;
        view
    }

    fn requests(&self) -> usize {
        self.market.server.requests().len()
    }

    fn status(&self) -> String {
        self.app.status.clone().unwrap_or_default().0
    }

    fn saved(&self) -> Settings {
        saved::load(&self.dir.join("config"), &statics()).settings
    }
}

impl Drop for View {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn nothing_runs_while_a_field_is_wrong() {
    let mut view = View::new("wrong").await;
    view.fill(Field::From, "Nowhere");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, None);
    let form = view.app.form.as_ref().unwrap();
    assert!(form.mistake(Field::From).is_some());
    assert!(form.mistake(Field::Cargo).is_some());
    assert_eq!(view.requests(), 0);
    assert_eq!(view.app.settings, Settings::default());
    assert!(!view.dir.join("config").exists(), "and nothing is kept");
}

#[tokio::test]
async fn filters_that_allow_nothing_say_so_on_the_form() {
    let mut view = View::new("nothing").await;
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1k");
    view.fill(Field::MaxJumps, "1");
    view.press(KeyCode::Enter);
    let note = view.app.form.as_ref().unwrap().note.clone();
    assert!(note.unwrap().contains("Widen"));
    assert_eq!((view.app.job, view.requests()), (None, 0));
}

#[tokio::test]
async fn filters_are_scanned_searched_kept_and_shown_with_their_names() {
    let mut view = View::new("scan").await;
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Scan));
    assert!(view.app.form.is_none());
    assert_eq!(view.app.scan.title, "Scanning 2 region books");
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.deal.profit, 100_000.0f64.min(80.0 * 8.5 + 40.0 * 3.875));
    assert_eq!(row.items, ["T1", "T2"]);
    let route: Vec<_> = row.route.iter().map(|it| (it.0.as_str(), it.1)).collect();
    assert_eq!(route, [("S1", 9), ("S2", 9), ("S3", 7), ("S4", 6)]);
    assert_eq!(row.lowest_security(), Some(6));
    let results = view.app.results.as_ref().unwrap();
    assert_eq!(results.taken, Some((TAKEN, TAKEN)));
    assert_eq!((results.books, results.failed_books), (2, 0));
    assert!(results.warnings.is_empty());
    assert!(view.status().contains("1 filled"), "{}", view.status());
    assert_eq!(view.saved().get(Field::From), Some("S1"));
    view.until(|app| app.selected_row().unwrap().from == "Station 60000001")
        .await;
    assert_eq!(view.app.selected_row().unwrap().to, "Station 60000004");
    assert_eq!(view.app.scan.pages, (0, 0));
    assert!(matches!(view.app.scan.plan, Some(Progress::Planned { .. })));
    assert!(view.steps.contains(&Step::Grouping));
    assert_eq!(view.session.orders_budget().unwrap().remaining, 11_000);
}

#[tokio::test]
async fn names_that_fail_are_a_warning_and_the_deals_stay() {
    let mut view = View::new("names").await;
    view.market
        .change(|state| state.refused.push("/universe/names"));
    view.fill(Field::From, "S1");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.until(|app| {
        app.results
            .as_ref()
            .is_some_and(|it| !it.warnings.is_empty())
    })
    .await;
    let results = view.app.results.as_ref().unwrap();
    assert!(results.warnings[0].contains("station names"));
    assert_eq!(results.rows[0].from, "S1 (station 60000001)");
}

#[tokio::test]
async fn averages_that_fail_are_a_warning() {
    let mut view = View::new("averages").await;
    view.market
        .change(|state| state.refused.push("/markets/prices"));
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    let warnings = &view.app.results.as_ref().unwrap().warnings;
    assert!(warnings[0].contains("cannot be flagged"), "{warnings:?}");
}

#[tokio::test]
async fn a_failed_book_is_a_warning_and_counted() {
    let mut view = View::new("failed").await;
    view.market
        .change(|state| state.refused.push("/markets/2/orders/?order_type=buy"));
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.press(KeyCode::Enter);
    view.idle().await;
    let results = view.app.results.as_ref().unwrap();
    assert!(results.rows.is_empty());
    assert_eq!((results.books, results.failed_books), (2, 1));
    assert!(results.warnings[0].contains("R2 buy orders are incomplete"));
}

#[tokio::test]
async fn a_mixed_book_is_a_warning() {
    let mut view = View::new("mixed").await;
    view.market.change(|state| state.mixed.push("/markets/2/"));
    view.fill(Field::Cargo, "1000");
    view.press(KeyCode::Enter);
    view.idle().await;
    let warnings = &view.app.results.as_ref().unwrap().warnings;
    assert!(warnings.iter().any(|it| it.contains("different snapshots")));
    assert!(!view.app.scan.again.is_empty(), "and it was fetched again");
}

#[tokio::test]
async fn a_scan_that_fetches_nothing_goes_back_to_the_form_with_why() {
    let mut view = View::new("all_failed").await;
    view.market.change(|state| state.refused.push("/orders/"));
    view.fill(Field::From, "S1");
    view.fill(Field::Cargo, "1000");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.results.is_none());
    let form = view.app.form.as_ref().unwrap();
    assert!(form.note.as_ref().unwrap().contains("refused"));
    assert_eq!(form.text(Field::From), "S1");
}

#[tokio::test]
async fn a_rescan_that_fails_leaves_the_deals_and_their_orders() {
    let mut view = View::with_deals("rescan_failed").await;
    view.market.change(|state| state.refused.push("/orders/"));
    view.press(KeyCode::Char('u'));
    view.idle().await;
    assert!(view.status().contains("Nothing could be fetched"));
    assert!(view.app.selected_row().is_some());
    view.press(KeyCode::Char('s'));
    view.idle().await;
    assert!(view.app.selected_row().is_some(), "still in memory");
}

#[tokio::test]
async fn a_rescan_fetches_the_orders_again() {
    let mut view = View::with_deals("rescan").await;
    let before = view.requests();
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[3].1.price = 30.0;
    });
    view.press(KeyCode::Char('u'));
    assert_eq!(view.app.job, Some(Job::Scan));
    view.idle().await;
    let orders = view.market.targets(before);
    let orders = orders.iter().filter(|it| it.contains("/orders/"));
    assert_eq!(orders.count(), 2);
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.deal.lines[0].lowest_bid, 30.0);
    assert_eq!(row.deal.as_of, Some(TAKEN + 300));
    view.press(KeyCode::Char('s'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.deal.lines[0].lowest_bid, 30.0, "and kept");
}

#[tokio::test]
async fn a_sort_and_the_flag_toggle_search_in_memory() {
    let mut view = View::with_deals("sort").await;
    let before = view.requests();
    view.press(KeyCode::Char('s'));
    view.idle().await;
    let options = view.app.results.as_ref().unwrap().options.clone();
    assert_eq!(options.params.sort, crate::deals::SortKey::Profit);
    view.press(KeyCode::Char('F'));
    view.idle().await;
    let results = view.app.results.as_ref().unwrap();
    assert!(results.options.params.hide_flagged);
    assert_eq!(results.rows.len(), 0, "each item has a single buy order");
    assert_eq!(view.requests(), before);
    assert!(view.status().contains("Nothing was fetched"));
    let saved = view.saved();
    assert_eq!(saved.get(Field::Sort), Some("profit"));
    assert!(saved.has(Field::HideFlagged));
}

#[tokio::test]
async fn the_npc_flag_searches_in_memory_and_is_saved() {
    // The corporation that owns the stations demands items 1 to 3, so the bid for item 1 of 365 days
    // is an NPC's.
    let statics = traded_statics(&[1, 2, 3], &[1, 2, 3]);
    let view = View::with_statics("npc", statics).await;
    view.market.change(|state| {
        let bid = state
            .orders
            .iter_mut()
            .find(|(_, order)| order.order_id == 21);
        bid.unwrap().1.duration = 365;
    });
    let mut view = View::with_deals_in(view).await;
    let types = |view: &View| -> Vec<i32> {
        let deal = &view.app.selected_row().unwrap().deal;
        deal.lines.iter().map(|line| line.type_id).collect()
    };
    assert_eq!(types(&view), [2], "the NPC's bid is left out by default");
    assert!(!view.saved().has(Field::IncludeNpcOrders));
    let before = view.requests();
    view.press(KeyCode::Char('v'));
    {
        let form = view.app.form.as_mut().unwrap();
        form.focus = Field::IncludeNpcOrders;
    }
    view.type_text(" ");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search), "not a scan");
    view.idle().await;
    assert!(
        view.app
            .results
            .as_ref()
            .unwrap()
            .options
            .params
            .include_npc
    );
    assert_eq!(types(&view), [1, 2]);
    assert_eq!(view.requests(), before, "nothing was fetched");
    assert!(view.saved().has(Field::IncludeNpcOrders));
    view.press(KeyCode::Char('v'));
    view.app.form.as_mut().unwrap().focus = Field::IncludeNpcOrders;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search));
    view.idle().await;
    assert_eq!(types(&view), [2]);
    assert_eq!(view.requests(), before);
    assert!(!view.saved().has(Field::IncludeNpcOrders));
}

#[tokio::test]
async fn limits_for_the_same_places_search_in_memory_and_other_places_are_scanned() {
    let mut view = View::with_deals("limits").await;
    let before = view.requests();
    view.press(KeyCode::Char('f'));
    view.fill(Field::Budget, "100");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search));
    view.idle().await;
    assert!(view.app.selected_row().unwrap().deal.cost <= 100.0);
    assert_eq!(view.requests(), before);
    view.press(KeyCode::Char('f'));
    view.fill(Field::To, "S2");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Scan));
    view.idle().await;
    assert_eq!(view.app.selected_row().unwrap().to_system, "S2");
}

/// Puts a contract of region 1 at the station of system 1 on the test market: one unit of item 2
/// for 5, which that system sells at 10 and system 4 buys at 15.
fn put_contract(view: &View, id: i64, title: &str) {
    let issued = unix_now() - 100;
    view.market.change(|state| {
        let mut contract = crate::esi::test_market::contract_json(id, 60_000_001, 5.0, issued);
        contract["title"] = title.into();
        state.contracts.push((1, contract));
        let items = crate::esi::test_market::items_json(&[(2, 1)]);
        state.items.insert(id, items);
    });
}

#[tokio::test]
async fn the_contracts_flag_of_the_form_scans_with_contracts_and_the_scan_reports_them() {
    let mut view = View::new("contracts_flag").await;
    put_contract(&view, 7, "Cheap\u{1b}[2J");
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    // Only a space turns it on, and it is off until then.
    view.app.form.as_mut().unwrap().focus = Field::Contracts;
    assert!(!view.app.form.as_ref().unwrap().is_on(Field::Contracts));
    view.type_text(" ");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.saved().has(Field::Contracts), "kept for the next run");
    let results = view.app.results.as_ref().unwrap();
    assert!(results.options.query.contracts);
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.deal.lots.len(), 1);
    assert_eq!(row.deal.lots[0].contract_id, 7);
    assert_eq!(row.lot_items, [["T2"]]);
    // The item request was answered, and the counts are in the log.
    assert_eq!(view.app.scan.contracts, Some((1, 1)));
    let log: Vec<&String> = view.app.log.iter().collect();
    let counts = log.iter().find(|line| line.starts_with("Contracts: "));
    let counts = counts.unwrap_or_else(|| panic!("{log:?}"));
    assert!(
        counts.contains("1 item exchanges listed, 1 kept"),
        "{counts}"
    );
    assert!(
        counts.contains("items asked for 1, 0 gone, 0 failed"),
        "{counts}"
    );
    assert!(counts.ends_with("0 left for later scans"), "{counts}");
    // Another scan of the same places without the flag finds none.
    view.press(KeyCode::Char('f'));
    view.app.form.as_mut().unwrap().focus = Field::Contracts;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.selected_row().unwrap().deal.lots.is_empty());
    assert!(!view.saved().has(Field::Contracts));
}

#[tokio::test]
async fn the_market_flag_of_the_form_searches_in_memory_and_leaves_the_contracts_the_only_source() {
    let mut view = View::new("market_flag").await;
    put_contract(&view, 7, "Cheap");
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    // The market is on until it is turned off, and contracts until they are turned on.
    view.app.form.as_mut().unwrap().focus = Field::Contracts;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(!view.saved().has(Field::Market), "on, and nothing is kept");
    let row = view.app.selected_row().unwrap();
    assert!(!row.deal.lines.is_empty() && row.deal.lots.len() == 1);
    // The names of the stations are fetched after the deals.
    view.named().await;
    let before = view.requests();
    view.press(KeyCode::Char('f'));
    let form = view.app.form.as_mut().unwrap();
    assert!(form.is_on(Field::Market));
    form.focus = Field::Market;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search), "not a scan");
    view.idle().await;
    assert_eq!(view.requests(), before, "nothing was fetched");
    assert!(view.saved().has(Field::Market), "kept for the next run");
    let results = view.app.results.as_ref().unwrap();
    assert!(!results.options.params.market && results.options.query.contracts);
    let row = view.app.selected_row().unwrap();
    assert!(row.deal.lines.is_empty(), "no market line");
    assert_eq!(row.deal.lots.len(), 1, "the contract is bought");
    // Turned on again, the market's goods are back, in memory too.
    view.press(KeyCode::Char('f'));
    view.app.form.as_mut().unwrap().focus = Field::Market;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(view.requests(), before);
    assert!(!view.app.selected_row().unwrap().deal.lines.is_empty());
    assert!(!view.saved().has(Field::Market));
}

#[tokio::test]
async fn with_no_source_on_a_scan_sends_nothing_and_says_so_and_a_search_in_memory_finds_none() {
    let mut view = View::new("no_source").await;
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.app.form.as_mut().unwrap().focus = Field::Market;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, None);
    let form = view.app.form.as_ref().unwrap();
    let note = form.note.as_deref().unwrap_or_default();
    assert!(note.starts_with("no source is on"), "{note}");
    assert_eq!(view.requests(), 0, "the server was not asked");
    assert!(!view.dir.join("config").exists(), "and nothing is kept");
    // What is in memory answers with no deal and the same words.
    let mut view = View::with_deals("no_source_memory").await;
    let before = view.requests();
    view.press(KeyCode::Char('f'));
    view.app.form.as_mut().unwrap().focus = Field::Market;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search));
    view.idle().await;
    assert_eq!(view.requests(), before);
    assert!(view.app.results.as_ref().unwrap().rows.is_empty());
    assert!(
        view.status().contains("No source is on"),
        "{}",
        view.status()
    );
    // Other places with no source are a scan, which is refused as the first was.
    view.press(KeyCode::Char('f'));
    view.fill(Field::To, "S2");
    view.press(KeyCode::Enter);
    assert!(view.app.job.is_none());
    let note = view.app.form.as_ref().and_then(|form| form.note.clone());
    assert!(note.unwrap().starts_with("no source is on"));
    assert_eq!(view.requests(), before);
}

#[tokio::test]
async fn failed_contract_pages_and_stopped_item_requests_are_warnings_of_the_search() {
    let view = View::with_deals("contracts_warn").await;
    let loaded = view.session.data.clone().unwrap();
    let results = view.app.results.as_ref().unwrap();
    assert!(results.warnings.is_empty(), "{:?}", results.warnings);
    let scan = crate::market::contracts::ContractScan {
        failed_pages: 2,
        stopped: true,
        waiting: 40,
        ..Default::default()
    };
    loaded.write().unwrap().contracts = Some(scan);
    let engine = &view.session.engine;
    let (settings, options) = (results.settings.clone(), results.options.clone());
    let names = engine.names.lock().unwrap();
    let held = loaded.read().unwrap();
    let found = Results::find(engine, &held, &names, &settings, &options, TAKEN);
    assert_eq!(found.warnings.len(), 2, "{:?}", found.warnings);
    assert!(found.warnings[0].starts_with("2 pages of contracts failed"));
    assert!(
        found.warnings[1].contains("stopped"),
        "{:?}",
        found.warnings
    );
    assert!(found.warnings[1].contains("40 contracts wait"));
}

#[tokio::test]
async fn assets_off_are_answered_from_memory_and_on_only_where_the_scan_read_them() {
    let view = View::with_deals("assets_memory").await;
    let mut options = view.app.results.as_ref().unwrap().options.clone();
    let held = |options: &Options| view.session.in_memory(options).is_some();
    assert!(held(&options));
    // The scan read no assets: a search with them scans again.
    options.query.assets = true;
    options.params.assets = true;
    assert!(!held(&options));
    // One that read them answers with them, and without them.
    let data = view.session.data.clone().unwrap();
    {
        let mut data = data.write().unwrap();
        data.query.assets = true;
        data.assets = Some(crate::engine::AssetScan::default());
    }
    assert!(held(&options));
    options.query.assets = false;
    options.params.assets = false;
    assert!(held(&options));
}

#[tokio::test]
async fn the_contract_count_matters_to_memory_only_with_contracts() {
    let mut view = View::with_deals("contracts_count").await;
    let mut options = view.app.results.as_ref().unwrap().options.clone();
    options.query.contracts = true;
    options.params.limits.budget = 1000.0;
    let plan = view.session.plan(&options).unwrap();
    view.session
        .scan(&mut view.app, options.clone(), plan, Freshness::Cached);
    view.idle().await;
    let held = |options: &Options| view.session.in_memory(options).is_some();
    assert!(held(&options));
    options.query.contract_scan_count = 501;
    assert!(!held(&options), "more contracts' items are to be asked for");
    // Without contracts the count asks for nothing, and what is held answers.
    let data = view.session.data.clone().unwrap();
    data.write().unwrap().query.contracts = false;
    options.query.contracts = false;
    assert!(held(&options));
}

#[tokio::test]
async fn with_contracts_a_budget_above_the_scans_is_not_answered_from_memory() {
    let mut view = View::with_deals("contracts_budget").await;
    let mut options = view.app.results.as_ref().unwrap().options.clone();
    options.query.contracts = true;
    options.params.limits.budget = 1000.0;
    assert!(
        view.session.in_memory(&options).is_none(),
        "scanned without"
    );
    let plan = view.session.plan(&options).unwrap();
    view.session
        .scan(&mut view.app, options.clone(), plan, Freshness::Cached);
    view.idle().await;
    let within = |budget: f64| {
        let mut options = options.clone();
        options.params.limits.budget = budget;
        view.session.in_memory(&options).is_some()
    };
    assert!(within(1000.0));
    assert!(
        within(500.0),
        "a lower budget leaves out more, which a search does"
    );
    assert!(
        !within(1000.5),
        "a contract dearer than 1000 had no items asked for"
    );
    // Without contracts the budget does not matter.
    let data = view.session.data.clone().unwrap();
    data.write().unwrap().query.contracts = false;
    options.query.contracts = false;
    options.params.limits.budget = 5000.0;
    assert!(view.session.in_memory(&options).is_some());
}

/// Puts contracts with IDs `ids` in region 1 at the station of system 1, as `put_contract` does,
/// the higher issued later, each for `price`.
fn put_contracts(view: &View, ids: std::ops::RangeInclusive<i64>, price: f64) {
    let now = unix_now();
    view.market.change(|state| {
        for id in ids {
            let issued = now - 10_000 + id;
            let contract = crate::esi::test_market::contract_json(id, 60_000_001, price, issued);
            state.contracts.push((1, contract));
            let items = crate::esi::test_market::items_json(&[(2, 1)]);
            state.items.insert(id, items);
        }
    });
}

/// The contracts whose items were asked for, in the order the requests came.
fn items_asked(view: &View) -> Vec<i64> {
    let targets = view.market.targets(0);
    let asked = targets.iter().filter_map(|target| {
        let rest = target.strip_prefix("/contracts/public/items/")?;
        rest.split('/').next()?.parse().ok()
    });
    asked.collect()
}

/// A view that has scanned system 1 to system 4 with contracts, asking the items of one a scan.
async fn with_contracts_scanned(name: &str, budget: &str) -> View {
    let mut view = View::new(name).await;
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.fill(Field::Budget, budget);
    view.fill(Field::ContractScanCount, "1");
    view.app.form.as_mut().unwrap().focus = Field::Contracts;
    view.type_text(" ");
    view
}

impl View {
    /// Takes in what jobs report until `done` says so of the view.
    async fn until_seen(&mut self, done: impl Fn(&View) -> bool) {
        for _ in 0..2000 {
            self.session.receive(&mut self.app, &mut self.receiver);
            if done(self) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!(
            "it took too long: {:?} {:?}",
            self.app.job, self.app.background
        );
    }
}

/// Takes in what jobs report until the fetch between scans has nothing left to ask for.
async fn until_all_are_fetched(view: &mut View) {
    view.until(|app| {
        (app.background.as_deref()).is_some_and(|line| line.contains("none left to fetch"))
    })
    .await;
}

#[tokio::test]
async fn with_contracts_the_view_fetches_the_items_left_between_scans_and_a_scan_asks_for_none() {
    let mut view = with_contracts_scanned("background_view", "1000").await;
    put_contracts(&view, 1..=8, 5.0);
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(
        items_asked(&view),
        [8],
        "the scan asked for the newest only"
    );
    until_all_are_fetched(&mut view).await;
    // The others, once each. The first chunk holds all 7, in 4 at a time: no fixed order.
    let mut asked = items_asked(&view);
    assert_eq!(asked[0], 8);
    asked.sort_unstable();
    assert_eq!(asked, (1..=8).collect::<Vec<_>>());
    // The head line says where it stands, and the log has what it found and when it was done.
    let line = view.app.background.clone().unwrap();
    assert!(
        line.starts_with("Contract items: none left to fetch"),
        "{line}"
    );
    let log: Vec<&String> = view.app.log.iter().collect();
    let listed = log
        .iter()
        .find(|line| line.starts_with("Contracts in the background: "));
    let listed = listed.unwrap_or_else(|| panic!("{log:?}"));
    assert!(
        listed.contains("8 kept by the last scan's rules, 7 without items known"),
        "{listed}"
    );
    // A scan asks for none of them, and what it finds is searched.
    let before = items_asked(&view).len();
    view.press(KeyCode::Char('u'));
    view.idle().await;
    assert_eq!(items_asked(&view).len(), before);
    let log: Vec<&String> = view.app.log.iter().collect();
    let counts = log
        .iter()
        .rev()
        .find(|line| line.starts_with("Contracts: "));
    let counts = counts.unwrap_or_else(|| panic!("{log:?}"));
    assert!(
        counts.contains("8 kept by the rules, 8 with items known before; items asked for 0"),
        "{counts}"
    );
}

#[tokio::test]
async fn nothing_is_asked_for_while_a_scan_runs_and_the_fetch_goes_on_after_it() {
    let mut view = with_contracts_scanned("background_pause", "1000").await;
    put_contracts(&view, 1..=100, 5.0);
    // Slow answers, so that the fetch is partway through its first chunk of 40 when `u` is pressed.
    view.market
        .change(|state| state.delay = Duration::from_millis(40));
    view.press(KeyCode::Enter);
    view.idle().await;
    view.until_seen(|view| items_asked(view).len() > 4).await;
    assert!(view.app.job.is_none());
    let before = items_asked(&view).len();
    view.press(KeyCode::Char('u'));
    assert!(view.app.job.is_some());
    // The scan asks for one contract itself. The fetch asks for none while the job runs, but
    // requests it had sent (4 at most) may reach the server after the count above. Left running,
    // it would ask for about 4 every 40 ms of the scan, some 30.
    view.idle().await;
    let during = items_asked(&view).len() - before;
    let most = crate::market::contracts::ITEMS_AT_ONCE + 1;
    assert!(during <= most, "{during} asked for while the scan ran");
    // After it the fetch goes on, and finishes.
    let after_scan = items_asked(&view).len();
    view.market.change(|state| state.delay = Duration::ZERO);
    view.until_seen(|view| items_asked(view).len() > after_scan)
        .await;
    until_all_are_fetched(&mut view).await;
    // Every contract was asked for. A request in flight when the scan started was dropped with
    // the fetch, and its answer lost, so those (4 at most) and the scan's own are asked for twice.
    let mut asked = items_asked(&view);
    asked.sort_unstable();
    let mut once = asked.clone();
    once.dedup();
    assert_eq!(once, (1..=100).collect::<Vec<_>>());
    let twice = asked.len() - once.len();
    assert!(
        twice <= crate::market::contracts::ITEMS_AT_ONCE + 1,
        "{twice} asked for twice: {asked:?}"
    );
}

#[tokio::test]
async fn the_fetch_follows_the_rules_of_the_last_scan_and_not_the_forms_unapplied_fields() {
    let mut view = with_contracts_scanned("background_rules", "20").await;
    put_contracts(&view, 1..=5, 5.0);
    // Dearer than the scan's budget of 20, and not in the budget the form will say.
    put_contracts(&view, 50..=50, 50.0);
    view.press(KeyCode::Enter);
    view.idle().await;
    // The form is open with a higher budget that is not applied.
    view.press(KeyCode::Char('f'));
    view.fill(Field::Budget, "1000");
    until_all_are_fetched(&mut view).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut asked = items_asked(&view);
    asked.sort_unstable();
    assert_eq!(asked, [1, 2, 3, 4, 5], "not 50");
    // Applied, the budget is that of the next scan, which asks for it.
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(items_asked(&view).contains(&50));
}

#[tokio::test]
async fn nothing_is_fetched_before_a_scan_or_without_contracts() {
    // The filters screen at start, with contracts on and not applied.
    let mut view = with_contracts_scanned("background_start", "1000").await;
    put_contracts(&view, 1..=5, 5.0);
    for _ in 0..40 {
        view.session.receive(&mut view.app, &mut view.receiver);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(view.requests(), 0);
    // A scan without contracts leaves none to fetch.
    view.app.form.as_mut().unwrap().focus = Field::Contracts;
    view.type_text(" ");
    assert!(!view.app.form.as_ref().unwrap().is_on(Field::Contracts));
    view.press(KeyCode::Enter);
    view.idle().await;
    for _ in 0..40 {
        view.session.receive(&mut view.app, &mut view.receiver);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let targets = view.market.targets(0);
    assert!(
        !targets.iter().any(|target| target.contains("contracts")),
        "{targets:?}"
    );
    assert_eq!(view.app.background, None);
}

#[tokio::test]
async fn a_fetch_that_stopped_waits_for_the_next_scan() {
    let mut view = with_contracts_scanned("background_stopped", "1000").await;
    put_contracts(&view, 1..=20, 5.0);
    // The scan's one item request fails, which stops nothing; the fetch's first two do.
    view.market
        .change(|state| state.down.push(("/contracts/public/items/", 502)));
    view.press(KeyCode::Enter);
    view.idle().await;
    view.until(|app| {
        (app.background.as_deref()).is_some_and(|line| line.starts_with("Contract items: stopped"))
    })
    .await;
    let line = view.app.background.clone().unwrap();
    assert!(line.contains("2 server errors in a row"), "{line}");
    assert!(line.ends_with("A scan starts it again"), "{line}");
    // It is not started again by the next frames, nor by a search of what is in memory.
    let asked = items_asked(&view).len();
    for _ in 0..40 {
        view.session.receive(&mut view.app, &mut view.receiver);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(items_asked(&view).len(), asked);
    // A scan starts it, once ESI answers again.
    view.market.change(|state| state.down.clear());
    view.press(KeyCode::Char('u'));
    view.idle().await;
    until_all_are_fetched(&mut view).await;
}

/// The IDs of the contracts bought in the deals on screen, in order.
fn lots_on_screen(view: &View) -> Vec<i64> {
    let rows = &view.app.results.as_ref().unwrap().rows;
    let mut ids: Vec<i64> = rows
        .iter()
        .flat_map(|row| row.deal.lots.iter().map(|lot| lot.contract_id))
        .collect();
    ids.sort_unstable();
    ids
}

/// The IDs of the contracts in the data of the scan on screen.
fn contracts_in_data(view: &View) -> Vec<i64> {
    let data = view.session.data.as_ref().unwrap().read().unwrap();
    let mut ids: Vec<i64> = data
        .snapshot
        .contracts
        .values()
        .flatten()
        .map(|open| open.contract.contract_id)
        .collect();
    ids.sort_unstable();
    ids
}

#[tokio::test]
async fn a_adds_the_contracts_the_fetch_found_and_searches_again_in_memory_asking_esi_for_nothing()
{
    let mut view = with_contracts_scanned("background_add", "1000").await;
    put_contracts(&view, 1..=8, 5.0);
    // Contract 3 is gone: ESI answers 404.
    view.market.change(|state| {
        state.items.remove(&3);
    });
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(contracts_in_data(&view), [8]);
    assert_eq!(lots_on_screen(&view), [8]);
    until_all_are_fetched(&mut view).await;
    // 7 were asked for; the gone one is not counted, nor the scan's own. The list has not changed.
    view.until(|app| app.found == 6).await;
    assert_eq!(lots_on_screen(&view), [8]);
    assert_eq!(view.app.job, None);

    let before = view.requests();
    view.press(KeyCode::Char('a'));
    assert_eq!(view.app.job, Some(Job::Search));
    assert_eq!(view.app.found, 0, "the count starts again");
    view.idle().await;
    assert_eq!(view.requests(), before, "ESI was asked for nothing");
    assert_eq!(contracts_in_data(&view), [1, 2, 4, 5, 6, 7, 8]);
    assert_eq!(lots_on_screen(&view), [1, 2, 4, 5, 6, 7, 8]);
    assert!(
        view.status()
            .contains("Added 6 contracts found in the background"),
        "{}",
        view.status()
    );
    let said = |text: &str| view.app.log.iter().any(|line| line == text);
    assert!(said("Added 6 contracts found in the background"));
    // The scan's own line in the log is as it was.
    let scan_line = |line: &&String| line.starts_with("Contracts: ");
    let scan_line = view.app.log.iter().find(scan_line).unwrap();
    assert!(scan_line.contains("items asked for 1"), "{scan_line}");

    // None are left to add: `a` says so and changes nothing.
    let listed = lots_on_screen(&view);
    view.press(KeyCode::Char('a'));
    assert_eq!(view.app.job, None);
    assert!(view.app.status.as_ref().unwrap().1, "a complaint");
    assert!(
        view.status()
            .contains("No contracts found in the background"),
        "{}",
        view.status()
    );
    assert_eq!(lots_on_screen(&view), listed);
    assert_eq!(contracts_in_data(&view), [1, 2, 4, 5, 6, 7, 8]);
    assert_eq!(view.app.found, 0);
}

#[tokio::test]
async fn a_with_none_found_says_so_and_changes_nothing() {
    let mut view = with_contracts_scanned("background_none", "1000").await;
    put_contracts(&view, 1..=1, 5.0);
    view.press(KeyCode::Enter);
    view.idle().await;
    let data = view.session.data.clone().unwrap();
    view.press(KeyCode::Char('a'));
    assert_eq!(view.app.job, None);
    assert!(
        view.status().contains("No contracts found"),
        "{}",
        view.status()
    );
    assert!(Arc::ptr_eq(&data, view.session.data.as_ref().unwrap()));
    assert_eq!(lots_on_screen(&view), [1]);
}

#[tokio::test]
async fn a_new_scan_starts_the_count_again() {
    let mut view = with_contracts_scanned("background_again", "1000").await;
    put_contracts(&view, 1..=8, 5.0);
    view.press(KeyCode::Enter);
    view.idle().await;
    view.until(|app| app.found == 7).await;
    view.press(KeyCode::Char('u'));
    view.idle().await;
    // The scan includes what was known, so the fetch has found nothing since it.
    view.until(|app| (app.background.as_deref()).is_some_and(|line| line.contains("none left")))
        .await;
    assert_eq!(view.app.found, 0);
    assert_eq!(contracts_in_data(&view), (1..=8).collect::<Vec<_>>());
    view.press(KeyCode::Char('a'));
    assert!(
        view.status().contains("No contracts found"),
        "{}",
        view.status()
    );
}

#[tokio::test]
async fn the_extra_costs_search_in_memory_and_are_saved() {
    let mut view = View::with_deals("extra costs").await;
    let before = view.requests();
    let first = view.app.selected_row().unwrap().deal.clone();
    view.press(KeyCode::Char('f'));
    view.fill(Field::ExtraCost, "2");
    view.fill(Field::ExtraCostPerJump, "1");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search), "no scan");
    view.idle().await;
    assert_eq!(view.requests(), before);
    let deal = &view.app.selected_row().unwrap().deal;
    assert_eq!((deal.from, deal.to), (first.from, first.to));
    let extra = 2.0 + f64::from(deal.jumps);
    assert_eq!(deal.profit, first.profit - extra);
    assert_eq!(deal.total_cost(), first.cost + extra);
    let saved = view.saved();
    assert_eq!(saved.get(Field::ExtraCost), Some("2"));
    assert_eq!(saved.get(Field::ExtraCostPerJump), Some("1"));
    // Either alone searches in memory too.
    for field in [Field::ExtraCost, Field::ExtraCostPerJump] {
        view.press(KeyCode::Char('f'));
        view.fill(field, "3");
        view.press(KeyCode::Enter);
        assert_eq!(view.app.job, Some(Job::Search), "{field:?}");
        view.idle().await;
        assert_eq!(view.requests(), before, "{field:?}");
    }
}

/// The types of a deal's market lines, in order of type.
fn line_types(deal: &Deal) -> Vec<i32> {
    let mut types: Vec<i32> = deal.lines.iter().map(|line| line.type_id).collect();
    types.sort_unstable();
    types
}

#[tokio::test]
async fn the_least_return_of_a_unit_searches_in_memory_and_is_saved() {
    // After the tax of 7.5%, type 1 bought at 10 and sold at 20 returns 85% a unit, and type 2
    // sold at 15 returns 38.75%.
    let mut view = View::with_deals("least return").await;
    let before = view.requests();
    let first = view.app.selected_row().unwrap().deal.clone();
    assert_eq!(line_types(&first), [1, 2]);
    view.press(KeyCode::Char('f'));
    view.fill(Field::MinItemRoi, "50");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search), "no scan");
    view.idle().await;
    assert_eq!(view.requests(), before);
    let deal = &view.app.selected_row().unwrap().deal;
    assert_eq!((deal.from, deal.to), (first.from, first.to));
    assert_eq!(line_types(deal), [1], "type 2 is left out");
    let kept = first.lines.iter().find(|line| line.type_id == 1).unwrap();
    assert_eq!(deal.lines[0], *kept, "type 1 is carried as it was");
    assert_eq!(view.saved().get(Field::MinItemRoi), Some("50"));
    assert_eq!(
        view.app
            .results
            .as_ref()
            .unwrap()
            .options
            .params
            .min_item_roi,
        0.5
    );
    // Blank again, type 2 is back, still without a scan.
    view.press(KeyCode::Char('f'));
    view.fill(Field::MinItemRoi, "");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search));
    view.idle().await;
    assert_eq!(view.requests(), before);
    assert_eq!(line_types(&view.app.selected_row().unwrap().deal), [1, 2]);
}

#[tokio::test]
async fn a_recheck_keeps_the_least_return_of_a_unit() {
    let mut view = View::with_deals("recheck least return").await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::MinItemRoi, "50");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(line_types(&view.app.selected_row().unwrap().deal), [1]);
    // Type 1 now costs 11, so the haul changes; type 2 still returns too little to be carried,
    // though the re-check lifts the minimums of a deal (ADR 0016, 0035).
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 11.0;
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.checked.as_ref().unwrap().state, State::Changed);
    assert_eq!(line_types(&row.deal), [1]);
}

fn places(view: &View) -> (Option<&str>, Option<&str>) {
    let settings = &view.app.settings;
    (settings.get(Field::From), settings.get(Field::To))
}

#[tokio::test]
async fn b_lists_both_trips_scans_from_the_cache_and_keeps_the_other_filters() {
    let mut view = View::with_deals("both").await;
    assert_eq!(places(&view), (Some("S1"), Some("S4")));
    let row = view.app.selected_row().unwrap();
    assert_eq!(
        (row.from_system.as_str(), row.to_system.as_str()),
        ("S1", "S4")
    );
    let before = view.requests();
    view.press(KeyCode::Char('b'));
    assert_eq!(
        view.app.job,
        Some(Job::Scan),
        "a scan, not a search in memory"
    );
    assert_eq!(places(&view), (Some("S4, S1"), Some("S1, S4")));
    view.idle().await;
    let results = view.app.results.as_ref().unwrap();
    assert_eq!(places(&view), (Some("S4, S1"), Some("S1, S4")));
    let list = |text| crate::market::query::Places::parse(text, &statics()).unwrap();
    assert_eq!(results.options.query.from, list("S1, S4"));
    assert_eq!(results.options.query.to, list("S4, S1"));
    assert_eq!(view.app.selected_row().unwrap().to_system, "S4");
    // The other filters stay, and the settings are saved as after the form.
    assert_eq!(view.app.settings.get(Field::Cargo), Some("1000"));
    assert_eq!(view.app.settings.get(Field::MinProfit), Some("0"));
    let saved = view.saved();
    assert_eq!(saved.get(Field::From), Some("S4, S1"));
    assert_eq!(saved.get(Field::To), Some("S1, S4"));
    assert_eq!(saved.get(Field::Cargo), Some("1000"));
    // The books of the trip there are in the cache from the first scan. The trip back needs two
    // that were not fetched, and only those are requested.
    let mut asked = view.market.targets(before);
    asked.sort();
    assert_eq!(
        asked,
        [
            "/markets/1/orders/?order_type=buy&page=1",
            "/markets/2/orders/?order_type=sell&page=1",
        ]
    );
}

#[tokio::test]
async fn b_again_puts_back_the_places_from_before_it() {
    let mut view = View::with_deals("both_back").await;
    view.press(KeyCode::Char('b'));
    view.idle().await;
    view.press(KeyCode::Char('b'));
    assert_eq!(view.app.job, Some(Job::Scan));
    assert_eq!(places(&view), (Some("S1"), Some("S4")));
    view.idle().await;
    assert_eq!(places(&view), (Some("S1"), Some("S4")));
    let saved = view.saved();
    assert_eq!(
        (saved.get(Field::From), saved.get(Field::To)),
        (Some("S1"), Some("S4"))
    );
    assert_eq!(view.session.both, None);
    // A third press starts from the selected deal again.
    view.press(KeyCode::Char('b'));
    view.idle().await;
    assert_eq!(places(&view), (Some("S4, S1"), Some("S1, S4")));
}

#[tokio::test]
async fn b_after_another_change_of_the_places_starts_from_the_selected_deal() {
    let mut view = View::with_deals("both_changed").await;
    view.press(KeyCode::Char('b'));
    view.idle().await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S2");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(places(&view), (Some("S1"), Some("S2")));
    assert_eq!(view.app.selected_row().unwrap().to_system, "S2");
    view.press(KeyCode::Char('b'));
    assert_eq!(places(&view), (Some("S2, S1"), Some("S1, S2")));
    view.idle().await;
    // What the second b puts back is what was there before it, not before the first.
    view.press(KeyCode::Char('b'));
    assert_eq!(places(&view), (Some("S1"), Some("S2")));
    view.idle().await;
}

#[tokio::test]
async fn b_is_refused_while_a_search_a_recheck_or_i_runs() {
    let mut view = View::with_deals("both_busy").await;
    let before = view.app.settings.clone();
    for (key, job) in [
        ('s', Job::Search),
        ('r', Job::Recheck),
        ('i', Job::Interest),
    ] {
        view.press(KeyCode::Char(key));
        assert_eq!(view.app.job, Some(job), "{key}");
        let sorted = view.app.settings.clone();
        view.press(KeyCode::Char('b'));
        assert_eq!(view.app.job, Some(job), "{key}");
        assert!(view.app.status.as_ref().unwrap().1, "{key}");
        assert_eq!(view.app.settings, sorted, "{key}");
        assert_eq!(view.session.both, None, "{key}");
        view.idle().await;
    }
    assert_eq!(
        places(&view),
        (before.get(Field::From), before.get(Field::To))
    );
}

#[tokio::test]
async fn b_does_nothing_with_no_deal_selected() {
    let mut view = View::with_deals("both_none").await;
    view.press(KeyCode::Char('v'));
    view.fill(Field::SkipBids, "1");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.selected_row().is_none());
    let (settings, before) = (view.app.settings.clone(), view.requests());
    view.press(KeyCode::Char('b'));
    assert_eq!(view.app.job, None);
    assert_eq!(view.app.settings, settings);
    assert_eq!((view.session.both.clone(), view.requests()), (None, before));
    assert_eq!(view.app.status, None);
}

#[tokio::test]
async fn b_restores_with_no_deal_selected_and_does_nothing_without_places_to_restore() {
    let mut view = View::with_deals("both_empty").await;
    view.press(KeyCode::Char('b'));
    view.idle().await;
    // A bid filter leaves the list empty, with b's places still set.
    view.press(KeyCode::Char('v'));
    view.fill(Field::SkipBids, "1");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.selected_row().is_none());
    assert_eq!(places(&view), (Some("S4, S1"), Some("S1, S4")));
    view.press(KeyCode::Char('b'));
    assert_eq!(view.app.job, Some(Job::Scan));
    assert_eq!(places(&view), (Some("S1"), Some("S4")));
    view.idle().await;
    assert_eq!(places(&view), (Some("S1"), Some("S4")));
    assert!(view.app.selected_row().is_none(), "the bid filter stays");
    // Nothing to restore and no deal: nothing happens.
    let before = view.requests();
    view.press(KeyCode::Char('b'));
    assert_eq!((view.app.job, view.requests()), (None, before));
    assert_eq!(places(&view), (Some("S1"), Some("S4")));
}

#[tokio::test]
async fn a_stopped_b_keeps_what_was_before_it_and_what_was_saved() {
    let mut view = View::with_deals("both_stopped").await;
    // The first press, stopped before it runs.
    view.press(KeyCode::Char('b'));
    assert_eq!(view.app.job, Some(Job::Scan));
    view.press(KeyCode::Esc);
    assert_eq!(view.app.job, None);
    assert_eq!(places(&view), (Some("S1"), Some("S4")));
    assert_eq!(view.session.both, None);
    let saved = view.saved();
    assert_eq!(
        (saved.get(Field::From), saved.get(Field::To)),
        (Some("S1"), Some("S4"))
    );
    // It works after that.
    view.press(KeyCode::Char('b'));
    view.idle().await;
    assert_eq!(places(&view), (Some("S4, S1"), Some("S1, S4")));
    let saved = view.saved();
    assert_eq!(saved.get(Field::From), Some("S4, S1"));
    // The second press, which restores, stopped before it runs.
    view.press(KeyCode::Char('b'));
    assert_eq!(view.app.job, Some(Job::Scan));
    view.press(KeyCode::Esc);
    assert_eq!(view.app.job, None);
    assert_eq!(places(&view), (Some("S4, S1"), Some("S1, S4")));
    assert!(
        view.session.both.is_some(),
        "the earlier places are not lost"
    );
    let saved = view.saved();
    assert_eq!(
        (saved.get(Field::From), saved.get(Field::To)),
        (Some("S4, S1"), Some("S1, S4"))
    );
    // So b still restores them.
    view.press(KeyCode::Char('b'));
    view.idle().await;
    assert_eq!(places(&view), (Some("S1"), Some("S4")));
    let saved = view.saved();
    assert_eq!(
        (saved.get(Field::From), saved.get(Field::To)),
        (Some("S1"), Some("S4"))
    );
    assert_eq!(view.session.both, None);
}

#[tokio::test]
async fn settings_of_a_scan_that_is_stopped_or_fails_are_not_saved() {
    // Stopped: the form's scan of other places.
    let mut view = View::with_deals("save_stopped").await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::To, "S2");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Scan));
    view.press(KeyCode::Esc);
    assert_eq!(view.saved().get(Field::To), Some("S4"));
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(
        view.saved().get(Field::To),
        Some("S2"),
        "saved when the results arrive"
    );
    // Failed: nothing is fetched, and no file is made.
    let mut view = View::new("save_failed").await;
    view.market.change(|state| state.refused.push("/orders/"));
    view.fill(Field::From, "S1");
    view.fill(Field::Cargo, "1000");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.results.is_none());
    assert!(!view.dir.join("config").exists());
    // Where memory answers, the settings are saved at once.
    let mut view = View::with_deals("save_memory").await;
    view.press(KeyCode::Char('v'));
    view.fill(Field::SkipBids, "1");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search));
    assert_eq!(view.saved().get(Field::SkipBids), Some("1"));
    view.idle().await;
}

#[tokio::test]
async fn b_that_cannot_be_planned_complains_and_leaves_the_filters() {
    let mut view = View::with_deals("both_plan").await;
    // No place passes a security of 0.2, which no form leaves with a list on screen.
    view.app.settings.set(Field::ToSecurity, Some("0.2"));
    let settings = view.app.settings.clone();
    view.press(KeyCode::Char('b'));
    assert_eq!(view.app.job, None);
    assert_eq!(view.app.settings, settings);
    assert_eq!(view.session.both, None);
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(problem && said.contains("Widen"), "{said}");
}

#[tokio::test]
async fn b_after_a_change_of_one_place_starts_from_the_selected_deal() {
    let mut view = View::with_deals("both_one_place").await;
    view.press(KeyCode::Char('b'));
    view.idle().await;
    // Only To changes: From still has what b wrote.
    view.press(KeyCode::Char('f'));
    view.fill(Field::To, "S2");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(places(&view), (Some("S4, S1"), Some("S2")));
    let row = view.app.selected_row().unwrap();
    let (from, to) = (row.from_system.clone(), row.to_system.clone());
    view.press(KeyCode::Char('b'));
    assert_eq!(
        places(&view),
        (
            Some(format!("{to}, {from}").as_str()),
            Some(format!("{from}, {to}").as_str())
        )
    );
    view.idle().await;
}

#[tokio::test]
async fn b_in_memory_remembers_and_saves_at_once() {
    let mut view = View::with_deals("both_memory").await;
    // The places that b writes, in the other order, so that they are in memory.
    view.press(KeyCode::Char('f'));
    view.fill(Field::From, "S1, S4");
    view.fill(Field::To, "S4, S1");
    view.press(KeyCode::Enter);
    view.idle().await;
    let before = view.requests();
    view.press(KeyCode::Char('b'));
    assert_eq!(view.app.job, Some(Job::Search), "memory answers");
    assert!(view.session.both.is_some());
    assert_eq!(
        view.saved().get(Field::From),
        view.app.settings.get(Field::From)
    );
    view.idle().await;
    assert_eq!(view.requests(), before);
    // So b again puts back the places from before it.
    view.press(KeyCode::Char('b'));
    assert_eq!(places(&view), (Some("S1, S4"), Some("S4, S1")));
    view.idle().await;
    assert_eq!(view.session.both, None);
}

#[tokio::test]
async fn a_stopped_b_leaves_nothing_for_the_next_job_to_keep() {
    let mut view = View::with_deals("both_stopped_next").await;
    view.press(KeyCode::Char('b'));
    view.press(KeyCode::Esc);
    view.press(KeyCode::Char('u'));
    assert_eq!(view.app.job, Some(Job::Scan));
    view.idle().await;
    assert_eq!(view.session.both, None, "what the stopped b was to keep");
    assert_eq!(view.saved().get(Field::From), Some("S1"));
    assert_eq!(view.saved().get(Field::To), Some("S4"));
}

#[tokio::test]
async fn b_with_settings_that_cannot_be_read_says_the_first_mistake_and_changes_nothing() {
    let mut view = View::with_deals("both_mistake").await;
    view.app.settings.set(Field::Cargo, Some("lots"));
    view.app.settings.set(Field::Budget, Some("much"));
    let settings = view.app.settings.clone();
    let mistakes = Options::parse(&settings, &statics(), true).unwrap_err();
    assert!(mistakes.len() >= 2, "{mistakes:?}");
    view.press(KeyCode::Char('b'));
    assert_eq!(view.app.job, None);
    assert_eq!(view.app.settings, settings);
    assert_eq!(view.session.both, None);
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(problem);
    assert_eq!(said, mistakes[0].with_option());
}

#[tokio::test]
async fn b_for_a_deal_with_a_system_that_has_no_name_complains_and_changes_nothing() {
    let mut view = View::with_deals("both_unnamed").await;
    let index = view.app.selected_index().unwrap();
    view.app.results.as_mut().unwrap().rows[index]
        .deal
        .from
        .system = 999;
    let settings = view.app.settings.clone();
    view.press(KeyCode::Char('b'));
    assert_eq!(view.app.job, None);
    assert_eq!(view.app.settings, settings);
    assert_eq!(view.session.both, None);
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(problem && said.contains("has no name"), "{said}");
}

#[tokio::test]
async fn a_form_without_a_list_in_memory_saves_and_says_there_is_none() {
    let mut view = View::with_deals("form_no_memory").await;
    view.session.data = None;
    view.press(KeyCode::Char('v'));
    view.fill(Field::SkipBids, "1");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, None);
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(problem && said.contains("nothing in memory"), "{said}");
    assert_eq!(view.saved().get(Field::SkipBids), Some("1"));
}

#[tokio::test]
async fn b_writes_a_system_named_as_a_region_with_system_before_it() {
    // The test world with system 4, in region 2, named as that region is.
    let statics = named_world(
        &[(1, 0.9, 1), (2, 0.9, 1), (3, 0.7, 1), (4, 0.6, 2)],
        &[(1, 2), (2, 3), (3, 4)],
        1,
        &[(4, "R2")],
    );
    let mut view = View::with_statics("both_named", statics).await;
    view.fill(Field::From, "S1");
    view.fill(Field::To, "system:R2");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    assert_eq!(
        (row.from_system.as_str(), row.to_system.as_str()),
        ("S1", "R2")
    );
    view.press(KeyCode::Char('b'));
    assert_eq!(
        places(&view),
        (Some("system:R2, S1"), Some("S1, system:R2"))
    );
    assert!(view.app.form.is_none() && view.app.job == Some(Job::Scan));
    view.idle().await;
}

#[tokio::test]
async fn bid_filters_search_in_memory() {
    let mut view = View::with_deals("bids").await;
    let before = view.requests();
    view.press(KeyCode::Char('v'));
    view.fill(Field::SkipBids, "1");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search));
    view.idle().await;
    assert!(view.app.selected_row().is_none());
    assert_eq!(view.requests(), before);
    assert_eq!(view.saved().get(Field::SkipBids), Some("1"));
    view.press(KeyCode::Char('v'));
    view.fill(Field::SkipBids, "x");
    view.press(KeyCode::Enter);
    let form = view.app.form.as_ref().unwrap();
    assert!(form.mistake(Field::SkipBids).is_some());
    assert_eq!(view.app.job, None);
    view.fill(Field::SkipBids, "");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.selected_row().is_some());
}

#[tokio::test]
async fn a_filter_that_compares_fetches_only_the_books_that_are_missing() {
    let mut view = View::with_deals("spread").await;
    view.market.change(|state| {
        state.orders.push((2, order(31, Side::Sell, 1, 4, 21.0, 5)));
    });
    let before = view.requests();
    view.press(KeyCode::Char('v'));
    view.fill(Field::MaxSpread, "10");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Extend));
    assert!(view.app.shows_progress());
    assert!(view.app.scan.title.contains("1 region book that"));
    view.idle().await;
    assert_eq!(
        view.market.targets(before),
        ["/markets/2/orders/?order_type=sell&page=1"]
    );
    assert!(view.status().starts_with("Fetched 1 region book"));
    assert_eq!(view.app.selected_row().unwrap().items, ["T1"]);
    assert_eq!(view.app.results.as_ref().unwrap().books, 3);
    // Now they are in memory.
    let before = view.requests();
    view.press(KeyCode::Char('v'));
    view.fill(Field::MaxSpread, "20");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search));
    view.idle().await;
    assert_eq!(view.requests(), before);
}

#[tokio::test]
async fn a_missing_book_that_fails_is_a_warning() {
    let mut view = View::with_deals("spread_failed").await;
    view.market
        .change(|state| state.refused.push("/markets/2/orders/?order_type=sell"));
    view.press(KeyCode::Char('v'));
    view.fill(Field::MaxSpread, "10");
    view.press(KeyCode::Enter);
    view.idle().await;
    let results = view.app.results.as_ref().unwrap();
    assert_eq!((results.rows.len(), results.failed_books), (0, 1));
    assert!(results.warnings[0].contains("R2 sell orders are incomplete"));
}

#[tokio::test]
async fn a_recheck_gives_the_cost_with_the_extra() {
    let mut view = View::with_deals("recheck extra").await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::ExtraCost, "2");
    view.fill(Field::ExtraCostPerJump, "1");
    view.press(KeyCode::Enter);
    view.idle().await;
    let before = view.app.selected_row().unwrap().deal.clone();
    assert!(before.extra.of(before.jumps) > 0.0);
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Changed);
    assert_eq!(checked.before[..2], [before.profit, before.total_cost()]);
    let after = checked.after.unwrap();
    assert_eq!(after[..2], [row.deal.profit, row.deal.total_cost()]);
    assert_eq!(
        row.deal.total_cost() - row.deal.cost,
        before.extra.of(before.jumps)
    );
}

#[tokio::test]
async fn a_recheck_shows_what_changed_and_its_age() {
    let mut view = View::with_deals("recheck").await;
    let before = view.app.selected_row().unwrap().deal.clone();
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
        state.orders.retain(|(_, order)| order.order_id != 22);
    });
    view.press(KeyCode::Char('r'));
    assert_eq!(view.app.job, Some(Job::Recheck));
    assert_eq!(view.app.rechecking, (0, 4));
    assert!(view.status().contains("4 requests, about 8 tokens"));
    view.idle().await;
    assert_eq!(view.app.rechecking, (4, 4));
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Changed);
    assert_eq!(checked.before[0], before.profit);
    assert_eq!(checked.after.unwrap()[0], row.deal.profit);
    let names: Vec<&str> = checked.changes.iter().map(|it| it.0.as_str()).collect();
    assert_eq!(names, ["T1", "T2"]);
    assert_eq!(checked.changes[0].1.after.unwrap().highest_ask, 12.0);
    assert_eq!(checked.changes[1].1.after, None);
    assert_eq!(row.items, ["T1"], "the names follow the new lines");
    assert_eq!(row.deal.as_of, Some(TAKEN + 300));
    assert_eq!(row.deal.others, before.others);
    assert!(view.status().contains("2 items changed"));
    assert!(!view.app.status.as_ref().unwrap().1);
    // The next search starts from what was fetched.
    let rechecked = row.deal.clone();
    view.press(KeyCode::Char('s'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.deal.profit, rechecked.profit);
    assert_eq!(row.deal.as_of, Some(TAKEN + 300));
    let results = view.app.results.as_ref().unwrap();
    assert_eq!(results.taken, Some((TAKEN, TAKEN + 300)));
    assert_eq!(row.checked, None);
}

#[tokio::test]
async fn a_recheck_that_changes_nothing_says_so() {
    let mut view = View::with_deals("recheck_same").await;
    let before = view.app.selected_row().unwrap().deal.clone();
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Same);
    assert!(checked.changes.is_empty() && checked.problems.is_empty());
    assert_eq!(row.deal, before);
    assert!(view.status().contains("nothing changed"));
    let spent =
        "The order requests of the re-check spent 8 tokens by ESI's count, over 4 responses";
    assert_eq!(view.app.log.back(), Some(&spent.to_string()));
}

#[tokio::test]
async fn a_recheck_with_a_listing_older_than_here_is_not_said_to_be_unchanged() {
    let mut view = View::with_deals("recheck_older").await;
    let before = view.app.selected_row().unwrap().deal.clone();
    view.market.change(|state| {
        state.modified = Some(TAKEN + 100);
        state.older.push("order_type=buy&type_id=2&");
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Partly);
    assert_eq!(checked.items, (1, 2));
    assert!(checked.problems[0].contains("older than those here"));
    assert_eq!(row.deal, before);
    assert_eq!(row.state(), Some(State::Partly));
    assert!(row.lost().is_none(), "its figures still hold");
    let said = "Re-checked 1 of 2 items, nothing changed in them. 1 listing could not be replaced, \
                see the details";
    assert_eq!(view.app.status, Some((said.to_string(), true)));
    // 204 s older than the others, as the oldest that ESI gave on 2026-12-02, and so older than
    // what is here.
    let held = view.session.data.as_ref().unwrap().read().unwrap();
    assert_eq!(held.snapshot.taken(2, Side::Buy, 2), Some(TAKEN));
    assert_eq!(held.snapshot.taken(2, Side::Buy, 1), Some(TAKEN + 100));
}

#[tokio::test]
async fn a_change_with_listings_not_replaced_says_how_many_items_were_rechecked() {
    let mut view = View::with_deals("recheck_part_changed").await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 100);
        state.orders[0].1.price = 12.0;
        state.older.push("type_id=2&");
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let checked = view.app.selected_row().unwrap().checked.clone().unwrap();
    assert_eq!((checked.state, checked.items), (State::Changed, (1, 2)));
    let said = view.status();
    assert!(
        said.starts_with("Re-checked 1 of 2 items, 1 item changed, profit"),
        "{said}"
    );
    assert!(said.ends_with(". 2 listings could not be replaced, see the details"));
}

#[tokio::test]
async fn a_recheck_stops_when_esi_answers_none_of_it_and_changes_nothing() {
    let mut view = View::with_deals("recheck_down").await;
    let rows = view.app.results.as_ref().unwrap().rows.clone();
    view.market
        .change(|state| state.down.push(("type_id", 504)));
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(
        view.app.results.as_ref().unwrap().rows,
        rows,
        "no mark either"
    );
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(
        said.starts_with("Stopped: ESI looks unavailable. ") && problem,
        "{said}"
    );
    assert!(
        said.ends_with(" See w") && said.chars().count() <= 80,
        "{said}"
    );
    let log: Vec<&String> = view.app.log.iter().collect();
    let stopped = log
        .iter()
        .find(|line| line.starts_with("ESI looks unavailable: "));
    let stopped = stopped.expect("the whole of it is in the log");
    assert!(
        stopped.contains(" requests got only server errors or no answer"),
        "{stopped}"
    );
    assert!(stopped.ends_with(". The job was stopped, and nothing was changed"));
    let spent = "The order requests of the re-check spent 0 tokens by ESI's count";
    assert!(log.iter().any(|line| line.starts_with(spent)), "{log:?}");
}

#[tokio::test]
async fn a_scan_stops_when_esi_answers_none_of_it_and_keeps_the_list() {
    let mut view = View::with_deals("scan_down").await;
    let spent = "The order requests of the scan spent 4 tokens by ESI's count, over 2 responses";
    assert!(
        view.app.log.contains(&spent.to_string()),
        "{:?}",
        view.app.log
    );
    let results = view.app.results.clone();
    let settings = view.app.settings.clone();
    view.market.change(|state| state.down.push(("/orders/", 0)));
    view.press(KeyCode::Char('u'));
    view.idle().await;
    assert_eq!(view.app.results, results);
    assert_eq!(view.app.settings, settings);
    assert!(view.status().starts_with("Stopped: ESI looks unavailable."));
}

#[tokio::test]
async fn a_scan_from_the_form_that_esi_does_not_answer_says_all_of_it_there() {
    let mut view = View::new("form_down").await;
    view.market
        .change(|state| state.down.push(("/orders/", 502)));
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.press(KeyCode::Enter);
    view.idle().await;
    let form = view.app.form.as_ref().expect("the form is open again");
    let note = form.note.clone().unwrap();
    assert!(note.starts_with("ESI looks unavailable: "), "{note}");
    assert!(note.ends_with("nothing was changed"), "{note}");
    assert_eq!(view.app.results, None);
}

#[tokio::test]
async fn a_haul_that_is_gone_keeps_its_figures() {
    let mut view = View::with_deals("recheck_gone").await;
    let before = view.app.selected_row().unwrap().deal.clone();
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders.retain(|(_, order)| !order.is_buy_order);
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!((checked.state, checked.after), (State::Gone, None));
    assert_eq!(row.deal, before);
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(said.contains("gone") && problem);
}

#[tokio::test]
async fn a_haul_below_the_minimum_is_told_from_one_that_is_gone() {
    let mut view = View::with_deals("recheck_below").await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::MinProfit, "800");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[4].1.price = 12.0;
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let checked = view.app.selected_row().unwrap().checked.clone().unwrap();
    assert_eq!(checked.state, State::BelowMinimum);
    assert!(checked.after.unwrap()[0] > 0.0);
    assert!(view.status().contains("minimums"));
}

#[tokio::test]
async fn a_haul_that_earns_less_than_its_extra_is_below_the_minimum_with_its_figures() {
    let mut view = View::with_deals("recheck_extra_below").await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::ExtraCost, "100");
    view.press(KeyCode::Enter);
    view.idle().await;
    // About 76 earned after the tax, less 100.
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[3].1.price = 11.5;
        state.orders[4].1.price = 11.5;
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.clone().unwrap();
    assert_eq!(checked.state, State::BelowMinimum);
    let after = checked.after.unwrap();
    assert!(after[0] < 0.0, "{after:?}");
    assert_eq!(after[0], row.deal.profit);
    assert!(view.status().contains("minimums"));
}

#[tokio::test]
async fn a_return_below_the_minimum_counts_too() {
    let mut view = View::with_deals("recheck_roi").await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::MinRoi, "60");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[3].1.price = 12.0;
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let checked = view.app.selected_row().unwrap().checked.clone().unwrap();
    assert_eq!(checked.state, State::BelowMinimum);
}

#[tokio::test]
async fn a_recheck_that_fetches_nothing_changes_nothing_and_says_so() {
    let mut view = View::with_deals("recheck_failed").await;
    let before = view.app.selected_row().unwrap().deal.clone();
    view.market.change(|state| state.refused.push("type_id"));
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Failed);
    assert_eq!(checked.problems.len(), 4);
    assert_eq!(row.deal, before);
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(said.contains("could be re-checked") && problem);
}

#[tokio::test]
async fn a_row_stays_as_it_was_shown_when_nothing_could_be_fetched() {
    // What is in memory can be newer than a row, when the re-check of another shared its items.
    let view = View::with_deals("recheck_newer").await;
    let row = view.app.selected_row().unwrap();
    let mut newer = row.deal.clone();
    newer.lines[0].units -= 1;
    newer.profit -= 1.0;
    let found = crate::engine::Rechecked {
        deal: Some(newer),
        problems: vec!["refused".to_string()],
        left_out: None,
        replaced: false,
        unreplaced: BTreeSet::new(),
        assets_problem: None,
    };
    let options = view.app.results.as_ref().unwrap().options.clone();
    let after = row.rechecked(found, &options, &view.session.engine, TAKEN);
    assert_eq!(after.deal, row.deal);
    let checked = after.checked.unwrap();
    assert_eq!(checked.state, State::Failed);
    assert!(checked.changes.is_empty());
    assert_eq!(checked.after, Some(checked.before));
}

#[tokio::test]
async fn a_recheck_reports_a_change_in_a_contract_as_one_in_a_line() {
    let view = View::with_deals("recheck_lots").await;
    let mut row = view.app.selected_row().unwrap().clone();
    let lot = crate::deals::Lot {
        contract_id: 7,
        price: 100.0,
        title: None,
        issuer_id: None,
        expires: TAKEN + 86_400,
        items: Vec::new(),
        sale: 150.0,
        profit: 50.0,
        volume: 0.0,
        viable: 0.0,
        total_volume: 0.0,
        flags: Default::default(),
    };
    row.deal.lots = vec![lot.clone()];
    let options = view.app.results.as_ref().unwrap().options.clone();
    let found = |lots: Vec<crate::deals::Lot>| crate::engine::Rechecked {
        deal: Some(Deal {
            lots,
            ..row.deal.clone()
        }),
        problems: Vec::new(),
        left_out: None,
        replaced: true,
        unreplaced: BTreeSet::new(),
        assets_problem: None,
    };
    let engine = &view.session.engine;
    let same = row.rechecked(found(vec![lot.clone()]), &options, engine, TAKEN);
    assert_eq!(same.checked.unwrap().state, State::Same);
    let lower = crate::deals::Lot {
        profit: 40.0,
        ..lot.clone()
    };
    for lots in [vec![lower], Vec::new()] {
        let after = row.rechecked(found(lots.clone()), &options, engine, TAKEN);
        let checked = after.checked.as_ref().unwrap();
        assert_eq!(checked.state, State::Changed, "{lots:?}");
        assert!(checked.changes.is_empty());
        assert_eq!(checked.lots.len(), 1);
        assert_eq!(checked.lots[0].after.is_some(), !lots.is_empty());
        let (said, problem) = said_of(&after, 2);
        assert!(said.starts_with("Re-checked, 1 contract changed"), "{said}");
        assert!(!problem);
    }
}

#[tokio::test]
async fn a_recheck_in_part_names_what_failed() {
    let mut view = View::with_deals("recheck_part").await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
        state.refused.push("order_type=buy&type_id=2&");
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Changed);
    assert!(checked.problems[0].contains("T2"));
    assert_eq!(row.deal.as_of, Some(TAKEN), "the oldest it still uses");
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(
        said.starts_with("Re-checked 1 of 2 items, 1 item changed"),
        "{said}"
    );
    assert!(said.contains(". 1 listing could not be replaced") && problem);
}

#[tokio::test]
async fn a_stopped_scan_reports_nothing_more() {
    let mut view = View::with_deals("stopped").await;
    let shown = view.app.results.clone();
    let before = view.requests();
    view.market.change(|state| {
        state.delay = Duration::from_millis(100);
        state.modified = Some(TAKEN + 300);
    });
    view.press(KeyCode::Char('u'));
    tokio::time::sleep(Duration::from_millis(20)).await;
    view.press(KeyCode::Esc);
    assert_eq!(view.app.job, None);
    assert_eq!(view.status(), "Stopped");
    tokio::time::sleep(Duration::from_millis(400)).await;
    view.session.receive(&mut view.app, &mut view.receiver);
    assert_eq!(view.app.results, shown);
    assert_eq!(view.app.job, None);
    let asked = view.market.targets(before);
    assert!(!asked.is_empty());
    assert!(
        !asked.iter().any(|it| it.contains("prices")),
        "it went on to the prices: {asked:?}"
    );
}

#[tokio::test]
async fn what_an_older_job_reports_is_ignored() {
    let mut view = View::with_deals("older").await;
    let old = Reporter {
        run: view.session.run,
        sender: view.session.sender.clone(),
    };
    view.session.stop();
    let mut results = view.app.results.clone().unwrap();
    results.pairs = 777;
    let shown = view.app.results.clone();
    old.send(Event::Found(Box::new(results.clone()), "old".to_string()));
    old.send(Event::Failed("old".to_string()));
    old.send(Event::Listings(77));
    view.session.receive(&mut view.app, &mut view.receiver);
    assert_eq!(view.app.results, shown);
    assert_ne!(view.status(), "old");
    assert_ne!(view.app.rechecking.0, 77);
    let new = Reporter {
        run: view.session.run,
        ..old
    };
    new.send(Event::Found(Box::new(results), "new".to_string()));
    view.session.receive(&mut view.app, &mut view.receiver);
    assert_eq!(view.app.results.as_ref().unwrap().pairs, 777);
}

#[tokio::test]
async fn orders_of_a_scan_stopped_before_its_search_are_not_used() {
    let mut view = View::with_deals("incoming").await;
    let held = view.session.data.clone().unwrap();
    let reporter = Reporter {
        run: view.session.run,
        sender: view.session.sender.clone(),
    };
    let other = View::with_deals("incoming_other").await;
    reporter.send(Event::Loaded(other.session.data.clone().unwrap()));
    view.session.receive(&mut view.app, &mut view.receiver);
    view.session.stop();
    assert!(Arc::ptr_eq(view.session.data.as_ref().unwrap(), &held));
    view.press(KeyCode::Char('s'));
    view.idle().await;
    assert!(Arc::ptr_eq(view.session.data.as_ref().unwrap(), &held));
}

#[tokio::test]
async fn settings_that_cannot_be_kept_are_only_logged() {
    let mut view = View::new("unwritable").await;
    std::fs::create_dir_all(&view.dir).unwrap();
    std::fs::write(view.dir.join("config"), "a file where the directory goes").unwrap();
    view.fill(Field::From, "S1");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.selected_row().is_some());
    assert!(view.app.log.iter().any(|it| it.contains("not be saved")));
}

#[tokio::test]
async fn log_lines_arrive_whatever_job_runs() {
    let mut view = View::new("log").await;
    let message = Message {
        run: None,
        event: Event::Log("holding requests".to_string()),
    };
    assert!(view.session.sender.send(message).is_ok());
    view.session.receive(&mut view.app, &mut view.receiver);
    assert_eq!(view.app.log, ["holding requests"]);
    assert_eq!(view.app.overlay, Overlay::None);
}

/// The deals from system 1 to region 1: item 3 is wanted in systems 2 and 3 at one price, which is
/// one haul, and item 2 in system 1 itself is not.
async fn with_two_places(name: &str) -> View {
    let mut view = View::new(name).await;
    view.market.change(|state| {
        state.orders.push((1, order(24, Side::Buy, 3, 3, 14.0, 20)));
    });
    view.fill(Field::From, "S1");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.until(|app| {
        let rows = app.results.as_ref().map_or(&[][..], |it| &it.rows);
        rows.len() == 2 && rows.iter().all(|row| row.from.starts_with("Station"))
    })
    .await;
    view
}

#[tokio::test]
async fn other_places_are_named_and_stay_after_a_recheck() {
    let mut view = with_two_places("others").await;
    let at = |view: &View| {
        let rows = &view.app.results.as_ref().unwrap().rows;
        rows.iter().position(|row| row.to_system == "S2").unwrap()
    };
    let index = at(&view);
    let others = vec!["Station 60000003".to_string()];
    let row = view.app.results.as_ref().unwrap().rows[index].clone();
    assert_eq!(row.others, others);
    for _ in 0..index {
        view.press(KeyCode::Char('j'));
    }
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[2].1.price = 11.0;
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let after = view.app.results.as_ref().unwrap().rows[index].clone();
    assert_eq!(after.checked.as_ref().unwrap().state, State::Changed);
    assert_eq!((after.others, after.deal.others), (others, row.deal.others));
    assert_eq!(after.deal.lines[0].highest_ask, 11.0);
}

#[tokio::test]
async fn a_favorites_row_is_the_lists_own_with_its_other_places() {
    let mut view = with_two_places("favorite_others").await;
    let rows = &view.app.results.as_ref().unwrap().rows;
    view.app.selected = rows.iter().position(|row| row.to_system == "S2").unwrap();
    view.press(KeyCode::Char('m'));
    // Searched again, the favorite's row is the list's, which a deal found alone would not be.
    view.press(KeyCode::Char('s'));
    view.idle().await;
    view.press(KeyCode::Char('M'));
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.others, ["Station 60000003"]);
    assert!(!row.deal.others.is_empty());
}

#[tokio::test]
async fn the_selected_deal_is_the_one_re_checked() {
    let mut view = with_two_places("selected").await;
    view.press(KeyCode::Char('j'));
    let items = view.app.selected_row().unwrap().deal.lines.len();
    let before = view.requests();
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(view.market.targets(before).len(), 2 * items);
    let rows = &view.app.results.as_ref().unwrap().rows;
    assert!(rows[0].checked.is_none() && rows[1].checked.is_some());
    assert_eq!(rows[1].checked.as_ref().unwrap().state, State::Same);
}

/// A view whose two items have a second buy order each, so neither is flagged for having one.
async fn with_two_bids_each(name: &str) -> View {
    let mut view = View::new(name).await;
    view.market.change(|state| {
        let second = [
            order(24, Side::Buy, 1, 4, 19.0, 80),
            order(25, Side::Buy, 2, 4, 14.0, 80),
        ];
        state.orders.extend(second.map(|order| (2, order)));
    });
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    view
}

fn make_new(view: &View, types: &[i32]) {
    view.market.change(|state| {
        state.modified = Some(TAKEN + 60);
        for (_, order) in &mut state.orders {
            if order.is_buy_order && types.contains(&order.type_id) {
                order.issued = unix_now();
            }
        }
    });
}

#[tokio::test]
async fn a_haul_that_flags_hide_is_filtered_and_not_gone() {
    let mut view = with_two_bids_each("filtered_flags").await;
    view.press(KeyCode::Char('F'));
    view.idle().await;
    let before = view.app.selected_row().unwrap().deal.clone();
    make_new(&view, &[1, 2]);
    view.market
        .change(|state| state.orders[3].1.volume_remain = 70);
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Filtered);
    assert_eq!(checked.after, None);
    assert_eq!(row.deal, before, "what it was, and not what it would be");
    let without = checked.without.as_ref().unwrap();
    assert_eq!(without.by, crate::engine::Filter::FLAGS);
    assert!(without.meets_minimums);
    assert_eq!(without.flags, "N");
    assert!(without.totals[0] > 0.0 && without.totals[0] < before.profit);
    assert_eq!(checked.changes.len(), 1, "compared with what it would be");
    assert!(checked.changes[0].1.after.is_some());
    let (said, problem) = view.app.status.clone().unwrap();
    assert_eq!(
        said,
        "Re-checked, still profitable, but your filters leave it out: flag toggle (F)"
    );
    assert!(problem && said.chars().count() <= 80);
    // It can be re-checked again, and is back when the orders are no longer new.
    view.market.change(|state| {
        state.modified = Some(TAKEN + 120);
        state.orders.iter_mut().for_each(|it| it.1.issued = 0);
        state.orders[3].1.volume_remain = 80;
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let checked = view.app.selected_row().unwrap().checked.clone().unwrap();
    assert_eq!((checked.state, checked.without), (State::Same, None));
}

#[tokio::test]
async fn a_haul_that_a_bid_filter_drops_is_filtered_and_says_so() {
    let mut view = with_two_bids_each("filtered_bids").await;
    view.press(KeyCode::Char('v'));
    view.fill(Field::SkipBids, "1");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::MinProfit, "200");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 60);
        state.orders.retain(|(_, order)| order.order_id < 24);
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let checked = view.app.selected_row().unwrap().checked.clone().unwrap();
    assert_eq!(checked.state, State::Filtered);
    assert!(view.status().ends_with("leave it out: bid filters (v)"));
    // Both a filter and a minimum exclude it.
    view.market.change(|state| {
        state.modified = Some(TAKEN + 120);
        state.orders[4].1.price = 10.9;
        state.orders[3].1.price = 10.9;
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let checked = view.app.selected_row().unwrap().checked.clone().unwrap();
    assert_eq!(checked.state, State::Filtered);
    assert!(!checked.without.unwrap().meets_minimums);
    let said = view.status();
    assert!(
        said.ends_with("leave it out: bid filters (v). Below the minimums too"),
        "{said}"
    );
}

#[tokio::test]
async fn a_haul_whose_buyers_turned_out_to_be_npcs_is_filtered_and_says_so() {
    let statics = traded_statics(&[], &[1, 2, 3]);
    let mut view = View::with_deals_in(View::with_statics("filtered_npc", statics).await).await;
    assert_eq!(view.app.selected_row().unwrap().deal.lines.len(), 2);
    // Both items' only bids now last 365 days, which is what an NPC's do.
    view.market.change(|state| {
        state.modified = Some(TAKEN + 60);
        for (_, order) in &mut state.orders {
            if order.order_id == 21 || order.order_id == 22 {
                order.duration = 365;
            }
        }
    });
    let before = view.requests();
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let checked = view.app.selected_row().unwrap().checked.clone().unwrap();
    assert_eq!(checked.state, State::Filtered);
    assert_eq!(checked.without.unwrap().by, crate::engine::Filter::NPC);
    let said = view.status();
    assert!(
        said.ends_with("your filters leave it out: NPC buy orders left out (v)"),
        "{said}"
    );
    assert_eq!(view.requests() - before, 4, "the re-check's own requests");
    // With them let in, it is not left out by them.
    view.press(KeyCode::Char('v'));
    view.app.form.as_mut().unwrap().focus = Field::IncludeNpcOrders;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.selected_row().is_some());
}

#[tokio::test]
async fn a_part_that_flags_hide_is_an_ordinary_change() {
    let mut view = with_two_bids_each("filtered_part").await;
    view.press(KeyCode::Char('F'));
    view.idle().await;
    make_new(&view, &[2]);
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!((checked.state, &checked.without), (State::Changed, &None));
    assert_eq!(row.items, ["T1"]);
    assert_eq!(checked.changes.last().unwrap().1.after, None);
}

#[tokio::test]
async fn a_remainder_that_a_filter_keeps_below_the_minimums_says_so() {
    let mut view = with_two_bids_each("filtered_below").await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::MinProfit, "500");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.press(KeyCode::Char('F'));
    view.idle().await;
    make_new(&view, &[1]);
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::BelowMinimum);
    assert_eq!(row.items, ["T2"], "what the filters allow");
    assert_eq!(checked.changes[0].0, "T1");
    assert_eq!(checked.changes[0].1.after, None);
    assert_eq!(checked.after.unwrap()[0], row.deal.profit);
    assert!(checked.without.is_some());
    assert!(
        view.status()
            .ends_with(". It would without: flag toggle (F)")
    );
}

/// A view with the deals of two systems on screen, whose names are still being fetched.
async fn while_names_load(name: &str) -> View {
    let mut view = View::new(name).await;
    let slow = Duration::from_millis(500);
    view.market.change(|state| state.names_delay = slow);
    view.fill(Field::From, "S1");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(!has_names(&view.app), "they are not here yet");
    assert!(view.session.naming);
    asked_for_names(&view).await;
    view
}

/// Waits until the server has been asked for names, so what it answers is settled.
async fn asked_for_names(view: &View) {
    for _ in 0..2000 {
        if name_requests(view) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    assert!(name_requests(view) > 0, "it is never asked");
    tokio::time::sleep(Duration::from_millis(20)).await;
}

fn has_names(app: &App) -> bool {
    let rows = app.results.as_ref().map_or(&[][..], |it| &it.rows);
    let named = |row: &Row| row.from.starts_with("Station") && row.to.starts_with("Station");
    !rows.is_empty() && rows.iter().all(named)
}

fn name_requests(view: &View) -> usize {
    let targets = view.market.targets(0);
    targets.iter().filter(|it| it.contains("names")).count()
}

#[tokio::test]
async fn names_arrive_after_a_recheck_and_leave_it_as_it_is() {
    let mut view = while_names_load("names_after_r").await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 60);
        state.orders.retain(|(_, order)| order.order_id != 22);
        state.orders[0].1.price = 11.0;
        state.orders[2].1.price = 11.0;
    });
    view.press(KeyCode::Char('j'));
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert!(!has_names(&view.app), "the re-check is done first");
    let before = view.app.selected_row().unwrap().clone();
    let status = view.app.status.clone();
    assert_eq!(before.checked.as_ref().unwrap().state, State::Changed);
    view.app.detail_scroll = 3;
    view.until(has_names).await;
    let row = view.app.selected_row().unwrap();
    assert_eq!(view.app.selected, 1);
    assert_eq!(view.app.detail_scroll, 3);
    assert_eq!(view.app.status, status);
    assert_eq!((&row.deal, &row.checked), (&before.deal, &before.checked));
    assert_eq!((&row.items, &row.route), (&before.items, &before.route));
    assert_eq!(name_requests(&view), 1);
    assert!(!view.session.naming);
}

#[tokio::test]
async fn names_that_arrive_during_a_recheck_are_not_lost_with_its_row() {
    let mut view = while_names_load("names_during_r").await;
    view.market
        .change(|state| state.delay = Duration::from_millis(1500));
    view.press(KeyCode::Char('r'));
    view.until(has_names).await;
    assert_eq!(view.app.job, Some(Job::Recheck), "it is still running");
    view.idle().await;
    assert!(view.app.selected_row().unwrap().checked.is_some());
    assert!(has_names(&view.app));
}

#[tokio::test]
async fn a_station_name_is_sent_once_it_is_here() {
    let mut view = while_names_load("names_sent").await;
    view.press(KeyCode::Char('c'));
    view.press(KeyCode::Char('C'));
    assert_eq!(view.out, b"", "no ID is sent in place of a name");
    let why = "Nothing sent: the destination station's name is not known yet";
    assert_eq!(view.app.status, Some((why.to_string(), true)));
    view.until(has_names).await;
    let row = view.app.selected_row().unwrap();
    let names = [row.from.clone(), row.to.clone()];
    view.press(KeyCode::Char('c'));
    view.press(KeyCode::Char('C'));
    assert_eq!(clipboard(&view.out), names);
    assert_eq!(names[0], "Station 60000001");
    let said = "Sent the destination station's name to the clipboard; the terminal may block it";
    assert_eq!(view.app.status, Some((said.to_string(), false)));
}

#[tokio::test]
async fn names_arrive_in_the_list_of_a_second_search() {
    let mut view = while_names_load("names_second").await;
    view.press(KeyCode::Char('s'));
    view.idle().await;
    let sort = |app: &App| app.results.as_ref().unwrap().options.params.sort;
    assert_eq!(sort(&view.app), crate::deals::SortKey::Profit);
    assert!(!has_names(&view.app), "the search does not wait for them");
    view.press(KeyCode::Char('j'));
    let pairs = |app: &App| -> Vec<_> {
        let rows = &app.results.as_ref().unwrap().rows;
        rows.iter()
            .map(|row| (row.deal.from, row.deal.to))
            .collect()
    };
    let before = pairs(&view.app);
    view.until(has_names).await;
    assert_eq!(sort(&view.app), crate::deals::SortKey::Profit);
    assert_eq!(pairs(&view.app), before);
    assert_eq!(view.app.selected, 1);
    assert!(!view.session.naming, "all of them are here");
    assert_eq!(name_requests(&view), 1, "and were asked for once");
}

#[tokio::test]
async fn names_that_a_newer_list_lacks_are_fetched_after_the_others() {
    let mut view = View::new("names_again").await;
    let slow = Duration::from_millis(500);
    view.market.change(|state| state.names_delay = slow);
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S2");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::To, "S4");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.session.naming && view.session.naming_again);
    view.until(has_names).await;
    assert_eq!(view.app.selected_row().unwrap().to, "Station 60000004");
    assert_eq!(name_requests(&view), 2);
    assert!(!view.session.naming && !view.session.naming_again);
}

#[tokio::test]
async fn a_stopped_recheck_does_not_stop_the_names() {
    let mut view = while_names_load("names_stopped").await;
    view.press(KeyCode::Char('r'));
    view.press(KeyCode::Esc);
    assert_eq!(view.app.job, None);
    view.until(has_names).await;
    assert_eq!(view.app.selected_row().unwrap().checked, None);
    assert_eq!(view.status(), "Stopped");
}

#[tokio::test]
async fn names_arrive_while_a_scan_runs_and_after_it_is_stopped() {
    let mut view = while_names_load("names_scan").await;
    view.market
        .change(|state| state.delay = Duration::from_millis(1500));
    view.press(KeyCode::Char('u'));
    view.until(has_names).await;
    assert_eq!(view.app.job, Some(Job::Scan));
    view.press(KeyCode::Esc);
    assert!(has_names(&view.app));
}

#[tokio::test]
async fn names_that_failed_are_asked_for_again_for_a_newer_list() {
    let mut view = View::new("names_failed_again").await;
    view.market.change(|state| {
        state.names_delay = Duration::from_millis(500);
        state.refused.push("/universe/names");
    });
    view.fill(Field::From, "S1");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.press(KeyCode::Char('s'));
    view.idle().await;
    asked_for_names(&view).await;
    view.market.change(|state| state.refused.clear());
    view.until(has_names).await;
    assert_eq!(name_requests(&view), 2);
    let warnings = &view.app.results.as_ref().unwrap().warnings;
    assert!(warnings.is_empty(), "nothing is lacking: {warnings:?}");
}

#[tokio::test]
async fn a_list_that_lacks_no_name_gets_no_warning_of_an_older_one() {
    let mut view = View::with_deals("names_old_warning").await;
    let shown = view.app.results.clone();
    view.session.naming = true;
    let message = Message {
        run: None,
        event: Event::Named(Some("refused".to_string())),
    };
    assert!(view.session.sender.send(message).is_ok());
    view.session.receive(&mut view.app, &mut view.receiver);
    assert_eq!(view.app.results, shown);
    assert!(!view.session.naming);
}

#[tokio::test]
async fn nothing_is_asked_for_where_every_name_is_known() {
    let mut view = View::with_deals("names_known").await;
    let before = name_requests(&view);
    view.press(KeyCode::Char('s'));
    view.idle().await;
    assert!(has_names(&view.app));
    assert!(!view.session.naming);
    assert_eq!(name_requests(&view), before);
}

#[tokio::test]
async fn names_that_arrived_during_a_search_are_in_its_list() {
    let mut view = View::with_deals("names_found").await;
    let before = view.requests();
    let mut results = view.app.results.clone().unwrap();
    results.rows[0].from = "S1 (station 60000001)".to_string();
    let reporter = Reporter {
        run: view.session.run,
        sender: view.session.sender.clone(),
    };
    reporter.send(Event::Found(Box::new(results), "found".to_string()));
    view.session.receive(&mut view.app, &mut view.receiver);
    assert_eq!(view.app.selected_row().unwrap().from, "Station 60000001");
    assert_eq!(view.requests(), before);
}

/// The lines of the selected deal, when its window opens.
fn lines_of(view: &mut View) -> Option<String> {
    view.press(KeyCode::Char('e'));
    if view.app.overlay == Overlay::None {
        return None;
    }
    assert_eq!(view.app.overlay, Overlay::Order(None));
    view.out.clear();
    view.press(KeyCode::Char('c'));
    let sent = clipboard(&view.out);
    assert_eq!(sent.len(), 1, "{sent:?}");
    view.press(KeyCode::Esc);
    assert_eq!(view.app.overlay, Overlay::None);
    sent.into_iter().next()
}

#[tokio::test]
async fn an_order_is_sent_by_c_alone_and_asks_nobody() {
    let mut view = View::with_deals("order").await;
    let (before, shown) = (view.requests(), view.app.results.clone());
    view.press(KeyCode::Char('e'));
    view.press(KeyCode::Down);
    view.press(KeyCode::Up);
    view.press(KeyCode::Char('e'));
    assert_eq!(view.app.overlay, Overlay::None);
    assert_eq!(view.out, b"", "opening and closing writes nothing");
    assert_eq!(lines_of(&mut view).unwrap(), "T1\t80\nT2\t40\n");
    view.press(KeyCode::Char('c'));
    let sent = clipboard(&view.out);
    assert_eq!(sent[1..], ["Station 60000001"], "the window is closed");
    assert_eq!((view.app.job, view.requests()), (None, before));
    assert_eq!(view.app.results, shown);
}

#[tokio::test]
async fn the_order_of_a_deal_that_changed_has_what_the_recheck_found() {
    let mut view = View::with_deals("order_changed").await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.volume_remain = 70;
        state.orders.retain(|(_, order)| order.order_id != 22);
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.checked.as_ref().unwrap().state, State::Changed);
    assert_eq!((row.deal.cost, row.deal.as_of), (700.0, Some(TAKEN + 300)));
    assert_eq!(lines_of(&mut view).unwrap(), "T1\t70\n");
}

#[tokio::test]
async fn the_order_of_a_deal_that_is_the_same_or_below_the_minimums_is_sent() {
    let mut view = View::with_deals("order_same").await;
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let state = |view: &View| {
        view.app
            .selected_row()
            .unwrap()
            .checked
            .clone()
            .unwrap()
            .state
    };
    assert_eq!(state(&view), State::Same);
    assert_eq!(lines_of(&mut view).unwrap(), "T1\t80\nT2\t40\n");
    view.press(KeyCode::Char('f'));
    view.fill(Field::MinProfit, "800");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[4].1.volume_remain = 12;
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(state(&view), State::BelowMinimum);
    assert_eq!(lines_of(&mut view).unwrap(), "T1\t80\nT2\t12\n");
}

#[tokio::test]
async fn a_failed_recheck_leaves_the_order_as_it_was() {
    let mut view = View::with_deals("order_failed").await;
    view.market.change(|state| state.refused.push("type_id"));
    for _ in 0..2 {
        view.press(KeyCode::Char('r'));
        view.idle().await;
        let row = view.app.selected_row().unwrap();
        assert_eq!(row.checked.as_ref().unwrap().state, State::Failed);
        assert_eq!(lines_of(&mut view).unwrap(), "T1\t80\nT2\t40\n");
    }
}

#[tokio::test]
async fn a_failed_recheck_does_not_make_a_deal_that_is_gone_exportable() {
    let mut view = View::with_deals("order_gone").await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders.retain(|(_, order)| !order.is_buy_order);
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let gone = "Not exported: a re-check found it gone, and its figures are from before it";
    assert_eq!(lines_of(&mut view), None);
    assert_eq!(view.app.status, Some((gone.to_string(), true)));
    view.market.change(|state| state.refused.push("type_id"));
    for _ in 0..2 {
        view.press(KeyCode::Char('r'));
        view.idle().await;
        let row = view.app.selected_row().unwrap();
        assert_eq!(row.checked.as_ref().unwrap().state, State::Failed);
        assert_eq!(lines_of(&mut view), None);
        assert_eq!(view.app.status, Some((gone.to_string(), true)));
    }
    view.press(KeyCode::Char('c'));
    assert_eq!(
        clipboard(&view.out),
        ["Station 60000001"],
        "the station, not the lines"
    );
    view.out.clear();
    // It is back, and then a failure leaves it as that found it.
    view.market.change(|state| {
        state.refused.clear();
        state.modified = Some(TAKEN + 600);
        state.orders.push((2, order(21, Side::Buy, 1, 4, 20.0, 60)));
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(lines_of(&mut view).unwrap(), "T1\t60\n");
    view.market.change(|state| state.refused.push("type_id"));
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(lines_of(&mut view).unwrap(), "T1\t60\n");
}

#[tokio::test]
async fn a_deal_that_filters_leave_out_is_not_exported() {
    let mut view = with_two_bids_each("order_filtered").await;
    view.press(KeyCode::Char('F'));
    view.idle().await;
    make_new(&view, &[1, 2]);
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let left_out = "Not exported: in a re-check your filters left it out. Its figures are older";
    assert_eq!(lines_of(&mut view), None);
    assert_eq!(view.app.status, Some((left_out.to_string(), true)));
    view.market.change(|state| state.refused.push("type_id"));
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(lines_of(&mut view), None);
    assert_eq!(view.app.status, Some((left_out.to_string(), true)));
}

#[tokio::test]
async fn a_part_that_is_left_out_is_not_in_the_order() {
    let mut view = with_two_bids_each("order_part").await;
    let all = lines_of(&mut view).unwrap();
    assert!(all.contains("T2\t"), "{all}");
    view.press(KeyCode::Char('F'));
    view.idle().await;
    make_new(&view, &[2]);
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(lines_of(&mut view).unwrap(), "T1\t100\n");
}

#[tokio::test]
async fn an_order_window_closes_when_its_recheck_or_a_search_lands() {
    let mut view = View::with_deals("order_lands").await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.volume_remain = 70;
        state.delay = Duration::from_millis(50);
    });
    view.press(KeyCode::Char('r'));
    view.press(KeyCode::Char('e'));
    assert_eq!(view.app.overlay, Overlay::Order(None), "it can be read");
    view.press(KeyCode::Char('c'));
    assert_eq!(clipboard(&view.out), ["T1\t80\nT2\t40\n"], "what is shown");
    view.idle().await;
    assert_eq!(view.app.overlay, Overlay::None);
    let said = view.status();
    assert!(
        said.starts_with("Order window closed. Re-checked, 1 item changed"),
        "{said}"
    );
    view.press(KeyCode::Char('c'));
    let sent = clipboard(&view.out);
    assert_eq!(sent[1..], ["Station 60000001"], "a late key sends no lines");
    assert_eq!(lines_of(&mut view).unwrap(), "T1\t70\nT2\t40\n");
    view.press(KeyCode::Char('s'));
    view.press(KeyCode::Char('e'));
    assert_eq!(view.app.overlay, Overlay::Order(None));
    view.idle().await;
    assert_eq!(view.app.overlay, Overlay::None);
    assert!(
        view.status()
            .starts_with("Order window closed. Nothing was fetched. ")
    );
}

#[tokio::test]
async fn an_order_window_stays_when_the_recheck_of_another_deal_lands() {
    let mut view = with_two_places("order_other").await;
    view.market
        .change(|state| state.delay = Duration::from_millis(50));
    let expected = order::text(&view.app.results.as_ref().unwrap().rows[1]);
    view.press(KeyCode::Char('r'));
    view.press(KeyCode::Char('j'));
    view.press(KeyCode::Char('e'));
    view.idle().await;
    assert_eq!(view.app.overlay, Overlay::Order(None));
    assert!(view.status().starts_with("Re-checked"), "{}", view.status());
    view.press(KeyCode::Char('c'));
    assert_eq!(clipboard(&view.out), [expected]);
}

#[tokio::test]
async fn the_order_is_that_of_the_deal_selected_in_the_list_turned_round() {
    let mut view = with_two_places("order_turned").await;
    let rows = view.app.results.as_ref().unwrap().rows.clone();
    let texts: Vec<String> = rows.iter().map(order::text).collect();
    assert_ne!(texts[0], texts[1]);
    assert_eq!(lines_of(&mut view).unwrap(), texts[0]);
    view.press(KeyCode::Char('S'));
    assert_eq!(lines_of(&mut view).unwrap(), texts[0], "it stays selected");
    view.press(KeyCode::Home);
    assert_eq!(lines_of(&mut view).unwrap(), texts[1]);
    // The re-check of the deal in the window is told from that of another there too.
    view.market
        .change(|state| state.delay = Duration::from_millis(50));
    view.press(KeyCode::Char('r'));
    view.press(KeyCode::Char('e'));
    view.idle().await;
    assert_eq!(view.app.overlay, Overlay::None);
}

#[tokio::test]
async fn an_order_window_goes_on_while_names_arrive() {
    let mut view = while_names_load("order_names").await;
    view.press(KeyCode::Char('e'));
    let expected = order::text(view.app.selected_row().unwrap());
    view.until(has_names).await;
    assert_eq!(view.app.overlay, Overlay::Order(None));
    view.press(KeyCode::Char('c'));
    assert_eq!(clipboard(&view.out), [expected]);
}

/// A row taken through re-checks that find `found`, one every 100 seconds from 100 on.
fn rechecked_by(view: &View, found: &[&str]) -> Row {
    let row = view.app.selected_row().unwrap();
    let options = view.app.results.as_ref().unwrap().options.clone();
    let mut rechecked = row.clone();
    for (number, what) in found.iter().enumerate() {
        let left_out = crate::engine::LeftOut {
            by: crate::engine::Filter::FLAGS,
            deal: row.deal.clone(),
        };
        let found = crate::engine::Rechecked {
            deal: (*what == "same").then(|| row.deal.clone()),
            left_out: (*what == "filtered").then_some(left_out),
            problems: vec![format!("problem {number}")],
            replaced: *what != "failed",
            unreplaced: BTreeSet::new(),
            assets_problem: None,
        };
        let at = 100 * (number as i64 + 1);
        rechecked = rechecked.rechecked(found, &options, &view.session.engine, at);
    }
    rechecked
}

#[tokio::test]
async fn failed_rechecks_keep_the_last_answer_and_when_it_was() {
    /// What re-checks find, what the row is shown as after them, and the answer it is lost by.
    type Case = (&'static [&'static str], State, Option<(State, i64)>);
    let view = View::with_deals("last_answer").await;
    let cases: [Case; 14] = [
        (&["failed"], State::Failed, None),
        (&["failed", "failed"], State::Failed, None),
        (&["gone"], State::Gone, Some((State::Gone, 100))),
        (&["gone", "failed"], State::Gone, Some((State::Gone, 100))),
        (
            &["gone", "failed", "failed"],
            State::Gone,
            Some((State::Gone, 100)),
        ),
        (
            &["gone", "failed", "gone"],
            State::Gone,
            Some((State::Gone, 300)),
        ),
        (
            &["gone", "failed", "gone", "failed"],
            State::Gone,
            Some((State::Gone, 300)),
        ),
        (&["gone", "failed", "same"], State::Partly, None),
        (&["gone", "failed", "same", "failed"], State::Failed, None),
        (
            &["filtered", "failed"],
            State::Filtered,
            Some((State::Filtered, 100)),
        ),
        (
            &["filtered", "failed", "failed"],
            State::Filtered,
            Some((State::Filtered, 100)),
        ),
        (
            &["filtered", "failed", "gone"],
            State::Gone,
            Some((State::Gone, 300)),
        ),
        (
            &["gone", "filtered", "failed"],
            State::Filtered,
            Some((State::Filtered, 200)),
        ),
        (
            &["failed", "filtered", "failed"],
            State::Filtered,
            Some((State::Filtered, 200)),
        ),
    ];
    for (found, shown, last) in cases {
        let row = rechecked_by(&view, found);
        assert_eq!(row.state(), Some(shown), "{found:?}");
        let lost = row.lost().map(|it| (it.state, it.at));
        assert_eq!(lost, last, "{found:?}");
        let refused = order::refusal(&row).is_some();
        assert_eq!(refused, last.is_some(), "{found:?}");
        // The answer is kept whole, and not one inside another.
        if let Some(lost) = row.lost() {
            assert_eq!(lost.problems, [format!("problem {}", lost.at / 100 - 1)]);
            assert_eq!(lost.without.is_some(), lost.state == State::Filtered);
            assert_eq!(lost.earlier, None, "{found:?}");
        }
        let checked = row.checked.as_ref().unwrap();
        assert_eq!(
            checked.at,
            100 * found.len() as i64,
            "the last one is dated too"
        );
        assert_eq!(row.deal, view.app.selected_row().unwrap().deal);
    }
    assert_eq!(view.app.selected_row().unwrap().state(), None);
}

#[tokio::test]
async fn the_footer_says_what_was_last_found_when_nothing_new_could_be_fetched() {
    let view = View::with_deals("last_said").await;
    let said = |found: &[&str]| said_of(&rechecked_by(&view, found), 2);
    let gone = "Nothing could be re-checked. Last found: gone. See the details";
    let filtered = "Nothing could be re-checked. Last found: left out by filters. See the details";
    let filtered = filtered.to_string();
    assert!(filtered.len() <= 80);
    for found in [&["gone", "failed"][..], &["gone", "failed", "failed"]] {
        assert_eq!(said(found), (gone.to_string(), true));
    }
    assert_eq!(said(&["filtered", "failed"]), (filtered, true));
    let plain = "Nothing could be re-checked. 1 listing could not be replaced, see the details";
    for found in [&["failed"][..], &["gone", "same", "failed"]] {
        assert_eq!(said(found), (plain.to_string(), true));
    }
}

fn row_of(view: &View) -> &Row {
    view.app.selected_row().unwrap()
}

#[tokio::test]
async fn a_deal_that_is_gone_stays_so_until_a_recheck_can_fetch_something() {
    let mut view = View::with_deals("stays_gone").await;
    let before = row_of(&view).deal.clone();
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders.retain(|(_, order)| !order.is_buy_order);
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let answer = row_of(&view).checked.clone();
    view.market.change(|state| state.refused.push("type_id"));
    for _ in 0..2 {
        view.press(KeyCode::Char('r'));
        view.idle().await;
        let row = row_of(&view);
        assert_eq!(row.checked.as_ref().unwrap().state, State::Failed);
        assert_eq!(
            (row.state(), row.lost()),
            (Some(State::Gone), answer.as_ref())
        );
        assert_eq!(row.checked.as_ref().unwrap().problems.len(), 4);
        assert_eq!(row.deal, before);
        assert!(
            view.status().contains("Last found: gone"),
            "{}",
            view.status()
        );
        assert!(view.app.status.as_ref().unwrap().1);
    }
    // Asked again and answered, it is gone once more.
    view.market.change(|state| {
        state.refused.clear();
        state.modified = Some(TAKEN + 600);
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let checked = row_of(&view).checked.clone().unwrap();
    assert_eq!((checked.state, checked.earlier), (State::Gone, None));
    assert!(view.status().contains("it is gone"));
    // And back, after another failure in between.
    view.market.change(|state| state.refused.push("type_id"));
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(row_of(&view).state(), Some(State::Gone));
    view.market.change(|state| {
        state.refused.clear();
        state.modified = Some(TAKEN + 900);
        state.orders.push((2, order(21, Side::Buy, 1, 4, 20.0, 60)));
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(
        (row_of(&view).state(), row_of(&view).lost()),
        (Some(State::Changed), None)
    );
    assert_eq!(row_of(&view).items, ["T1"]);
    let names = &row_of(&view).checked.as_ref().unwrap().changes;
    assert_eq!(
        names.len(),
        2,
        "compared with what it was before it was gone"
    );
}

#[tokio::test]
async fn a_deal_that_is_left_out_stays_so_when_nothing_can_be_fetched() {
    let mut view = with_two_bids_each("stays_filtered").await;
    view.press(KeyCode::Char('F'));
    view.idle().await;
    make_new(&view, &[1, 2]);
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let answer = row_of(&view).checked.clone();
    assert!(answer.as_ref().unwrap().without.is_some());
    view.market.change(|state| state.refused.push("type_id"));
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = row_of(&view);
    assert_eq!(
        (row.state(), row.lost()),
        (Some(State::Filtered), answer.as_ref())
    );
    assert!(view.status().contains("Last found: left out by filters"));
    assert!(row.matches("t1"), "it is still found by a name");
    // A search lists what there is, and forgets what re-checks found.
    view.press(KeyCode::Char('F'));
    view.idle().await;
    assert_eq!(row_of(&view).checked, None);
}

// Items of interest (ADR 0015).

const SCORED: &str =
    "2 items paid alone in the hold. 2 are of interest for holds of 512 to 1,023 m3";

/// Makes `types` the only items of interest for holds of 1,000 m3, each paying from `from` to `to`.
fn interested(view: &View, types: &[i32], (from, to): (i32, i32)) {
    let mut interest = view.session.engine.interest.lock().unwrap();
    *interest = Interest::default();
    // Region 2 has system 4.
    let system = |region| if region == 2 { 4 } else { region };
    let paid = Paid {
        from,
        to,
        from_system: system(from),
        to_system: system(to),
        structure: false,
        per_jump: 1.0,
        at: TAKEN,
    };
    let found = types.iter().map(|&type_id| (type_id, vec![paid])).collect();
    interest.rescore(9, found, |_| true, TAKEN);
}

#[tokio::test]
async fn a_scan_scores_the_items_keeps_them_and_marks_them() {
    let view = View::with_deals("interest_scan").await;
    assert!(
        view.app.log.contains(&SCORED.to_string()),
        "{:?}",
        view.app.log
    );
    assert!(view.dir.join("data").join(crate::interest::FILE).exists());
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.of_interest, BTreeSet::from([1, 2]));
    assert!(view.app.results.as_ref().unwrap().warnings.is_empty());
    let read = Interest::load(&view.dir.join("data"));
    assert_eq!(read.types(9), BTreeSet::from([1, 2]));
}

#[tokio::test]
async fn a_search_in_memory_scores_nothing() {
    let mut view = View::with_deals("interest_search").await;
    interested(&view, &[3], (1, 2));
    view.press(KeyCode::Char('s'));
    view.idle().await;
    assert_eq!(
        view.session.engine.interest_types(1000.0),
        BTreeSet::from([3])
    );
    assert!(view.app.selected_row().unwrap().of_interest.is_empty());
}

#[tokio::test]
async fn i_fetches_whole_books_where_they_cost_less_and_searches_again() {
    let mut view = View::with_deals("interest_books").await;
    let before = view.requests();
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
    });
    view.press(KeyCode::Char('i'));
    assert_eq!(view.app.job, Some(Job::Interest));
    assert_eq!(view.app.rechecking, (0, 2));
    assert_eq!(
        view.status(),
        "Fetching 2 items of interest with 2 requests, about 4 tokens"
    );
    view.idle().await;
    assert_eq!(view.app.rechecking, (2, 2));
    let mut targets = view.market.targets(before);
    targets.retain(|it| !it.starts_with("/universe/names"));
    targets.sort();
    assert_eq!(
        targets,
        [
            "/markets/1/orders/?order_type=sell&page=1",
            "/markets/2/orders/?order_type=buy&page=1",
        ]
    );
    let status = view.status();
    assert!(
        status.starts_with("Fetched 2 items of interest: 0 listings and 2 region books. "),
        "{status}"
    );
    assert!(status.contains("pairs could be profitable"), "{status}");
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.deal.lines[0].highest_ask, 12.0);
    assert_eq!(row.deal.as_of, Some(TAKEN + 300));
    assert_eq!(row.of_interest, BTreeSet::from([1, 2]));
    assert!(!view.app.log.iter().any(|line| line.contains("could not")));
}

#[tokio::test]
async fn i_fetches_by_item_where_that_costs_less() {
    let mut view = View::with_deals("interest_items").await;
    interested(&view, &[1], (1, 2));
    let before = view.requests();
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
        state.orders[1].1.price = 12.0;
    });
    view.press(KeyCode::Char('i'));
    view.idle().await;
    let mut targets = view.market.targets(before);
    targets.retain(|it| !it.starts_with("/universe/names"));
    targets.sort();
    assert_eq!(
        targets,
        [
            "/markets/1/orders/?order_type=sell&type_id=1&page=1",
            "/markets/2/orders/?order_type=buy&type_id=1&page=1",
        ]
    );
    assert!(
        view.status()
            .starts_with("Fetched 1 item of interest: 2 listings and 0 region books. ")
    );
    let row = view.app.selected_row().unwrap();
    let ask = |type_id| {
        let line = row.deal.lines.iter().find(|line| line.type_id == type_id);
        line.unwrap().highest_ask
    };
    assert_eq!((ask(1), ask(2)), (12.0, 10.0), "item 2 was not fetched");
    assert_eq!(row.deal.as_of, Some(TAKEN));
    assert_eq!(row.of_interest, BTreeSet::from([1]));
    let results = view.app.results.as_ref().unwrap();
    assert_eq!(results.taken, Some((TAKEN, TAKEN + 300)));
    let spent = "The order requests of the refresh of the items of interest spent 4 tokens by \
                 ESI's count, over 2 responses";
    assert!(
        view.app.log.contains(&spent.to_string()),
        "{:?}",
        view.app.log
    );
}

#[tokio::test]
async fn i_says_what_could_not_be_replaced() {
    let mut view = View::with_deals("interest_failed").await;
    interested(&view, &[1], (1, 2));
    view.market
        .change(|state| state.refused.push("order_type=sell&type_id=1&"));
    view.press(KeyCode::Char('i'));
    view.idle().await;
    let status = view.status();
    assert!(
        status.starts_with("Fetched 1 item of interest, 0 of them in full: 1 listing and 0 region books. 1 could not be replaced, see w. "),
        "{status}"
    );
    let logged = view.app.log.iter().any(|line| {
        line.starts_with("T1: the sell orders in R1 could not be fetched, the older ones are kept")
    });
    assert!(logged, "{:?}", view.app.log);
}

#[tokio::test]
async fn i_without_items_of_interest_fetches_nothing_and_says_why() {
    let mut view = View::with_deals("interest_none").await;
    let before = view.requests();
    interested(&view, &[], (1, 2));
    view.press(KeyCode::Char('i'));
    assert_eq!(view.app.job, None);
    assert_eq!(
        view.app.status,
        Some((
            "No items of interest are known for holds of 512 to 1,023 m3. A scan (u) scores them"
                .to_string(),
            true
        ))
    );
    interested(&view, &[1, 2], (7, 7));
    view.press(KeyCode::Char('i'));
    assert_eq!(view.app.job, None);
    assert_eq!(
        view.status(),
        "None of the 2 items of interest for holds of 512 to 1,023 m3 paid in the regions in memory"
    );
    assert_eq!(view.requests(), before);
}

#[tokio::test]
async fn a_stopped_fetch_of_the_items_of_interest_leaves_the_list() {
    let mut view = View::with_deals("interest_stopped").await;
    let shown = view.app.results.clone();
    view.market.change(|state| {
        state.delay = Duration::from_millis(100);
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
    });
    view.press(KeyCode::Char('i'));
    tokio::time::sleep(Duration::from_millis(20)).await;
    view.press(KeyCode::Esc);
    assert_eq!((view.app.job, view.status()), (None, "Stopped".to_string()));
    tokio::time::sleep(Duration::from_millis(400)).await;
    view.session.receive(&mut view.app, &mut view.receiver);
    assert_eq!(view.app.results, shown);
    // Nothing was merged, so a search in memory finds what it found before.
    view.press(KeyCode::Char('s'));
    view.idle().await;
    view.press(KeyCode::Char('s'));
    view.idle().await;
    view.press(KeyCode::Char('s'));
    view.idle().await;
    view.press(KeyCode::Char('s'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.deal, shown.unwrap().rows[0].deal);
}

#[tokio::test]
async fn i_says_how_many_items_paid_outside_the_regions_in_memory() {
    let mut view = View::with_deals("interest_elsewhere").await;
    {
        let mut interest = view.session.engine.interest.lock().unwrap();
        *interest = Interest::default();
        let paid = |from, to, from_system, to_system| Paid {
            from,
            to,
            from_system,
            to_system,
            structure: false,
            per_jump: 1.0,
            at: TAKEN,
        };
        let found = [(1, vec![paid(1, 2, 1, 4)]), (2, vec![paid(7, 7, 7, 7)])];
        interest.rescore(9, found.into(), |_| true, TAKEN);
    }
    view.press(KeyCode::Char('i'));
    assert_eq!(
        view.status(),
        "Fetching 1 items of interest with 2 requests, about 4 tokens"
    );
    view.idle().await;
    let status = view.status();
    assert!(
        status.starts_with(
            "Fetched 1 item of interest: 2 listings and 0 region books. 1 paid outside the \
             regions in memory. "
        ),
        "{status}"
    );
}

#[tokio::test]
async fn the_marks_follow_the_items_of_a_recheck() {
    let mut view = View::with_deals("interest_recheck").await;
    assert_eq!(
        view.app.selected_row().unwrap().of_interest,
        BTreeSet::from([1, 2])
    );
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders.retain(|(_, order)| order.order_id != 22);
    });
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    assert_eq!(row.items, ["T1"]);
    assert_eq!(row.of_interest, BTreeSet::from([1]));
}

#[tokio::test]
async fn scores_that_cannot_be_kept_are_a_warning() {
    let mut view = View::with_deals("interest_unsaved").await;
    let file = view.dir.join("data").join(crate::interest::FILE);
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir_all(&file).unwrap();
    view.press(KeyCode::Char('u'));
    view.idle().await;
    let warnings = &view.app.results.as_ref().unwrap().warnings;
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with(&format!("{SCORED}. They could not be saved: ")),
        "{warnings:?}"
    );
    let logged = view.app.log.iter().filter(|line| line.starts_with(SCORED));
    assert_eq!(logged.count(), 2);
}

#[tokio::test]
async fn a_damaged_file_is_a_warning_until_a_scan_replaces_it() {
    let mut view = View::with_deals("interest_damaged").await;
    let data = view.dir.join("data");
    std::fs::write(data.join(crate::interest::FILE), "{").unwrap();
    *view.session.engine.interest.lock().unwrap() = Interest::load(&data);
    view.press(KeyCode::Char('F'));
    view.idle().await;
    let warnings = &view.app.results.as_ref().unwrap().warnings;
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("damaged"), "{warnings:?}");
    view.press(KeyCode::Char('u'));
    view.idle().await;
    assert!(view.app.results.as_ref().unwrap().warnings.is_empty());
    assert_eq!(Interest::load(&data).note, None);
}

/// The favorite of a haul from the station of system `from` to that of system `to`, with the
/// figures of `deal`. The test world has a station numbered 60,000,000 plus its system in each.
fn favorite_between(deal: &Deal, from: i32, to: i32, names: (&str, &str)) -> Favorite {
    let spot = |system: i32| Spot {
        system,
        location: 60_000_000 + i64::from(system),
    };
    let mut favorite = Favorite::from_deal(deal, names.0.into(), names.1.into(), 7);
    (favorite.from, favorite.to) = (spot(from), spot(to));
    favorite
}

/// The favorites kept in the view's store, and what could not be read of them.
fn kept(view: &View) -> favorites::Kept {
    favorites::load_from(&FileStore::new(view.dir.join("config")))
}

#[tokio::test]
async fn marking_keeps_a_favorite_and_each_search_checks_it() {
    let mut view = View::with_deals("favorite_check").await;
    let first = view.app.selected_row().unwrap().deal.clone();
    view.press(KeyCode::Char('m'));
    let said = view.status();
    assert_eq!(
        said, "Marked as a favorite: Station 60000001 to Station 60000004",
        "{said}"
    );
    let saved = kept(&view);
    assert_eq!(saved.note, None);
    let favorite = saved.favorites.first().unwrap();
    assert_eq!(saved.favorites.len(), 1);
    assert_eq!(
        (favorite.from.location, favorite.to.location),
        (60_000_001, 60_000_004)
    );
    assert_eq!(favorite.from_name, "Station 60000001");
    assert_eq!(favorite.to_name, "Station 60000004");
    assert_eq!(favorite.figures.profit, first.profit);
    assert!(!favorite.gone);
    // The price of one item rises, so the deal between them earns less.
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
    });
    view.press(KeyCode::Char('u'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    assert_ne!(row.deal.profit, first.profit);
    let favorite = view.app.favorites.first().unwrap().clone();
    assert_eq!(favorite.figures.profit, row.deal.profit);
    assert_eq!(favorite.figures.seen, row.deal.as_of.unwrap());
    assert_eq!(kept(&view).favorites.first(), Some(&favorite), "and kept");
    // Nobody wants the goods any more: no deal, and the favorite is gone, with its last figures.
    view.market.change(|state| {
        state.modified = Some(TAKEN + 600);
        state
            .orders
            .retain(|(_, order)| !(order.is_buy_order && order.system_id == 4));
    });
    view.press(KeyCode::Char('u'));
    view.idle().await;
    assert!(view.app.selected_row().is_none());
    let gone = view.app.favorites.first().unwrap().clone();
    assert!(gone.gone);
    assert_eq!(gone.figures, favorite.figures);
    assert_eq!(kept(&view).favorites.first(), Some(&gone), "gone is kept");
    // The deal comes back, and the favorite is no longer gone.
    view.market.change(|state| {
        state.modified = Some(TAKEN + 900);
        state.orders.push((2, order(21, Side::Buy, 1, 4, 20.0, 80)));
    });
    view.press(KeyCode::Char('u'));
    view.idle().await;
    let back = view.app.favorites.first().unwrap().clone();
    assert!(!back.gone);
    assert_eq!(
        back.figures.profit,
        view.app.selected_row().unwrap().deal.profit
    );
    assert_eq!(kept(&view).favorites.first(), Some(&back));
}

#[tokio::test]
async fn a_search_that_does_not_cover_a_favorite_leaves_it_as_it_was() {
    let mut view = View::with_deals("favorite_uncovered").await;
    // Systems 2 and 3 are not among the places this search is asked for.
    let deal = &view.app.selected_row().unwrap().deal;
    let elsewhere = favorite_between(deal, 2, 3, ("Two", "Three"));
    view.app.favorites.mark(elsewhere.clone());
    view.market
        .change(|state| state.modified = Some(TAKEN + 300));
    view.press(KeyCode::Char('u'));
    view.idle().await;
    assert_eq!(view.app.favorites.first(), Some(&elsewhere));
    // Nothing changed, so nothing was written.
    assert_eq!(kept(&view).favorites.len(), 0);
}

#[tokio::test]
async fn a_favorite_below_the_depth_of_the_list_is_not_gone() {
    let mut view = View::new("favorite_depth").await;
    view.fill(Field::From, "S1");
    view.fill(Field::To, "any");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    let count = view.app.results.as_ref().unwrap().rows.len();
    assert!(count >= 2, "{count} deals");
    for _ in 0..count {
        view.press(KeyCode::Char('m'));
        view.press(KeyCode::Down);
    }
    let before: Vec<_> = view.app.favorites.iter().cloned().collect();
    assert_eq!(before.len(), count);
    // Only the best deal is listed, in memory.
    view.press(KeyCode::Char('v'));
    view.fill(Field::Depth, "1");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(view.app.results.as_ref().unwrap().rows.len(), 1);
    // The ones that are not listed are checked on their own, and are found.
    let after: Vec<_> = view.app.favorites.iter().cloned().collect();
    assert!(after.iter().all(|favorite| !favorite.gone), "{after:?}");
    assert_eq!(
        after.iter().map(|it| it.figures.profit).collect::<Vec<_>>(),
        before
            .iter()
            .map(|it| it.figures.profit)
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn the_favorites_keep_each_removal_and_each_move() {
    let mut view = View::with_deals("favorite_list").await;
    let deal = view.app.selected_row().unwrap().deal.clone();
    for number in 0..3 {
        let name = format!("Name{number}");
        let mut favorite = favorite_between(&deal, 1, 4, (&name, "To"));
        favorite.from.location += number;
        view.app.favorites.mark(favorite);
    }
    let names = |favorites: &Favorites| -> Vec<String> {
        favorites.iter().map(|it| it.from_name.clone()).collect()
    };
    view.press(KeyCode::Char('M'));
    assert_eq!(view.app.listing, Listing::Favorites);
    view.press(KeyCode::Char('J'));
    assert_eq!(names(&kept(&view).favorites), ["Name1", "Name0", "Name2"]);
    view.press(KeyCode::Char('J'));
    assert_eq!(names(&kept(&view).favorites), ["Name1", "Name2", "Name0"]);
    view.press(KeyCode::Char('K'));
    assert_eq!(names(&kept(&view).favorites), ["Name1", "Name0", "Name2"]);
    view.press(KeyCode::Char('d'));
    assert_eq!(names(&kept(&view).favorites), ["Name1", "Name2"]);
    assert_eq!(names(&view.app.favorites), ["Name1", "Name2"]);
    view.press(KeyCode::Char('m'));
    assert_eq!(names(&kept(&view).favorites), ["Name1"]);
    // Going back to the list keeps what it was.
    view.press(KeyCode::Char('M'));
    assert_eq!(view.app.listing, Listing::Deals);
    assert_eq!(names(&kept(&view).favorites), ["Name1"]);
}

/// The user's case of ADR 0031: a search from S1 to anywhere, its deal to S4 marked, then a scan
/// from S1 to S2 with `more` typed into the filters, whose places leave S4 out and which fetches no
/// buy orders of region 2, and the favorites shown. Returns the deal that was marked.
async fn uncovered(view: &mut View, more: &[(Field, &str)]) -> Deal {
    view.fill(Field::From, "S1");
    view.fill(Field::To, "any");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    let rows = &view.app.results.as_ref().unwrap().rows;
    let at = rows.iter().position(|row| row.deal.to.system == 4).unwrap();
    view.app.selected = at;
    let marked = view.app.selected_row().unwrap().deal.clone();
    view.press(KeyCode::Char('m'));
    view.press(KeyCode::Char('f'));
    view.fill(Field::To, "S2");
    for (field, text) in more {
        view.fill(*field, text);
    }
    view.press(KeyCode::Enter);
    view.idle().await;
    view.named().await;
    view.press(KeyCode::Char('M'));
    assert_eq!(view.app.listing, Listing::Favorites);
    marked
}

/// The targets of the market orders asked for since `from` requests ago.
fn orders_asked(view: &View, from: usize) -> Vec<String> {
    let mut asked = view.market.targets(from);
    asked.retain(|it| it.starts_with("/markets/") && !it.contains("prices"));
    asked.sort();
    asked
}

#[tokio::test]
async fn r_on_a_favorite_the_search_did_not_cover_fetches_only_the_books_it_lacks() {
    let mut view = View::new("favorite_fetch").await;
    let marked = uncovered(&mut view, &[]).await;
    let favorite = view.app.selected_favorite().unwrap().clone();
    assert!(favorite.is_pair(60_000_001, 60_000_004));
    assert!(!view.app.is_covered(&favorite));
    assert_eq!(
        view.app.selected_row().unwrap().deal,
        marked,
        "as it was found"
    );
    // Item 1 is wanted at more in S4 now.
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[3].1.price = 25.0;
    });
    let before = view.requests();
    view.press(KeyCode::Char('r'));
    assert_eq!(view.app.job, Some(Job::Favorite));
    assert_eq!(
        view.status(),
        "Fetching 1 region book for Station 60000001 to Station 60000004"
    );
    assert_eq!(view.app.rechecking, (0, 1));
    view.idle().await;
    assert_eq!(view.app.rechecking, (1, 1));
    // The sell orders of region 1 are in memory; only the buy orders of region 2 were fetched.
    assert_eq!(
        orders_asked(&view, before),
        ["/markets/2/orders/?order_type=buy&page=1"]
    );
    let row = view.app.selected_row().unwrap().clone();
    assert!(row.has_deal());
    assert_eq!(row.items, ["T1", "T2"]);
    assert!(
        row.deal.profit > marked.profit,
        "{} {}",
        row.deal.profit,
        marked.profit
    );
    assert_eq!(row.deal.as_of, Some(TAKEN));
    assert!(view.app.is_covered(&favorite));
    // It is the search of what is in memory that answers for it.
    let said = view.status();
    assert!(
        said.starts_with(
            "Fetched 1 region book for Station 60000001 to Station 60000004. 1 pairs could be"
        ),
        "{said}"
    );
    // The figures are kept.
    let saved = kept(&view).favorites.first().unwrap().clone();
    assert_eq!(saved.figures.profit, row.deal.profit);
    assert!(!saved.gone);
    assert_eq!(view.app.favorites.first(), Some(&saved));
    // A later search of what is in memory answers for it, and its places still decide the list.
    view.press(KeyCode::Char('s'));
    assert_eq!(view.app.listing, Listing::Deals);
    view.idle().await;
    let results = view.app.results.as_ref().unwrap();
    assert!(!results.rows.is_empty());
    assert!(results.rows.iter().all(|row| row.deal.to.system == 2));
    assert!(view.app.is_covered(&favorite));
    assert_eq!(
        view.app.favorites.first(),
        Some(&saved),
        "found again, not gone"
    );
    view.press(KeyCode::Char('M'));
    assert_eq!(
        view.app.selected_row().unwrap().deal.profit,
        row.deal.profit
    );
    // r again re-checks its items, as in the list.
    let before = view.requests();
    view.press(KeyCode::Char('r'));
    assert_eq!(view.app.job, Some(Job::Recheck));
    view.idle().await;
    let asked = orders_asked(&view, before);
    assert_eq!(asked.len(), 4, "{asked:?}");
    assert!(asked.iter().all(|it| it.contains("type_id")), "{asked:?}");
    // A scan of other places forgets what was fetched for it.
    view.press(KeyCode::Char('f'));
    view.fill(Field::To, "S3");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(!view.app.is_covered(&favorite));
}

#[tokio::test]
async fn r_strikes_a_favorite_out_where_no_deal_is_left_and_keeps_that() {
    let mut view = View::new("favorite_fetch_gone").await;
    uncovered(&mut view, &[]).await;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state
            .orders
            .retain(|(_, order)| !(order.is_buy_order && order.system_id == 4));
    });
    let figures = view.app.favorites.first().unwrap().figures;
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let favorite = view.app.favorites.first().unwrap().clone();
    assert!(favorite.gone);
    assert_eq!(favorite.figures, figures, "the last seen");
    assert!(view.app.is_covered(&favorite));
    assert_eq!(kept(&view).favorites.first(), Some(&favorite));
    let said = view.status();
    assert!(
        said.starts_with("Fetched 1 region book for Station 60000001 to Station 60000004. "),
        "{said}"
    );
    // The row is the deal from before, to show what it was.
    assert!(view.app.selected_row().unwrap().has_deal());
}

#[tokio::test]
async fn r_on_a_favorite_fetches_the_sell_orders_a_bid_filter_compares_with() {
    let mut view = View::new("favorite_fetch_asks").await;
    view.market.change(|state| {
        state.orders.push((2, order(31, Side::Sell, 1, 4, 21.0, 5)));
    });
    uncovered(&mut view, &[]).await;
    view.press(KeyCode::Char('v'));
    view.fill(Field::MaxSpread, "10");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.press(KeyCode::Char('M'));
    let before = view.requests();
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(
        orders_asked(&view, before),
        [
            "/markets/2/orders/?order_type=buy&page=1",
            "/markets/2/orders/?order_type=sell&page=1"
        ]
    );
    // Within 10% of 21 only T1 at 20 is left.
    assert_eq!(view.app.selected_row().unwrap().items, ["T1"]);
}

#[tokio::test]
async fn taking_the_mark_off_forgets_the_pair_and_r_answers_from_the_books_in_memory() {
    let mut view = View::new("favorite_forget").await;
    uncovered(&mut view, &[]).await;
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let fetched_for = |view: &View| {
        let data = view.session.data.as_ref().unwrap();
        data.read().unwrap().fetched_for.clone()
    };
    let favorite = view.app.favorites.first().unwrap().clone();
    assert_eq!(
        fetched_for(&view),
        BTreeSet::from([(favorite.from, favorite.to)])
    );
    view.press(KeyCode::Char('m'));
    assert!(view.app.favorites.is_empty() && view.app.answers.is_empty());
    assert!(fetched_for(&view).is_empty());
    // Kept again, as after a restart: its books are in memory, but nothing asked r for it.
    assert!(view.app.favorites.mark(favorite.clone()));
    view.press(KeyCode::Char('s'));
    view.idle().await;
    assert!(!view.app.is_covered(&favorite));
    view.press(KeyCode::Char('M'));
    let before = view.requests();
    view.press(KeyCode::Char('r'));
    assert_eq!(
        view.status(),
        "Finding the deal for Station 60000001 to Station 60000004 in memory"
    );
    view.idle().await;
    assert_eq!(orders_asked(&view, before), Vec::<String>::new());
    assert!(view.app.is_covered(&favorite));
    assert!(view.app.selected_row().unwrap().has_deal());
    let said = view.status();
    assert!(
        said.starts_with("The books for Station 60000001 to Station 60000004 were in memory. "),
        "{said}"
    );
}

#[tokio::test]
async fn m_marks_nothing_while_a_scan_of_other_places_runs() {
    let mut view = View::with_deals("favorite_mark_scan").await;
    view.press(KeyCode::Char('f'));
    view.fill(Field::To, "S2");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Scan));
    // The deals of the scan before are still in the list, but its progress is on screen.
    assert!(view.app.selected_row().is_some());
    view.press(KeyCode::Char('m'));
    view.idle().await;
    assert!(view.app.favorites.is_empty());
    assert!(view.app.answers.is_empty());
}

#[tokio::test]
async fn a_bid_filter_set_after_r_leaves_the_favorite_uncovered_until_r_fetches_its_asks() {
    let mut view = View::new("favorite_fetch_asks_later").await;
    view.market.change(|state| {
        state.orders.push((2, order(31, Side::Sell, 1, 4, 21.0, 5)));
    });
    uncovered(&mut view, &[]).await;
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let favorite = view.app.favorites.first().unwrap().clone();
    assert!(view.app.is_covered(&favorite) && !favorite.gone);
    // A bid filter that compares with the sell orders of region 2, which are not in memory.
    view.press(KeyCode::Char('v'));
    view.fill(Field::MaxSpread, "10");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(
        view.app.favorites.first(),
        Some(&favorite),
        "not struck out"
    );
    assert_eq!(kept(&view).favorites.first(), Some(&favorite));
    assert!(!view.app.is_covered(&favorite));
    // r fetches only what it lacks now.
    view.press(KeyCode::Char('M'));
    let before = view.requests();
    view.press(KeyCode::Char('r'));
    view.idle().await;
    assert_eq!(
        orders_asked(&view, before),
        ["/markets/2/orders/?order_type=sell&page=1"]
    );
    assert!(view.app.is_covered(&favorite));
    assert_eq!(view.app.selected_row().unwrap().items, ["T1"]);
    assert!(!view.app.favorites.first().unwrap().gone);
}

#[tokio::test]
async fn a_failed_book_leaves_the_favorite_as_it_was() {
    let mut view = View::new("favorite_fetch_failed").await;
    uncovered(&mut view, &[]).await;
    view.market
        .change(|state| state.refused.push("/markets/2/orders/?order_type=buy"));
    let before = view.app.favorites.first().unwrap().clone();
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let said = view.status();
    assert!(
        said.starts_with(
            "Fetched 0 of 1 region book for Station 60000001 to Station 60000004, see w. "
        ),
        "{said}"
    );
    assert_eq!(view.app.favorites.first(), Some(&before));
    assert!(!view.app.is_covered(&before));
    assert!(
        view.app
            .log
            .iter()
            .any(|line| line.contains("could not be fetched in full"))
    );
}

#[tokio::test]
async fn esc_stops_the_fetch_for_a_favorite() {
    let mut view = View::new("favorite_fetch_stopped").await;
    uncovered(&mut view, &[]).await;
    let before = view.app.favorites.first().unwrap().clone();
    view.market.change(|state| {
        state.delay = Duration::from_millis(300);
        state.modified = Some(TAKEN + 300);
    });
    view.press(KeyCode::Char('r'));
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(view.app.job, Some(Job::Favorite));
    view.press(KeyCode::Esc);
    assert_eq!(view.app.job, None);
    assert_eq!(view.status(), "Stopped");
    tokio::time::sleep(Duration::from_millis(500)).await;
    view.session.receive(&mut view.app, &mut view.receiver);
    assert_eq!(view.app.job, None);
    assert_eq!(view.app.favorites.first(), Some(&before));
    assert!(!view.app.is_covered(&before));
    assert_eq!(view.app.listing, Listing::Favorites);
}

#[tokio::test]
async fn r_fetches_nothing_where_the_search_does_not_allow_the_way() {
    let mut view = View::new("favorite_fetch_jumps").await;
    uncovered(&mut view, &[(Field::MaxJumps, "1")]).await;
    let before = view.requests();
    view.press(KeyCode::Char('r'));
    assert_eq!(view.app.job, None);
    let (said, problem) = view.app.status.clone().unwrap();
    assert_eq!(
        said,
        "The route security, jumps, or structures of the search do not allow the way for Station \
         60000001 to Station 60000004. f changes them"
    );
    assert!(problem);
    assert_eq!(view.requests(), before);
}

#[tokio::test]
async fn r_on_a_covered_favorite_rechecks_it_as_in_the_list() {
    let mut view = View::with_deals("favorite_recheck").await;
    view.press(KeyCode::Char('m'));
    view.press(KeyCode::Char('M'));
    view.market.change(|state| {
        state.modified = Some(TAKEN + 300);
        state.orders[0].1.price = 12.0;
    });
    let before = view.requests();
    view.press(KeyCode::Char('r'));
    assert_eq!(view.app.job, Some(Job::Recheck));
    view.idle().await;
    let asked = orders_asked(&view, before);
    assert!(asked.iter().all(|it| it.contains("type_id")), "{asked:?}");
    let row = view.app.selected_row().unwrap().clone();
    assert_eq!(row.checked.as_ref().unwrap().state, State::Changed);
    // Only the price of T1 rose.
    assert!(
        view.status().contains("1 item changed"),
        "{}",
        view.status()
    );
    // The list's row of the same pair has it too, and the favorite its figures, kept.
    assert_eq!(view.app.results.as_ref().unwrap().rows[0], row);
    let favorite = view.app.favorites.first().unwrap().clone();
    assert_eq!(favorite.figures.profit, row.deal.profit);
    assert_eq!(kept(&view).favorites.first(), Some(&favorite));
}

#[tokio::test]
async fn names_that_arrive_replace_the_place_holders_of_a_favorite_and_are_kept() {
    let mut view = View::new("favorite_names").await;
    // Marked from a list whose names were not known, which gave a system and an ID.
    let deal = crate::tui::test_support::row(0).deal;
    let names = ("S1 (station 60000001)", "S4 (station 60000004)");
    view.app
        .favorites
        .mark(favorite_between(&deal, 1, 4, names));
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.press(KeyCode::Enter);
    view.idle().await;
    view.until(|app| {
        app.selected_row()
            .is_some_and(|it| it.from.starts_with("Station"))
    })
    .await;
    let favorite = view.app.favorites.first().unwrap();
    assert_eq!(favorite.from_name, "Station 60000001");
    assert_eq!(favorite.to_name, "Station 60000004");
    assert_eq!(kept(&view).favorites.first(), Some(favorite), "and kept");
}

#[tokio::test]
async fn a_favorite_that_cannot_be_kept_is_said_in_the_log() {
    let mut view = View::with_deals("favorite_unsaved").await;
    // A file where the directory of the settings should be.
    let config = view.dir.join("config");
    std::fs::remove_dir_all(&config).unwrap();
    std::fs::write(&config, "in the way").unwrap();
    view.press(KeyCode::Char('m'));
    assert_eq!(view.app.favorites.len(), 1, "it is marked for the session");
    let log = view.app.log.back().unwrap();
    assert!(
        log.starts_with("The favorites could not be saved: "),
        "{log}"
    );
}

// Presets of the filters form (ADR 0033).

impl View {
    /// A Ctrl chord, with what it asks for done.
    fn chord(&mut self, letter: char) {
        let action = self.app.on_key(control(letter));
        act(&mut self.out, &mut self.app, &mut self.session, action);
    }

    fn kept_presets(&self) -> presets::Kept {
        presets::load(&self.dir.join("config"))
    }
}

#[tokio::test]
async fn a_saved_preset_is_loaded_run_and_kept_after_a_restart() {
    let mut view = View::new("presets").await;
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.chord('s');
    view.type_text("Run");
    view.press(KeyCode::Enter);
    assert!(
        view.status().contains("Saved the preset 'Run'"),
        "{}",
        view.status()
    );
    // The file has it, as typed.
    let kept = view.kept_presets();
    assert_eq!(kept.note, None);
    let names: Vec<&str> = kept.presets.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["Run"]);
    let run = kept.presets.named("Run").unwrap();
    assert_eq!(
        run.over(&Settings::default()).get(Field::Cargo),
        Some("1000")
    );
    // Other values, loaded over, are replaced by the preset's, and the search runs as usual.
    view.fill(Field::From, "S2");
    view.fill(Field::Cargo, "5");
    view.fill(Field::Budget, "1");
    view.chord('o');
    view.press(KeyCode::Enter);
    assert_eq!(view.app.form.as_ref().unwrap().text(Field::From), "S1");
    assert_eq!(view.app.form.as_ref().unwrap().text(Field::Budget), "");
    assert_eq!(view.requests(), 0, "loading fetches nothing");
    view.press(KeyCode::Enter);
    view.idle().await;
    let settings = &view.app.results.as_ref().unwrap().settings;
    assert_eq!(
        [Field::From, Field::To, Field::Cargo].map(|field| settings.get(field)),
        [Some("S1"), Some("S4"), Some("1000")]
    );
    assert_eq!(settings.get(Field::Budget), None);
    assert!(!view.app.results.as_ref().unwrap().rows.is_empty());
    // Deleting is kept too, and the file then lists the rest.
    view.app.presets.put(presets::Preset::new("Other", []));
    view.session.perform(&mut view.app, Action::SavePresets);
    assert_eq!(view.kept_presets().presets.len(), 2);
    view.press(KeyCode::Char('f'));
    view.chord('o');
    view.press(KeyCode::Char('d'));
    let kept = view.kept_presets();
    let names: Vec<&str> = kept.presets.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["Other"]);
}

#[tokio::test]
async fn a_loaded_value_that_does_not_hold_is_the_forms_mistake() {
    let mut view = View::new("presets_mistake").await;
    let preset = presets::Preset::new(
        "Old",
        [
            (Field::From, presets::Value::Text("Nowhere".into())),
            (Field::To, presets::Value::Text("S4".into())),
            (Field::Cargo, presets::Value::Text("1000".into())),
        ],
    );
    view.app.presets.put(preset);
    view.chord('o');
    view.press(KeyCode::Enter);
    assert_eq!(view.app.form.as_ref().unwrap().text(Field::From), "Nowhere");
    view.press(KeyCode::Enter);
    let form = view.app.form.as_ref().expect("the form stays open");
    assert!(form.mistake(Field::From).unwrap().contains("Nowhere"));
    assert_eq!(form.focus, Field::From, "the focus is on it");
    assert_eq!(view.app.job, None, "nothing runs");
    assert_eq!(view.requests(), 0);
}

#[tokio::test]
async fn the_marks_of_a_loaded_preset_stay_through_a_refusal_and_go_when_run_or_saved() {
    let mut view = View::new("presets_marks").await;
    let old = presets::Preset::new(
        "Old",
        [
            (Field::From, presets::Value::Text("Nowhere".into())),
            (Field::To, presets::Value::Text("S4".into())),
            (Field::Cargo, presets::Value::Text("1000".into())),
        ],
    );
    view.app.presets.put(old);
    view.chord('o');
    view.press(KeyCode::Enter);
    let marked = view.app.form.as_ref().unwrap().unsaved().len();
    assert_eq!(marked, presets::FIELDS.len() - 3, "the form's other fields");
    // Applying finds a mistake: nothing runs and the marks stay.
    view.press(KeyCode::Enter);
    let form = view.app.form.as_ref().unwrap();
    assert!(form.mistake(Field::From).is_some());
    assert_eq!(form.unsaved().len(), marked);
    // Once the mistake is mended, applying runs the form, which closes with its marks.
    view.fill(Field::From, "S1");
    view.press(KeyCode::Enter);
    assert!(view.app.form.is_none(), "{:?}", view.app.form);
    // Saving a preset takes the marks off, in a view of its own.
    let mut view = View::new("presets_marks_saved").await;
    view.app.presets.put(presets::Preset::new("Old", []));
    view.chord('o');
    view.press(KeyCode::Enter);
    assert_eq!(
        view.app.form.as_ref().unwrap().unsaved().len(),
        presets::FIELDS.len()
    );
    view.chord('s');
    view.type_text("New");
    view.press(KeyCode::Enter);
    assert!(view.app.form.as_ref().unwrap().unsaved().is_empty());
}

#[tokio::test]
async fn presets_that_cannot_be_written_are_said_and_kept_in_memory() {
    let mut view = View::new("presets_unwritable").await;
    std::fs::create_dir_all(view.dir.join("config").join("presets.json")).unwrap();
    view.fill(Field::Cargo, "1000");
    view.chord('s');
    view.type_text("P");
    view.press(KeyCode::Enter);
    let said = view.app.status.clone().unwrap();
    assert!(said.1 && said.0.contains("could not be saved"), "{said:?}");
    assert!(
        view.app
            .log
            .iter()
            .any(|line| line.contains("could not be saved"))
    );
    assert_eq!(view.app.presets.len(), 1, "it is in the view for now");
}

#[tokio::test]
async fn a_recheck_of_a_deal_whose_contract_was_accepted_reports_it_and_drops_its_names() {
    let mut view = View::new("contracts_recheck").await;
    put_contract(&view, 7, "Cheap");
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.app.form.as_mut().unwrap().focus = Field::Contracts;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(view.app.selected_row().unwrap().deal.lots.len(), 1);
    // The contract was accepted by someone else.
    view.market
        .change(|state| state.contracts.retain(|(_, it)| it["contract_id"] != 7));
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Changed, "{:?}", checked.problems);
    assert_eq!(checked.lots.len(), 1);
    assert_eq!(checked.lots[0].contract_id, 7);
    assert!(checked.lots[0].before.is_some() && checked.lots[0].after.is_none());
    assert_eq!(checked.lot_names.get(&2).map(String::as_str), Some("T2"));
    // The row now is the deal without it, and its names follow.
    assert!(row.deal.lots.is_empty() && row.lot_items.is_empty());
    assert!(
        view.status().contains("1 contract changed"),
        "{}",
        view.status()
    );
}

#[tokio::test]
async fn a_recheck_names_the_items_of_a_contract_that_came_into_the_deal() {
    let view = View::with_deals("recheck_new_lot").await;
    let row = view.app.selected_row().unwrap().clone();
    assert!(row.deal.lots.is_empty());
    let item = crate::deals::LotItem {
        type_id: 2,
        units: 3,
        carried: 3,
        needed: 3,
        sale: 30.0,
        volume: Some(1.0),
        blueprint_copy: false,
        left: None,
        assembled: 0,
        bids: Vec::new(),
        flags: Default::default(),
    };
    let lot = crate::deals::Lot {
        contract_id: 9,
        price: 10.0,
        title: None,
        issuer_id: None,
        expires: TAKEN + 86_400,
        items: vec![item],
        sale: 30.0,
        profit: 20.0,
        volume: 3.0,
        viable: 1.0,
        total_volume: 3.0,
        flags: Default::default(),
    };
    let found = crate::engine::Rechecked {
        deal: Some(Deal {
            lots: vec![lot],
            ..row.deal.clone()
        }),
        problems: Vec::new(),
        left_out: None,
        replaced: true,
        unreplaced: BTreeSet::new(),
        assets_problem: None,
    };
    let options = view.app.results.as_ref().unwrap().options.clone();
    let after = row.rechecked(found, &options, &view.session.engine, TAKEN);
    let checked = after.checked.as_ref().unwrap();
    assert_eq!(checked.lots.len(), 1);
    assert!(checked.lots[0].before.is_none() && checked.lots[0].after.is_some());
    assert_eq!(checked.lot_names.get(&2).map(String::as_str), Some("T2"));
    assert_eq!(after.lot_items, [["T2"]]);
}

#[tokio::test]
async fn a_recheck_of_a_deal_of_only_a_contract_counts_the_items_it_carries() {
    use crate::deals::{Lot, LotItem};
    let mut view = View::with_deals("recheck_contract_items").await;
    let mut row = view.app.selected_row().unwrap().clone();
    let item = |type_id, carried| LotItem {
        type_id,
        units: carried,
        carried,
        needed: 0,
        sale: 10.0,
        volume: Some(1.0),
        blueprint_copy: false,
        left: None,
        assembled: 0,
        bids: Vec::new(),
        flags: Default::default(),
    };
    // The two items of the deal are in one contract, a third is left behind in it.
    let lot = Lot {
        contract_id: 7,
        price: 100.0,
        title: None,
        issuer_id: None,
        expires: TAKEN + 86_400,
        items: vec![item(1, 5), item(2, 5), item(3, 0)],
        sale: 150.0,
        profit: 50.0,
        volume: 10.0,
        viable: 10.0,
        total_volume: 11.0,
        flags: Default::default(),
    };
    row.deal.lots = vec![lot];
    row.deal.lines.clear();
    row.items.clear();
    row.lot_items = vec![["One", "Two", "Three"].map(str::to_string).to_vec()];
    let at = view.app.selected;
    view.app.results.as_mut().unwrap().rows[at] = row;
    view.market.change(|state| {
        state.modified = Some(TAKEN + 100);
        state.older.push("type_id=2&");
    });
    view.press(KeyCode::Char('r'));
    // Two items are carried, so two are re-checked, with a request for each side.
    let title = view.status();
    assert!(
        title.starts_with("Re-checking 2 items with 4 requests, about 8 tokens"),
        "{title}"
    );
    view.idle().await;
    let checked = view.app.selected_row().unwrap().checked.clone().unwrap();
    // The one listing that could not be replaced is for an item of the contract.
    assert_eq!(checked.items, (1, 2));
    let said = view.status();
    assert!(said.starts_with("Re-checked 1 of 2 items"), "{said}");
    assert!(
        said.ends_with("listings could not be replaced, see the details"),
        "{said}"
    );
}

// The waypoints (ADR 0032): the logins are stand-ins for EVE's SSO on a local server, and the
// requests of the character dialog and of the waypoints go to the market's server, which answers
// the waypoints 204 as ESI is recalled to.

use crate::esi::test_server::{Reply, Request, Server};
use crate::sso::{self, Character, Endpoints, Saved, SsoConfig, TokenFile};
use crate::tui::waypoint::{Jumps, Known, Login, Run};

const ACCESS_TOKEN: &str = "the-access-token";

/// The character of the tests' first login.
const PILOT: u64 = 2_112_000_001;

/// A stand-in for the SSO's token endpoint that refuses any refresh, or gives an access token
/// for it: `ACCESS_TOKEN` for `refresh-1`, and `access-` and the refresh token for another. It
/// hands back the same refresh token.
async fn sso_server(refuse: bool) -> Server {
    Server::start(move |request| {
        let given = url::form_urlencoded::parse(request.body.as_bytes())
            .find(|(name, _)| name == "refresh_token")
            .map(|(_, value)| value.into_owned())
            .unwrap_or_default();
        let access = match given.as_str() {
            "refresh-1" => ACCESS_TOKEN.to_string(),
            other => format!("access-{other}"),
        };
        match refuse {
            true => Reply::new(400, r#"{"error": "invalid_grant"}"#),
            false => Reply::new(
                200,
                serde_json::json!({
                    "access_token": access,
                    "expires_in": 1199,
                    "refresh_token": given,
                })
                .to_string(),
            ),
        }
    })
    .await
}

/// A login of the character `id` named `name` with the refresh token `refresh`, whose refreshes
/// go to `token`.
fn login_of(
    view: &View,
    token: &str,
    id: u64,
    name: &str,
    refresh: &str,
) -> Arc<sso::Session<TokenFile>> {
    let endpoints = Endpoints {
        authorize: "https://sso.invalid/v2/oauth/authorize/".to_string(),
        token: token.to_string(),
    };
    let config = SsoConfig {
        client_id: "0123456789abcdef".to_string(),
        port: 8642,
    };
    let saved = Saved {
        refresh_token: refresh.to_string(),
        character: Some(Character {
            id,
            name: name.to_string(),
        }),
        scopes: None,
    };
    let store = TokenFile::in_dir(&view.dir.join("data"));
    // A refused refresh is sent once more after a pause, shorter here.
    Arc::new(
        sso::Session::new(config, endpoints, store, saved, sso::client(false))
            .pausing(std::time::Duration::from_millis(100)),
    )
}

/// Puts the characters `pilots`, `(id, name, refresh token)`, in the view as logged in, whose
/// refreshes the stand-in answers.
fn log_in_as(view: &mut View, sso: &Server, pilots: &[(u64, &str, &str)]) {
    let token = format!("{}/v2/oauth/token", sso.base);
    let logins = pilots
        .iter()
        .map(|&(id, name, refresh)| login_of(view, &token, id, name, refresh))
        .collect();
    view.session.waypoints = Run::with_login(Login::Open(logins));
}

/// Puts one character in the view as logged in, in game in system 1 by the market.
fn log_in(view: &mut View, sso: &Server) {
    log_in_as(view, sso, &[(PILOT, "Some Pilot", "refresh-1")]);
    view.market
        .change(|state| _ = state.pilots.insert(PILOT, (1, true)));
}

fn waypoint_requests(view: &View) -> Vec<Request> {
    let all = view.market.server.requests();
    all.into_iter()
        .filter(|request| request.target.starts_with("/ui/autopilot/waypoint/"))
        .collect()
}

/// The requests of the character dialog whose target has `part`.
fn character_requests(view: &View, part: &str) -> Vec<Request> {
    let all = view.market.server.requests();
    all.into_iter()
        .filter(|request| {
            request.target.starts_with("/characters/") && request.target.contains(part)
        })
        .collect()
}

/// The destination, and whether the other waypoints are cleared, of each waypoint request.
fn sent(view: &View) -> Vec<(i64, bool)> {
    waypoint_requests(view)
        .iter()
        .map(|request| {
            assert_eq!(request.method, "POST");
            assert_eq!(request.query("add_to_beginning").as_deref(), Some("false"));
            let id = request.query("destination_id").unwrap().parse().unwrap();
            (
                id,
                request.query("clear_other_waypoints").unwrap() == "true",
            )
        })
        .collect()
}

/// The access token each waypoint request was sent with.
fn bearers(view: &View) -> Vec<String> {
    waypoint_requests(view)
        .iter()
        .map(|request| request.headers.get("authorization").cloned().unwrap())
        .collect()
}

/// A view with the favorites `(from, to)` of stations by system, in the favorites' list.
async fn with_favorites(name: &str, pairs: &[(i32, i32)]) -> View {
    let mut view = View::with_deals(name).await;
    let deal = view.app.selected_row().unwrap().deal.clone();
    for &(from, to) in pairs {
        let favorite = favorite_between(&deal, from, to, ("Source", "Sink"));
        view.app.favorites.mark(favorite);
    }
    view.press(KeyCode::Char('M'));
    assert_eq!(view.app.listing, Listing::Favorites);
    view
}

/// Whether the dialog is open and everything it asks of its characters is in.
fn answered(app: &App) -> bool {
    app.overlay == Overlay::Characters
        && app.dialog.as_ref().is_some_and(|dialog| {
            dialog
                .pilots
                .iter()
                .all(|pilot| pilot.jumps != Known::Asking && pilot.online != Known::Asking)
        })
}

/// Opens the character dialog with `g`, and waits for its answers.
async fn open_dialog(view: &mut View) {
    view.press(KeyCode::Char('g'));
    assert_eq!(view.app.overlay, Overlay::Characters, "{}", view.status());
    view.until(answered).await;
}

/// What `g` and then Enter do in `view`, logged in to a stand-in that gives a token: it runs
/// until the waypoints are done, and returns what the view said and whether that is a problem.
async fn set_waypoints(view: &mut View) -> (String, bool) {
    let sso = sso_server(false).await;
    log_in(view, &sso);
    open_dialog(view).await;
    view.press(KeyCode::Enter);
    assert!(view.app.is_waypointing());
    view.until(|app| !app.is_waypointing()).await;
    view.app.status.clone().unwrap()
}

#[tokio::test]
async fn a_deal_sets_its_source_clearing_the_other_waypoints_and_then_its_destination() {
    let mut view = View::with_deals("waypoint_deal").await;
    let sso = sso_server(false).await;
    log_in(&mut view, &sso);
    let deal = view.app.selected_row().unwrap().deal.clone();
    let (from, to) = (deal.from.location, deal.to.location);
    open_dialog(&mut view).await;
    view.press(KeyCode::Enter);
    assert!(view.app.is_waypointing());
    assert_eq!(view.app.overlay, Overlay::None, "Enter closes the dialog");
    view.until(|app| !app.is_waypointing()).await;
    assert_eq!(sent(&view), [(from, true), (to, false)]);
    for request in waypoint_requests(&view) {
        let bearer = format!("Bearer {ACCESS_TOKEN}");
        assert_eq!(request.headers.get("authorization"), Some(&bearer));
        assert_eq!(request.body, "");
    }
    let said = view.status();
    assert_eq!(
        said, "Set 2 waypoints: Station 60000001, Station 60000004 for Some Pilot",
        "{said}"
    );
    assert!(!view.app.status.as_ref().unwrap().1);
    // Each request is in the log with the status of its answer, and the token is in none.
    let log: Vec<&String> = view.app.log.iter().collect();
    for station in ["Station 60000001", "Station 60000004"] {
        let line = format!("Waypoint set: {station} (204)");
        assert!(log.iter().any(|it| **it == line), "{line} in {log:?}");
    }
    assert!(
        log.iter().all(|line| !line.contains(ACCESS_TOKEN)),
        "{log:?}"
    );
    // One refresh served the dialog's requests and the waypoints.
    assert_eq!(sso.requests().len(), 1);
}

#[tokio::test]
async fn the_favorites_set_every_station_in_order_and_leave_out_a_repeat_of_the_one_before() {
    // The stations 1, 4, 4, 2, 2, 1: the repeats are left out.
    let mut view = with_favorites("waypoint_favorites", &[(1, 4), (4, 2), (2, 1)]).await;
    let (said, problem) = set_waypoints(&mut view).await;
    let station = |system: i64| 60_000_000 + system;
    assert_eq!(
        sent(&view),
        [
            (station(1), true),
            (station(4), false),
            (station(2), false),
            (station(1), false),
        ]
    );
    assert!(!problem && said.starts_with("Set 4 waypoints: "), "{said}");
    // The list shown is the favorites', and nothing in it changed.
    assert_eq!(view.app.favorites.len(), 3);
}

#[tokio::test]
async fn a_refused_request_is_said_and_stops_the_rest() {
    let mut view = with_favorites("waypoint_refused", &[(1, 4), (4, 2)]).await;
    view.market
        .change(|state| state.refused.push("destination_id=60000004"));
    let (said, problem) = set_waypoints(&mut view).await;
    // The source was set, the destination was refused, and the last station was not tried.
    assert_eq!(sent(&view), [(60_000_001, true), (60_000_004, false)]);
    assert!(problem);
    assert!(
        said.starts_with("1 of 3 set: ESI answered 400 for "),
        "{said}"
    );
    // It was refused, so it is known not to be set.
    assert!(!said.contains("may or may not"), "{said}");
    assert!(
        view.app
            .log
            .iter()
            .any(|line| line.contains("failed") && line.contains("400")),
        "{:?}",
        view.app.log
    );
}

#[tokio::test]
async fn a_failed_request_is_said_not_sent_again_and_stops_the_rest() {
    let mut view = View::with_deals("waypoint_failed").await;
    // ESI answers a server error: the request may have been acted on, so it is not sent again,
    // though the view's client sends other requests again once.
    view.market
        .change(|state| state.down.push(("destination_id=60000001", 503)));
    let (said, problem) = set_waypoints(&mut view).await;
    assert!(problem);
    assert!(
        said.starts_with("Nothing set: ESI answered 503, so "),
        "{said}"
    );
    assert!(
        said.ends_with("Station 60000001 may or may not be set"),
        "{said}"
    );
    // One request: not the retry, and not the destination.
    assert_eq!(sent(&view).len(), 1);
    assert_eq!(waypoint_requests(&view).len(), 1);
}

/// What the view holds that a key that sets nothing leaves as it was.
fn state_of(view: &View) -> String {
    let app = &view.app;
    format!(
        "{:?} {:?} {} {:?} {:?} {:?} {:?} {}",
        app.listing,
        app.job,
        app.selected,
        app.overlay,
        app.dialog,
        app.favorites,
        app.log,
        app.is_waypointing()
    )
}

/// Presses `g` in the favorites and then in the list of deals, and checks that each says how to
/// log in and changes nothing else, with no request sent.
async fn says_how_to_log_in(mut view: View) {
    for list in ["the favorites", "the deals"] {
        let before = state_of(&view);
        view.press(KeyCode::Char('g'));
        let (said, problem) = view.app.status.clone().unwrap();
        assert!(problem, "{list}");
        assert!(said.contains("--login"), "{list}: {said}");
        assert!(said.starts_with("Not logged in to EVE"), "{list}: {said}");
        assert!(said.chars().count() <= 80, "fits 80 columns: {said}");
        assert_eq!(state_of(&view), before, "{list}");
        assert!(waypoint_requests(&view).is_empty(), "{list}");
        assert!(character_requests(&view, "").is_empty(), "{list}");
        view.press(KeyCode::Char('M'));
    }
}

fn paths_in(name: &str) -> crate::Paths {
    let dir = scratch_dir(name);
    crate::Paths {
        cache: dir.join("cache"),
        data: dir.join("data"),
        config: dir.join("config"),
    }
}

#[tokio::test]
async fn without_a_login_source_the_key_says_how_to_log_in_and_changes_nothing_else() {
    says_how_to_log_in(with_favorites("waypoint_no_source", &[(1, 4)]).await).await;
}

#[tokio::test]
async fn with_nothing_saved_the_key_says_how_to_log_in_and_changes_nothing_else() {
    let mut view = with_favorites("waypoint_nothing_saved", &[(1, 4)]).await;
    let paths = paths_in("waypoint_nothing_saved_files");
    view.session.waypoints =
        Run::with_login(Login::Files(Arc::new(crate::sso::SavedLogins::new(paths))));
    says_how_to_log_in(view).await;
}

#[tokio::test]
async fn with_a_login_but_no_sso_json_the_key_says_how_to_log_in_and_changes_nothing_else() {
    let mut view = with_favorites("waypoint_no_sso_json", &[(1, 4)]).await;
    let paths = paths_in("waypoint_no_sso_json_files");
    let saved = Saved {
        refresh_token: "refresh-1".to_string(),
        character: None,
        scopes: None,
    };
    std::fs::create_dir_all(&paths.data).unwrap();
    sso::RefreshStore::save(&TokenFile::in_dir(&paths.data), &saved, None).unwrap();
    view.session.waypoints =
        Run::with_login(Login::Files(Arc::new(crate::sso::SavedLogins::new(paths))));
    says_how_to_log_in(view).await;
}

#[tokio::test]
async fn a_refresh_that_is_refused_says_to_log_in_again_and_sends_no_waypoint() {
    let mut view = View::with_deals("waypoint_refused_login").await;
    let sso = sso_server(true).await;
    log_in(&mut view, &sso);
    open_dialog(&mut view).await;
    // The dialog says why it knows nothing of the character, which it does not dim.
    let pilot = view.app.dialog.as_ref().unwrap().pilots[0].clone();
    let why = "the login was refused: --login again".to_string();
    assert_eq!(pilot.online, Known::Unknown(why));
    assert!(!pilot.away());
    assert!(character_requests(&view, "").is_empty());
    view.press(KeyCode::Enter);
    view.until(|app| !app.is_waypointing()).await;
    assert_eq!(
        sso.requests().len(),
        2,
        "the dialog's refresh, sent once more after a pause; the waypoints' gets its refusal \
         without sending the token again"
    );
    assert!(waypoint_requests(&view).is_empty());
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(problem);
    assert!(
        said.contains("Log in again with eve_trader --login"),
        "{said}"
    );
    assert!(said.chars().count() <= 80, "{said}");
    assert!(view.app.log.iter().all(|line| !line.contains("Waypoint")));
}

#[tokio::test]
async fn a_refresh_that_cannot_be_reached_is_said_so_and_does_not_ask_to_log_in_again() {
    let mut view = View::with_deals("waypoint_unreachable_login").await;
    // An address nothing listens at: a port that was bound and then let go.
    let gone = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}/v2/oauth/token", listener.local_addr().unwrap())
    };
    let logins = vec![
        login_of(&view, &gone, 1, "First Pilot", "refresh-1"),
        login_of(&view, &gone, 2, "Second Pilot", "refresh-2"),
    ];
    view.session.waypoints = Run::with_login(Login::Open(logins));
    open_dialog(&mut view).await;
    // Both are listed with `?` and a reason that fits the dialog at 80 columns.
    let dialog = view.app.dialog.clone().unwrap();
    assert_eq!(dialog.pilots.len(), 2);
    for pilot in &dialog.pilots {
        let why = pilot.online.reason().unwrap();
        assert!(why.contains("could not be reached"), "{why}");
        assert_eq!(pilot.jumps.reason(), Some(why));
    }
    view.press(KeyCode::Down);
    view.press(KeyCode::Enter);
    view.until(|app| !app.is_waypointing()).await;
    let (said, problem) = view.app.status.clone().unwrap();
    assert!(problem);
    assert!(said.starts_with("Waypoints were not set: "), "{said}");
    assert!(said.contains("could not be reached"), "{said}");
    assert!(!said.contains("Log in again"), "{said}");
    assert!(waypoint_requests(&view).is_empty());
    // G on the first: the same, and the dialog stays open.
    view.press(KeyCode::Char('g'));
    view.until(answered).await;
    view.press(KeyCode::Char('G'));
    assert_eq!(view.app.overlay, Overlay::Characters);
    view.until(|app| !app.is_waypointing()).await;
    let said = view.status();
    assert!(said.contains("could not be reached"), "{said}");
    assert_eq!(view.app.overlay, Overlay::Characters);
    assert!(waypoint_requests(&view).is_empty());
}

#[tokio::test]
async fn esc_stops_the_waypoints_and_what_it_had_asked_is_ignored() {
    let mut view = View::with_deals("waypoint_stop").await;
    let sso = sso_server(false).await;
    log_in(&mut view, &sso);
    open_dialog(&mut view).await;
    view.market
        .change(|state| state.delay = Duration::from_millis(400));
    view.press(KeyCode::Enter);
    assert!(view.app.is_waypointing());
    // A second press while they are being set starts nothing.
    view.press(KeyCode::Char('g'));
    assert!(view.status().contains("Esc stops it"), "{}", view.status());
    // The first request is in, and waits for its answer.
    for _ in 0..200 {
        if !waypoint_requests(&view).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    view.press(KeyCode::Esc);
    assert!(!view.app.is_waypointing());
    assert!(view.status().starts_with("Stopped"), "{}", view.status());
    tokio::time::sleep(Duration::from_millis(900)).await;
    view.session.receive(&mut view.app, &mut view.receiver);
    assert!(view.status().starts_with("Stopped"), "{}", view.status());
    assert!(
        view.app
            .log
            .iter()
            .all(|line| !line.starts_with("Waypoint set"))
    );
    // Only the first was sent: the one after it waited for its answer.
    assert_eq!(waypoint_requests(&view).len(), 1);
}

#[tokio::test]
async fn the_key_with_nothing_to_set_says_so() {
    let mut view = View::with_deals("waypoint_nothing").await;
    let sso = sso_server(false).await;
    log_in(&mut view, &sso);
    view.app.results.as_mut().unwrap().rows.clear();
    view.press(KeyCode::Char('g'));
    assert_eq!(view.status(), "There is no deal to set as waypoints");
    view.press(KeyCode::Char('M'));
    view.press(KeyCode::Char('g'));
    assert_eq!(view.status(), "There are no favorites to set as waypoints");
    assert!(waypoint_requests(&view).is_empty());
    assert!(sso.requests().is_empty());
}

// The character dialog (P13-5).

/// The market's systems with a low-security shortcut: 1 - 2 - 3 - 4 of 0.9 to 0.6, and 4 - 5 - 1
/// through 5, of 0.3. The deals are those of the market, from system 1 to system 4 by 0.5 and
/// above.
fn shortcut_statics() -> StaticData {
    crate::graph::tests::traded_world(
        &[
            (1, 0.9, 1),
            (2, 0.9, 1),
            (3, 0.7, 1),
            (4, 0.6, 2),
            (5, 0.3, 2),
        ],
        &[(1, 2), (2, 3), (3, 4), (4, 5), (5, 1)],
        &[],
        &[],
    )
}

/// A view with the deals of the market on `shortcut_statics`, and three characters: 11 in game
/// in system 4, 12 not in game in system 3, and 13 in game whose location ESI refuses.
async fn with_three(name: &str) -> (View, Server) {
    let view = View::with_statics(name, shortcut_statics()).await;
    let mut view = View::with_deals_in(view).await;
    let sso = sso_server(false).await;
    log_in_as(
        &mut view,
        &sso,
        &[
            (11, "In Game", "refresh-11"),
            (12, "Away", "refresh-12"),
            (13, "No Location", "refresh-13"),
        ],
    );
    view.market.change(|state| {
        state.pilots.insert(11, (4, true));
        state.pilots.insert(12, (3, false));
        state.pilots.insert(13, (2, true));
        state.forbidden.push("/characters/13/location/");
    });
    (view, sso)
}

#[tokio::test]
async fn the_dialog_lists_every_character_with_its_jumps_by_two_routes_and_whether_in_game() {
    let (mut view, _sso) = with_three("characters_dialog").await;
    assert_eq!(view.app.selected_row().unwrap().deal.from.system, 1);
    open_dialog(&mut view).await;
    let dialog = view.app.dialog.clone().unwrap();
    assert_eq!(dialog.to, "S1");
    let names: Vec<&str> = dialog.pilots.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["In Game", "Away", "No Location"]);
    let both = |shortest, safe| Known::Is(Jumps { shortest, safe });
    // From 4 to 1: through 5 by the shortest route, and back by 3 and 2 through 0.5.. only.
    assert_eq!(dialog.pilots[0].jumps, both(Some(2), Some(3)));
    assert_eq!(dialog.pilots[1].jumps, both(Some(2), Some(2)));
    assert_eq!(
        dialog.pilots[2].jumps,
        Known::Unknown("ESI answered 403: --login again".to_string())
    );
    let online: Vec<&Known<bool>> = dialog.pilots.iter().map(|it| &it.online).collect();
    assert_eq!(
        online,
        [&Known::Is(true), &Known::Is(false), &Known::Is(true)]
    );
    assert!(dialog.pilots[1].away() && !dialog.pilots[0].away());
    // Each character's requests went with its own token, and none is in the log.
    for (id, token) in [(11, "access-refresh-11"), (12, "access-refresh-12")] {
        for request in character_requests(&view, &format!("/characters/{id}/")) {
            let bearer = format!("Bearer {token}");
            assert_eq!(request.headers.get("authorization"), Some(&bearer));
        }
    }
    assert!(
        view.app
            .log
            .iter()
            .any(|line| line.starts_with("No Location: location: ") && line.contains("403")),
        "{:?}",
        view.app.log
    );
    assert!(view.app.log.iter().all(|line| !line.contains("access-")));
    // Up and Down select, and stop at the ends.
    view.press(KeyCode::Up);
    view.press(KeyCode::Down);
    view.press(KeyCode::Down);
    view.press(KeyCode::Down);
    assert_eq!(view.app.dialog.as_ref().unwrap().selected, 2);
    assert!(waypoint_requests(&view).is_empty());
}

#[tokio::test]
async fn esc_closes_the_dialog_and_sends_nothing() {
    let (mut view, _sso) = with_three("characters_esc").await;
    open_dialog(&mut view).await;
    view.press(KeyCode::Esc);
    assert_eq!(view.app.overlay, Overlay::None);
    assert_eq!(view.app.dialog, None);
    tokio::time::sleep(Duration::from_millis(100)).await;
    view.session.receive(&mut view.app, &mut view.receiver);
    assert!(waypoint_requests(&view).is_empty());
    assert!(!view.app.is_waypointing());
}

#[tokio::test]
async fn enter_on_a_character_in_game_sends_to_it_alone_and_closes_the_dialog() {
    let (mut view, _sso) = with_three("characters_enter").await;
    open_dialog(&mut view).await;
    // The third: in game, its location unknown.
    view.press(KeyCode::Down);
    view.press(KeyCode::Down);
    view.press(KeyCode::Enter);
    assert_eq!(view.app.overlay, Overlay::None);
    view.until(|app| !app.is_waypointing()).await;
    assert_eq!(sent(&view), [(60_000_001, true), (60_000_004, false)]);
    assert_eq!(bearers(&view), ["Bearer access-refresh-13"; 2]);
    let said = view.status();
    assert!(said.ends_with(" for No Location"), "{said}");
}

#[tokio::test]
async fn g_on_a_character_not_in_game_asks_again_and_says_when_esi_updates_its_answer() {
    let (mut view, _sso) = with_three("characters_again").await;
    open_dialog(&mut view).await;
    view.press(KeyCode::Down);
    let asked = character_requests(&view, "/online/").len();
    view.press(KeyCode::Char('g'));
    assert_eq!(view.app.overlay, Overlay::Characters, "it stays open");
    view.until(answered).await;
    assert_eq!(character_requests(&view, "/online/").len(), asked + 1);
    let said = view.status();
    assert!(
        said.starts_with("ESI's answer is still the one it keeps until ")
            && said.contains(": Away is not in game. G sets the route anyway"),
        "{said}"
    );
    // A time of the clock, `HH:MM:SS`.
    let time = said
        .split("until ")
        .nth(1)
        .and_then(|rest| rest.split(':').take(3).collect::<Vec<_>>().get(2).copied())
        .unwrap_or_default();
    assert!(time.starts_with(|it: char| it.is_ascii_digit()), "{said}");
    assert!(view.app.dialog.as_ref().unwrap().pilots[1].away());
    assert!(waypoint_requests(&view).is_empty());
    // In game now: g says so, and then sets the route and closes the dialog.
    view.market
        .change(|state| _ = state.pilots.insert(12, (3, true)));
    view.press(KeyCode::Char('g'));
    view.until(answered).await;
    assert_eq!(view.status(), "Away is in game now. g sets the route");
    assert!(!view.app.dialog.as_ref().unwrap().pilots[1].away());
    view.press(KeyCode::Char('g'));
    assert_eq!(view.app.overlay, Overlay::None);
    view.until(|app| !app.is_waypointing()).await;
    assert_eq!(bearers(&view), ["Bearer access-refresh-12"; 2]);
}

#[tokio::test]
async fn shift_g_sends_to_a_character_not_in_game_and_keeps_the_dialog_open() {
    let (mut view, _sso) = with_three("characters_anyway").await;
    open_dialog(&mut view).await;
    view.press(KeyCode::Down);
    view.press(KeyCode::Char('G'));
    assert!(view.app.is_waypointing());
    view.until(|app| !app.is_waypointing()).await;
    assert_eq!(view.app.overlay, Overlay::Characters);
    assert_eq!(bearers(&view), ["Bearer access-refresh-12"; 2]);
    assert_eq!(
        view.status(),
        "Set 2 waypoints: Station 60000001, Station 60000004 for Away"
    );
    let log: Vec<&String> = view.app.log.iter().collect();
    assert!(
        log.iter()
            .any(|line| *line == "Waypoint set: Station 60000004 (204)"),
        "{log:?}"
    );
}

// The one-field dialogs of the space menu (ADR 0036).

/// Opens the dialog or the group that `keys` reach from the list.
fn menu(view: &mut View, keys: &str) {
    view.press(KeyCode::Char(' '));
    view.type_text(keys);
}

#[tokio::test]
async fn enter_in_a_field_dialog_applies_the_value_and_searches_again_in_memory() {
    let mut view = View::with_deals("dialog_applies").await;
    let requests = view.requests();
    menu(&mut view, "fws");
    let form = view.app.form.as_ref().unwrap();
    assert_eq!(form.fields(), [Field::RouteSecurity]);
    view.type_text("0.7");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.form.is_none(), "the dialog is closed");
    assert_eq!(view.app.settings.get(Field::RouteSecurity), Some("0.7"));
    let results = view.app.results.as_ref().unwrap();
    assert_eq!(results.settings.get(Field::RouteSecurity), Some("0.7"));
    // What it did not show is as it was, and nothing was fetched.
    assert_eq!(view.app.settings.get(Field::From), Some("S1"));
    assert_eq!(view.app.settings.get(Field::Cargo), Some("1000"));
    assert_eq!(view.requests(), requests);
    assert!(view.status().contains("1 filled"), "{}", view.status());
    // The filters form shows the value, and it was saved.
    view.press(KeyCode::Char('f'));
    let form = view.app.form.as_ref().unwrap();
    assert_eq!(form.text(Field::RouteSecurity), "0.7");
    assert_eq!(view.saved().get(Field::RouteSecurity), Some("0.7"));
}

#[tokio::test]
async fn enter_in_a_dialog_from_the_favorites_searches_and_shows_the_deals_as_f_does() {
    let mut view = View::with_deals("dialog_from_favorites").await;
    view.press(KeyCode::Char('M'));
    menu(&mut view, "fws");
    assert_eq!(view.app.listing, Listing::Favorites);
    view.type_text("0.7");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.form.is_none());
    assert_eq!(view.app.listing, Listing::Deals);
    // The filters form's Enter from the favorites ends the same way.
    view.press(KeyCode::Char('M'));
    view.press(KeyCode::Char('f'));
    view.press(KeyCode::Enter);
    view.idle().await;
    assert_eq!(view.app.listing, Listing::Deals);
}

#[tokio::test]
async fn a_value_that_does_not_read_is_said_and_the_dialog_stays_open() {
    let mut view = View::with_deals("dialog_refuses").await;
    let before = view.app.settings.clone();
    menu(&mut view, "fws");
    view.type_text("x");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, None, "nothing ran");
    let form = view.app.form.as_ref().unwrap();
    assert_eq!(form.fields(), [Field::RouteSecurity]);
    let said = form.mistake(Field::RouteSecurity).unwrap();
    assert!(said.contains("'x'"), "{said}");
    assert_eq!(view.app.settings, before);
    // A better value is taken from the same dialog.
    view.press(KeyCode::Backspace);
    view.type_text("0.6");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.form.is_none());
    assert_eq!(view.app.settings.get(Field::RouteSecurity), Some("0.6"));
    // Esc discards what was typed, and the form that follows has what was there.
    menu(&mut view, "fws");
    view.type_text("9");
    view.press(KeyCode::Esc);
    assert!(view.app.form.is_none());
    assert_eq!(view.app.settings.get(Field::RouteSecurity), Some("0.6"));
    view.press(KeyCode::Char('f'));
    let form = view.app.form.as_ref().unwrap();
    assert_eq!(form.text(Field::RouteSecurity), "0.6");
}

#[tokio::test]
async fn a_flag_dialog_changes_the_setting_as_the_form_does() {
    let mut view = View::with_deals("dialog_flag").await;
    assert!(!view.app.settings.has(Field::IncludeNpcOrders));
    menu(&mut view, "vbn");
    view.press(KeyCode::Char(' '));
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.settings.has(Field::IncludeNpcOrders));
    assert_eq!(view.app.settings.get(Field::From), Some("S1"));
    // Esc leaves it as it is, and Space again turns it off.
    menu(&mut view, "vbn");
    assert!(
        view.app
            .form
            .as_ref()
            .unwrap()
            .is_on(Field::IncludeNpcOrders)
    );
    view.press(KeyCode::Char(' '));
    view.press(KeyCode::Esc);
    assert!(view.app.settings.has(Field::IncludeNpcOrders));
    menu(&mut view, "vbn");
    view.press(KeyCode::Char(' '));
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(!view.app.settings.has(Field::IncludeNpcOrders));
}

#[tokio::test]
async fn a_group_dialog_applies_its_fields_together_and_leaves_the_rest() {
    let mut view = View::with_deals("dialog_group").await;
    menu(&mut view, "fh ");
    let form = view.app.form.as_mut().unwrap();
    assert_eq!(
        form.fields(),
        [Field::Cargo, Field::Budget, Field::Collateral]
    );
    form.clear();
    view.type_text("500");
    view.press(KeyCode::Tab);
    view.type_text("2B");
    view.press(KeyCode::Enter);
    view.idle().await;
    assert!(view.app.form.is_none());
    let settings = &view.app.settings;
    assert_eq!(settings.get(Field::Cargo), Some("500"));
    assert_eq!(settings.get(Field::Budget), Some("2B"));
    assert_eq!(settings.get(Field::From), Some("S1"));
    assert_eq!(settings.get(Field::MinProfit), Some("0"));
}

#[tokio::test]
async fn with_no_source_a_bid_filter_that_needs_the_asks_fetches_nothing_and_says_so() {
    // The same change with the market on fetches the sell orders it compares with.
    let asks = |view: &mut View| {
        view.market.change(|state| {
            state.orders.push((2, order(31, Side::Sell, 1, 4, 21.0, 5)));
        });
    };
    let mut view = View::new("no_source_asks_control").await;
    asks(&mut view);
    let mut view = View::with_deals_in(view).await;
    view.named().await;
    view.press(KeyCode::Char('v'));
    view.fill(Field::MaxSpread, "10");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Extend), "a book is fetched");
    view.idle().await;
    // With no source on, nothing is fetched and the status says so.
    let mut view = View::new("no_source_asks").await;
    asks(&mut view);
    let mut view = View::with_deals_in(view).await;
    view.named().await;
    view.press(KeyCode::Char('f'));
    view.app.form.as_mut().unwrap().focus = Field::Market;
    view.type_text(" ");
    view.press(KeyCode::Enter);
    view.idle().await;
    let before = view.requests();
    view.press(KeyCode::Char('v'));
    view.fill(Field::MaxSpread, "10");
    view.press(KeyCode::Enter);
    assert_eq!(view.app.job, Some(Job::Search), "not a fetch");
    view.idle().await;
    assert_eq!(view.requests(), before, "nothing was fetched");
    assert!(
        view.status().starts_with("No source is on"),
        "{}",
        view.status()
    );
    // `s` searches again with the same words and no request, and `i` is refused.
    view.press(KeyCode::Char('s'));
    view.idle().await;
    assert!(
        view.status().starts_with("No source is on"),
        "{}",
        view.status()
    );
    view.press(KeyCode::Char('i'));
    assert_eq!(view.app.job, None);
    assert!(
        view.status().starts_with("no source is on"),
        "{}",
        view.status()
    );
    assert_eq!(view.requests(), before);
}

#[tokio::test]
async fn with_no_source_r_on_a_favorite_the_search_did_not_cover_is_refused_and_fetches_nothing() {
    let mut view = View::new("no_source_favorite").await;
    uncovered(&mut view, &[]).await;
    let favorite = view.app.selected_favorite().unwrap().clone();
    assert!(!view.app.is_covered(&favorite));
    view.app.settings.set_flag(Field::Market, false);
    view.press(KeyCode::Char('s'));
    view.idle().await;
    assert!(!view.app.results.as_ref().unwrap().options.has_source());
    let before = view.requests();
    view.press(KeyCode::Char('M'));
    assert_eq!(view.app.listing, Listing::Favorites);
    view.press(KeyCode::Char('r'));
    assert_eq!(view.app.job, None);
    assert!(
        view.status().starts_with("no source is on"),
        "{}",
        view.status()
    );
    assert_eq!(view.requests(), before);
}

/// A login of character `id`, `Pilot <id>`, with the assets scope, whose refresh token the test
/// market's token endpoint does not know, so that its refresh fails.
fn unknown_login(
    market: &TestMarket,
    dir: &std::path::Path,
    id: u64,
) -> Arc<crate::sso::Session<crate::sso::TokenFile>> {
    use crate::sso::{ASSETS_SCOPE, Character, Endpoints, Saved, SsoConfig, TokenFile};
    Arc::new(crate::sso::Session::new(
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
            scopes: Some(vec![ASSETS_SCOPE.to_string()]),
        },
        crate::sso::client(false),
    ))
}

/// Scans from system 1 to system 4 with the *Assets* box on, as the form's space turns it on, and
/// the *Market* box off where `market_off`.
async fn scan_with_assets(view: &mut View, market_off: bool) {
    view.fill(Field::From, "S1");
    view.fill(Field::To, "S4");
    view.fill(Field::Cargo, "1000");
    view.fill(Field::MinProfit, "0");
    view.app.form.as_mut().unwrap().focus = Field::Assets;
    assert!(!view.app.form.as_ref().unwrap().is_on(Field::Assets));
    view.type_text(" ");
    if market_off {
        view.app.form.as_mut().unwrap().focus = Field::Market;
        view.type_text(" ");
    }
    view.press(KeyCode::Enter);
    view.idle().await;
}

#[tokio::test]
async fn the_assets_box_with_no_character_logged_in_says_so_and_goes_on_with_the_market() {
    let mut view = View::new("assets_no_login").await;
    scan_with_assets(&mut view, false).await;
    assert!(view.saved().has(Field::Assets), "kept for the next run");
    // The market's deals are listed as without assets.
    let results = view.app.results.as_ref().unwrap();
    assert!(results.options.query.assets);
    assert!(!results.rows.is_empty());
    assert!(results.rows.iter().all(|row| row.deal.assets.is_none()));
    // The scan screen has what was read, the warnings line above the list says why, and the log
    // keeps both.
    let scan = view
        .app
        .scan
        .assets
        .as_ref()
        .expect("the scan screen's step");
    let lines = scan.lines();
    assert_eq!(lines[0], "Assets: none were read");
    assert!(
        lines[1].starts_with("warning: no character is logged in"),
        "{lines:?}"
    );
    assert!(
        results
            .warnings
            .iter()
            .any(|it| it.starts_with("no character is logged in")),
        "{:?}",
        results.warnings
    );
    let log: Vec<&String> = view.app.log.iter().collect();
    for line in &lines {
        assert!(log.contains(&line), "{line} is not in the log {log:?}");
    }
}

#[tokio::test]
async fn two_characters_whose_refresh_fails_are_each_said_on_the_screen_and_in_the_log_and_the_scan_goes_on()
 {
    let logins = |market: &TestMarket, dir: &std::path::Path| {
        let sessions = vec![unknown_login(market, dir, 8), unknown_login(market, dir, 9)];
        crate::engine::Logins::Open(sessions)
    };
    let mut view = View::with_logins("assets_two_failed", statics(), logins).await;
    scan_with_assets(&mut view, false).await;
    assert!(
        !view.app.results.as_ref().unwrap().rows.is_empty(),
        "the market goes on"
    );
    let scan = view
        .app
        .scan
        .assets
        .clone()
        .expect("the scan screen's step");
    let lines = scan.lines();
    assert_eq!(
        lines[0],
        "Assets: read for 0 of 2 characters, 0 units at 0 places at the sources"
    );
    assert_eq!(lines.len(), 3, "{lines:?}");
    for (line, name) in lines[1..].iter().zip(["Pilot 8", "Pilot 9"]) {
        let said = format!("warning: the assets of {name} were not read: ");
        assert!(line.starts_with(&said), "{line}");
    }
    let log: Vec<String> = view.app.log.iter().cloned().collect();
    for line in &lines {
        assert!(log.contains(line), "{line} is not in the log {log:?}");
    }
    let warnings = &view.app.results.as_ref().unwrap().warnings;
    assert_eq!(
        warnings
            .iter()
            .filter(|it| it.starts_with("the assets of "))
            .count(),
        2
    );
}

#[tokio::test]
async fn r_on_a_deal_with_assets_reads_them_again_and_says_which_are_fewer_or_gone() {
    use crate::esi::test_server::{Assets, asset_json};
    let logins = |market: &TestMarket, dir: &std::path::Path| {
        crate::engine::Logins::Open(vec![unknown_login(market, dir, 7)])
    };
    let mut view = View::with_logins("assets_recheck", statics(), logins).await;
    let at = 60_000_001;
    let hold = |view: &View, quantity: Option<i64>| {
        view.market.change(|state| {
            let record = quantity
                .map(|quantity| asset_json(1, 1, quantity, (at, "station"), "Hangar", false));
            state.assets = vec![Assets::new(
                7,
                "access-7",
                vec![record.into_iter().collect()],
            )];
        });
    };
    view.market.change(|state| {
        state
            .orders
            .push((1, order(31, Side::Buy, 1, 1, 12.0, 100)));
        state
            .access
            .insert("refresh-7".to_string(), "access-7".to_string());
    });
    hold(&view, Some(30));
    scan_with_assets(&mut view, true).await;
    let found = view
        .app
        .results
        .as_ref()
        .unwrap()
        .rows
        .iter()
        .position(|row| row.deal.character() == Some(7))
        .unwrap_or_else(|| {
            panic!(
                "{:?} {:?}",
                view.app.scan.assets,
                view.app.results.as_ref().unwrap().warnings
            )
        });
    view.app.selected = found;
    assert_eq!(view.app.selected_row().unwrap().asset_items, ["T1"]);
    assert_eq!(view.app.scan.assets.as_ref().unwrap().units, 30);
    // Nothing changed: re-checked, and the assets were asked for once more.
    let before = view
        .market
        .targets(0)
        .iter()
        .filter(|it| it.contains("/assets/"))
        .count();
    view.press(KeyCode::Char('r'));
    let title = view.status();
    assert_eq!(
        title,
        "Re-checking 1 item with 4 requests, 1 of them for the assets of Pilot 7, about 8 tokens"
    );
    view.idle().await;
    let asked = view
        .market
        .targets(0)
        .iter()
        .filter(|it| it.contains("/assets/"))
        .count();
    assert_eq!(asked, before + 1);
    assert_eq!(
        view.app
            .selected_row()
            .unwrap()
            .checked
            .as_ref()
            .unwrap()
            .state,
        State::Same
    );
    assert!(view.status().starts_with("Re-checked"), "{}", view.status());
    // The title counts a request for each page that the scan read of the assets.
    {
        let data = view.session.data.clone().unwrap();
        let mut held = data.write().unwrap();
        let scan = held.assets.as_mut().unwrap();
        assert_eq!(scan.pages_of("Pilot 7"), Some(1));
        scan.characters[0].1.as_mut().unwrap().pages = 3;
    }
    view.press(KeyCode::Char('r'));
    assert_eq!(
        view.status(),
        "Re-checking 1 item with 6 requests, 3 of them for the assets of Pilot 7, about 12 tokens"
    );
    view.idle().await;
    // Assets that cannot be read again leave the figures as the scan had them: partly re-checked.
    view.market
        .change(|state| state.assets[0].failing = vec![(1, 403)]);
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Partly);
    assert!(checked.problems.is_empty(), "the listings are not blamed");
    let said = checked.assets_problem.as_deref().unwrap();
    assert!(
        said.starts_with("The assets of Pilot 7 could not be read again: "),
        "{said}"
    );
    assert_eq!(row.deal.assets.as_ref().unwrap().lines[0].units, 30);
    assert_eq!(
        view.status(),
        "Re-checked, nothing changed in them. The assets could not be read again, see the details"
    );
    view.market.change(|state| state.assets[0].failing.clear());
    // Fewer: 10 of the 30 are left.
    hold(&view, Some(10));
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Changed);
    assert_eq!(checked.assets.len(), 1);
    assert_eq!(row.deal.assets.as_ref().unwrap().lines[0].units, 10);
    assert!(
        view.status().contains("1 asset changed"),
        "{}",
        view.status()
    );
    // Gone: none are left, and with the market off nothing else is carried, so the deal is gone
    // and keeps its figures from before.
    hold(&view, None);
    view.press(KeyCode::Char('r'));
    view.idle().await;
    let row = view.app.selected_row().unwrap();
    let checked = row.checked.as_ref().unwrap();
    assert_eq!(checked.state, State::Gone);
    assert!(
        checked
            .assets
            .iter()
            .any(|(_, change)| change.after.is_none())
    );
    assert_eq!(row.deal.assets.as_ref().unwrap().lines[0].units, 10);
    assert!(view.status().contains("it is gone"), "{}", view.status());
}

#[test]
fn what_a_recheck_says_of_the_assets_agrees_with_every_count() {
    use crate::deals::change::{AssetChange, Change, Figures};
    use crate::tui::test_support::{checked, with_assets};
    let asset = |type_id| {
        let change = AssetChange {
            type_id,
            before: None,
            after: None,
        };
        (format!("Asset {type_id}"), change)
    };
    let said = |assets: usize, items: usize, unread: bool| {
        let mut row = with_assets();
        let mut found = checked(State::Changed);
        found.assets = (0..assets as i32).map(asset).collect();
        found.changes = (0..items as i32)
            .map(|id| {
                let none = Change {
                    type_id: id,
                    before: None::<Figures>,
                    after: None::<Figures>,
                };
                (format!("Item {id}"), none)
            })
            .collect();
        if unread {
            found.assets_problem =
                Some("The assets of Pilot could not be read again: refused".into());
        }
        row.checked = Some(found);
        said_of(&row, 3)
    };
    let profit = ", profit 50.0M to 40.0M";
    assert_eq!(
        said(1, 0, false).0,
        format!("Re-checked, 1 asset changed{profit}")
    );
    assert_eq!(
        said(2, 0, false).0,
        format!("Re-checked, 2 assets changed{profit}")
    );
    assert_eq!(
        said(2, 1, false).0,
        format!("Re-checked, 1 item and 2 assets changed{profit}")
    );
    assert_eq!(
        said(1, 3, false).0,
        format!("Re-checked, 3 items and 1 asset changed{profit}")
    );
    // The assets that were not read are named apart from the listings, and are a problem.
    let (text, problem) = said(1, 0, true);
    assert_eq!(
        text,
        format!(
            "Re-checked, 1 asset changed{profit}. The assets could not be read again, see the details"
        )
    );
    assert!(problem);
    assert!(!text.contains("listing"), "{text}");
}
