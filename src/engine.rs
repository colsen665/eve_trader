//! The way from what is asked for to the deals: fetching, searching, and re-checking. The report
//! and the view both go through it.

use crate::deals::search::{Found, Market, between, search};
use crate::deals::steady::BidFilter;
use crate::deals::tax::{STATIONS, StationTax};
use crate::deals::{Deal, Params};
use crate::esi::markets::{AveragePrice, PRICES_PATH, Side};
use crate::esi::{EsiClient, EsiError, Freshness, unix_now};
use crate::graph::Graph;
use crate::market::fetch::{Progress, scan, type_orders};
use crate::market::query::{Ends, Query};
use crate::market::reach::Reach;
use crate::market::snapshot::{RegionBook, Snapshot};
use crate::names::{self, StationNames};
use crate::static_data::StaticData;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};
use tokio::task::JoinSet;

pub const NOTHING_MATCHES: &str = "no system passes the filters at both ends with a route between them. \
                                   Widen the places, the security filters, or --max-jumps";

/// What stays the same from one scan to the next.
pub struct Engine {
    pub statics: StaticData,
    pub graph: Arc<Graph>,
    pub client: Arc<EsiClient>,
    pub names: Mutex<StationNames>,
    /// The stations with a sales tax of their own.
    taxes: &'static [StationTax],
    reach: Reach,
}

/// What has to be downloaded for a query.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub ends: Ends,
    pub books: Vec<(i32, Side)>,
}

/// What was downloaded for a query.
pub struct Loaded {
    pub query: Query,
    pub ends: Ends,
    /// Without their orders, which are in the snapshot.
    pub books: Vec<RegionBook>,
    pub snapshot: Snapshot,
    averages: HashMap<i32, f64>,
    /// Why the average prices are not known.
    pub averages_error: Option<String>,
}

/// Where the download of a query stands.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Scan(Progress),
    /// Reading CCP's average prices.
    Averages,
    /// Sorting the orders by type.
    Grouping,
}

/// What keeps a haul from being carried, though it is profitable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// Flagged orders and items are hidden.
    Flags,
    Bids,
    /// Lifting one of them is not enough, or lifting either is.
    Both,
}

impl Filter {
    /// What it is called in the view, with its key.
    pub fn name(self) -> &'static str {
        match self {
            Self::Flags => "flag toggle (F)",
            Self::Bids => "bid filters (v)",
            Self::Both => "flags (F) and bids (v)",
        }
    }
}

/// A haul that the flag toggle and the bid filters leave out.
#[derive(Debug, Clone, PartialEq)]
pub struct LeftOut {
    /// What it would be without both. It is not what can be carried under them.
    pub deal: Deal,
    pub by: Filter,
}

/// What a re-check found.
#[derive(Debug, Clone, PartialEq)]
pub struct Rechecked {
    /// The haul between the same places with what is now for sale and wanted, under the flag toggle
    /// and the bid filters, whether or not it meets the minimums.
    pub deal: Option<Deal>,
    /// What the flag toggle and the bid filters keep out of it. `None` with no deal means that
    /// nothing is profitable.
    pub left_out: Option<LeftOut>,
    /// The orders that could not be replaced, and why.
    pub problems: Vec<String>,
    /// Whether any were replaced.
    pub replaced: bool,
}

impl Engine {
    /// `data` is where station names are kept.
    pub fn new(statics: StaticData, client: Arc<EsiClient>, data: &Path) -> Self {
        let graph = Arc::new(Graph::new(&statics));
        Self {
            reach: Reach::new(graph.clone()),
            names: Mutex::new(StationNames::load(data)),
            taxes: &STATIONS,
            statics,
            graph,
            client,
        }
    }

    /// What a query needs, or why nothing can be found for it.
    pub fn plan(&self, query: &Query, with_asks: bool) -> Result<Plan, String> {
        let ends = Ends::find(query, &self.graph, &self.statics);
        let books = ends.books(&self.graph, with_asks);
        match books.is_empty() {
            true => Err(NOTHING_MATCHES.to_string()),
            false => Ok(Plan { ends, books }),
        }
    }

    pub async fn load(
        &self,
        query: Query,
        plan: Plan,
        freshness: Freshness,
        mut on: impl FnMut(Step),
    ) -> Loaded {
        let mut books = scan(&self.client, &plan.books, freshness, |progress| {
            on(Step::Scan(progress));
        })
        .await;
        on(Step::Averages);
        let averages = self
            .client
            .get::<Vec<AveragePrice>>(PRICES_PATH, &[], freshness)
            .await;
        let (averages, averages_error) = match averages {
            Ok(prices) => (
                prices
                    .into_iter()
                    .filter_map(|price| Some((price.type_id, price.average_price?)))
                    .collect(),
                None,
            ),
            Err(error) => (
                HashMap::new(),
                Some(format!(
                    "prices cannot be flagged, the averages failed: {error}"
                )),
            ),
        };
        on(Step::Grouping);
        let snapshot = Snapshot::new(&books, query.structures, &self.statics);
        books.iter_mut().for_each(drop_orders);
        Loaded {
            query,
            ends: plan.ends,
            books,
            snapshot,
            averages,
            averages_error,
        }
    }

    /// The books that are needed and that `loaded` has nothing of.
    pub fn missing(&self, loaded: &Loaded, with_asks: bool) -> Vec<(i32, Side)> {
        let has = |key: &(i32, Side)| {
            let is = |book: &RegionBook| (book.region, book.side) == *key && !book.is_missing();
            loaded.books.iter().any(is)
        };
        let mut books = loaded.ends.books(&self.graph, with_asks);
        books.retain(|key| !has(key));
        books
    }

    /// Downloads books that `loaded` has nothing of, and adds them to it.
    pub async fn extend(
        self: &Arc<Self>,
        loaded: &Arc<RwLock<Loaded>>,
        books: &[(i32, Side)],
        mut on: impl FnMut(Step),
    ) {
        let books = scan(&self.client, books, Freshness::Cached, |progress| {
            on(Step::Scan(progress));
        })
        .await;
        on(Step::Grouping);
        let (engine, loaded) = (self.clone(), loaded.clone());
        blocking(move || loaded.write().unwrap().add(books, &engine.statics)).await;
    }

    pub fn search(&self, loaded: &Loaded, params: &Params, now: i64) -> Found {
        search(
            &self.market(loaded, now),
            &loaded.query,
            &loaded.ends,
            params,
        )
    }

    fn market<'a>(&'a self, loaded: &'a Loaded, now: i64) -> Market<'a> {
        Market {
            statics: &self.statics,
            graph: &self.graph,
            reach: &self.reach,
            snapshot: &loaded.snapshot,
            averages: &loaded.averages,
            taxes: self.taxes,
            now,
        }
    }

    /// Fetches the names of the stations in `deals` that are not known yet.
    pub async fn fetch_names(&self, deals: &[Deal]) -> Result<(), EsiError> {
        let shown = Self::places(deals);
        names::fetch(&self.names, &self.client, &self.statics, shown).await
    }

    /// Whether a station in `deals` has no name yet.
    pub fn lacks_names(&self, deals: &[Deal]) -> bool {
        let names = self.names.lock().unwrap();
        !names.missing(&self.statics, Self::places(deals)).is_empty()
    }

    fn places(deals: &[Deal]) -> Vec<i64> {
        let mut shown: Vec<i64> = Vec::new();
        for deal in deals {
            shown.extend([deal.from.location, deal.to.location]);
            shown.extend(deal.others.iter().map(|other| other.to.location));
        }
        shown
    }

    /// The listings a re-check of `deal` fetches: its items where they are bought and where they
    /// are sold, and the sell orders there when a bid filter compares with them.
    pub fn listings(&self, deal: &Deal, params: &Params) -> BTreeSet<(i32, Side, i32)> {
        let region = |system| Some(self.graph.region(self.graph.number(system)?));
        let mut books = Vec::new();
        books.extend(region(deal.from.system).map(|region| (region, Side::Sell)));
        books.extend(region(deal.to.system).map(|region| (region, Side::Buy)));
        if params.bids.needs_asks() {
            books.extend(region(deal.to.system).map(|region| (region, Side::Sell)));
        }
        let of_line = |type_id| {
            books
                .iter()
                .map(move |&(region, side)| (region, side, type_id))
        };
        deal.lines
            .iter()
            .flat_map(|line| of_line(line.type_id))
            .collect()
    }

    /// Fetches the items of `deal` again, replaces their orders in `loaded`, and fills the haul
    /// between the same two places again. `on` gets how many listings are in.
    pub async fn recheck(
        self: &Arc<Self>,
        loaded: &Arc<RwLock<Loaded>>,
        params: &Params,
        deal: &Deal,
        mut on: impl FnMut(usize),
    ) -> Rechecked {
        let mut tasks = JoinSet::new();
        for (region, side, type_id) in self.listings(deal, params) {
            let client = self.client.clone();
            tasks.spawn(async move {
                let fresh = Freshness::Revalidate;
                let book = type_orders(&client, region, side, type_id, fresh).await;
                (type_id, book)
            });
        }
        let mut fetched = Vec::new();
        while let Some(joined) = tasks.join_next().await {
            fetched.push(joined.expect("fetching a listing does not panic"));
            on(fetched.len());
        }
        fetched.sort_by_key(|(type_id, book)| (*type_id, book.side, book.region));

        let (engine, loaded) = (self.clone(), loaded.clone());
        let (params, from, to) = (*params, deal.from, deal.to);
        blocking(move || {
            let mut problems = Vec::new();
            let mut replaced = false;
            let mut held = loaded.write().unwrap();
            for (type_id, book) in &fetched {
                match held.replace(*type_id, book, &engine.statics) {
                    Ok(()) => replaced = true,
                    Err(problem) => problems.push(problem),
                }
            }
            drop(held);
            let held = loaded.read().unwrap();
            let market = engine.market(&held, unix_now());
            let fill = |params: &Params| between(&market, &held.query, params, from, to);
            let deal = fill(&without_minimums(params));
            Rechecked {
                left_out: left_out(deal.as_ref(), &params, &fill),
                deal,
                problems,
                replaced,
            }
        })
        .await
    }
}

fn without_minimums(params: Params) -> Params {
    Params {
        min_profit: 0.0,
        min_roi: 0.0,
        ..params
    }
}

/// What the flag toggle and the bid filters leave out, when without them there would be a haul and
/// with them there is none, or when without them the minimums would be met and with them they are
/// not.
fn left_out(
    deal: Option<&Deal>,
    params: &Params,
    fill: &impl Fn(&Params) -> Option<Deal>,
) -> Option<LeftOut> {
    let (hides, filters) = (params.hide_flagged, params.bids.is_active());
    let meets = |deal: &Deal| deal.meets_minimums(params);
    if (!hides && !filters) || deal.is_some_and(meets) {
        return None;
    }
    let lift = |flags: bool, bids: bool| {
        let lifted = Params {
            hide_flagged: params.hide_flagged && !flags,
            bids: if bids {
                BidFilter::default()
            } else {
                params.bids
            },
            ..without_minimums(*params)
        };
        fill(&lifted).filter(|found| deal.is_none() || meets(found))
    };
    let without = lift(true, true)?;
    let by = match (hides, filters) {
        (true, false) => Filter::Flags,
        (false, _) => Filter::Bids,
        (true, true) => match (lift(true, false).is_some(), lift(false, true).is_some()) {
            (true, false) => Filter::Flags,
            (false, true) => Filter::Bids,
            _ => Filter::Both,
        },
    };
    Some(LeftOut { deal: without, by })
}

impl Loaded {
    fn add(&mut self, mut books: Vec<RegionBook>, statics: &StaticData) {
        self.snapshot.add(&books, self.query.structures, statics);
        books.iter_mut().for_each(drop_orders);
        let new = |book: &RegionBook| {
            let is = |added: &RegionBook| (added.region, added.side) == (book.region, book.side);
            !books.iter().any(is)
        };
        self.books.retain(new);
        self.books.extend(books);
        self.books.sort_by_key(|book| (book.region, book.side));
    }

    /// Replaces the orders of one type by those in `book`, unless it is incomplete or older than
    /// what is here.
    fn replace(
        &mut self,
        type_id: i32,
        book: &RegionBook,
        statics: &StaticData,
    ) -> Result<(), String> {
        let what = format!(
            "{}: the {} orders in {}",
            statics.item(type_id).map_or("?", |item| item.name.as_str()),
            book.side.as_str(),
            statics.region_name(book.region).unwrap_or("?")
        );
        if let Some((_, error)) = book.failed.first() {
            return Err(format!(
                "{what} could not be fetched, the older ones are kept: {error}"
            ));
        }
        let taken = self.snapshot.taken(book.region, book.side, type_id);
        if book.as_of.is_none() && taken.is_some() {
            return Err(format!(
                "{what} came without their age, the older ones are kept"
            ));
        }
        if book.as_of < taken {
            return Err(format!("{what} are older than those here, which are kept"));
        }
        if book.mixed {
            return Err(format!(
                "{what} are from different snapshots, the older ones are kept"
            ));
        }
        self.snapshot
            .replace_type(book, type_id, self.query.structures, statics);
        Ok(())
    }

    /// When ESI took the oldest and the newest of what is here.
    pub fn taken(&self) -> Option<(i64, i64)> {
        let times = || {
            let books = self.snapshot.as_of.values();
            books.chain(self.snapshot.rechecked.values()).copied()
        };
        Some((times().min()?, times().max()?))
    }
}

/// Runs `work` where it may take long.
pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(work)
        .await
        .expect("the work does not panic")
}

fn drop_orders(book: &mut RegionBook) {
    book.orders = Vec::new();
}

#[cfg(test)]
mod tests;
