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
| [0021](docs/decisions/0021-what-the-view-fetches-and-keeps.md) | What the view fetches and keeps | user; when a form searches in memory, revalidation, the re-check's rules, and what is kept: plan, kept by the user on review | Accepted |
| [0022](docs/decisions/0022-sales-tax-by-station.md) | Sales tax by station | user for the table and the rate; plan for the rest, confirmed by the user | Accepted |
| [0023](docs/decisions/0023-order-export.md) | Order export | user for the key, the lines, `c`, and the price check; plan for the rest, confirmed by the user | Accepted |
| [0024](docs/decisions/0024-stations-without-orders-of-their-own.md) | Stations without orders of their own | plan, confirmed by the user | Accepted |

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
- [ ] The sales tax at Amarr VIII (Oris) - Emperor Family Academy, station 60008494 (0022). CCP's notes
      of 2026-11-06 reduce the sales tax and the broker's fee there, and its article of 2026-10-28 says
      50% for six months. The expansion was released on 2026-11-10, so the end is near 2027-05-10, by
      inference. The program charges half of the usual tax there before that day, so its profits are
      too high, by 1.6875% of the sale at Accounting 5, if the full tax is charged
- [ ] That the 50% multiplies the tax of the Accounting level, and does not subtract from it (0022)
- [ ] Whose sales tax applies when a bid is filled from another station within its range: that of the
      station delivered to, as the program has it, or of the one where the order was placed (0022)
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
- [ ] The import into multibuy of lines that `c` sent, also with a name that has letters outside ASCII
      or a no-break space (0023)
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

- [x] A table of stations with their own sales tax and its end date: Amarr VIII (Oris) - Emperor Family
      Academy, station 60008494, at 50% until 2027-05-10. The rate and the end date are marked as
      unverified (0022)
- [x] The station's tax in the fill, the bounds, the lowest profitable bid, and the figures shown. A
      bound has to use the lowest tax of a system's stations, or it can be too low (0012, 0022)
- [x] The tax of each deal shown where it is not the usual one (0022)
- [x] Tests: the search against evaluating every pair, with stations of different taxes in one
      system, and the end date on both sides
  - 346 tests, 30 of them new. Two compare the search with rows found another way on 1,000 random
    worlds of four stations in a system, in every sort, in chunks of 1, 2, 7, and 64 pairs. Without
    bid filters and flags it pruned in 510, 501, 437, and 36 of 600 rounds, and with them in 139, 136,
    117, and 12 of 400. Of 11,584 rows compared, each size counted, 8,288 are at a station with a tax
    of its own, and 444 lose ISK at the usual tax.
  - 101 mutations, 99 of them caught, each by a failing test. The two left change nothing. One leaves
    out a station that is already in the list of places, and one lets bids through that the fill then
    finds not to be profitable. Six others survived at first, and led to new tests.
  - On the copy of all regions of 2026-12-01, 1,035 deals to station 60008494 in three reports were
    recomputed from the raw orders by a separate script, at Accounting 0, 3, and 5. None differs. 190
    of them lose ISK at the full tax. 47 were skipped, since not all of their items are listed or the
    source has no name. The script reads the rules as the program does, so it does not settle what is
    under *To verify in game*.
  - 20 reports against the program before this phase, 3,781 rows, with the age of the data left out.
    Three reports are the same. Of all rows, 2,704 are the same, 738 have the lower tax, 326 are
    new and to the station, and 328 are gone: 102 have a source that now has a row to the station, and
    226 are off the end of the list. 11 rows differ only in their other places. One has the station
    among them, five have a source with a row to the station, which took places over or gave them up, and
    five differ in which pairs were filled. Those five are the same when every pair is filled. Two
    rows to other stations are new, since the row they had joined now has another cargo. One report
    has the line that explains the flags as well, for a new row.
  - Driven in a terminal of 80x24 on that copy: the details of the first deal have the line.
  - The search takes as long as before: 0.08 s in nine of nine runs before and eight of nine after, any
    to any with every filter open and no minimum profit.
  - Checked again apart from that, on the same copy: 21 deals to the station, 121 item lines, and the
    14 totals that list every item, recomputed by another script, without a difference. 28 were
    skipped for their source's name. 14 other mutations are each caught by a failing test.
  - The end, the display, and the other choices were confirmed by the user on 2026-12-01.

### Phase 3.3: Stations without orders of their own

- [x] A haul to the stations without buy orders of their own, where the first station of the system has
      some (0010, 0024). That first station stood for them, so the haul to them alone was not listed.
      It predates phase 3.2
  - 368 tests, 22 of them new. 20 of the new ones fail on the code before this phase, and so do the four
    random tests that were extended.
  - Correction: those random tests could not have found this. The slow way they compare with had the
    first station stand for the others too, unless an order was placed there, and the worlds either had
    one station in each system or left the first one without orders. It now tries every station, and
    orders are placed at all of them. The other places of a row are compared as well. On 1,600 random
    worlds, in chunks of 1, 2, 7, and 64 pairs, 17,752 rows were compared, each size counted, and every
    other place of 8,009 of them. 1,670 rows and other places are at a station that stands since the
    first one has orders of its own. The slow way shares the fill, and the reach of an order, with the
    search. With bid filters and flags it shares the fill of a pair of places.
  - In the slow way, a share of exactly 80% was rounded to below it, so two rows were merged otherwise
    than in the search. The search was right, and the slow way now divides last.
  - Another random test compares the places of 22,538 pairs with the orders of every place in the
    system. Of 54,502 places 249 are added, none has the orders of a station that is filled anyway,
    and no set of orders is left out.
  - 109 mutations, 108 of them caught, each by a failing test. The one left changes nothing: without
    the early return, the same places are found more slowly. One other survived at first, and led to a
    stricter test.
  - 37 reports, 8 of them of 1,000 deals and the others of up to 100, against the program before this
    phase, on the copies of all regions and of The Forge. 13 are the same but for the age of the data. Of
    10,572 rows, 10,562 are the same. Six are new, in one report of 1,000, and move six off its end. Four
    name another place, an added station where the haul scores the same, in reports by ROI and by
    profit per m³. 454 rows differ in their other places: 709 are new, each at an added station, and 357 are
    gone, each from a list that is full at 20. In the reports, 182 "or to" lines are new and 118 are gone.
  - Filling every station gives the same 10,572 rows.
  - Correction: that none of the rows differ when every station is filled, recorded here for six
    reports, does not hold in general. Rows differ in four of these 37. Nor does the first station
    always earn as much as those without orders: 5 of the 6,782 added places earn more than every other
    place filled for their pair.
  - By a separate script from the raw orders: at each of the 10 rows and 709 other places, the first
    station has an order of its own and the named one has none. The 22 item lines of the 10 rows are
    right. The whole cargo was filled again for 4 rows and 427 other places, without a difference. The
    others have a filter or a limit that the script does not model, and it reads the rules as the program
    does.
  - In those reports the same 91,172 pairs are filled. The places filled for them go from 155,129 to
    161,911, 4.4% more, and at most 8.5% more in one report. 929 of the 6,782 added have the cargo of
    another station, since the limits or a filter leave the orders that differ unused, and 812 have
    none, 747 of them with a bid filter. 5,980 places are filled beside another station with the usual
    tax that has no order of its own either. They were before, since a place is added only where there
    is no such station.
  - Checked again apart from that, on another copy of the orders: 12 reports, 2,100 rows. None is gained,
    lost, or of another profit, and 2,080 are the same to the byte but for the age of the data. 11 other
    mutations are each caught by a failing test.
  - Search time, as the median of 9 runs before and 9 after, taken in turns under load: 0.10 and
    0.09 s, 0.16 and 0.19 s, 0.10 and 0.10 s, for three searches any to any. The ranges overlap.

### Phase 4: View

- [x] Filter form with validation and remembered settings (0002, 0021)
- [x] Scan progress with the token budget and error limit (0003)
- [x] Deals table with sorts, search, flag toggle, and data age (0006, 0014, 0016)
- [x] Details: items with price limits, the route, and the other delivery stations (0005, 0010)
- [x] `v` display form for the bid filters, which searches again without fetching unless a filter
      needs the destination's sell orders (0020)
- [x] `u` scans, and `r` re-checks the selected deal and shows what changed (0016, 0021). Tested
      against the local test server only
- [x] Tests: key handling and render tests, and one driven run
- [ ] `u` and `r` against ESI: the tokens they cost, that a listing by type has a `Last-Modified` no
      older than the region's book, how often it is refused as older, and the peak memory of `u`.
      None of this is verified live (0021)
- [ ] The budget, pacing, error limit, and refetch lines of the progress view in a live scan. The
      driven run was offline, where ESI says none of them (0003)
  - 316 tests, 161 of them new. 349 mutations of the state, search, files, requests, and drawing of
    phase 4. 348 are caught, each by a failing test. The one left changes nothing but how often the
    hold is filled: without a filter set, the haul is filled once more to find that nothing is left
    out. 26 others survived at first. One was in code that could not be reached, which was removed,
    one changed nothing that could be seen and was replaced, and the others led to new or stricter
    tests. The loop and the terminal in `src/tui/mod.rs` have no unit tests.
  - Correction: of the 280 mutations first recorded as caught, two ran into the time limit without
    the failing test being seen, since a test that scrolls to the end of the details never ended.
    That test now ends, and both are caught by failing tests. Their hung test runs had been left
    running. A mutation run now ends its own tests, and limits their memory.
  - Correction: a re-check said that a haul was gone, with nothing profitable there, when it was the
    flag toggle or the bid filters that left it out. Reproduced for both. It is now a state of its
    own (0021), and an item that is no longer in the cargo is said to be no longer carried, not gone.
  - Correction: a re-check, or any other job, started while station names were being fetched stopped
    that, and the names were missing until the next search. They are now fetched beside the jobs.
  - Driven in a terminal on an offline copy of the orders, on 2026-12-01. In six runs with other
    sorts, bid filters, flags, and limits, 590 lines of 80 deals in the details were those of
    `--report` with the same settings. The first run of one case ended early, since an interrupt
    sent to another run by the program's path reached it, and it was done again.
  - 17 reports, with other options and over two sets of orders, are the same as those of the program
    before this phase, except for the age of the data.
  - Restoring the terminal was checked for quitting, Ctrl-C, an interrupt from outside, and panics of
    the UI, of a task, and of a search, in a copy that panics on a key. Correction: a panic in a task
    restored the terminal while the view was being drawn, which wrote over the shell. The loop now
    restores it.
  - Correction: the plan of a scan was compared with the rate-limit group that had the least left. In
    a view that had also fetched names or prices that could be another group. It is now the group of
    the order requests. `--report` compared before anything else was fetched.
  - Structures were tested only by unit tests.

### Phase 4.1: Order export

Starts once phase 3.2 is merged, since both change the view. The game imports several orders at once
from pasted lines of an item name and an amount. The user chose the key, the separator, the copy
by `c`, and the price check. The rest is the plan's.

- [x] `e` opens a window with the selected deal's items, one line each: the item's full name, a tab,
      and the units as plain digits. The window has no side borders or padding and starts at the left
      edge. A tab is drawn as spaces there, so only `c` gives tabs
- [x] For the check by hand, chosen by the user: the title has the deal's total cost and the age of its
      orders, to compare with multibuy's total, and beside each line stands its "buy up to" price. A
      total at or below the cost can still hide one item that got dearer and another cheaper.
      Selecting with the mouse takes the prices along. The source station is not named: the user
      chose the details for that
- [x] `c` in the window sends those lines, without the prices, to the clipboard through the terminal
      (OSC 52). The window says "sent to the clipboard", not "copied": the terminal may block it, and
      the program cannot tell. Lines end with a line break, and no name is cut or wrapped. A name
      wider than the screen is said to be cut in the window, and `c` still gives all of it
- [x] A deal that a re-check found gone or left out by the filters is not exported. A line says why,
      since its figures are from before the re-check
- [x] The keys in the help, the footer, and a new ADR with its row here (0023)
- [x] Tests: the text to the byte, names with quotes and non-ASCII letters, a long name at 80 columns,
      a deal that changed in a re-check, and what is sent to the terminal
- [x] In game: the import of lines with a tab, and the price it buys at. Checked by the user on
      2026-12-01. Lines with a tab are imported. They open a multibuy window from the item and the
      amount, and pasted prices are ignored, so the "buy up to" prices of the details are checked by
      hand before buying. The window's station list is set to "current station", and other stations in
      the region can be chosen depending on skills, as the user reports. So the total is comparable
      with the deal's cost when docked at its source station, or with that station chosen
  - Of 27,515 items in the static data, none has a tab, a line break, or two spaces in a row in its
    name, and 113 end in a number, so the amount has to be on every line. The longest is 89
    characters.
  - 381 tests, 35 of them new. 143 mutations, 142 of them caught, each by a failing test, and none by the
    time limit. The one left changes nothing: it keeps what an earlier re-check found where only a
    failed one reads it. Five others survived at first, and led to stricter tests. The loop in
    `src/tui/mod.rs`, which draws a frame and then does what a key asks for, has no unit test. The two
    halves have, and it was driven.
  - A trap that the tests hold: a re-check that fetches nothing replaces the state of one that found the
    deal gone or left out, so the deal would be exported. The earlier state is now kept for that. The
    details and the list said only that nothing could be fetched, until the task below.
  - Driven in a terminal of tmux on an offline copy of all regions, on 2026-12-01, with the bytes the
    program wrote kept and decoded. Opening and closing the window wrote no sequence, and each `c` one,
    after the end of a frame. 114 item lines of 60 deals were those of `--report` by the program before
    this phase, with the same names, units, prices, and costs. The report lists at most ten items a
    deal. In another list of 50 deals the lines on the first screen of each, at most 19, were those
    sent. The longest had 95 lines in 2,907 bytes. The first screen of one deal was read again at every
    width from 80 to 160.
  - tmux 3.8 passed the sequence on with `set-clipboard on`, and dropped it with its default, `external`.
    The same sequence in tmux's pass-through was dropped too, unless `allow-passthrough` was on (0023).
  - 12 runs of `--report`, `--scan-stats`, and a mistaken option have the same output as the program
    before this phase, except for ages and times. Eight of them list deals, 326 in all.
  - Checked again apart from that: 30 deals driven in a pseudo-terminal, each with the report's items and
    units in what `c` wrote, and nothing written on opening. 17 other mutations are each caught by a
    failing test. 38 item names have characters outside ASCII: quotation marks, dashes, and in 6 a
    no-break space.
  - In the footer `Tab pane` made room for `e order`. A problem that is said while a re-check runs no
    longer has the re-check's progress after it, and is red.
- [x] A row that was gone or left out, and that a later re-check could fetch nothing for, keeps its mark
      and style, and the details say so. Chosen by the user on 2026-12-01 (0021)
  - 390 tests, 9 of them new: 14 sequences of re-checks, and gone, failed, failed, gone, and back, and
    left out and failed, against the local test server. 65 mutations, 64 of them caught, each by a
    failing test, and none by the time limit. The one left changes nothing: an answer that could fetch
    something has no earlier one to prefer.
  - Driven in a terminal of tmux at 80x24 and 120x40, in a copy of the program that asks a local server
    in place of ESI, on an offline copy of the orders. The row that was gone is the same, styles
    included, after one and two failed re-checks. The screens after a failed re-check of a row that was
    never gone, a second one, a haul found gone, and one found gone again are those of the program
    before this task, styles included, except for ages. Left out was not driven.
  - 12 runs of `--report`, `--scan-stats`, and a mistaken option have the same output as before, except
    for ages and times. Nine of them list deals, 376 in all.
- [ ] `c` in a terminal outside tmux, and the import of what it sent into multibuy. Neither is verified
      (0023)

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
