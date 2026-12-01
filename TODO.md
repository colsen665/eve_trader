# TODO

A task is checked once its tests pass. Measurements and corrections go under the task they belong
to, and work found along the way is added here. Numbers in parentheses are the ADRs a task
implements, in `docs/decisions/`.

## Decision log

| ADR | Decision | Chosen by | Status |
| --- | --- | --- | --- |
| [0001](docs/decisions/0001-record-decisions.md) | Record decisions | user | Accepted |
| [0002](docs/decisions/0002-standalone-rust-tui.md) | Standalone Rust TUI | user | Accepted |
| [0003](docs/decisions/0003-download-whole-regions.md) | Download whole regions | plan | Accepted |
| [0004](docs/decisions/0004-instant-trades-at-both-ends.md) | Instant trades at both ends | user | Accepted |
| [0005](docs/decisions/0005-one-stop-each-with-mixed-cargo.md) | One stop each, with mixed cargo | user | Accepted |
| [0006](docs/decisions/0006-rank-by-profit-per-jump.md) | Rank by net profit per jump | user; the zero-jump rule: plan | Accepted |
| [0007](docs/decisions/0007-wildcards-at-either-end.md) | Wildcards at either end | user | Accepted |
| [0008](docs/decisions/0008-three-security-filters-and-offline-routes.md) | Three security filters and offline routes | user; endpoints exempt from the route floor, Zarzakh exclusion: plan | Accepted |
| [0009](docs/decisions/0009-structures-opt-in.md) | Player structures are opt-in | user; range rules for structures: plan | Accepted |
| [0010](docs/decisions/0010-deliver-anywhere-in-range.md) | Deliver anywhere in a buy order's range | user; gate distance on the full graph: plan | Accepted. The merging of deals is superseded by 0019 |
| [0011](docs/decisions/0011-limits-and-collateral.md) | Limits, and what collateral means | user | Accepted |
| [0012](docs/decisions/0012-bound-and-prune-search.md) | Bound-and-prune deal search | plan | Accepted |
| [0013](docs/decisions/0013-greedy-cargo-fill.md) | Greedy cargo fill | plan | Accepted |
| [0014](docs/decisions/0014-rules-and-flags.md) | Rules always applied, suspicious deals flagged | user; thresholds: plan | Accepted |
| [0015](docs/decisions/0015-items-of-interest.md) | Items of interest | user; half-life, cargo classes and list size: plan | Accepted |
| [0016](docs/decisions/0016-manual-scan-and-re-check.md) | Manual scan and re-check | user; token estimate: plan | Accepted |
| [0017](docs/decisions/0017-user-agent-without-contact.md) | User-Agent without a contact until publication | user | Accepted |
| [0018](docs/decisions/0018-which-items-take-part.md) | Which items take part | plan | Accepted |
| [0019](docs/decisions/0019-merge-near-identical-hauls.md) | Merge near-identical hauls | user | Accepted |
| [0020](docs/decisions/0020-bids-a-cargo-may-count-on.md) | Bids a cargo may count on | user; asks from the whole region, usable bids: plan | Accepted |

## To verify in game

These need a person at the client. Each is an assumption the results depend on.

- [x] The sales tax shown at the user's Accounting level, against `0.075 x (1 - 0.11 x level)` (0004).
      Checked by the user on 2026-12-01 at level 5: a sale at an NPC station was taxed 3.375% of
      its value with no broker's fee, as the formula gives at level 5. Level 4 would give 4.2%
- [ ] The "Safety tax" in the sell window (0004). It was 0 at a high-security NPC station. The user
      reports that it is charged in one region. CCP's notes of 2026-05-19 add "5% market fees" to
      "non-instant orders" in Exordium, and those of 2026-05-21 fix a case of "the safety market tax
      in Exordium". That the two are the same is an inference. By that wording an immediate sale
      does not pay it. The thread the user named could not be read. To check: an immediate sale in
      Exordium
- [ ] The sales tax at Amarr VIII (Oris) - Emperor Family Academy, station 60008494 (0004). CCP's notes
      of 2026-11-06 reduce the sales tax and the broker's fee there, and its article of 2026-10-28 says
      50% for six months. The expansion was released on 2026-11-10, so the end is near 2027-05-10, by
      inference. The program charges the full tax there, so its profits are too low, by 1.6875% of
      the sale at Accounting 5
- [ ] Whether buy orders lasting over 90 days are NPC orders that stay available (0020)
      Observed on 2026-12-01 on a 365-day sell order: between two snapshots, around a test purchase
      of 1 unit, its price fell by 0.11% and it had a new issue time, under the same order ID, with
      its volume still full. It was the only one of the 59 orders of its type in the region that
      changed. So such prices can move. Whether the purchase caused it, and whether buy orders do
      the same, is not known
      Measured on 2026-12-01 between two snapshots of The Forge 25 minutes apart. Of 26,322 sell and
      3,010 buy orders over 90 days, none was partly filled, none had a changed volume, and none was
      gone or new. 7 sell orders, all of one type, changed price by at most 0.61%, and no buy order
      did. 76 and 13 had a new issue time, 69 and 13 of them at the same price. Of the player-length
      orders, 26.7% of the sell and 39.4% of the buy orders were partly filled, volumes only fell, and
      no issue time changed without the price. This fits the user's assumption that only NPC orders
      keep their volume. It covers 25 minutes, and not the time a long haul takes
      A test sale of 1 unit into a long-lived buy order, whose buyer the client names as an NPC
      corporation, also fits: ESI then showed the order under the same order ID with its volume
      full, a new issue time, and its price up by 0.19%. So the sale and a new issue time and price
      fall in the same minute, and the volume was full afterwards
- [x] Whether a buy order can be filled from an NPC station in another system within its range (0010).
      Reported as correct by the user on 2026-12-01, for a test of three bids with ranges of 2
      jumps, 40 jumps, and the region, filled from an NPC station 1 jump away in the same region
- [ ] Whether a buy order's range in jumps counts a path through another region (0010). The test
      above does not show it, since the station was next to the bids' system and in the same region
- [ ] Whether a ranged buy order placed in a structure can be filled from an NPC station (0009)
- [x] Jump counts at the same security setting (0008). Checked against Dotlan on 2026-11-30, which
      the user names as matching the game: Jita to Amarr is 34 preferring high security and 11
      fastest, and Jita to Dodixie is 15 preferring high security. The counts here are the same.
      Dotlan's 34 passes Hirizan, Rayeret, and Munory, shown as 0.5 with a true security below it.
      ESI's `secure` route gives 45 for Jita to Amarr. The two 34-jump routes differ in the systems
      between, so more than one is shortest
- [ ] Whether an unpublished item with orders, such as an expired booster, can be bought (0018)
- [x] One top deal, end to end: prices, quantities, tax, and jumps (0004, 0012). The plan said the
      top three, and one was done. Checked by the user on 2026-12-01, on a deal between two NPC
      stations. The buy orders match, with and without `--structures`. The sell order matches in
      price and volume in both the client and ESI, and the time left fits. The item's volume in m³
      is the same in both, and the route is 1 jump with both systems shown as 0.9. Buying 1 unit
      cost the order's price with no fee, a price that had changed after the scan, as recorded
      above for the 365-day sell order. Selling 1 unit to the buy order was booked with the
      fraction of its price dropped, and with the tax of the formula at level 5 with its fraction
      dropped; at level 4 the tax would have been 1 ISK more. The journal shows whole ISK only. The
      two journal lines reported show no broker's fee or Safety tax

## Phases

Each phase ends with a working program, `cargo test`, `cargo clippy --all-targets -- -D warnings`
and `cargo fmt --check` clean, and a commit offered.

### Phase 0: Project records

- [x] `docs/decisions/`, ADRs 0001 to 0017 (0001)
- [x] `TODO.md` with the decision log and these phases (0001)
- [x] `AGENTS.md`, and `CLAUDE.md` importing it (0001)

### Phase 1: Foundation

- [x] Crate, dependencies, licenses, `.gitignore`, platform paths, `--version` (0002, 0017)
- [x] ESI client copied from eve_lpstore, with rate-limit groups keyed by route template. The
      original keys them by first path segment, which puts prices, history, and orders under one
      entry (0002)
- [x] Parallel pages and typed deserialization (0003)
- [x] Transport errors retried with backoff. The original returns them at once (0002)
- [x] Gzipped cache with ETag, `Last-Modified`, and page count, revalidated with `If-None-Match` (0016)
- [x] 404 as the end of pagination on page 2 and later only, and failed pages reported (0003)
- [x] Static data: published market types with packaged volume, regions, systems, NPC stations,
      and gates (0005, 0008)
- [x] Station names by `POST /universe/names/`, kept permanently, with `<system> (station <id>)` as
      the fallback. The static data has no station names (0009)
- [x] Tests: 429 hold, pacing, 304, parallel pages, failed page, 404 on pages 1 and 2, route keys,
      and the static data extraction
  - 58 tests. 18 mutations of the behaviours they cover, all caught. Correction: the low-budget gate
    had survived at first, since the test server answered faster than the spacing, and the test is
    now two.
  - Measured against the live export on 2026-11-30: 114 regions, 8,490 systems, 13,982 gates with
    both directions counted, 5,211 NPC stations, and 19,846 market items. Download and extraction
    took 5.6 s and 226 MB at peak. The kept file is 2.0 MB and loads in under 13 ms.

### Phase 2: Scan

- [x] Compact orders and the snapshot by type and system (0003)
- [x] `any`, region, and system parsing, with `region:` and `system:` prefixes (0007)
- [x] Source, destination, and route security filters (0008)
- [x] Regions to fetch, from the filters and maximum jumps (0007)
- [x] First pages first, the exact token cost shown, and a notice when the scan has to be paced (0003)
- [x] Mixed `Last-Modified` handled, orders deduplicated, incomplete regions reported (0003)
- [x] Buy-order reach, with the structure rules (0009, 0010)
- [x] `--scan-stats`, and a cold any-to-any scan measured: pages, tokens, time, and peak memory.
      Expected near the 1,617 pages counted on 2026-11-30 (0003)
- [x] Tests: filters, region choice, reach on hand-built graphs, mixed and incomplete regions
  - 91 tests. 25 mutations of phase 2, all caught. Correction: `a_low_budget_spaces_requests` from
    phase 1 failed once under load, and now compares the first and last request only. Five runs
    since have passed.
  - Cold any to any with every security filter open, 4 in flight, measured on 2026-11-30: 1,617
    pages in 80 books (40 regions, both sides), 3,255 tokens, 375 MB of JSON, 33.1 s, 376 MB peak
    memory, no retries or errors. Three books had pages from an older snapshot, and all were
    consistent after the second fetch. The page count equals the one counted before, but the two
    are not the same set: sides are counted apart, and regions without an NPC station are left out.
  - 1,117,921 sell and 362,488 buy orders kept, 16,942 types on both sides, 66,025 orders in
    structures left out.
  - A repeat seconds later took 1.9 s and 155 tokens, with 1,517 pages from disk, and 619 MB peak:
    reads from disk are not limited by `--max-inflight`, so more pages are parsed at once.
  - The Forge to Domain at 0.5 within 20 jumps matches no system pair, which an independent search
    confirms: the nearest pair is 29 apart. An empty match says what to widen.
  - Not seen here: a scan long enough to span several 5-minute expiries. The peak of a repeat is
    higher than of a cold scan, and is not limited.

### Phase 3: Deals

- [x] Routes with a security floor, Zarzakh excluded (0008)
- [x] Cargo fill under m³, cost, and sale value, with `min_volume` (0005, 0011, 0013)
- [x] Sales tax, minimum profit and ROI (0004, 0011). ISK per EHP was built too, and removed on
      2026-12-01
- [x] Pair bounds and the pruned top K for every sort key (0006, 0012)
- [x] Near-identical deals merged into one row (0019)
- [x] Flags from average prices and from the orders (0014)
- [x] `--report` (0002)
- [x] Tests: the pruned top K equals evaluating every pair on small random universes. The fill keeps
      every limit, is never below the best single item, and its gap to exhaustive search on small
      cases is recorded here (0012, 0013)
- [x] Live: `--from "The Forge" --to Domain`, and any to any, with the search time recorded here
  - 131 tests. 46 mutations of phase 3, all caught after three corrections: no test needed more than
    one weighting in the fill, none told merging by price from merging by order, and the oracle test of the search pruned nothing at first, since
    each of its cases fit in one chunk of 64 pairs. It now takes pairs one at a time and prunes in
    228 of its 600 rounds.
  - The fill against exhaustive search, on 1,409 small random cases without minimum volumes: 1,390
    exact, 99.88% of the best profit overall, 86.2% in the worst case.
  - Live on 2026-12-01: `--from "The Forge" --to Domain` had 3,147 pairs and filled 64. Any to any
    with every filter open and no minimum profit had 992,182 pairs and filled 448 to 11,072 by
    sort, in 0.07 to 0.10 s. With the minimum of 1M it had 126,640. Peak memory was 600 to 680 MB.
  - Report lines recomputed from the raw cached orders by a separate script: 608 of 610 before the
    merging and 502 of 507 after it, none differing and the rest not matched by name. The script
    checks prices, ranges, and minimum volumes, from the same reading of the rules as the program,
    so it does not settle what is listed under *To verify in game*.
  - Correction: item names were cut to 40 letters, which makes 2,009 of them the same as another.
    They are no longer cut.

### Phase 3.1: Bid filters and source flags

- [x] Flags read from the selling side only, except for structures (0014)
- [x] `--skip-bids`, `--min-bids`, `--min-volume`, `--max-spread`, `--min-imbalance` (0020)
- [x] The destination's sell orders fetched when a filter compares with them (0020)
- [x] Tests: each filter, usable bids, and cargoes checked again from the rules on random worlds
  - 155 tests. 22 mutations, all caught after two tests were added. The random test found an error
    in the first version: a bid left with fewer units than its minimum by an NPC bid above it still
    stood behind the others, and could be the one skipped.
  - Live on 2026-12-01, 100 rows with the hold filled again, as the share of items with a player's
    best bid that lose ISK or cannot all be sold when it goes, and the profit summed over the rows:
    none 55% and 1,347M; `--skip-bids 1` 0% and 938M; `--min-bids 2` 15% and 1,039M; `--min-bids 3` 8% and
    967M; `--min-volume 100` 33% and 1,034M; `--max-spread 20` 37% and 1,179M; `--min-imbalance -50` 36%
    and 1,216M. Counting NPC bids as well, each stays at 33% or above. Only the first ten items of a
    deal were looked at. The 28% of the profit first given for `--skip-bids 1` was for cargoes that
    were not filled again, and filled again it is 70%.

### Phase 3.2: Sales tax by station

Starts once phase 4 is merged, since both change the search. The user chose a built-in table, and to
use CCP's 50% without a check in game.

- [ ] A table of stations with their own sales tax and its end date: Amarr VIII (Oris) - Emperor Family
      Academy, station 60008494, at 50% until 2027-05-10. The rate and the end date are marked as
      unverified (0004)
- [ ] The station's tax in the fill, the bounds, the lowest profitable bid, and the figures shown. A
      bound has to use the lowest tax of a system's stations, or it can be too low (0012)
- [ ] The tax of each deal shown where it is not the usual one
- [ ] Tests: the search against evaluating every pair, with stations of different taxes in one
      system, and the end date on both sides

### Phase 4: View

- [ ] Filter form with validation and remembered settings (0002)
- [ ] Scan progress with the token budget and error limit (0003)
- [ ] Deals table with sorts, search, flag toggle, and data age (0006, 0014, 0016)
- [ ] Details: items with price limits, the route, and the other delivery stations (0005, 0010)
- [ ] `v` display form for the bid filters, which searches again without fetching unless a filter
      needs the destination's sell orders (0020)
- [ ] `u` scans, and `r` re-checks the selected deal and shows what changed (0016)
- [ ] Tests: key handling and render tests, and one driven run

### Phase 5: Items of interest

- [ ] Scores after a full scan, per cargo class, halving every 7 days (0015)
- [ ] `interest.json`: load, save, and a corrupt or older file (0015)
- [ ] `i` refreshes by item or by whole region, whichever costs fewer tokens, and merges (0015)
- [ ] `--interest`, and items of interest marked in the view (0015)
- [ ] Tests: decay, the choice by token cost, and the merge keeping other orders and their ages

### Phase 6: Documentation

- [ ] README with usage, limitations, and ESI use
- [ ] `--help` complete, and checked against the option table by a test
- [ ] `TODO.md`, its decision log, and the ADRs brought up to date (0001)
