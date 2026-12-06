//! What the view shows of a search, with every name looked up, so drawing needs nothing else.

use crate::deals::change::{Change, changes};
use crate::deals::{Deal, Spot};
use crate::engine::{Engine, Filter, LeftOut, Loaded, Rechecked};
use crate::market::query::Query;
use crate::names::StationNames;
use crate::options::{Options, Settings};
use crate::report::warnings;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use std::collections::BTreeSet;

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
            others: deal.others.iter().map(|other| place(other.to)).collect(),
            of_interest: BTreeSet::new(),
            checked: None,
            deal,
        }
    }

    /// Marks the items of the deal that are among `types`.
    fn mark(&mut self, types: &BTreeSet<i32>) {
        let lines = self.deal.lines.iter();
        let marked = lines.filter(|line| types.contains(&line.type_id));
        self.of_interest = marked.map(|line| line.type_id).collect();
    }

    /// Looks the names of its places up again.
    fn rename(&mut self, engine: &Engine, names: &StationNames) {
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

    /// Whether `text`, in lower case, is in a name of a station, system, or item of the deal.
    pub fn matches(&self, text: &str) -> bool {
        [&self.from, &self.to, &self.from_system, &self.to_system]
            .into_iter()
            .chain(&self.items)
            .any(|name| name.to_lowercase().contains(text))
    }
}

fn item_names(deal: &Deal, engine: &Engine) -> Vec<String> {
    deal.lines
        .iter()
        .map(|line| item_name(line.type_id, engine))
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
    [deal.profit, deal.cost, deal.volume]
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
        let params = &options.params;
        let lines = &self.deal.lines;
        let whole = lines
            .iter()
            .filter(|line| !found.unreplaced.contains(&line.type_id));
        let items = (whole.count(), lines.len());
        let state = match &found.deal {
            _ if !found.replaced => State::Failed,
            None if found.left_out.is_some() => State::Filtered,
            None => State::Gone,
            Some(deal) if !deal.meets_minimums(params) => State::BelowMinimum,
            Some(_) if changed.is_empty() && found.problems.is_empty() => State::Same,
            Some(_) if changed.is_empty() => State::Partly,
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
                without: None,
                problems: found.problems,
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
            changes: changed
                .into_iter()
                .map(|change| (item_name(change.type_id, engine), change))
                .collect(),
            without: found
                .left_out
                .map(|left_out| Without::new(&left_out, options)),
            problems: found.problems,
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
        let found = engine.search(loaded, &options.params, now);
        let types = engine.interest_types(options.params.limits.cargo);
        // On wasm32 the engine is not `Sync` (its cache store is the page's), and rayon has one
        // thread there anyway, so the rows are made one after another.
        #[cfg(not(target_arch = "wasm32"))]
        let deals = found.deals.into_par_iter();
        #[cfg(target_arch = "wasm32")]
        let deals = found.deals.into_iter();
        let rows = deals
            .map(|deal| {
                let mut row = Row::new(deal, &loaded.query, engine, names);
                row.mark(&types);
                row
            })
            .collect();
        let failed = loaded.books.iter().filter(|book| !book.failed.is_empty());
        let mut warnings = warnings(&loaded.books, &engine.statics);
        warnings.extend(loaded.averages_error.clone());
        warnings.extend(engine.interest.lock().unwrap().note.clone());
        Self {
            rows,
            settings: settings.clone(),
            options: options.clone(),
            pairs: found.pairs,
            filled: found.filled,
            taken: loaded.taken(),
            warnings,
            books: loaded.books.len(),
            failed_books: failed.count(),
        }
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
    use crate::tui::test_support::row;
    use std::sync::Arc;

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
