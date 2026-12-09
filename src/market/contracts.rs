//! Public contracts in a scan (ADR 0030): each source region's list, which contracts could pay
//! before their items are known, and their items, at most a set number of contracts a scan
//! ([`ITEMS_PER_SCAN`] by default), newest issued first; and what the view asks for between
//! scans ([`Wanted`], [`Report`]).

use super::outage::{UNANSWERED, Unavailable, Watch};
use crate::esi::contracts::{Contract, Items, contract_items, contracts_path};
use crate::esi::markets::FIRST_STRUCTURE_ID;
use crate::esi::{EsiClient, EsiError, Freshness, Page};
use crate::format::format_number;
use crate::market::snapshot::OpenContract;
use crate::rt::JoinSet;
use crate::static_data::StaticData;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How many contracts a scan asks the items of, at most: the rest wait for later scans (ADR 0030).
/// Chosen by the plan from P11-2's counts, as a number to change once P11-5 has measured a scan:
/// The Forge listed 26,245 open item exchanges, so about 53 scans would cover it, and Domain's
/// 2,557 take 6. At [`ITEMS_AT_ONCE`] in flight, 500 requests are 125 rounds, about 12 to 40 s
/// if a request takes 0.1 to 0.3 s, which is not measured.
pub const ITEMS_PER_SCAN: usize = 500;

/// The most a scan may be asked to ask the items of (`--contract-scan-count`, ADR 0030): above the
/// 48,505 contracts P11-2 counted across all regions.
pub const MOST_PER_SCAN: usize = 50_000;

/// How many item requests a scan has in flight at once: the client's default of
/// [`EsiConfig::max_inflight`](crate::esi::EsiConfig::max_inflight), which bounds them anyway, so
/// that the requests go out newest first and a stop drops no more than these.
pub const ITEMS_AT_ONCE: usize = 4;

/// How few errors ESI may say are left in its window for the fetch between scans to go on (ADR
/// 0030): below this it waits for the window to reset. ESI's limit is 100 errors a window (ADR
/// 0026), and a contract that is gone counts toward it (recalled), so a fifth is kept for what the
/// user starts. Proposed in P11-11 and chosen by the user on 2026-12-09.
pub const ERRORS_KEPT: u32 = 20;

/// The least time between two readings of a listing by the fetch between scans, where the pages
/// say they expire sooner. ESI caches them for 30 minutes (P11-2).
pub const RELIST_AFTER_AT_LEAST: Duration = Duration::from_secs(60);

/// How many contracts the fetch between scans asks the items of before it lets a scan in and
/// looks at the error limit again.
pub const BACKGROUND_CHUNK: usize = 40;

/// What the fetch between scans (ADR 0030) is tuned by. [`Default`] is what the view uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// Hold while ESI says fewer errors than this are left.
    pub keep_errors: u32,
    /// The least time between two readings of the listing.
    pub relist_after_at_least: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            keep_errors: ERRORS_KEPT,
            relist_after_at_least: RELIST_AFTER_AT_LEAST,
        }
    }
}

/// What a scan kept contracts by, so that what is fetched between scans is chosen by the same
/// rules (ADR 0030): the regions it listed, and the data of [`Rules`], owned.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub regions: Vec<i32>,
    pub budget: f64,
    pub structures: bool,
    /// The systems the From filter passed, by ID.
    pub sources: HashSet<i32>,
    /// The system of every player structure with orders in the scan.
    pub structure_systems: HashMap<i64, i32>,
}

impl Wanted {
    /// The rules at `now`, in unix seconds.
    pub fn rules<'a>(&'a self, now: i64, statics: &'a StaticData) -> Rules<'a> {
        Rules {
            now,
            budget: self.budget,
            structures: self.structures,
            sources: &self.sources,
            statics,
            structure_systems: &self.structure_systems,
        }
    }
}

/// The contracts the fetch between scans found with items since the scan whose data they belong
/// to: open, not gone, and not in that data. The scan's data holds one, and the fetch writes to
/// it, so clones share what they hold (ADR 0030).
#[derive(Debug, Clone, Default)]
pub struct Finds(Arc<Mutex<Held>>);

#[derive(Debug, Default)]
struct Held {
    held: BTreeMap<i64, OpenContract>,
    /// Those [`Finds::take`] gave out, which are not held again.
    taken: HashSet<i64>,
}

impl Finds {
    /// How many contracts are held, as `take` would give them.
    pub fn len(&self) -> usize {
        self.0.lock().unwrap().held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Holds `open`, unless it is held or was taken.
    pub fn insert(&self, open: OpenContract) {
        let mut found = self.0.lock().unwrap();
        let id = open.contract.contract_id;
        if !found.taken.contains(&id) {
            found.held.entry(id).or_insert(open);
        }
    }

    /// Gives out what is held, in order of contract ID, and holds none of it again.
    pub fn take(&self) -> Vec<OpenContract> {
        let mut found = self.0.lock().unwrap();
        let held = std::mem::take(&mut found.held);
        found.taken.extend(held.keys());
        held.into_values().collect()
    }
}

/// Why the fetch between scans stopped on its own.
#[derive(Debug, Clone, PartialEq)]
pub enum Stop {
    /// ESI answered none of the first pages of the listing (ADR 0026).
    Unavailable(Unavailable),
    /// [`UNANSWERED`] item requests in a row failed with a server error or no answer; `left`
    /// contracts were not asked for.
    NoAnswer { left: usize },
}

/// What the fetch between scans reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    /// The listing was read and the rules applied: `kept` contracts pass them, of which `left`
    /// have no items known, and `failed_pages` pages of the listing failed.
    Listed {
        kept: usize,
        left: usize,
        failed_pages: usize,
    },
    /// Some contracts' items were answered. The three counts are since the fetch started, and
    /// `left` is what the last listing had without items, less what was asked for since.
    Asked {
        asked: usize,
        gone: usize,
        failed: usize,
        left: usize,
    },
    /// Waiting for ESI's error window to reset, with `errors` left in it.
    Held { errors: u32, seconds: u64 },
    /// Nothing is left to ask for; the listing is read again at `at`, in unix seconds.
    Waiting { at: i64 },
    /// It stopped, and does not go on until a scan has run.
    Stopped(Stop),
}

/// How the line of the fetch between scans ([`Report::line`]) begins.
const LINE_HEAD: &str = "Contract items: ";

/// `line` with how many contracts the fetch has found since the scan on screen, and that `a` adds
/// them, first, so that a narrow terminal cuts the counts after it and not the key. With none
/// found, `line` as it is.
pub fn with_found(line: &str, found: usize) -> String {
    if found == 0 {
        return line.to_string();
    }
    let rest = line.strip_prefix(LINE_HEAD).unwrap_or(line);
    let count = format_number(found as f64, 0);
    format!("{LINE_HEAD}{count} found since the scan, a to add; {rest}")
}

impl Report {
    /// The line the view shows while this is the latest report.
    pub fn line(&self) -> String {
        let number = |count: usize| format_number(count as f64, 0);
        match self {
            Self::Listed { left: 0, .. } => "Contract items: none left to fetch".to_string(),
            Self::Listed { left, .. } => format!("Contract items: {} left to fetch", number(*left)),
            Self::Asked {
                asked,
                gone,
                failed,
                left,
            } => format!(
                "Contract items: {} left, {} asked for, {} gone, {} failed",
                number(*left),
                number(*asked),
                number(*gone),
                number(*failed)
            ),
            Self::Held { errors, seconds } => format!(
                "Contract items: held {seconds} s, ESI has {errors} errors left in its window"
            ),
            Self::Waiting { at } => format!(
                "Contract items: none left to fetch; the contracts are listed again from {} UTC",
                clock(*at)
            ),
            Self::Stopped(Stop::Unavailable(_)) => {
                "Contract items: stopped, ESI looks unavailable. A scan starts it again".to_string()
            }
            Self::Stopped(Stop::NoAnswer { left }) => format!(
                "Contract items: stopped after {UNANSWERED} server errors in a row, {} left. A \
                 scan starts it again",
                number(*left)
            ),
        }
    }

    /// What the log (`w`) says of it, where it says anything: not each answer, which would fill
    /// it.
    pub fn log(&self) -> Option<String> {
        let number = |count: usize| format_number(count as f64, 0);
        match self {
            Self::Listed {
                kept,
                left,
                failed_pages,
            } => {
                let mut text = format!(
                    "Contracts in the background: {} kept by the last scan's rules, {} without \
                     items known",
                    number(*kept),
                    number(*left)
                );
                if *failed_pages > 0 {
                    text.push_str(&format!("; {failed_pages} pages of the listing failed"));
                }
                Some(text)
            }
            Self::Asked { .. } => None,
            Self::Held { .. } | Self::Waiting { .. } | Self::Stopped(Stop::NoAnswer { .. }) => {
                Some(self.line())
            }
            Self::Stopped(Stop::Unavailable(unavailable)) => Some(format!(
                "Contracts in the background stopped: {unavailable}. A scan starts them again"
            )),
        }
    }
}

/// The time of day in UTC, as `11:04`.
fn clock(at: i64) -> String {
    let second = at.rem_euclid(86_400);
    format!("{:02}:{:02}", second / 3600, second / 60 % 60)
}

/// One region's public contracts, as ESI listed them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RegionContracts {
    pub region: i32,
    /// Each once, in the order listed.
    pub contracts: Vec<Contract>,
    /// When ESI took the oldest of the pages, in unix seconds.
    pub as_of: Option<i64>,
    /// How many pages ESI said there are.
    pub pages: u32,
    /// The pages that could not be fetched, with why.
    pub failed: Vec<(u32, String)>,
}

/// What a scan did with contracts, for the log.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContractScan {
    /// The budget the contracts were left out by: one over it had no items asked for, so a search
    /// with a higher budget needs another scan.
    pub budget: f64,
    /// The regions whose lists were asked for, their pages, and the pages that failed.
    pub regions: usize,
    pub pages: u32,
    pub failed_pages: usize,
    /// Item exchanges that anyone can accept, as listed.
    pub listed: usize,
    /// Those that pass the rules of [`Rules`].
    pub eligible: usize,
    /// Of those, the ones whose items were known before the scan.
    pub known: usize,
    /// Contracts whose item request was answered or failed in this scan, and of those, the ones
    /// ESI said are gone and the ones that failed. The other contracts with items not known are in
    /// `waiting`, so no contract is in both.
    pub asked: usize,
    pub gone: usize,
    pub failed: usize,
    /// Left for later scans: past the number a scan asks for, or not asked once the item requests
    /// had stopped, those still in flight at the stop included.
    pub waiting: usize,
    /// Whether the item requests stopped since ESI looked unavailable.
    pub stopped: bool,
}

impl ContractScan {
    /// What the scan did with contracts, in a line for the log.
    pub fn text(&self) -> String {
        let number = |count: usize| format_number(count as f64, 0);
        let mut text = format!(
            "Contracts: {} pages of {} regions, {} failed; {} item exchanges listed, {} kept by \
             the rules, {} with items known before; items asked for {}, {} gone, {} failed; {} \
             left for later scans",
            format_number(f64::from(self.pages), 0),
            number(self.regions),
            number(self.failed_pages),
            number(self.listed),
            number(self.eligible),
            number(self.known),
            number(self.asked),
            number(self.gone),
            number(self.failed),
            number(self.waiting)
        );
        if self.stopped {
            text.push_str("; the item requests stopped, since ESI looked unavailable");
        }
        text
    }

    /// What is wrong with the scan, where something is: contracts that were not searched.
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        if self.failed_pages > 0 {
            warnings.push(format!(
                "{} pages of contracts failed, so the contracts on them were not searched",
                self.failed_pages
            ));
        }
        if self.failed > 0 {
            warnings.push(format!(
                "The items of {} contracts could not be fetched, so they were not searched",
                self.failed
            ));
        }
        if self.stopped {
            warnings.push(format!(
                "The requests for contracts' items stopped, since ESI looked unavailable; {} \
                 contracts wait for a later scan",
                self.waiting
            ));
        }
        warnings
    }
}

/// Fetches the public contracts of `regions`, every page. `watch` is told how each first page
/// ended, as for a book (ADR 0026).
pub async fn listed(
    client: &Arc<EsiClient>,
    regions: &[i32],
    freshness: Freshness,
    watch: &Arc<Watch>,
) -> Vec<RegionContracts> {
    let mut tasks = JoinSet::new();
    for &region in regions {
        let (client, watch) = (client.clone(), watch.clone());
        tasks.spawn(async move { region_contracts(&client, region, freshness, &watch).await });
    }
    let mut found = Vec::new();
    while let Some(joined) = tasks.join_next().await {
        found.push(joined.expect("fetching contracts does not panic"));
    }
    found.sort_by_key(|listed| listed.region);
    found
}

async fn region_contracts(
    client: &Arc<EsiClient>,
    region: i32,
    freshness: Freshness,
    watch: &Watch,
) -> RegionContracts {
    let path = contracts_path(region);
    let first = client.page::<Contract>(&path, &[], 1, freshness).await;
    watch.note(&first);
    let last = first.as_ref().map_or(1, |page| page.pages.max(1));
    let mut pages: BTreeMap<u32, Result<Page<Contract>, EsiError>> = BTreeMap::from([(1, first)]);
    pages.extend(client.pages(&path, &[], 2..=last, freshness, || ()).await);
    let mut listed = RegionContracts {
        region,
        pages: last,
        ..RegionContracts::default()
    };
    let mut seen = HashSet::new();
    for (number, page) in pages {
        match page {
            Ok(page) => {
                listed.as_of = listed.as_of.into_iter().chain(page.modified).min();
                let fresh = page.items.into_iter();
                let fresh = fresh.filter(|contract| seen.insert(contract.contract_id));
                listed.contracts.extend(fresh);
            }
            Err(error) => listed.failed.push((number, error.to_string())),
        }
    }
    listed
}

/// What a contract has to pass for its items to be asked for (ADR 0030), as far as is known
/// before its items are: an item exchange that anyone can accept, not expired, with a price
/// within the budget, at a place that `--structures` allows, in a system the From filter passes.
/// Whether it asks for items is known only from its items.
pub struct Rules<'a> {
    /// In unix seconds.
    pub now: i64,
    pub budget: f64,
    pub structures: bool,
    /// The systems the From filter passes, by ID.
    pub sources: &'a HashSet<i32>,
    pub statics: &'a StaticData,
    /// The system of every player structure with orders. ESI lists a contract's start location
    /// without its system.
    pub structure_systems: &'a HashMap<i64, i32>,
}

impl Rules<'_> {
    /// The system the contract starts in, when it passes.
    pub fn system(&self, contract: &Contract) -> Option<i32> {
        let price = contract.price?;
        if !contract.is_open_item_exchange()
            || contract.date_expired <= self.now
            || price > self.budget
        {
            return None;
        }
        let location = contract.start_location_id?;
        let system = match location < FIRST_STRUCTURE_ID {
            true => self.statics.station_system(location)?,
            false if self.structures => *self.structure_systems.get(&location)?,
            false => return None,
        };
        self.sources.contains(&system).then_some(system)
    }
}

/// Newest issued first. A contract without its time of issue comes after those with one, and
/// contracts issued at the same time, or without one, by falling ID, which is taken to grow with
/// time (an inference, not checked).
pub fn newest_first(contracts: &mut [(Contract, i32)]) {
    contracts.sort_by_key(|(contract, _)| {
        (Reverse(contract.date_issued), Reverse(contract.contract_id))
    });
}

/// What [`fetch_items`] found.
#[derive(Debug, Default)]
pub struct FetchedItems {
    /// In the order they were answered.
    pub items: Vec<(Contract, Items)>,
    pub failed: usize,
    /// Those not asked for, or dropped in flight, after the requests stopped.
    pub not_asked: usize,
    /// Whether they stopped since ESI looked unavailable.
    pub stopped: bool,
    /// How many of the last requests answered had failed in a row with a server error or no
    /// answer, for a fetch that goes on in the next call.
    pub in_a_row: usize,
}

/// Asks for the items of `contracts`, in their order, [`ITEMS_AT_ONCE`] at a time. `on` gets how
/// many are answered, and of how many.
///
/// When [`UNANSWERED`] requests in a row have failed with a server error or no answer, through
/// their retries, ESI looks unavailable, and the rest are not asked: the scan goes on with what
/// it has, and they wait for a later one. The job stop of ADR 0026 covers the first pages of a
/// job; this keeps one contract after another from running through its retries.
pub async fn fetch_items(
    client: &Arc<EsiClient>,
    contracts: Vec<Contract>,
    on: impl FnMut(usize, usize),
) -> FetchedItems {
    fetch_items_after(client, contracts, 0, on, |_, _| ()).await
}

/// [`fetch_items`] for a fetch that goes on in several calls: `in_a_row` is how many requests
/// before had failed in a row, as [`FetchedItems::in_a_row`] of the call before says. `keep` gets
/// each answer as it arrives, with nothing awaited between, so that a fetch that is dropped
/// loses none that came.
pub async fn fetch_items_after(
    client: &Arc<EsiClient>,
    contracts: Vec<Contract>,
    in_a_row: usize,
    mut on: impl FnMut(usize, usize),
    mut keep: impl FnMut(&Contract, &Items),
) -> FetchedItems {
    let total = contracts.len();
    let mut queue = contracts.into_iter();
    let mut tasks = JoinSet::new();
    let spawn = |tasks: &mut JoinSet<_>, contract: Contract| {
        let client = client.clone();
        tasks.spawn(async move {
            let items = contract_items(&client, &contract).await;
            (contract, items)
        });
    };
    for contract in queue.by_ref().take(ITEMS_AT_ONCE) {
        spawn(&mut tasks, contract);
    }
    let mut fetched = FetchedItems::default();
    let mut done = 0;
    let mut in_a_row = in_a_row;
    while let Some(joined) = tasks.join_next().await {
        done += 1;
        on(done, total);
        match joined {
            Ok((contract, Ok(items))) => {
                in_a_row = 0;
                keep(&contract, &items);
                fetched.items.push((contract, items));
            }
            Ok((_, Err(error))) => {
                fetched.failed += 1;
                in_a_row = match error.is_unanswered() {
                    true => in_a_row + 1,
                    false => 0,
                };
            }
            Err(_) => fetched.failed += 1,
        }
        if in_a_row >= UNANSWERED {
            fetched.stopped = true;
            break;
        }
        if let Some(next) = queue.next() {
            spawn(&mut tasks, next);
        }
    }
    fetched.in_a_row = in_a_row;
    fetched.not_asked = queue.len() + tasks.len();
    fetched
}

// Native only: tokio's runtime and the local test server.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
