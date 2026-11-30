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
| [0010](docs/decisions/0010-deliver-anywhere-in-range.md) | Deliver anywhere in a buy order's range | user; gate distance on the full graph: plan | Accepted |
| [0011](docs/decisions/0011-limits-and-collateral.md) | Limits, and what collateral means | user | Accepted |
| [0012](docs/decisions/0012-bound-and-prune-search.md) | Bound-and-prune deal search | plan | Accepted |
| [0013](docs/decisions/0013-greedy-cargo-fill.md) | Greedy cargo fill | plan | Accepted |
| [0014](docs/decisions/0014-rules-and-flags.md) | Rules always applied, suspicious deals flagged | user; thresholds: plan | Accepted |
| [0015](docs/decisions/0015-items-of-interest.md) | Items of interest | user; half-life, cargo classes and list size: plan | Accepted |
| [0016](docs/decisions/0016-manual-scan-and-re-check.md) | Manual scan and re-check | user; token estimate: plan | Accepted |
| [0017](docs/decisions/0017-user-agent-without-contact.md) | User-Agent without a contact until publication | user | Accepted |

## To verify in game

These need a person at the client. Each is an assumption the results depend on.

- [ ] The sales tax shown at the user's Accounting level, against `0.075 x (1 - 0.11 x level)` (0004)
- [ ] Whether a buy order's range in jumps counts a path through another region (0010)
- [ ] Whether a ranged buy order placed in a structure can be filled from an NPC station (0009)
- [ ] Jump counts of a few routes, against the in-game route at the same security setting (0008)
- [ ] The top three deals of a scan: prices, quantities, tax, and jumps (0004, 0012)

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

- [ ] Compact orders and the snapshot by type and system (0003)
- [ ] `any`, region, and system parsing, with `region:` and `system:` prefixes (0007)
- [ ] Source, destination, and route security filters (0008)
- [ ] Regions to fetch, from the filters and maximum jumps (0007)
- [ ] First pages first, the exact token cost shown, and a notice when the scan has to be paced (0003)
- [ ] Mixed `Last-Modified` handled, orders deduplicated, incomplete regions reported (0003)
- [ ] Buy-order reach, with the structure rules (0009, 0010)
- [ ] `--scan-stats`, and a cold any-to-any scan measured: pages, tokens, time, and peak memory.
      Expected near the 1,617 pages counted on 2026-11-30 (0003)
- [ ] Tests: filters, region choice, reach on hand-built graphs, mixed and incomplete regions

### Phase 3: Deals

- [ ] Routes with a security floor, Zarzakh excluded (0008)
- [ ] Cargo fill under m³, cost, and sale value, with `min_volume` (0005, 0011, 0013)
- [ ] Sales tax, minimum profit and ROI, ISK per EHP (0004, 0011)
- [ ] Pair bounds and the pruned top K for every sort key (0006, 0012)
- [ ] Equivalent deals collapsed to one row (0010)
- [ ] Flags from average prices and from the orders (0014)
- [ ] `--report` (0002)
- [ ] Tests: the pruned top K equals evaluating every pair on small random universes. The fill keeps
      every limit, is never below the best single item, and its gap to exhaustive search on small
      cases is recorded here (0012, 0013)
- [ ] Live: `--from "The Forge" --to Domain`, and any to any, with the search time recorded here

### Phase 4: View

- [ ] Filter form with validation and remembered settings (0002)
- [ ] Scan progress with the token budget and error limit (0003)
- [ ] Deals table with sorts, search, flag toggle, and data age (0006, 0014, 0016)
- [ ] Details: items with price limits, the route, and the other delivery stations (0005, 0010)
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
