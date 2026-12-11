//! The way from what is asked for to the deals: fetching, searching, and re-checking. The report
//! and the view both go through it.

use crate::deals::search::{Found, Market, alone, between_each, between_for, search, search_with};
use crate::deals::steady::BidFilter;
use crate::deals::tax::{STATIONS, StationTax};
use crate::deals::{Deal, Params, SortKey, Spot};
use crate::esi::contracts::{Contract, Items, cached_items};
use crate::esi::markets::{AveragePrice, FIRST_STRUCTURE_ID, PRICES_PATH, Side, orders_path};
use crate::esi::{EsiClient, EsiError, Freshness, Spent, unix_now};
use crate::graph::Graph;
use crate::interest::{self, FILE, Interest, PAIRS, Paid, Refresh, class, class_text};
use crate::market::contracts::{
    ContractScan, Finds, RegionContracts, Wanted, fetch_items, listed, newest_first,
};
use crate::market::coverage::{Coverage, fetched_in_full, has_books};
use crate::market::fetch::{Progress, scan, type_orders};
use crate::market::outage::{Unavailable, Watch};
use crate::market::query::{Ends, Query};
use crate::market::reach::Reach;
use crate::market::snapshot::{OpenContract, RegionBook, Snapshot};
use crate::names::{self, StationNames};
use crate::rt::{JoinSet, MaybeSend};
use crate::static_data::StaticData;
use crate::text_store::SharedTextStore;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};

pub const NOTHING_MATCHES: &str = "no system passes the filters at both ends with a route between them. \
                                   Widen the places, the security filters, or --max-jumps";

/// Why a scan with no source on asks ESI for nothing: *Market* is off and so are the contracts and
/// the assets (ADR 0037).
pub const NO_SOURCE: &str = "no source is on: the market is off, and contracts and assets are not \
                             asked for. Leave out --no-market, or add --contracts or --assets";

/// The view's status where a search in memory has no source on, which is short for the status line.
pub const NO_SOURCE_SAID: &str = "No source is on: Market, Contracts and Assets are off";

/// What stays the same from one scan to the next.
pub struct Engine {
    pub statics: StaticData,
    pub graph: Arc<Graph>,
    pub client: Arc<EsiClient>,
    pub names: Mutex<StationNames>,
    pub interest: Mutex<Interest>,
    /// The stations with a sales tax of their own.
    taxes: &'static [StationTax],
    reach: Reach,
    /// The items of contracts asked for or read from the cache in this session, gone ones too, by
    /// contract ID, with the contract's expiry.
    known_items: Mutex<HashMap<i64, (i64, Items)>>,
    /// Held while contracts' items are asked for, by a scan and by the fetch between scans, one at
    /// a time, so that no contract is asked for by both and what is asked for is in
    /// `known_items` before the other looks (ADR 0030).
    fetching: tokio::sync::Mutex<()>,
    /// Where a scan with assets finds the characters logged in (ADR 0037).
    logins: Logins,
}

/// What has to be downloaded for a query.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub ends: Ends,
    pub books: Vec<(i32, Side)>,
    /// The regions whose public contracts are listed: those of the sources with
    /// [`Query::contracts`], none without (ADR 0030).
    pub contracts: Vec<i32>,
    /// The most a contract may cost for its items to be asked for. Infinite unless set by
    /// [`within`](Self::within).
    pub budget: f64,
}

impl Plan {
    /// The plan with the budget of the search, so that the items of a contract that costs more
    /// are not asked for (ADR 0030).
    #[must_use]
    pub fn within(self, budget: f64) -> Self {
        Self { budget, ..self }
    }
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
    /// The favorites' pairs that [`Engine::fetch_pair`] fetched the books of. A search of this
    /// answers for them wherever its places are, while it has their books (ADR 0031).
    pub fetched_for: BTreeSet<(Spot, Spot)>,
    /// What the scan did with contracts, with [`Query::contracts`] (ADR 0030).
    pub contracts: Option<ContractScan>,
    /// What the scan kept contracts by, which the fetch between scans keeps to (ADR 0030).
    pub wanted: Option<Wanted>,
    /// What the fetch between scans found since the scan, which `a` adds to `snapshot` (ADR 0030).
    pub found: Finds,
    /// What the scan did with the characters' assets, with [`Query::assets`] (ADR 0037). A search
    /// in memory with assets is answered from it only where it is `Some`.
    pub assets: Option<AssetScan>,
}

/// Where the download of a query stands.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Scan(Progress),
    /// Asking for the items of contracts: `done` of `total` (ADR 0030).
    Contracts {
        done: usize,
        total: usize,
    },
    /// The characters' assets were read and placed: what was read and what failed (ADR 0037).
    Assets(AssetScan),
    /// Reading CCP's average prices.
    Averages,
    /// Sorting the orders by type.
    Grouping,
}

/// What keeps a haul from being carried, though it is profitable: any of the three that apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filter {
    /// Flagged orders and items are hidden.
    pub flags: bool,
    pub bids: bool,
    /// NPC buy orders are left out (ADR 0029).
    pub npc: bool,
}

impl Filter {
    pub const FLAGS: Self = Self::of(true, false, false);
    pub const BIDS: Self = Self::of(false, true, false);
    pub const NPC: Self = Self::of(false, false, true);
    const NONE: Self = Self::of(false, false, false);

    pub const fn of(flags: bool, bids: bool, npc: bool) -> Self {
        Self { flags, bids, npc }
    }

    fn count(self) -> usize {
        usize::from(self.flags) + usize::from(self.bids) + usize::from(self.npc)
    }

    /// The ones it holds, each alone.
    fn each(self) -> impl Iterator<Item = Self> {
        let held = move |one: &Self| {
            (one.flags && self.flags) || (one.bids && self.bids) || (one.npc && self.npc)
        };
        [Self::FLAGS, Self::BIDS, Self::NPC]
            .into_iter()
            .filter(held)
    }

    /// Both together.
    fn with(self, other: Self) -> Self {
        Self::of(
            self.flags || other.flags,
            self.bids || other.bids,
            self.npc || other.npc,
        )
    }

    /// The same without `other`.
    fn without(self, other: Self) -> Self {
        Self::of(
            self.flags && !other.flags,
            self.bids && !other.bids,
            self.npc && !other.npc,
        )
    }

    /// What it is called in the view, with its key.
    pub fn name(self) -> String {
        if self == Self::FLAGS {
            return "flag toggle (F)".to_string();
        }
        if self == Self::BIDS {
            return "bid filters (v)".to_string();
        }
        if self == Self::NPC {
            return "NPC buy orders left out (v)".to_string();
        }
        let mut parts = Vec::new();
        if self.flags {
            parts.push("flags (F)");
        }
        if self.bids {
            parts.push("bids (v)");
        }
        if self.npc {
            parts.push("NPC buy orders (v)");
        }
        match parts.split_last() {
            Some((last, [])) => last.to_string(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        }
    }
}

/// A haul that the flag toggle, the bid filters, and leaving NPC buy orders out keep from being carried.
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
    /// The types with a listing that could not be replaced.
    pub unreplaced: BTreeSet<i32>,
    /// Why the assets of the deal's character could not be read again, for a deal with assets
    /// (ADR 0037); they are then as the scan read them.
    pub assets_problem: Option<String>,
}

/// What each item earns alone in the hold, in the books a scan fetched in full.
#[derive(Debug, Clone, PartialEq)]
pub struct Scored {
    pub class: i32,
    /// By type. An item without a profitable haul there is not in it.
    pub items: BTreeMap<i32, Vec<Paid>>,
    /// The books fetched in full.
    pub covered: BTreeSet<(i32, Side)>,
    /// What the scan searched for, and the systems its settings allow at each end.
    pub query: Query,
    pub ends: Ends,
}

impl Scored {
    /// Whether a pair's two books were fetched in full.
    fn has_books(&self, paid: &Paid) -> bool {
        has_books(&self.covered, paid.from, paid.to)
    }
}

/// What a refresh of the items of interest replaced.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Refreshed {
    /// Whole books and listings of one type.
    pub books: usize,
    pub listings: usize,
    /// What could not be replaced, and why.
    pub problems: Vec<String>,
    /// The items whose every book and listing was replaced.
    pub in_full: usize,
}

/// What the order requests of a job cost, by ESI's `X-Ratelimit-Used`, as a line of the log. `job`
/// names it, as in "the re-check".
pub fn spent_text(job: &str, spent: Spent) -> String {
    spent_by(&format!("The order requests of {job}"), spent)
}

/// What `requests` spent, as [`spent_text`] says it of a job's order requests.
pub fn spent_by(requests: &str, spent: Spent) -> String {
    let responses = match spent.responses {
        1 => "1 response".to_string(),
        count => format!("{count} responses"),
    };
    let mut text = format!(
        "{requests} spent {} tokens by ESI's count, over {responses}",
        spent.tokens
    );
    match spent.unreported {
        0 => {}
        1 => text.push_str(", of which 1 did not say what it cost"),
        count => text.push_str(&format!(", of which {count} did not say what they cost")),
    }
    text
}

impl Engine {
    /// `data` is the directory where station names and the items of interest are kept.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(statics: StaticData, client: Arc<EsiClient>, data: &Path) -> Self {
        Self::with_store(
            statics,
            client,
            Arc::new(crate::text_store::FileStore::new(data)),
        )
    }

    /// `store` is where station names and the items of interest are kept.
    pub fn with_store(statics: StaticData, client: Arc<EsiClient>, store: SharedTextStore) -> Self {
        let graph = Arc::new(Graph::new(&statics));
        Self {
            reach: Reach::new(graph.clone()),
            names: Mutex::new(StationNames::load_from(store.clone())),
            interest: Mutex::new(Interest::load_from(store)),
            taxes: &STATIONS,
            known_items: Mutex::default(),
            fetching: tokio::sync::Mutex::new(()),
            logins: Logins::None,
            statics,
            graph,
            client,
        }
    }

    /// What a query needs, or why nothing can be found for it.
    pub fn plan(&self, query: &Query, with_asks: bool) -> Result<Plan, String> {
        let ends = Ends::find(query, &self.graph, &self.statics);
        let books = ends.books(&self.graph, with_asks);
        let contracts = match query.contracts {
            true => ends.contract_regions(&self.graph),
            false => Vec::new(),
        };
        match books.is_empty() {
            true => Err(NOTHING_MATCHES.to_string()),
            false => Ok(Plan {
                ends,
                books,
                contracts,
                budget: f64::INFINITY,
            }),
        }
    }

    /// What the order requests have cost so far, by ESI's count.
    pub fn order_tokens(&self) -> Spent {
        self.client.spent_on(&orders_path(0))
    }

    /// Downloads what `plan` needs, unless ESI answers none of the first pages (ADR 0026).
    pub async fn load(
        &self,
        query: Query,
        plan: Plan,
        freshness: Freshness,
        mut on: impl FnMut(Step),
    ) -> Result<Loaded, Unavailable> {
        // A region's first page of contracts is a first page of the job, as a book's is.
        let watch = Watch::new(plan.books.len() + plan.contracts.len());
        // The contracts are listed and the assets read while the books are fetched; their requests
        // share the client.
        let fetch = async {
            let books = scan(&self.client, &plan.books, freshness, &watch, |progress| {
                on(Step::Scan(progress));
            });
            let listed = listed(&self.client, &plan.contracts, freshness, &watch);
            let assets = async {
                match query.assets {
                    true => Some(self.read_assets(freshness).await),
                    false => None,
                }
            };
            tokio::join!(books, listed, assets)
        };
        let (mut books, listed, assets) = watch.run(fetch).await?;
        let mut snapshot = Snapshot::new(&books, query.structures, &self.statics);
        let assets = match assets {
            Some((scan, read)) => Some(
                self.assets(
                    &mut snapshot,
                    &mut books,
                    scan,
                    read,
                    &query,
                    &plan,
                    freshness,
                    &mut on,
                )
                .await?,
            ),
            None => None,
        };
        let (contracts, wanted) = match plan.contracts.is_empty() {
            true => (None, None),
            false => {
                let (scan, wanted) = self
                    .contracts(&mut snapshot, listed, &query, &plan, &mut on)
                    .await;
                (Some(scan), Some(wanted))
            }
        };
        on(Step::Averages);
        let (averages, averages_error) = self.averages(freshness).await;
        on(Step::Grouping);
        books.iter_mut().for_each(drop_orders);
        Ok(Loaded {
            query,
            ends: plan.ends,
            books,
            snapshot,
            averages,
            averages_error,
            fetched_for: BTreeSet::new(),
            contracts,
            wanted,
            found: Finds::default(),
            assets,
        })
    }

    /// Puts the assets read into `snapshot`, after fetching the buy orders of the source regions
    /// where they are that the plan did not fetch, so that each is valued at the best bid where it
    /// is (ADR 0037). Those books join `books`.
    #[allow(clippy::too_many_arguments)]
    async fn assets(
        &self,
        snapshot: &mut Snapshot,
        books: &mut Vec<RegionBook>,
        mut said: AssetScan,
        read: Vec<assets::Read>,
        query: &Query,
        plan: &Plan,
        freshness: Freshness,
        on: &mut impl FnMut(Step),
    ) -> Result<AssetScan, Unavailable> {
        let structures = query.structures.then(|| snapshot.structure_systems());
        let held_buys: BTreeSet<i32> = (plan.books.iter())
            .filter(|(_, side)| *side == Side::Buy)
            .map(|(region, _)| *region)
            .collect();
        let sources = &plan.ends.sources;
        let regions = self.asset_regions(&read, sources, structures.as_ref(), &held_buys);
        if !regions.is_empty() {
            let wanted: Vec<(i32, Side)> =
                regions.iter().map(|&region| (region, Side::Buy)).collect();
            let watch = Watch::new(wanted.len());
            let fetch = scan(&self.client, &wanted, freshness, &watch, |progress| {
                on(Step::Scan(progress));
            });
            let extra = watch.run(fetch).await?;
            snapshot.add(&extra, query.structures, &self.statics);
            books.extend(extra);
            books.sort_by_key(|book| (book.region, book.side));
            said.regions = regions.len();
        }
        self.put_assets(snapshot, read, sources, structures.as_ref(), &mut said);
        on(Step::Assets(said.clone()));
        Ok(said)
    }

    /// Puts the listed contracts whose items are known into `snapshot`, after asking for the
    /// items of at most [`Query::contract_scan_count`] of those that pass the rules of
    /// ADR 0030 ([`Wanted::rules`]), newest issued first. Items known from an earlier scan, in
    /// memory or in the cache, cost no request and do not count toward that number. A contract
    /// whose items are not known is not searched. Also returns what it kept them by, for the fetch
    /// between scans.
    async fn contracts(
        &self,
        snapshot: &mut Snapshot,
        listed: Vec<RegionContracts>,
        query: &Query,
        plan: &Plan,
        on: &mut impl FnMut(Step),
    ) -> (ContractScan, Wanted) {
        // Alone among those who ask for contracts' items, from what is known to what is asked.
        let _fetching = self.fetching.lock().await;
        let now = unix_now();
        let sources: HashSet<i32> = plan
            .ends
            .sources
            .iter()
            .map(|&n| self.graph.id(n))
            .collect();
        let structure_systems = match query.structures {
            true => snapshot.structure_systems(),
            false => HashMap::new(),
        };
        let wanted = Wanted {
            regions: plan.contracts.clone(),
            budget: plan.budget,
            structures: query.structures,
            sources,
            structure_systems,
        };
        let rules = wanted.rules(now, &self.statics);
        let mut scan = ContractScan {
            regions: listed.len(),
            budget: plan.budget,
            ..ContractScan::default()
        };
        let mut eligible = Vec::new();
        for region in listed {
            scan.pages = scan.pages.saturating_add(region.pages);
            scan.failed_pages += region.failed.len();
            if let Some(as_of) = region.as_of {
                snapshot.contracts_as_of.insert(region.region, as_of);
            }
            for contract in region.contracts {
                scan.listed += usize::from(contract.is_open_item_exchange());
                if let Some(system) = rules.system(&contract) {
                    eligible.push((contract, system));
                }
            }
        }
        scan.eligible = eligible.len();
        newest_first(&mut eligible);
        let (mut known, mut unknown) = self.split_known(eligible).await;
        scan.known = known.len();
        scan.waiting = unknown.len().saturating_sub(query.contract_scan_count);
        unknown.truncate(query.contract_scan_count);
        let to_ask = unknown.len();
        let systems: HashMap<i64, i32> = unknown
            .iter()
            .map(|(contract, system)| (contract.contract_id, *system))
            .collect();
        let asked = unknown.into_iter().map(|(contract, _)| contract).collect();
        let fetched = fetch_items(&self.client, asked, |done, total| {
            on(Step::Contracts { done, total });
        })
        .await;
        scan.asked = to_ask - fetched.not_asked;
        scan.failed = fetched.failed;
        scan.waiting += fetched.not_asked;
        scan.stopped = fetched.stopped;
        {
            let mut memory = self.known_items.lock().unwrap();
            memory.retain(|_, (expires, _)| *expires > now);
            for (contract, items) in fetched.items {
                scan.gone += usize::from(matches!(items, Items::Gone { .. }));
                memory.insert(contract.contract_id, (contract.date_expired, items.clone()));
                let system = systems[&contract.contract_id];
                known.push((contract, system, items));
            }
        }
        let open = known
            .into_iter()
            .filter_map(|(contract, system, items)| match items {
                Items::Listed(items) => Some(OpenContract {
                    contract,
                    system,
                    items,
                }),
                Items::Gone { .. } => None,
            });
        snapshot.add_contracts(open);
        (scan, wanted)
    }

    /// `contracts` split into those whose items are known without a request, with them, and the
    /// others, each in the order given.
    async fn split_known(
        &self,
        contracts: Vec<(Contract, i32)>,
    ) -> (Vec<(Contract, i32, Items)>, Vec<(Contract, i32)>) {
        let mut known = Vec::new();
        let mut unknown = Vec::new();
        for (contract, system) in contracts {
            match self.known(&contract).await {
                Some(items) => known.push((contract, system, items)),
                None => unknown.push((contract, system)),
            }
        }
        (known, unknown)
    }

    /// The items of a contract when they are known without a request: from an earlier scan of this
    /// session, or kept in the cache until the contract expires.
    async fn known(&self, contract: &Contract) -> Option<Items> {
        let id = contract.contract_id;
        if let Some((_, items)) = self.known_items.lock().unwrap().get(&id) {
            return Some(items.clone());
        }
        let items = cached_items(&self.client, contract).await?;
        let mut memory = self.known_items.lock().unwrap();
        memory.insert(id, (contract.date_expired, items.clone()));
        Some(items)
    }

    /// CCP's average prices by type, or why they are not known.
    async fn averages(&self, freshness: Freshness) -> (HashMap<i32, f64>, Option<String>) {
        let averages = self
            .client
            .get::<Vec<AveragePrice>>(PRICES_PATH, &[], freshness)
            .await;
        match averages {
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
        }
    }

    /// What each item earns alone in the hold, on its best pairs by profit per jump, in the books
    /// that were fetched in full (ADR 0015). The minimums of a deal are not applied, since an item
    /// below them can still be part of a cargo that meets them, but a pair that earns less than its
    /// extra cost does not score (ADR 0034). The least return of each unit is, since a unit below
    /// it is part of no cargo (ADR 0035). Everything else is as `params` say.
    pub fn score(&self, loaded: &Loaded, params: &Params, now: i64) -> Scored {
        let params = Params {
            sort: SortKey::ProfitPerJump,
            depth: PAIRS,
            min_profit: 0.0,
            min_roi: f64::NEG_INFINITY,
            // The items of interest measure the market, whatever sources a search uses, and its
            // orders are downloaded in any case (ADR 0037).
            market: true,
            assets: false,
            ..*params
        };
        let covered = fetched_in_full(&loaded.books);
        let found = alone(
            &self.market(loaded, now),
            &loaded.query,
            &loaded.ends,
            &params,
        );
        let region = |system| Some(self.graph.region(self.graph.number(system)?));
        let mut scored = Scored {
            class: class(params.limits.cargo),
            items: BTreeMap::new(),
            covered,
            query: loaded.query.clone(),
            ends: loaded.ends.clone(),
        };
        let mut items = BTreeMap::new();
        for (type_id, deals) in found {
            let pairs: Vec<Paid> = deals
                .iter()
                .filter_map(|deal| {
                    let paid = Paid {
                        from: region(deal.from.system)?,
                        to: region(deal.to.system)?,
                        from_system: deal.from.system,
                        to_system: deal.to.system,
                        structure: deal.from.location >= FIRST_STRUCTURE_ID
                            || deal.to.location >= FIRST_STRUCTURE_ID,
                        per_jump: deal.per_jump(),
                        at: deal.as_of.unwrap_or(now),
                    };
                    scored.has_books(&paid).then_some(paid)
                })
                .collect();
            if !pairs.is_empty() {
                items.insert(type_id, pairs);
            }
        }
        scored.items = items;
        scored
    }

    /// Whether the scan of `scored` covers a pair (ADR 0015): its settings could have found it, and
    /// it fetched the pair's two books in full. Its places, securities, and structures allow both
    /// ends, and its route security and jumps allow the way between them. What the hold, the limits,
    /// the tax, and the filters make of the pair does not matter: the scan's figure replaces it.
    pub fn coverage<'a>(&'a self, scored: &Scored) -> impl FnMut(&Paid) -> bool + 'a {
        let mut coverage = Coverage::new(
            &self.graph,
            scored.query.clone(),
            scored.ends.clone(),
            scored.covered.clone(),
        );
        move |paid: &Paid| coverage.covers_systems(paid.from_system, paid.to_system, paid.structure)
    }

    /// What the search of `loaded` covers, by the same rule as [`coverage`](Self::coverage): a pair
    /// it covers is one whose absence from its list means the pair has no deal there.
    pub fn coverage_of<'a>(&'a self, loaded: &Loaded) -> Coverage<'a> {
        Coverage::new(
            &self.graph,
            loaded.query.clone(),
            loaded.ends.clone(),
            fetched_in_full(&loaded.books),
        )
    }

    /// [`search`](Self::search), and for each of `pairs`, a source and a delivery place, whether the
    /// search covers it (`coverage_of`), or `r` on a favorite asked for it (`Loaded::fetched_for`)
    /// and the books it needs under `params` are in memory in full (`lacking`), and if so the deal
    /// the search would find between them under `params`, whether or not it lists it, as
    /// [`between`] finds it. `r` asks only for a pair whose way the query allows, and the query of
    /// `loaded` does not change. `None` for a pair it does not
    /// answer for; `Some(None)` for one with nothing profitable, no minimums met, or no way allowed
    /// between. A covered pair's deal comes from the index the search built, so it costs one fill
    /// and no pass over the orders; the other pairs share one index of their own ends.
    pub fn search_with(
        &self,
        loaded: &Loaded,
        params: &Params,
        now: i64,
        pairs: &[(Spot, Spot)],
    ) -> (Found, Vec<Option<Option<Deal>>>) {
        let mut covers = self.coverage_of(loaded);
        let in_full = fetched_in_full(&loaded.books);
        let with_asks = params.bids.needs_asks();
        let (mut covered, mut fetched) = (Vec::new(), Vec::new());
        let answered: Vec<Option<bool>> = pairs
            .iter()
            .map(|pair| {
                let (from, to) = *pair;
                if covers.covers(from, to) {
                    covered.push(*pair);
                    return Some(true);
                }
                let has = loaded.fetched_for.contains(pair)
                    && self.lacking(&in_full, from, to, with_asks).is_empty();
                if has {
                    fetched.push(*pair);
                }
                has.then_some(false)
            })
            .collect();
        let market = self.market(loaded, now);
        let query = &loaded.query;
        let (found, deals) = search_with(&market, query, &loaded.ends, params, &covered);
        let mut deals = deals.into_iter();
        // A pair outside the places has no source or destination in the search's index.
        let mut others = between_each(&market, query, params, &fetched).into_iter();
        let answers = answered
            .into_iter()
            .map(|answered| match answered? {
                true => Some(deals.next().flatten()),
                false => Some(others.next().flatten()),
            })
            .collect();
        (found, answers)
    }

    /// Scores what a scan fetched, takes it into the items of interest, and keeps them. Returns
    /// what to say, and whether that is a problem.
    pub fn rescore(&self, loaded: &Loaded, params: &Params, now: i64) -> (String, bool) {
        let scored = self.score(loaded, params, now);
        let holds = class_text(scored.class);
        if scored.covered.is_empty() {
            let text = format!(
                "No book was fetched in full, so the items of interest for holds of {holds} are \
                 as they were"
            );
            return (text, true);
        }
        let mut interest = self.interest.lock().unwrap();
        let found = scored.items.len();
        interest.rescore(
            scored.class,
            scored.items.clone(),
            self.coverage(&scored),
            now,
        );
        let kept = interest.top(scored.class, now).len();
        let text = scored_text(found, kept, &holds);
        match interest.save() {
            Ok(true) => {
                // What was wrong with the file is gone with it.
                interest.note = None;
                (text, false)
            }
            Ok(false) => (format!("{text}. {FILE} is left as it is"), true),
            Err(error) => (format!("{text}. They could not be saved: {error}"), true),
        }
    }

    /// The types of interest for a hold of `cargo` m³.
    pub fn interest_types(&self, cargo: f64) -> BTreeSet<i32> {
        self.interest.lock().unwrap().types(class(cargo))
    }

    /// What refreshes the items of interest of the hold in `params`, in the books of `loaded` that
    /// are not missing, with how many items there are.
    pub fn refresh_plan(&self, loaded: &Loaded, params: &Params, now: i64) -> (Refresh, usize) {
        let books = loaded.books.iter().filter(|book| !book.is_missing());
        let books = books.map(|book| (book.region, book.side)).collect();
        let pages = |region, side| {
            let book = loaded
                .books
                .iter()
                .find(|book| (book.region, book.side) == (region, side));
            book.map(|book| book.pages)
        };
        self.interest_plan(params, &books, pages, now)
    }

    /// What fetches the items of interest of the hold in `params` in `books`, with how many items
    /// there are.
    pub fn interest_plan(
        &self,
        params: &Params,
        books: &BTreeSet<(i32, Side)>,
        pages: impl Fn(i32, Side) -> Option<u32>,
        now: i64,
    ) -> (Refresh, usize) {
        let class = class(params.limits.cargo);
        let items = self.interest.lock().unwrap().top(class, now);
        let refresh = interest::plan(&items, params.bids.needs_asks(), books, pages);
        (refresh, items.len())
    }

    /// The pages of a book that the cache knows of, current or not.
    pub async fn cached_pages(&self, region: i32, side: Side) -> Option<u32> {
        let query = [("order_type", side.as_str().to_string())];
        self.client.cached_pages(&orders_path(region), &query).await
    }

    /// Fetches what `refresh` asks for. `on` gets how many requests are answered, and how many
    /// there are: those of [`Refresh::requests`] until the first pages of the books say how many
    /// pages they have.
    async fn fetch_refresh(
        &self,
        refresh: &Refresh,
        freshness: Freshness,
        mut on: impl FnMut(usize, usize),
    ) -> Result<(Vec<RegionBook>, Vec<(i32, RegionBook)>), Unavailable> {
        let keys: Vec<(i32, Side)> = refresh
            .books
            .iter()
            .map(|&(region, side, _)| (region, side))
            .collect();
        let watch = Watch::new(keys.len() + refresh.listings.len());
        let fetch = async {
            let (mut firsts, mut rest) = (0, 0);
            let mut total = refresh.requests();
            let books = match keys.is_empty() {
                true => Vec::new(),
                false => {
                    scan(&self.client, &keys, freshness, &watch, |progress| {
                        match progress {
                            Progress::Counting { done, .. } => firsts = done,
                            Progress::Planned { pages, .. } => {
                                total = keys.len() + pages as usize + refresh.listings.len();
                            }
                            Progress::Fetching { done, .. } => rest = done as usize,
                            Progress::Again { .. } => return,
                        }
                        on(firsts + rest, total);
                    })
                    .await
                }
            };
            let done = firsts + rest;
            let listings = self
                .listings_of(
                    refresh.listings.iter().copied(),
                    freshness,
                    &watch,
                    |count| {
                        on(done + count, total);
                    },
                )
                .await;
            (books, listings)
        };
        watch.run(fetch).await
    }

    /// Fetches each of `listings`, a region, a side, and a type, and returns them by type. `on` gets
    /// how many are in.
    async fn listings_of(
        &self,
        listings: impl IntoIterator<Item = (i32, Side, i32)>,
        freshness: Freshness,
        watch: &Arc<Watch>,
        mut on: impl FnMut(usize),
    ) -> Vec<(i32, RegionBook)> {
        let mut tasks = JoinSet::new();
        for (region, side, type_id) in listings {
            let (client, watch) = (self.client.clone(), watch.clone());
            tasks.spawn(async move {
                let book = type_orders(&client, region, side, type_id, freshness, &watch).await;
                (type_id, book)
            });
        }
        let mut fetched = Vec::new();
        while let Some(joined) = tasks.join_next().await {
            fetched.push(joined.expect("fetching a listing does not panic"));
            on(fetched.len());
        }
        fetched.sort_by_key(|(type_id, book)| (*type_id, book.side, book.region));
        fetched
    }

    /// Fetches the items of interest as `refresh` says and replaces their orders in `loaded`, by the
    /// rules of a re-check. A whole book replaces every type of it but those that a re-check took
    /// after it.
    pub async fn refresh(
        self: &Arc<Self>,
        loaded: &Arc<RwLock<Loaded>>,
        refresh: &Refresh,
        freshness: Freshness,
        on: impl FnMut(usize, usize),
    ) -> Result<Refreshed, Unavailable> {
        let (books, listings) = self.fetch_refresh(refresh, freshness, on).await?;
        let (engine, loaded) = (self.clone(), loaded.clone());
        let of_item = refresh.of_item.clone();
        let refreshed = blocking(move || {
            let mut refreshed = Refreshed::default();
            let mut failed = BTreeSet::new();
            let mut held = loaded.write().unwrap();
            for book in books {
                let key = (book.region, book.side, None);
                match held.replace_book(book, &engine.statics) {
                    Ok(()) => refreshed.books += 1,
                    Err(problem) => {
                        refreshed.problems.push(problem);
                        failed.insert(key);
                    }
                }
            }
            for (type_id, book) in &listings {
                match held.replace(*type_id, book, &engine.statics) {
                    Ok(()) => refreshed.listings += 1,
                    Err(problem) => {
                        refreshed.problems.push(problem);
                        failed.insert((book.region, book.side, Some(*type_id)));
                    }
                }
            }
            let whole = |type_id: i32, &(region, side): &(i32, Side)| {
                !failed.contains(&(region, side, None))
                    && !failed.contains(&(region, side, Some(type_id)))
            };
            refreshed.in_full = of_item
                .iter()
                .filter(|(type_id, books)| books.iter().all(|book| whole(**type_id, book)))
                .count();
            refreshed
        })
        .await;
        Ok(refreshed)
    }

    /// Fetches the items of interest as `refresh` says, with nothing else, for `--interest`. Returns
    /// them with the listings that could not be used, and why.
    pub async fn load_interest(
        &self,
        query: Query,
        plan: Plan,
        refresh: &Refresh,
        freshness: Freshness,
        on: impl FnMut(usize, usize),
    ) -> Result<(Loaded, Vec<String>), Unavailable> {
        let (mut books, listings) = self.fetch_refresh(refresh, freshness, on).await?;
        let (averages, averages_error) = self.averages(freshness).await;
        let snapshot = Snapshot::new(&books, query.structures, &self.statics);
        books.iter_mut().for_each(drop_orders);
        let mut loaded = Loaded {
            query,
            ends: plan.ends,
            books,
            snapshot,
            averages,
            averages_error,
            fetched_for: BTreeSet::new(),
            contracts: None,
            wanted: None,
            found: Finds::default(),
            assets: None,
        };
        let mut problems = Vec::new();
        for (type_id, book) in &listings {
            if let Some((_, error)) = book.failed.first() {
                let what = listing_name(*type_id, book, &self.statics);
                problems.push(format!("{what} could not be fetched: {error}"));
            } else if let Err(problem) = loaded.replace(*type_id, book, &self.statics) {
                problems.push(problem);
            }
        }
        Ok((loaded, problems))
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
    ) -> Result<(), Unavailable> {
        let watch = Watch::new(books.len());
        let fetch = scan(&self.client, books, Freshness::Cached, &watch, |progress| {
            on(Step::Scan(progress));
        });
        let books = watch.run(fetch).await?;
        on(Step::Grouping);
        let (engine, loaded) = (self.clone(), loaded.clone());
        blocking(move || loaded.write().unwrap().add(books, &engine.statics)).await;
        Ok(())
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
    /// are sold, the sell orders there when a bid filter compares with them, and the buy orders
    /// where a character's assets are, which value them (ADR 0037).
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
        // A contract's items sold are re-checked as market goods are. The contract is not: what it
        // gives cannot change, and whether it is still open is not asked here.
        let types = deal.carried_types();
        let mut listings: BTreeSet<(i32, Side, i32)> =
            types.into_iter().flat_map(of_line).collect();
        let held = deal.assets.iter().flat_map(|assets| &assets.lines);
        let valued = region(deal.from.system).into_iter().flat_map(|region| {
            held.clone()
                .map(move |line| (region, Side::Buy, line.type_id))
        });
        listings.extend(valued);
        listings
    }

    /// Fetches the items of `deal` again, replaces their orders in `loaded`, and fills the haul
    /// between the same two places again, under the least return of each unit that `deal` was
    /// found with. `on` gets how many listings are in.
    pub async fn recheck(
        self: &Arc<Self>,
        loaded: &Arc<RwLock<Loaded>>,
        params: &Params,
        deal: &Deal,
        on: impl FnMut(usize),
    ) -> Result<Rechecked, Unavailable> {
        let listings = self.listings(deal, params);
        // With contracts, the source region's are listed again, so one that is gone leaves the deal
        // (ADR 0030).
        let source = self.graph.number(deal.from.system);
        let source = source.filter(|_| !deal.lots.is_empty());
        let regions: Vec<i32> = source
            .map(|number| self.graph.region(number))
            .into_iter()
            .collect();
        // A deal with a character's assets reads that character's assets again (ADR 0037).
        let character = deal.character();
        let watch = Watch::new(listings.len() + regions.len());
        let fetch = async {
            let books = self.listings_of(listings, Freshness::Revalidate, &watch, on);
            let contracts = listed(&self.client, &regions, Freshness::Revalidate, &watch);
            let assets = async {
                match character {
                    Some(character) => Some(self.reread_assets(character).await),
                    None => None,
                }
            };
            tokio::join!(books, contracts, assets)
        };
        let (fetched, contracts, reread) = watch.run(fetch).await?;

        let (engine, loaded) = (self.clone(), loaded.clone());
        // Filled under the least return of each unit that the deal was found with, which can be
        // above the option's where it was filled again to meet the minimum return (ADR 0035), so
        // that the haul re-checked holds the cargo the list found.
        let params = Params {
            min_item_roi: deal.min_item_roi,
            ..*params
        };
        let (from, to) = (deal.from, deal.to);
        // A deal with a character's assets is filled again for that character, from the assets
        // just read (ADR 0037).
        let rechecked = blocking(move || {
            let mut problems = Vec::new();
            let mut replaced = false;
            let mut unreplaced = BTreeSet::new();
            let mut assets_problem = None;
            let mut held = loaded.write().unwrap();
            for (type_id, book) in &fetched {
                match held.replace(*type_id, book, &engine.statics) {
                    Ok(()) => replaced = true,
                    Err(problem) => {
                        problems.push(problem);
                        unreplaced.insert(*type_id);
                    }
                }
            }
            for region in &contracts {
                if let Err(problem) = held.snapshot.keep_listed(region, from.location) {
                    problems.push(problem);
                }
            }
            if let (Some(character), Some(reread)) = (character, reread) {
                let name = held.snapshot.characters.get(&character).cloned();
                match reread {
                    // A re-check that replaced no listing is not taken for one: the row keeps the
                    // deal it had, so the assets it was found with stay as they were.
                    Ok(read) if replaced => {
                        let structures = held.query.structures;
                        let structures = structures.then(|| held.snapshot.structure_systems());
                        let sources = held.ends.sources.clone();
                        let snapshot = &mut held.snapshot;
                        engine.replace_assets(snapshot, read, &sources, structures.as_ref());
                    }
                    Ok(_) => {}
                    Err(problem) => {
                        let name = name.unwrap_or_else(|| "the character".to_string());
                        assets_problem = Some(format!(
                            "The assets of {name} could not be read again: {problem}"
                        ));
                    }
                }
            }
            drop(held);
            let held = loaded.read().unwrap();
            let market = engine.market(&held, unix_now());
            let fill =
                |params: &Params| between_for(&market, &held.query, params, (from, to), character);
            let deal = fill(&without_minimums(params));
            Rechecked {
                left_out: left_out(deal.as_ref(), &params, &fill),
                deal,
                problems,
                replaced,
                unreplaced,
                assets_problem,
            }
        })
        .await;
        Ok(rechecked)
    }

    /// The books a favorite's pair needs that `loaded` does not have in full: the sell orders of
    /// the source's region, the buy orders of the destination's, and the sell orders there when
    /// a bid filter compares with them (`with_asks`). A book with a page that failed is fetched
    /// again (ADR 0031).
    pub fn pair_books(
        &self,
        loaded: &Loaded,
        from: Spot,
        to: Spot,
        with_asks: bool,
    ) -> Vec<(i32, Side)> {
        self.lacking(&fetched_in_full(&loaded.books), from, to, with_asks)
    }

    /// The books of the pair that are not among `in_full`, by the rule of [`Ends::books`].
    fn lacking(
        &self,
        in_full: &BTreeSet<(i32, Side)>,
        from: Spot,
        to: Spot,
        with_asks: bool,
    ) -> Vec<(i32, Side)> {
        let number = |spot: Spot| self.graph.number(spot.system);
        let (Some(source), Some(destination)) = (number(from), number(to)) else {
            return Vec::new();
        };
        let ends = Ends {
            sources: vec![source],
            destinations: vec![destination],
        };
        let mut books = ends.books(&self.graph, with_asks);
        books.retain(|book| !in_full.contains(book));
        books
    }

    /// Whether the route security, the jumps, and the structures of the search of `loaded` allow
    /// the way from one place to another, wherever its places are.
    pub fn allows(&self, loaded: &Loaded, from: Spot, to: Spot) -> bool {
        self.coverage_of(loaded).allows(from, to)
    }
}

/// `params` with no minimums of a deal, so that a haul whose profit, net of its extra cost (ADR
/// 0034), is below 0 is still found, and can be told as below the minimums rather than gone. The
/// least return of each unit stays (ADR 0035): it decides what is carried, as the bid filters do,
/// so the haul re-checked holds what the list would. Without a minimum return, the deal is not
/// filled again under a higher one: a re-check sets it to the deal's own beforehand.
fn without_minimums(params: Params) -> Params {
    Params {
        min_profit: f64::NEG_INFINITY,
        min_roi: f64::NEG_INFINITY,
        ..params
    }
}

/// What the flag toggle, the bid filters, and leaving NPC buy orders out keep out, when without them
/// there would be a haul and with them there is none, or when without them the minimums would be met
/// and with them they are not.
///
/// Counted in memory, from `fill` alone: one fill with all of them lifted, and, where more than one
/// applies, one for each of them lifted by itself and one for each left in.
fn left_out(
    deal: Option<&Deal>,
    params: &Params,
    fill: &impl Fn(&Params) -> Option<Deal>,
) -> Option<LeftOut> {
    let active = Filter::of(
        params.hide_flagged,
        params.bids.is_active(),
        !params.include_npc,
    );
    let meets = |deal: &Deal| deal.meets_minimums(params);
    if active.count() == 0 || deal.is_some_and(meets) {
        return None;
    }
    let lift = |lifted: Filter| {
        let lifted = Params {
            hide_flagged: params.hide_flagged && !lifted.flags,
            bids: if lifted.bids {
                BidFilter::default()
            } else {
                params.bids
            },
            include_npc: params.include_npc || lifted.npc,
            ..without_minimums(*params)
        };
        fill(&lifted).filter(|found| deal.is_none() || meets(found))
    };
    let without = lift(active)?;
    // The ones the haul needs lifted, else those that lift it alone, else all that apply.
    let by = if active.count() == 1 {
        active
    } else {
        let needed = |one: &Filter| lift(active.without(*one)).is_none();
        let needed: Vec<Filter> = active.each().filter(needed).collect();
        let alone: Vec<Filter> = active.each().filter(|one| lift(*one).is_some()).collect();
        let join = |parts: &[Filter]| parts.iter().fold(Filter::NONE, |all, one| all.with(*one));
        match (needed.is_empty(), alone.is_empty()) {
            (false, _) => join(&needed),
            (true, false) => join(&alone),
            (true, true) => active,
        }
    };
    Some(LeftOut { deal: without, by })
}

impl Loaded {
    /// Puts the contracts the fetch between scans found into the snapshot, as a scan puts its own,
    /// each at its system by the rules of the scan that is here at `now`, so that one that has
    /// expired since is left out. Returns how many were added; none are held after.
    pub fn add_found(&mut self, statics: &StaticData, now: i64) -> usize {
        let Some(wanted) = &self.wanted else {
            return 0;
        };
        let rules = wanted.rules(now, statics);
        let open: Vec<OpenContract> = (self.found.take().into_iter())
            .filter_map(|open| {
                let system = rules.system(&open.contract)?;
                Some(OpenContract { system, ..open })
            })
            .collect();
        let added = open.len();
        self.snapshot.add_contracts(open);
        added
    }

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
        let what = listing_name(type_id, book, statics);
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

    /// Replaces one side of a region by `book`, unless it is incomplete, from different snapshots,
    /// or older than what is here. Types that a re-check took after it keep those orders.
    fn replace_book(&mut self, mut book: RegionBook, statics: &StaticData) -> Result<(), String> {
        let what = format!(
            "The {} orders in {}",
            book.side.as_str(),
            statics.region_name(book.region).unwrap_or("?")
        );
        if let Some((_, error)) = book.failed.first() {
            return Err(format!(
                "{what} could not be fetched in full, the older ones are kept: {} pages failed, \
                 the first with {error}",
                book.failed.len()
            ));
        }
        let taken = self.snapshot.as_of.get(&(book.region, book.side)).copied();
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
            .replace_book(&book, self.query.structures, statics);
        drop_orders(&mut book);
        self.books
            .retain(|held| (held.region, held.side) != (book.region, book.side));
        self.books.push(book);
        self.books.sort_by_key(|book| (book.region, book.side));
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

/// Runs `work` where it may take long. `Send` natively only: in the browser the work runs on the
/// page's thread, and the engine's client holds a cache store that is not `Send` there.
pub(crate) async fn blocking<T: MaybeSend + 'static>(
    work: impl FnOnce() -> T + MaybeSend + 'static,
) -> T {
    crate::rt::spawn_blocking(work)
        .await
        .expect("the work does not panic")
}

/// A listing of one type, as it is named in what is said about it.
fn listing_name(type_id: i32, book: &RegionBook, statics: &StaticData) -> String {
    format!(
        "{}: the {} orders in {}",
        statics.item(type_id).map_or("?", |item| item.name.as_str()),
        book.side.as_str(),
        statics.region_name(book.region).unwrap_or("?")
    )
}

/// What a scoring says: how many items paid alone, and how many of them are of interest for `holds`.
fn scored_text(found: usize, kept: usize, holds: &str) -> String {
    let items = if found == 1 { "item" } else { "items" };
    let are = if kept == 1 { "is" } else { "are" };
    format!("{found} {items} paid alone in the hold. {kept} {are} of interest for holds of {holds}")
}

fn drop_orders(book: &mut RegionBook) {
    book.orders = Vec::new();
}

mod assets;
mod background;

pub use assets::{AssetScan, CharacterRead, Logins, NO_CHARACTER};

// Native only: tokio's runtime, the local test server, and files.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
