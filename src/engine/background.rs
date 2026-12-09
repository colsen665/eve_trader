//! The fetch of contracts' items between scans (ADR 0030, P11-11).
//!
//! The view starts it once a scan with contracts has finished and stops it when a job starts, so
//! it runs only while nothing else does. It chooses contracts by what the last scan kept them by
//! ([`Wanted`]), asks for the items of those whose items are not known, newest issued first, and
//! puts what it gets where a scan reads it (`known_items` and the cache), so the next scan finds
//! them known and asks for none of them.

use super::*;
use crate::esi::contracts::{contracts_path, items_path};
use crate::market::contracts::{BACKGROUND_CHUNK, Pace, Report, Stop, fetch_items_after};
use crate::rt::time::{Instant, sleep, sleep_until};
use std::time::Duration;

impl Engine {
    /// Asks for the items of the contracts that `wanted` keeps and whose items are not known,
    /// newest issued first, and goes on until it is dropped or stops. It reports to `report`, and
    /// puts the contracts it gets items for, open and not gone, in `found`.
    ///
    /// It reads the listing of `wanted`'s regions, from the cache while the pages are current,
    /// and again once they have expired, which finds the contracts issued since. A contract it
    /// has seen gone is remembered as one, so it is not asked for twice. It holds while ESI says
    /// fewer errors than `pace.keep_errors` are left, until the window resets. It stops, and
    /// returns, when ESI answers none of the listing's first pages (ADR 0026) or
    /// [`UNANSWERED`](crate::market::outage::UNANSWERED) item requests in a row fail with a server
    /// error or no answer, as a scan's item requests do.
    ///
    /// It asks in chunks, each while holding `fetching`, which a scan also holds while it asks for
    /// items: neither asks for a contract the other has asked for, and what it asked for is in
    /// `known_items` before the next to ask looks. Each answer is kept as it arrives, so that
    /// dropping it keeps what had come.
    pub async fn fetch_between_scans(
        &self,
        wanted: &Wanted,
        found: &Finds,
        pace: Pace,
        mut report: impl FnMut(Report),
    ) {
        let (mut asked, mut gone, mut failed) = (0, 0, 0);
        let mut in_a_row = 0;
        loop {
            let watch = Watch::new(wanted.regions.len());
            let lists = listed(&self.client, &wanted.regions, Freshness::Cached, &watch);
            let lists = match watch.run(lists).await {
                Ok(lists) => lists,
                Err(unavailable) => {
                    report(Report::Stopped(Stop::Unavailable(unavailable)));
                    return;
                }
            };
            let read_at = unix_now();
            let failed_pages = lists.iter().map(|region| region.failed.len()).sum();
            let rules = wanted.rules(read_at, &self.statics);
            let mut kept = Vec::new();
            for contract in lists.into_iter().flat_map(|region| region.contracts) {
                if let Some(system) = rules.system(&contract) {
                    kept.push((contract, system));
                }
            }
            newest_first(&mut kept);
            let (known, unknown) = self.split_known(kept).await;
            let systems: HashMap<i64, i32> = unknown
                .iter()
                .map(|(contract, system)| (contract.contract_id, *system))
                .collect();
            let queue: Vec<Contract> = unknown.into_iter().map(|(contract, _)| contract).collect();
            report(Report::Listed {
                kept: known.len() + queue.len(),
                left: queue.len(),
                failed_pages,
            });
            drop(known);
            // Where the pages say they expire, but not sooner than the pace allows.
            let expires = self
                .listing_expires(&wanted.regions)
                .await
                .unwrap_or(read_at);
            let least = i64::try_from(pace.relist_after_at_least.as_secs()).unwrap_or(i64::MAX);
            let next = expires.max(read_at.saturating_add(least));

            let mut at = 0;
            while at < queue.len() && unix_now() < next {
                self.hold_for_errors(pace, &mut report).await;
                let end = (at + BACKGROUND_CHUNK).min(queue.len());
                let fetched = {
                    let _fetching = self.fetching.lock().await;
                    let now = unix_now();
                    self.known_items
                        .lock()
                        .unwrap()
                        .retain(|_, (expires, _)| *expires > now);
                    // A scan may have asked for some meanwhile.
                    let chunk: Vec<Contract> = {
                        let memory = self.known_items.lock().unwrap();
                        let unknown =
                            |contract: &&Contract| !memory.contains_key(&contract.contract_id);
                        queue[at..end].iter().filter(unknown).cloned().collect()
                    };
                    let keep = |contract: &Contract, items: &Items| {
                        let expires = (contract.date_expired, items.clone());
                        self.known_items
                            .lock()
                            .unwrap()
                            .insert(contract.contract_id, expires);
                        // What a scan puts in its data: open, and asking for nothing.
                        if let Items::Listed(items) = items
                            && contract.is_open_item_exchange()
                            && items.iter().all(|item| item.is_included)
                            && let Some(&system) = systems.get(&contract.contract_id)
                        {
                            let contract = contract.clone();
                            let items = items.clone();
                            found.insert(OpenContract {
                                contract,
                                system,
                                items,
                            });
                        }
                    };
                    fetch_items_after(&self.client, chunk, in_a_row, |_, _| (), keep).await
                };
                in_a_row = fetched.in_a_row;
                let answered = fetched.items.len() + fetched.failed;
                asked += answered;
                failed += fetched.failed;
                gone += fetched
                    .items
                    .iter()
                    .filter(|(_, items)| matches!(items, Items::Gone { .. }))
                    .count();
                at = end;
                // What a stop left of the chunk waits for a later pass too.
                let left = queue.len() - at + fetched.not_asked;
                if fetched.stopped {
                    report(Report::Stopped(Stop::NoAnswer { left }));
                    return;
                }
                report(Report::Asked {
                    asked,
                    gone,
                    failed,
                    left,
                });
            }
            // The queue is done, or the pages have expired and the listing is read again.
            let wait = next.saturating_sub(unix_now());
            if at >= queue.len() && wait > 0 {
                report(Report::Waiting { at: next });
                sleep(Duration::from_secs(wait.unsigned_abs())).await;
            }
        }
    }

    /// When the listing of `regions` stops being current, by the cache, in unix seconds: the
    /// earliest of its pages. `None` when a page of any region is not cached.
    async fn listing_expires(&self, regions: &[i32]) -> Option<i64> {
        let mut earliest = i64::MAX;
        for &region in regions {
            earliest = earliest.min(self.client.cached_until(&contracts_path(region)).await?);
        }
        Some(earliest)
    }

    /// Waits for ESI's error window to reset while it says fewer errors than `pace.keep_errors`
    /// are left in it, so that what the user starts has them. What it said is that of the last
    /// response to an item request; once its window has ended it no longer holds.
    async fn hold_for_errors(&self, pace: Pace, report: &mut impl FnMut(Report)) {
        let Some((errors, ends)) = self.client.errors_left_on(&items_path(0)) else {
            return;
        };
        if errors >= pace.keep_errors {
            return;
        }
        // The headers give whole seconds, so a second more, as the client's own hold does.
        let until = ends + Duration::from_secs(1);
        let seconds = until.saturating_duration_since(Instant::now()).as_secs();
        report(Report::Held { errors, seconds });
        sleep_until(until).await;
    }
}
