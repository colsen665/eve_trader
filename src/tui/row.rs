//! What the view shows of a search, with every name looked up, so drawing needs nothing else.

use crate::deals::change::{AssetChange, Change, LotChange, asset_changes, changes, lot_changes};
use crate::deals::flags::Flags;
use crate::deals::{Deal, Extra, Lot, Spot};
use crate::engine::{AssetScan, Engine, Filter, LeftOut, Loaded, Rechecked};
use crate::favorites::{self, Favorite, Figures, Finding};
use crate::market::contracts::ContractScan;
use crate::market::query::Query;
use crate::names::{StationNames, placeholder};
use crate::options::{Options, Settings};
use crate::report::warnings;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// A deal of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub deal: Deal,
    /// The station names, never cut. Where a name is not known, the system and the ID.
    pub from: String,
    pub to: String,
    /// Whether the names of the two stations are known.
    pub from_named: bool,
    pub to_named: bool,
    pub from_system: String,
    pub to_system: String,
    /// The systems of a route with the fewest jumps, both ends included, with their displayed
    /// security in tenths.
    pub route: Vec<(String, i32)>,
    /// The names of the deal's items, in their order.
    pub items: Vec<String>,
    /// The names of the items of each of the deal's contracts, in the order of its items.
    pub lot_items: Vec<Vec<String>>,
    /// The names of the items of the character's assets that the deal carries, in the order of
    /// their lines (ADR 0037).
    pub asset_items: Vec<String>,
    /// The names of the deal's other delivery places, in their order.
    pub others: Vec<String>,
    /// The deal's items that are of interest for its hold (ADR 0015).
    pub of_interest: BTreeSet<i32>,
    /// What the last re-check of it found.
    pub checked: Option<Checked>,
}

impl Row {
    pub fn new(deal: Deal, query: &Query, engine: &Engine, names: &StationNames) -> Self {
        let place = |spot: Spot| names.label(spot.location, spot.system, &engine.statics);
        let system = |id| match engine.statics.system(id) {
            Some(system) => system.name.clone(),
            None => format!("system {id}"),
        };
        let graph = &engine.graph;
        let number = |spot: Spot| graph.number(spot.system);
        let route = number(deal.from)
            .zip(number(deal.to))
            .and_then(|(from, to)| graph.route(from, to, query.route_security))
            .unwrap_or_default();
        Self {
            from: place(deal.from),
            to: place(deal.to),
            from_named: names.knows(deal.from.location),
            to_named: names.knows(deal.to.location),
            from_system: system(deal.from.system),
            to_system: system(deal.to.system),
            route: route
                .into_iter()
                .map(|number| (system(graph.id(number)), graph.security(number)))
                .collect(),
            items: item_names(&deal, engine),
            lot_items: lot_item_names(&deal, engine),
            asset_items: asset_item_names(&deal, engine),
            others: deal.others.iter().map(|other| place(other.to)).collect(),
            of_interest: BTreeSet::new(),
            checked: None,
            deal,
        }
    }

    /// The row of a deal that a search or a fetch for a favorite found outside the list, with its
    /// items of interest marked as the list's are.
    pub fn found(
        deal: Deal,
        query: &Query,
        engine: &Engine,
        names: &StationNames,
        types: &BTreeSet<i32>,
    ) -> Self {
        let mut row = Self::new(deal, query, engine, names);
        row.mark(types);
        row
    }

    /// The row of a favorite for which no deal is in memory: its figures last seen, with nothing
    /// to carry (ADR 0031). The route and the names are looked up as for a deal.
    pub fn of_figures(
        favorite: &Favorite,
        query: &Query,
        engine: &Engine,
        names: &StationNames,
    ) -> Self {
        Self::new(figures_deal(favorite), query, engine, names)
    }

    /// The same without the static data, where it is not at hand: the names the favorite keeps,
    /// the systems by number, and no route. A search replaces it with [`of_figures`]'s.
    ///
    /// [`of_figures`]: Self::of_figures
    pub fn of_favorite(favorite: &Favorite) -> Self {
        // `StationNames::label` gives the system and the ID where a name is not known, and the
        // favorite keeps that; such a name is not sent to the clipboard.
        let named = |name: &str, spot: Spot| {
            !name.is_empty() && !name.ends_with(&placeholder(spot.location, ""))
        };
        let system = |spot: Spot| format!("system {}", spot.system);
        Self {
            from: favorite.from_text(),
            to: favorite.to_text(),
            from_named: named(&favorite.from_name, favorite.from),
            to_named: named(&favorite.to_name, favorite.to),
            from_system: system(favorite.from),
            to_system: system(favorite.to),
            route: Vec::new(),
            items: Vec::new(),
            lot_items: Vec::new(),
            asset_items: Vec::new(),
            others: Vec::new(),
            of_interest: BTreeSet::new(),
            checked: None,
            deal: figures_deal(favorite),
        }
    }

    /// Whether it has a deal to carry, rather than a favorite's figures alone: market goods, a
    /// contract, or a character's assets.
    pub fn has_deal(&self) -> bool {
        !self.deal.lines.is_empty() || !self.deal.lots.is_empty() || self.deal.assets.is_some()
    }

    /// The pair of stations of its deal, by their locations.
    pub fn pair(&self) -> (i64, i64) {
        (self.deal.from.location, self.deal.to.location)
    }

    /// Marks the items of the deal that are among `types`.
    fn mark(&mut self, types: &BTreeSet<i32>) {
        let lines = self.deal.lines.iter();
        let marked = lines.filter(|line| types.contains(&line.type_id));
        self.of_interest = marked.map(|line| line.type_id).collect();
    }

    /// Looks the names of its places up again.
    pub(super) fn rename(&mut self, engine: &Engine, names: &StationNames) {
        let place = |spot: Spot| names.label(spot.location, spot.system, &engine.statics);
        self.from = place(self.deal.from);
        self.to = place(self.deal.to);
        self.from_named = names.knows(self.deal.from.location);
        self.to_named = names.knows(self.deal.to.location);
        let others = self.deal.others.iter();
        self.others = others.map(|other| place(other.to)).collect();
    }

    /// The lowest security of the route, its ends included.
    pub fn lowest_security(&self) -> Option<i32> {
        self.route.iter().map(|(_, security)| *security).min()
    }

    /// Whether `text`, in lower case, is in a name of a station, system, or item of the deal, those
    /// of its contracts and assets included, or the name of the character whose assets it carries.
    pub fn matches(&self, text: &str) -> bool {
        [&self.from, &self.to, &self.from_system, &self.to_system]
            .into_iter()
            .chain(&self.items)
            .chain(self.lot_items.iter().flatten())
            .chain(&self.asset_items)
            .chain(self.deal.assets.iter().map(|assets| &assets.name))
            .any(|name| name.to_lowercase().contains(text))
    }
}

/// A deal with a favorite's figures and nothing to carry, for its row. Its cost is not known, and
/// is 0.
fn figures_deal(favorite: &Favorite) -> Deal {
    let figures = &favorite.figures;
    Deal {
        from: favorite.from,
        to: favorite.to,
        jumps: figures.jumps,
        cost: 0.0,
        sale: 0.0,
        profit: figures.profit,
        extra: Extra::default(),
        min_item_roi: 0.0,
        volume: figures.volume,
        lines: Vec::new(),
        lots: Vec::new(),
        assets: None,
        as_of: Some(figures.seen),
        flags: Flags::default(),
        own_tax: None,
        others: Vec::new(),
    }
}

/// What a search found of a favorite's two stations, and what the favorites show for them (ADR
/// 0031).
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// The row of the deal found between them, or where none was found, that of the favorite's
    /// figures, which a row with a deal that is kept from before goes over.
    pub row: Row,
    /// Whether what is in memory answers for them: the search covered them, or `r` fetched the
    /// books they need.
    pub covered: bool,
}

impl Answer {
    /// The pair, by the locations of its stations.
    pub fn pair(&self) -> (i64, i64) {
        self.row.pair()
    }
}

/// What a search with these `rows` found of each of `favorites`, from the `answers` the engine
/// gave in their order (`Engine::search_with`): a pair it answered for with a deal has the row of
/// that deal, which is the list's own where the list has a deal between the two stations; any other
/// has the row of its figures. `types` are the items of interest of the hold.
fn answers(
    rows: &[Row],
    favorites: &[Favorite],
    answers: Vec<Option<Option<Deal>>>,
    (engine, loaded, names): (&Engine, &Loaded, &StationNames),
    types: &BTreeSet<i32>,
) -> Vec<Answer> {
    let query = &loaded.query;
    favorites
        .iter()
        .zip(answers)
        .map(|(favorite, answer)| {
            let pair = (favorite.from.location, favorite.to.location);
            let listed = || rows.iter().find(|row| row.pair() == pair).cloned();
            let covered = answer.is_some();
            let row = match answer.flatten() {
                Some(deal) => {
                    listed().unwrap_or_else(|| Row::found(deal, query, engine, names, types))
                }
                None => Row::of_figures(favorite, query, engine, names),
            };
            Answer { row, covered }
        })
        .collect()
}

/// What a re-check of a row says of its favorite: the figures of its deal where that still meets
/// the minimums and the filters, else none, as a search would find it (ADR 0031). `None` where it
/// says nothing, as when nothing could be fetched.
pub fn finding(row: &Row) -> Option<Finding> {
    let checked = row.checked.as_ref()?;
    let figures = match checked.state {
        State::Same | State::Partly | State::Changed => Some(Figures::of(&row.deal, checked.at)),
        State::BelowMinimum | State::Filtered | State::Gone => None,
        State::Failed => return None,
    };
    Some(Finding {
        from: row.deal.from.location,
        to: row.deal.to.location,
        figures,
    })
}

fn item_names(deal: &Deal, engine: &Engine) -> Vec<String> {
    deal.lines
        .iter()
        .map(|line| item_name(line.type_id, engine))
        .collect()
}

fn lot_item_names(deal: &Deal, engine: &Engine) -> Vec<Vec<String>> {
    let names = |lot: &Lot| -> Vec<String> {
        let items = lot.items.iter();
        items.map(|item| item_name(item.type_id, engine)).collect()
    };
    deal.lots.iter().map(names).collect()
}

fn asset_item_names(deal: &Deal, engine: &Engine) -> Vec<String> {
    let lines = deal.assets.iter().flat_map(|assets| &assets.lines);
    lines.map(|line| item_name(line.type_id, engine)).collect()
}

/// The names of the types that the changes of contracts speak of.
fn lot_changes_names(lots: &[LotChange], engine: &Engine) -> BTreeMap<i32, String> {
    let sides = lots.iter().flat_map(|lot| [&lot.before, &lot.after]);
    let figures = sides.flatten().flat_map(|figures| &figures.items);
    figures
        .map(|item| (item.type_id, item_name(item.type_id, engine)))
        .collect()
}

fn item_name(type_id: i32, engine: &Engine) -> String {
    let item = engine.statics.item(type_id);
    item.map_or_else(|| format!("type {type_id}"), |item| item.name.clone())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Same,
    /// Nothing changed in the items that were re-checked, and some listings could not be replaced,
    /// such as one older than the orders here (ADR 0021).
    Partly,
    Changed,
    /// It is still profitable, and no longer meets the minimum profit or return.
    BelowMinimum,
    /// It is still profitable, and the flag toggle or the bid filters leave all of it out.
    Filtered,
    /// Nothing between the two places is profitable, whatever is hidden or filtered.
    Gone,
    /// Nothing could be fetched.
    Failed,
}

/// What a re-check of a row found.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub state: State,
    /// In unix seconds.
    pub at: i64,
    /// The profit, the cost, and the m³ before it and, unless it is gone or filtered out, after it.
    pub before: [f64; 3],
    pub after: Option<[f64; 3]>,
    /// The items that changed, with their names.
    pub changes: Vec<(String, Change)>,
    /// The contracts that changed (ADR 0030).
    pub lots: Vec<LotChange>,
    /// The types of the character's assets that changed, with their names (ADR 0037).
    pub assets: Vec<(String, AssetChange)>,
    /// Why the character's assets could not be read again, when they could not, which the listings'
    /// `problems` do not say (ADR 0037).
    pub assets_problem: Option<String>,
    /// The names of the items of those contracts, by type.
    pub lot_names: BTreeMap<i32, String>,
    pub without: Option<Without>,
    pub problems: Vec<String>,
    /// The items whose every listing was replaced, and the items of the deal before it.
    pub items: (usize, usize),
    /// What an earlier re-check found, when that was that the figures do not hold and this one
    /// fetched nothing.
    pub earlier: Option<Box<Checked>>,
}

/// What a haul would be without the flag toggle and the bid filters.
#[derive(Debug, Clone, PartialEq)]
pub struct Without {
    pub by: Filter,
    /// The profit, the cost, and the m³.
    pub totals: [f64; 3],
    pub meets_minimums: bool,
    /// The letters of its flags.
    pub flags: String,
}

fn totals(deal: &Deal) -> [f64; 3] {
    [deal.profit, deal.total_cost(), deal.volume]
}

impl Without {
    fn new(left_out: &LeftOut, options: &Options) -> Self {
        Self {
            by: left_out.by,
            totals: totals(&left_out.deal),
            meets_minimums: left_out.deal.meets_minimums(&options.params),
            flags: left_out.deal.flags.letters(),
        }
    }
}

impl Row {
    /// The re-check that found that the figures do not hold: gone, or left out by the filters. A
    /// later one that fetched nothing leaves it so.
    pub fn lost(&self) -> Option<&Checked> {
        let checked = self.checked.as_ref()?;
        match checked.state {
            State::Filtered | State::Gone => Some(checked),
            State::Failed => checked.earlier.as_deref(),
            State::Same | State::Partly | State::Changed | State::BelowMinimum => None,
        }
    }

    /// What the row is shown as: how the last re-check left it, or that nothing could be fetched
    /// where it was not lost.
    pub fn state(&self) -> Option<State> {
        let checked = self.lost().or(self.checked.as_ref())?;
        Some(checked.state)
    }

    /// The row with what a re-check of it found. A haul that is gone or filtered out keeps its
    /// figures, so what it was is still readable.
    pub fn rechecked(&self, found: Rechecked, options: &Options, engine: &Engine, at: i64) -> Self {
        // The items of a haul that is filtered out are compared with what it would be, since that is
        // what happened to them.
        let now = found.deal.as_ref();
        let now = now.or(found.left_out.as_ref().map(|left_out| &left_out.deal));
        let changed = changes(&self.deal, now);
        let lots_changed = lot_changes(&self.deal, now);
        let assets_changed = asset_changes(&self.deal, now);
        let params = &options.params;
        let types = self.deal.carried_types();
        let whole = types.iter().filter(|id| !found.unreplaced.contains(id));
        let items = (whole.count(), types.len());
        let same = changed.is_empty() && lots_changed.is_empty() && assets_changed.is_empty();
        let problems = found.problems;
        let assets_problem = found.assets_problem;
        let state = match &found.deal {
            _ if !found.replaced => State::Failed,
            None if found.left_out.is_some() => State::Filtered,
            None => State::Gone,
            Some(deal) if !deal.meets_minimums(params) => State::BelowMinimum,
            Some(_) if same && problems.is_empty() && assets_problem.is_none() => State::Same,
            Some(_) if same => State::Partly,
            Some(_) => State::Changed,
        };
        let mut row = self.clone();
        if state == State::Failed {
            row.checked = Some(Checked {
                state,
                at,
                before: totals(&self.deal),
                after: Some(totals(&self.deal)),
                changes: Vec::new(),
                lots: Vec::new(),
                assets: Vec::new(),
                assets_problem,
                lot_names: BTreeMap::new(),
                without: None,
                problems,
                items,
                earlier: self.lost().cloned().map(Box::new),
            });
            return row;
        }
        row.checked = Some(Checked {
            state,
            at,
            before: totals(&self.deal),
            after: found.deal.as_ref().map(totals),
            lot_names: lot_changes_names(&lots_changed, engine),
            lots: lots_changed,
            assets: assets_changed
                .into_iter()
                .map(|change| (item_name(change.type_id, engine), change))
                .collect(),
            assets_problem,
            changes: changed
                .into_iter()
                .map(|change| (item_name(change.type_id, engine), change))
                .collect(),
            without: found
                .left_out
                .map(|left_out| Without::new(&left_out, options)),
            problems,
            items,
            earlier: None,
        });
        if let Some(deal) = found.deal {
            // The other places are still those of the search, and come from its orders.
            row.deal = Deal {
                others: std::mem::take(&mut row.deal.others),
                ..deal
            };
            row.items = item_names(&row.deal, engine);
            row.lot_items = lot_item_names(&row.deal, engine);
            row.asset_items = asset_item_names(&row.deal, engine);
            row.mark(&engine.interest_types(params.limits.cargo));
        }
        row
    }
}

/// What a search found, ready to be shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Results {
    /// Best first.
    pub rows: Vec<Row>,
    /// What they were searched for with.
    pub settings: Settings,
    pub options: Options,
    pub pairs: usize,
    pub filled: usize,
    /// When ESI took the oldest and the newest of the orders, in unix seconds.
    pub taken: Option<(i64, i64)>,
    pub warnings: Vec<String>,
    /// How many books were asked for, and how many of them failed in whole or in part.
    pub books: usize,
    pub failed_books: usize,
}

impl Results {
    /// Searches, with the names that are known so far.
    pub fn find(
        engine: &Engine,
        loaded: &Loaded,
        names: &StationNames,
        settings: &Settings,
        options: &Options,
        now: i64,
    ) -> Self {
        Self::find_with(engine, loaded, names, settings, options, now, &[]).0
    }

    /// Searches, and answers for the two stations of each of `favorites` as `Engine::search_with`
    /// does, from the same pass over the orders: what it found of them (`favorites::findings`), and
    /// their rows.
    pub fn find_with(
        engine: &Engine,
        loaded: &Loaded,
        names: &StationNames,
        settings: &Settings,
        options: &Options,
        now: i64,
        favorites: &[Favorite],
    ) -> (Self, Vec<Finding>, Vec<Answer>) {
        let pairs: Vec<(Spot, Spot)> = favorites.iter().map(|it| (it.from, it.to)).collect();
        let (found, answered) = engine.search_with(loaded, &options.params, now, &pairs);
        let types = engine.interest_types(options.params.limits.cargo);
        // On wasm32 the engine is not `Sync` (its cache store is the page's), and rayon has one
        // thread there anyway, so the rows are made one after another.
        #[cfg(not(target_arch = "wasm32"))]
        let deals = found.deals.into_par_iter();
        #[cfg(target_arch = "wasm32")]
        let deals = found.deals.into_iter();
        let rows: Vec<Row> = deals
            .map(|deal| Row::found(deal, &loaded.query, engine, names, &types))
            .collect();
        let listed = rows.iter().map(|row| &row.deal);
        let findings = favorites::findings(&pairs, listed, now, &answered);
        let answers = answers(&rows, favorites, answered, (engine, loaded, names), &types);
        let failed = loaded.books.iter().filter(|book| !book.failed.is_empty());
        let mut warnings = warnings(&loaded.books, &engine.statics);
        warnings.extend(loaded.averages_error.clone());
        warnings.extend(loaded.contracts.iter().flat_map(ContractScan::warnings));
        warnings.extend(loaded.assets.iter().flat_map(AssetScan::warnings));
        warnings.extend(engine.interest.lock().unwrap().note.clone());
        let results = Self {
            rows,
            settings: settings.clone(),
            options: options.clone(),
            pairs: found.pairs,
            filled: found.filled,
            taken: loaded.taken(),
            warnings,
            books: loaded.books.len(),
            failed_books: failed.count(),
        };
        (results, findings, answers)
    }

    pub fn deals(&self) -> Vec<Deal> {
        self.rows.iter().map(|row| row.deal.clone()).collect()
    }

    /// Looks the names of every place up again.
    pub fn rename(&mut self, engine: &Engine) {
        let names = engine.names.lock().unwrap();
        for row in &mut self.rows {
            row.rename(engine, &names);
        }
    }
}

// Native only: tokio's runtime and files.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::EsiConfig;
    use crate::esi::EsiClient;
    use crate::esi::cache::scratch_dir;
    use crate::graph::tests::world;
    use crate::tui::test_support::{row, with_contract};
    use std::sync::Arc;

    #[test]
    fn an_item_carried_in_two_places_is_one_item() {
        let mut deal = with_contract().deal;
        // The contract carries types 11 and 12, and the goods are types 1 and 2.
        assert_eq!(
            deal.carried_types(),
            std::collections::BTreeSet::from([1, 2, 11, 12])
        );
        deal.lines[0].type_id = 11;
        assert_eq!(
            deal.carried_types(),
            std::collections::BTreeSet::from([2, 11, 12])
        );
    }

    #[tokio::test]
    async fn a_row_has_the_names_of_its_own_other_places() {
        let client = Arc::new(EsiClient::new(EsiConfig::default()));
        let dir = scratch_dir("row_names");
        let engine = Engine::new(world(&[(1, 0.9, 1)], &[]), client, &dir);
        let names = engine.names.lock().unwrap();
        let mut deal = row(0).deal;
        deal.others[0].to = Spot {
            system: 1,
            location: 60_000_001,
        };
        let row = Row::new(deal, &Query::default(), &engine, &names);
        assert_eq!(row.others, ["S1 (station 60000001)"]);
        assert_ne!(row.to, row.others[0]);
    }

    #[tokio::test]
    async fn a_row_knows_which_of_its_station_names_are_known() {
        let client = Arc::new(EsiClient::new(EsiConfig::default()));
        let dir = scratch_dir("row_named");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("station_names.json"),
            r#"{"60000001":"Station One"}"#,
        )
        .unwrap();
        let engine = Engine::new(world(&[(1, 0.9, 1)], &[]), client, &dir);
        let names = engine.names.lock().unwrap();
        let (known, unknown) = (60_000_001, 60_000_002);
        let mut deal = row(0).deal;
        for (from, to) in [(known, unknown), (unknown, known), (known, known)] {
            deal.from.location = from;
            deal.to.location = to;
            let new = Row::new(deal.clone(), &Query::default(), &engine, &names);
            let mut renamed = row(0);
            renamed.deal = deal.clone();
            (renamed.from_named, renamed.to_named) = (to == known, from == known);
            renamed.rename(&engine, &names);
            for row in [new, renamed] {
                let named = (row.from_named, row.to_named);
                assert_eq!(named, (from == known, to == known), "{from} {to}");
                assert_eq!(row.from_named, row.from == "Station One");
                assert_eq!(row.to_named, row.to == "Station One");
            }
        }
        drop(names);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_deal_of_assets_alone_is_a_deal_and_its_names_and_character_are_looked_in() {
        use crate::tui::test_support::with_assets;
        let mut only = with_assets();
        only.deal.lines.clear();
        only.items.clear();
        assert!(only.has_deal(), "assets are something to carry");
        only.deal.assets = None;
        assert!(!only.has_deal());
        let row = with_assets();
        for text in ["gamma rig", "delta ore", "epsilon", "pilot"] {
            assert!(row.matches(text), "{text}");
        }
        assert!(!row.matches("zeta"));
        assert!(!self::row(0).matches("pilot"));
    }

    #[tokio::test]
    async fn a_row_has_the_names_of_the_assets_it_carries() {
        let client = Arc::new(EsiClient::new(EsiConfig::default()));
        let dir = scratch_dir("row_asset_names");
        let engine = Engine::new(world(&[(1, 0.9, 1)], &[]), client, &dir);
        let names = engine.names.lock().unwrap();
        let mut deal = crate::tui::test_support::with_assets().deal;
        let assets = deal.assets.as_mut().unwrap();
        assets.lines.truncate(2);
        let row = Row::new(deal, &Query::default(), &engine, &names);
        // The static data of the test world has no such types, so each is named by its number.
        assert_eq!(row.asset_items, ["type 21", "type 22"]);
        assert_eq!(
            row.deal.assets.as_ref().unwrap().lines.len(),
            row.asset_items.len()
        );
    }

    #[test]
    fn every_name_is_looked_in() {
        let mut row = row(0);
        row.from = "Alpha Storage".to_string();
        row.to = "Beta Plant".to_string();
        row.from_system = "Gamma".to_string();
        row.to_system = "Delta".to_string();
        row.items = vec!["Epsilon".to_string(), "Zeta É".to_string()];
        for text in ["alpha st", "plant", "gamma", "delta", "epsilon", "zeta é"] {
            assert!(row.matches(text), "{text}");
        }
        assert!(!row.matches("eta plants"));
    }
}
