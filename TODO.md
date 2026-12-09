# TODO

A task is checked once its tests pass. Measurements and corrections go under the task they belong
to, and work found along the way is added here. Numbers in parentheses are the ADRs a task
implements, in `docs/decisions/`.

## Decision log

| ADR | Decision | Chosen by | Status |
| --- | --- | --- | --- |
| [0001](docs/decisions/0001-record-decisions.md) | Record decisions | user | Accepted |
| [0002](docs/decisions/0002-standalone-rust-tui.md) | Standalone Rust TUI | user | Accepted |
| [0003](docs/decisions/0003-download-whole-regions.md) | Download whole regions | plan; the error-limit line of the order requests: user on 2026-12-02 | Accepted |
| [0004](docs/decisions/0004-instant-trades-at-both-ends.md) | Instant trades at both ends | user | Accepted |
| [0005](docs/decisions/0005-one-stop-each-with-mixed-cargo.md) | One stop each, with mixed cargo | user | Accepted |
| [0006](docs/decisions/0006-rank-by-profit-per-jump.md) | Rank by net profit per jump | user; the zero-jump rule: plan | Accepted |
| [0007](docs/decisions/0007-wildcards-at-either-end.md) | Wildcards at either end | user | Accepted |
| [0008](docs/decisions/0008-three-security-filters-and-offline-routes.md) | Three security filters and offline routes | user; endpoints exempt from the route floor, Zarzakh exclusion: plan | Accepted |
| [0009](docs/decisions/0009-structures-opt-in.md) | Player structures are opt-in | user; range rules for structures: plan | Accepted |
| [0010](docs/decisions/0010-deliver-anywhere-in-range.md) | Deliver anywhere in a buy order's range | user; gate distance on the full graph: plan | Accepted. The merging of deals is superseded by 0019 |
| [0011](docs/decisions/0011-limits-and-collateral.md) | Limits, and what collateral means | user | Accepted |
| [0012](docs/decisions/0012-bound-and-prune-search.md) | Bound-and-prune deal search | plan | Accepted |
| [0013](docs/decisions/0013-greedy-cargo-fill.md) | Greedy cargo fill | plan; contracts in the fill: user on 2026-12-08 | Accepted |
| [0014](docs/decisions/0014-rules-and-flags.md) | Rules always applied, suspicious deals flagged | user; thresholds: plan | Accepted |
| [0015](docs/decisions/0015-items-of-interest.md) | Items of interest | user; half-life, cargo classes and list size: plan; the score, the rescoring, its coverage by the scan's settings, `--interest`, and what `i` says of items not fetched in full: user on 2026-12-02; the rest of the implementation: plan | Accepted |
| [0016](docs/decisions/0016-manual-scan-and-re-check.md) | Manual scan and re-check | user; token estimate: plan; the tokens spent in the log: user on 2026-12-02, which jobs and how: plan | Accepted |
| [0017](docs/decisions/0017-user-agent-without-contact.md) | User-Agent without a contact until publication | user | Accepted |
| [0018](docs/decisions/0018-which-items-take-part.md) | Which items take part | plan | Accepted |
| [0019](docs/decisions/0019-merge-near-identical-hauls.md) | Merge near-identical hauls | user | Accepted |
| [0020](docs/decisions/0020-bids-a-cargo-may-count-on.md) | Bids a cargo may count on | user; asks from the whole region, usable bids: plan | Accepted |
| [0021](docs/decisions/0021-what-the-view-fetches-and-keeps.md) | What the view fetches and keeps | user; when a form searches in memory, revalidation, the re-check's rules, and what is kept: plan, kept by the user on review; a re-check with listings refused as older: user on 2026-12-02, the rest of it: plan | Accepted |
| [0022](docs/decisions/0022-sales-tax-by-station.md) | Sales tax by station | user for the table and the rate; plan for the rest, confirmed by the user | Accepted |
| [0023](docs/decisions/0023-order-export.md) | Order export | user for the key, the lines, `c`, and the price check; plan for the rest, confirmed by the user; on 2026-12-08, for no window for a deal of contracts alone and the removal of characters that reorder text | Accepted |
| [0024](docs/decisions/0024-stations-without-orders-of-their-own.md) | Stations without orders of their own | plan, confirmed by the user | Accepted |
| [0025](docs/decisions/0025-station-name-to-the-clipboard.md) | Station name to the clipboard | user for the keys, the text, the stations covered, and names with `(` left as they are; plan for the rest | Accepted |
| [0026](docs/decisions/0026-stop-when-esi-does-not-answer.md) | Stop when ESI does not answer | user on 2026-12-02 for stopping the whole job, what is said, the jobs covered, the window in which the downtime is named, and a request keeping its turn; plan for the threshold and what counts as an answer | Accepted |
| [0027](docs/decisions/0027-browser-demo.md) | A browser demo with Ratzilla | user on 2026-12-05 for the demo, taking eve_lpstore's decisions, the scan scope, and the deploy; plan for the rest | Accepted |
| [0028](docs/decisions/0028-both-ways.md) | Lists of places, and `b` for both ways | user on 2026-12-06 for the key, the lists, what is listed, the toggle, the cached scan, the order of the places, restoring with no deal, and saving when a scan answers; plan for the rest | Accepted |
| [0029](docs/decisions/0029-npc-buy-orders-left-out.md) | NPC buy orders left out unless asked for | user on 2026-12-08 for leaving them out entirely by default, checking how they are identified, and the rule: over 90 days and in the owner's trades; plan for the rest | Accepted |
| [0030](docs/decisions/0030-contracts-as-a-source.md) | Public contracts as a source | user on 2026-12-08 for contracts, items no buy order takes valued at 0, carrying what pays, the viable volume, and the item list; after P11-2, for `--contracts` off until P11-5 and a cap on item requests per scan, newest first; after P11-3, for the cap of 500, how a contract competes in the fill, keeping every minimum, and a contract whose items stop partway taken as gone; after P11-4, for the issuer shown by ID and titles wrapped by display width; after P11-5, for `--contracts` staying off by default, the cap as an option of the filters form, 500 by default, and items fetched in the background for the current filters; plan for the rest | Accepted |
| [0031](docs/decisions/0031-favorites.md) | Favorites | user on 2026-12-08 for station pairs, the window, the red strike-out until removal, the favorites as the list with the deal keys, and `r` fetching what an uncovered favorite lacks; plan for the rest | Accepted |
| [0032](docs/decisions/0032-eve-login-and-waypoints.md) | EVE login and waypoints | user on 2026-12-08 for the login, a deal as one entry, the favorites as waypoints, and the client ID in a local file; plan for the rest | Accepted |
| [0033](docs/decisions/0033-filter-presets.md) | Filter presets | user on 2026-12-08 for presets of the filters form, Ctrl-S and Ctrl-O, a question before overwriting, and `--preset`; plan for the rest | Accepted |
| [0034](docs/decisions/0034-extra-costs.md) | Extra costs of a haul | user on 2026-12-08 for `--extra-cost` and `--extra-cost-per-jump` on the filters form, in the profit and return but not the budget, over the haul's jumps, the cost column with the extra, and both in a preset; plan for the rest | Accepted |
| [0035](docs/decisions/0035-minimum-return-per-unit.md) | A minimum return for each unit carried | user on 2026-12-09 for a minimum per unit, `--min-item-roi`, a contract held to it as a whole, the field on the filters form and in a preset, and the form's notes made shorter to fit 80x24; after P11-13, for a deal that fails the minimum return filled again under a minimum per unit searched between the two, with or without `--min-item-roi`; the rest by the agent's proposal in P11-13, accepted by the user | Accepted |

## To verify against ESI

These need live requests to ESI, at a time the user chooses. Each is an assumption the program
depends on.

- [ ] What ESI answers during the daily downtime from 11:00 UTC, and whether those errors count toward
      its error limit (0026). The program stops a job when 2 first pages have failed after their
      retries before any was answered. Observed by the user on 2026-12-02, with the program's
      User-Agent, 5 requests in all:
  - At 11:05:41 UTC, `GET /status/` answered 502 after 0.11 s, with the body
    `{"status":502,"error":"Bad Gateway"}`, `x-ratelimit-group: status`, `x-ratelimit-used: 0`, and no
    `x-esi-error-limit-*` headers.
  - `GET /markets/10000002/orders/?order_type=sell&page=1&type_id=34` and
    `/markets/10000043/orders/?order_type=buy&page=1` each answered 504 after 10.09 s, with the body
    `{"error":"Timeout contacting tranquility","timeout":10}`, `x-esi-cache-status: MISS`,
    `x-ratelimit-group: market-order`, `x-ratelimit-used: 0`, `x-ratelimit-remaining` 10,156 and
    10,190, no `x-esi-error-limit-*` headers, and no `Retry-After`.
  - At 11:08:12, the first poll after that, `/status/` answered 200 in 0.10 s (`x-esi-cache-status:
    HIT`, `x-ratelimit-used: 2`) with a `start_time` of 2026-12-02T11:05:35Z and 0 players, and at
    11:08:13 the same listing of The Forge answered 200 in 0.16 s (`HIT`, `x-ratelimit-used: 2`). So the
    server reported a start at 11:05:35 while requests from 11:05:41 to 11:06:01 still had 502 and 504.
    When normal answers came back between 11:06:01 and 11:08:12 is not known.
  - Not known: whether the 502 and 504 count toward an error limit, since none was sent with them;
    whether the answers before 11:05:41 were the same; and how long other downtimes last. This one
    lasted at most about 8 minutes, so the window of 11:00 to 11:30 UTC in which the program names the
    downtime is not a measured length.
- [ ] What ESI's CORS rules allow a page (0027): the `If-None-Match` request header, used to
      revalidate (0016), and `POST /universe/names/` with a JSON body (0009), each of which needs a
      preflight; and whether `Last-Modified`, `X-Pages`, `X-Ratelimit-Used`, and the error-limit
      headers can be read. eve_lpstore's plan records, on 2026-12-05, that ESI answers with
      `access-control-allow-origin: *`, that its preflight allows `x-user-agent` and
      `x-compatibility-date`, and that it exposes `X-Pages`, `Retry-After`, `Etag`, and the
      error-limit and rate-limit headers. Not checked here. Checked in the browser by P8-9
      Partly, on 2026-12-06: a scan ran in the page, so, by inference, `X-User-Agent` passes the
      preflight and the page count can be read. `If-None-Match`, the `POST`, and the other headers
      are not checked.
- [ ] How ESI answers the page's requests with the fetch cache mode `no-store` (0027), which by
      the Fetch standard adds `Cache-Control: no-cache` and `Pragma: no-cache` to them, as recalled
      and not checked here: whether a 304 still comes back for `If-None-Match`, and what it costs

- [x] The public contract routes (0030): `GET /contracts/public/{region_id}/` and `GET
      /contracts/public/items/{contract_id}/`, their fields, page size, cache times, rate-limit
      groups and token cost, and how many contracts each region has. Measured by the user on
      2026-12-08 (P11-2), with the numbers there and in ADR 0030. Observed: no `X-Ratelimit-*`
      headers on either route, 30 minutes of cache for the pages and 1 hour for the items, the
      required fields present. Inferred, not checked: no token-limited group, and 1,000 contracts
      a page. The optional fields were not checked one by one.
- [ ] EVE's SSO and the waypoint route (0032): the authorization code flow with PKCE for a program
      without a secret, the callback fixed at registration, the token's lifetime and refresh, and
      `POST /ui/autopilot/waypoint/` with the scope `esi-ui.write_waypoint.v1`, including what it
      answers when the character is not in game. Recalled, not checked. Checked by P13-4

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
- [x] How NPC orders are identified (0029): whether every order lasting over 90 days is an NPC's,
      whether any NPC order lasts 90 days or less, and whether a player can place one over 90 days.
      Chosen by the user on 2026-12-08 to be checked before `--include-npc-orders` is built. Checked
      on 2026-12-08 in The Forge (P10-2): only 90 days or fewer and 365 days occur; every 365-day
      order is of a type its station's owner lists as supply (sell) or demand (buy) in the static
      data, and the two looked up in game were NPC corporations' while two 90-day orders were
      players'. Whether an NPC order of 90 days or fewer exists was not seen either way, and other
      regions were not looked at
- [ ] Whether an item in a contract that is assembled, damaged, or a blueprint copy can be sold to a
      buy order, and the room an assembled item takes (0030). The plan values blueprint copies at 0
- [ ] Whether a waypoint set through ESI reaches the client, for a station and for a list (0032). P13-4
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
- [x] The import into multibuy of lines that `c` sent from a terminal outside tmux (0023). Checked
      by the user on 2026-12-02: the import worked. The terminal was not named
- [ ] The import into multibuy of lines with a name that has letters outside ASCII or a no-break
      space (0023). Not known to have been among the lines checked on 2026-12-02
- [x] Pasting a station name that `c` or `C` sent in the list into the game's search (0025). Checked
      by the user on 2026-12-02, outside tmux: `c` and `C` sent the names, and the search took them.
      It found no name with a `(` in it, such as `Amarr VIII (Oris) - Emperor Family Academy`. The
      start of such a name, up to before the `(`, as `Amarr VIII`, finds the station among other
      matches. Not worked around, chosen by the user on 2026-12-02 (0025)
- [ ] Pasting a station name with characters outside ASCII into the game's search (0025). Not known
      to have been among the names checked on 2026-12-02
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
- [ ] That an undamaged, unfitted assembled ship bought in a contract can be repackaged at an NPC
      station, and then takes its packaged volume (0030). The program counts its packaged volume
      and marks it "assembled: repackage at the source". Seen by the user on 2026-12-09: contract
      238981469 holds an assembled Rattlesnake, which the program had counted at 50,000 m³.
- [ ] That repackaging a ship destroys the rigs fitted to it, and not those of a T3 cruiser (0030).
      Recalled, not checked; chosen by the user on 2026-12-09 to value such rigs at 0.
- [ ] Whether a rig fitted to a ship in a contract is listed as a record of quantity 1, and a loose
      stack as more (0030). Observed on 2026-12-09: ESI's public items of contract 238945311 carry
      no `is_singleton`, so ESI cannot say an item is assembled. The program guesses that a rig
      record of quantity 1 beside a ship other than a T3 cruiser is fitted, chosen by the user.
      Check with a contract known to hold a fitted ship. Contract 238981469 lists 3 Large Core
      Defense Field Purger II, a rig, worth 210M of its 1.11B sale.
- [ ] Whether an assembled ship can be sold to a buy order without repackaging it (0030).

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
- [x] First pages first, the most tokens the scan can cost shown, and a notice when the scan has to be
      paced (0003). Correction on 2026-12-02: this said the exact cost. What is shown is 2 tokens a
      page, and an unchanged page costs 1 (0016)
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
- [ ] `u` and `r` against ESI: the tokens they cost, that a listing by type has a `Last-Modified` no
      older than the region's book, how often it is refused as older, and the peak memory of `u`.
      Measured live on 2026-12-02, see below. Not checked: the tokens are inferred, and the
      listing's age is corrected below (0021)
  - Run on 2026-12-02 in the view, in tmux at 120x40, any to any with every security filter open, a
    hold of 60k, 4 in flight, after a scan from the form. Times are from that scan's start, t=0.
  - The program shows no tokens spent for `u` or `r`, and the budget only during a scan. The tokens
    below are counted from the cache files each action rewrote: 2 for a response whose ETag changed
    and 1 for one whose ETag stayed, the costs ESI's rate-limiting page gives for a 200 and a 304.
    That an unchanged ETag was a 304 is an inference.
  - `u` at +86 s, 29 s: 1,619 pages, and 82 fetched again since The Forge's buy orders (81 pages)
    and sell orders (1) came from two snapshots. 419 pages had a new ETag and 1,200 the same: 2,120
    to 2,202 tokens by the count, as the 82 cost 1 or 2 before they were fetched again. Its plan
    said at most 3,078 tokens for the pages after the first 80. 416 of the 419 changed pages were
    The Forge's, whose `Last-Modified` had gone from -214 s to +86 s. The other 78 books still
    had the snapshot of the scan.
  - Observed in the budget line during `u`: 6,001 before its first answer and 4,041 at its end. The
    drop is not the cost: tokens spent 15 minutes earlier came back meanwhile, and the line rose to
    6,094 within 0.1 s of the start. 12,000 less 4,041 is 7,959 tokens in the window. The scan
    before it was 3,244 tokens by the count, and other requests from the same address in that
    window at most 2,508 tokens. With `u` that is 7,872 to 7,954, which fits, by inference, since
    their share is an upper bound.
  - Peak memory of `u`: VmHWM, reset just before it, went from 326,700 kB to 1,020,828 kB in a
    sample at its end, and read 1,019,180 kB afterwards (KiB, as `/proc` gives them): about 1.05 GB,
    under the 1.2 GB that ADR 0021 estimates. The scan from the form before it, with its search and
    scoring, peaked at 354,620 kB. After `u` the program held 931,080 kB.
  - `r` on three deals from +184 to +227 s: 6, 64, and 46 listings, as many as their footers
    planned. None was in the cache, so all were new: 232 tokens by the count, the 12, 128, and 92
    the footers said. Every listing had one page, with at most 140 orders.
  - Correction to what this task assumed: a listing by type can be older than the region's book. 25
    of the 116 were refused as older: 3 of 6 (buy orders in The Forge, 81 to 204 s older than the
    book), 20 of 64 (sell orders in The Forge, up to 175 s), and 2 of 46 (buy orders in Domain,
    9 s). Their `Last-Modified` differed from listing to listing and lay before the request. The 3
    other listings of the first deal, of another region, had the time of the request. That ESI keeps
    each URL for up to 5 minutes, and that others had asked for these listings of The Forge, is an
    inference. The deal with 20 refused listings was marked `=`, nothing changed, and the footer
    said that 20 listings could not be replaced.
  - Since then, chosen by the user on 2026-12-02 (phase 7 below): such a re-check is marked `~` and
    says how many items were re-checked, and the tokens ESI says each response cost are summed in the
    log. Neither was run against ESI, so the tokens of this task are still inferred.
- [ ] The budget, pacing, error limit, and refetch lines of the progress view in a live scan. The
      driven run was offline, where ESI says none of them. Seen live on 2026-12-02, see below. Not
      checked: the error-limit line is corrected below (0003)
  - Seen in the scan from the form, t=0 to +44 s, 80 books of 1,619 pages and 3 fetched
    again, and in `u` above, captured from tmux every 0.25 and 0.05 s.
  - Budget: "9,148 of 12,000 tokens left per 15m (market-order)" with 12 first pages in, then a new
    figure with the answers, 6,001 at the end. Pacing: "Not needed for this plan" in both, for plans
    of 3,078 tokens with 8,990 and about 6,000 left. A plan over the budget, and the spacing below a
    tenth of it, did not occur, and are not verified live. Refetch: "Verge Vendor buy: 1 pages are
    from an older snapshot, fetching them again" and the same for Exordium buy, 2 pages, in the
    scan, and The Forge buy, 81 pages, and sell, 1 page, in `u`. Afterwards each book had one
    `Last-Modified` in the cache.
  - Correction: the error-limit line does not show an error limit of the order requests. It said
    "ESI has not said" through the 1,619 pages of the scan, and "100 errors left, the window resets
    in 55 s" once the average prices had been read at its end. In `u` it said "resets in 54 s" for
    28 s, unchanged, and 44 s after the prices were read again. So it shows the last values of
    `/markets/prices/`. That the order route sends no `X-ESI-Error-Limit-*` headers at all is an
    inference from these two scans. ESI's rate-limiting page says its headers and the error-limit
    headers are exclusive. The hold that the README describes for no errors left can then come only
    from the prices route.
  - Since then, chosen by the user on 2026-12-02 (phase 7 below): the line shows only what the order
    requests send, and says when they send none. The refetch line has "1 page is" for one page. Not
    seen live yet.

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
- [x] `c` in a terminal outside tmux, and the import of what it sent into multibuy (0023). Checked
      by the user on 2026-12-02. Names with letters outside ASCII stay under *To verify in game*

### Phase 4.2: Station name to the clipboard

The user chose the keys, the text, and which stations are covered on 2026-12-02. The rest is the
plan's, and is listed in ADR 0025.

- [x] In the list, in either pane, `c` sends the selected deal's source station name to the clipboard
      and `C` its destination station name: the whole name alone, with no line break, through OSC 52
      as in the order window. `c` in the order window still sends its lines, and Ctrl-C still quits.
      The other delivery stations are not covered. The help and the README have the keys, and the
      footer does not, since its keys take 78 of 80 columns (0025)
- [x] A name that is not known is not sent, nor anything in its place, and the footer says why in red:
      not known yet for a station, a structure for a structure. A deal found gone or left out has its
      stations sent. What is said fits in 80 columns (0025)
  - 484 tests, 14 of them new: the bytes sent to the terminal for each end, a name with letters outside
    ASCII and a no-break space, a name not known yet, a structure, a deal found gone, left out, failed,
    or below the minimums, a control character, a terminal that cannot be written to, the keys in each
    pane, while a job runs, in the popups, forms, and the text to look for, and names that arrive after
    the list, against the local test server. Four tests held that `c` outside the order window writes
    nothing, and now hold that it sends the source station's name.
  - 29 mutations of the keys, the names a row knows, what is sent, and what is said. All are caught,
    each by a failing test, and none by the time limit. 3 survived at first: whether a row knows its
    names was set when it is made, and no test read it there, since the view looks the names up again
    after every search. A test of the row holds it now. One more did not compile and is not counted.
  - Driven in a terminal of tmux 3.8 with `set-clipboard on`, at 120x40 and 80x24, on the offline copy
    of the orders, in a copy of the program whose ESI address is a closed local port, with the bytes
    the program wrote kept and decoded. The station names were those of an earlier local file, with
    Jita 4-4's replaced by a made-up name with letters outside ASCII, a no-break space, and `Ω`. 9
    sequences were written, 8 names and 1 order, each after the end of a frame, and tmux's buffers
    held the same 9 texts. A station whose name was not known, at either end, and a structure as the
    destination wrote none, and the footer said why. `C` in the order window closed it, and `c` after
    that sent the source station's name. No deal of the copy had a structure as its source, and no
    re-check was driven, so a deal found gone or left out was not.
- [x] Pasting a sent name into the game's search, and `c` and `C` in a terminal outside tmux (0025).
      Checked by the user on 2026-12-02, with the finding on `(` under *To verify in game*. Names
      with characters outside ASCII stay there

### Phase 5: Items of interest

The user chose the score, the rescoring, its coverage by the scan's settings, and `--interest` on
2026-12-02. The rest is the plan's, and is listed in ADR 0015.

- [x] Scores after a full scan, per cargo class, halving every 7 days (0015). The score is the mean
      profit per jump of the 3 best rows of the item alone in the hold, a missing one counting as
      nothing. A scan replaces the pairs it covers: those its places, securities, jumps, and structures
      could have found, whose two books it fetched in full. The others keep what is left of their
      scores. The hold, limits, tax, and filters do not decide coverage (plan)
  - Correction: the first version covered a pair wherever the scan fetched its two books, as first
    chosen, so a scan with narrower settings in the same regions dropped pairs it could not reach. The
    user chose on 2026-12-02 to cover by the scan's settings as well. A pair now keeps its two systems
    and whether a structure is at either end. Tests hold that 5 scans with narrower places, end
    securities, or jumps keep three pairs that no longer pay and that they could not reach, that a
    route floor of 0.8 drops the one it reaches and keeps the two it cannot, that 3 jumps drop all
    three, and that a scan from one system to another replaces the pair it reaches and keeps the
    other.
  - Each item is searched alone with the search's own bounds, pair by pair. A random test compares it
    with a search of a market that holds that item alone, on 300 worlds of four stations a system with
    taxes, bid filters, and flags: 1,436 items, 1,769 rows, the same to the field, other places
    included. In chunks of 64 the rows are the same, and their other places can differ, since more
    pairs are filled.
  - On the offline copy of 25 regions of 2026-12-02, scoring took 0.02 s after a search any to any at
    0.5 and above, and 0.04 to 0.06 s with every security filter open, in which up to 1,744 items
    paid. The peak memory of that report was 542 to 596 MB in two runs, against 568 to 584 MB of the
    program before this phase, with other tests running at the time. With the coverage by
    settings, which searches the routes from each stored pair's source system once, scoring took 0.00
    to 0.05 s in the 11 reports below. The peak memory was not measured again.
- [x] `interest.json`: load, save, and a corrupt or older file (0015). Version 1. A damaged or older
      file is a warning and is replaced by the next scan. A newer or unreadable one is a warning and is
      left as it is
- [x] `i` refreshes by item or by whole region, whichever costs fewer tokens, and merges (0015). A
      listing of one type is counted as one page. The pages of a book come from what is in memory for
      `i`, and from the cache for `--interest`. A tie goes to the listings. The merge is that of `r`,
      and a whole book keeps the types a re-check took after it
- [x] `--interest`, and items of interest marked in the view (0015). An `i` before an item's name in the
      details, in a column that only a deal with one has. `i items` took the place of `/ find` in the
      footer
- [x] Tests: decay, the choice by token cost, and the merge keeping other orders and their ages
  - 467 tests, 55 of them new.
  - 82 mutations of the scores, the file, the plan of a refresh, the merge of a whole book, the search of
    an item alone, and the view. All are caught, each by a failing test, and none by the time limit. 12
    survived at first, and led to 7 new tests and a stricter one: a book with one failed page was not
    tested apart from a missing one, nor an item with more than 3 pairs that a sort by profit orders
    otherwise, nor a book as old as what it replaces or as a re-check, nor an order in two regions, nor
    the progress of books and listings together, nor a missing book in a refresh, nor an empty class in
    the file.
  - After the change of coverage, 16 mutations of it and of what a pair keeps: each end, the way, the
    jumps, the route floor, structures at either end, the books, and an unknown system. All are caught,
    each by a failing test, and none by the time limit.
  - 14 runs of `--report`, `--scan-stats`, and two mistaken commands have the output of the program
    before this phase, except for ages and times, and a new line on standard error with what was
    scored. 11 of them list deals, 1,240 in all.
  - `--interest` was compared with a scan by the program before this phase, of a copy of the books that
    holds only what `--interest` fetched, served by a local stand-in for ESI built from the same
    offline copy. In 9 reports that list deals, 1,220 in all, the deals are the same to the byte but for
    ages. In 1 of them, any to any with every filter open, the scan also warns of 16 regions that the
    copy lacks, both sides, which `--interest` does not ask for. 5 of the 9 fetched by item only, and 4
    fetched 1 or 2 books whole, such as Domain's buy orders, 61 pages for 100 listings. A hold of a
    class with no items ended with the error.
  - Both comparisons were repeated after the change of coverage, with the same outcome: 14 runs the
    same, and 8 of 9 reports of `--interest` the same to the byte, the ninth but for the 32 warnings.
    The first report fetched 293 listings where it had fetched 281, so the pairs kept differ. That this
    is since fewer pairs drop is an inference.
  - Driven in tmux at 120x40 and 80x24 on that copy, with the stand-in: a scan from the form scored
    1,361 items and kept 100. The marks in the details of the first deal are those of the file. `i`
    fetched 100 items with 319 requests, 296 listings and 3 books of 23 pages, and the list was the
    same as before it, since the stand-in serves the same orders. Esc during `i` left the list. `u`
    scored again. The help has `i` and the marks.
- [ ] `i` and `--interest` against ESI: the tokens they cost, whether a listing of one type fits on
      one page, and how often one is refused as older than the book in memory. Measured live on
      2026-12-02, see below. Not checked: the tokens are inferred (0015)
  - Run on 2026-12-02 against ESI, after the scan, `u`, and `r` of phase 4 above, with the 100 items
    that the scan from the form scored for holds of 32,768 to 65,535 m³, of 1,878 that paid. Tokens
    are counted from the cache as there, and times are from the start of that scan.
  - `i` at +241 s, 15 s: the footer planned 100 items with 329 requests, about 658 tokens. It made
    329 requests: 313 listings and 4 whole books of 16 pages, the sell orders of three regions and
    the buy orders of one. 296 listings were new to the cache. Of the 17 that the re-checks had
    fetched, 16 had the same ETag and 1 a new one, and the 16 book pages had the same: 626 tokens by
    the count. 10 listings, all in The Forge, were refused as older than the orders in memory, up to
    124 s older, and 303 replaced them.
  - `--interest` at +575 s, 29 s, once the listings that `i` cached had expired. Its plan line was
    "100 of 100 items of interest for holds of 32,768 to 65,535 m3: 313 listings and 4 region books,
    329 requests, at most 658 tokens". It made 329 requests: 13 listings had a new ETag, and 300
    listings and the 16 book pages the same, with a later `Last-Modified`: 342 tokens by the count.
    None was refused, and nothing was warned of: only the 4 books fetched whole are in memory to be
    older than. Its peak memory was 65,908 kB by `time -v`.
  - Each of the 742 listings that `r`, `i`, and `--interest` fetched had one page, with at most 140
    orders.
  - The plans count 2 tokens a request, so they are the most it can cost. `i` spent 626 of 658, by
    the count, and `--interest` 342 of 658, since 300 of its 313 listings had the ETag they had had
    5 to 6 minutes before.
  - Since then (phase 7 below), `i` logs and `--interest` writes to standard error the tokens ESI says
    each response cost, and `i` says how many items it fetched in full. Not run against ESI yet, so
    the tokens above are still inferred.

### Phase 6: Documentation

- [x] README with usage, limitations, and ESI use. The view and its keys, `--report`, `--interest`, every
      option, the files by platform, how hauls are found, the limitations, and the requests, the token
      budget, the cache, and the User-Agent (0017). Each open item under *To verify in game*, each
      unchecked live item of phases 4 and 5, and the tax levels other than 5 (0004) are marked as
      unverified there. The only external links are CCP's ESI documentation and the static data export
      the program downloads
- [x] `--help` complete, and checked against the option table by a test. It now says when the view
      opens, how a name that is both a region and a system is written, the defaults and largest values
      that were missing, that the bid filters are off unless set, the station with its own tax and that
      the 90-day rule is not verified, and that `--verbose` prints where files are kept
- [x] `--help` wrapped at 80 columns, chosen by the user on 2026-12-02. The help of an option goes on
      under its own column, indented by 27 spaces, and the paragraphs before and after the options and
      the legend of the flags are wrapped too. Before this phase each option had one line, and the
      widest, that of `--interest`, was 146 columns
  - The widest line of `--help` is now 80 columns, in 78 lines. A test holds every line to 80 columns,
    with no space at its end and words one space apart, the help of each option to start at the same
    column, and every line that goes on to start at that column. 5 mutations, each caught by a failing
    test: the options wrapped at 80 rather than at what is left of it, a line that goes on one column
    further, paragraphs wrapped at 90, two spaces between words, and a space at a line's end. The
    first runs of two of them did not apply, since their text did not match the formatted code, and
    were done again
- [x] The keys in the view's help checked against the keys the list handles. `?` and `Shift-Tab` were
      handled and not in the help, and are now. Home and End have a line of their own
- [x] `TODO.md`, its decision log, and the ADRs brought up to date (0001)
  - 470 tests, 3 of them new, and one replaced by a stricter one that reads an option's help over the
    lines it is wrapped into. The help has a line for every option
    of the table, with its value and help text, and nothing reads an option that is not in it: every
    whole `"--…"` literal of `src/main.rs` and every field's option. Each option of the table is read
    by one or the other. The README has a row for every option, and names no other outside the build
    command. Every printable key, with and without Ctrl, F1 to F12, and 15 other keys, are pressed in
    the list, idle and during a re-check: a key does something, an action or a change of the state,
    exactly when the help names it.
  - 9 mutations, all caught, each by a failing test: the help without `?` or Shift-Tab, the help naming
    `W`, an option nobody reads, an option read and not in the table, a blank help text, a help line
    left out, and the README without one option's row or with an option that does not exist. The
    README check let a missing row pass at first, since the option was named elsewhere, and is now
    stricter.
  - The form, find, and popup keys are not checked against a list: they are in the footer, not the
    help.
  - Run offline only, with every directory in a scratch location, checked with `--verbose`:
    `--help`, `--version`, `--clear-cache`, `--interest` without `--report`, and an option without its
    value. The README's Linux paths are those printed. Those of macOS and Windows are read from the
    `directories` crate, and were not tried.
  - Corrections, each recorded in its ADR: ADR 0003 said single-item requests serve re-checks only,
    and `i` and `--interest` use them too. ADR 0012 named ADR 0010 for merging, which 0019 replaced,
    and said a change of the limits searches in memory, where a change of the maximum jumps scans
    (0021). The task under phase 2 above said the exact token cost. ADRs 0004, 0008, 0010, 0011, 0012,
    and 0014 were changed on 2026-12-01 and gave only their first date, and now say so as ADR 0015
    does.
  - Checked without a finding: every ADR has its row with the same title, status, and chooser; every
    link of the decision log and every ADR number cited exists; the constants that ADRs 0014, 0015,
    0019, 0020, and 0022 state are those of the code.

### Phase 7: After the live ESI checks

The user chose these on 2026-12-02, after the live checks recorded under phases 4 and 5. The rest is
the plan's, and is listed in each ADR.

- [x] A re-check where some listings were not replaced, such as one refused as older, is not marked
      `=`. Where nothing changed in what was re-checked it is marked `~`. The footer and the details
      say how many of the deal's items were re-checked, and `i` how many it fetched in full (0021,
      0015)
- [x] The error-limit line of the progress view shows only what the order requests send, and says
      when they send none. The README says which route can start the hold for no errors left. The
      refetch line says "1 page is" for one page (0003)
- [x] The tokens each response says it cost, by `X-Ratelimit-Used`, summed over a job's order
      requests: in the log after a scan, `u`, the books a filter needs, `r`, and `i`, and on standard
      error for `--report` and `--interest` (0016)
- [x] A job whose first pages ESI does not answer stops, says that ESI looks unavailable, and names the
      daily downtime from 11:00 to 11:30 UTC. A request with a server error or a dropped connection
      keeps its turn through its retries (0026)
- [x] ADR 0021's estimate of 1.2 GB replaced by the 1.05 GB measured, and ADR 0015's consequence that
      `i` was not measured against ESI brought up to date
- [x] Tests: the mark, the counts, the error limit by route, the tokens by route, the stop of each job,
      and the turn kept
  - 509 tests, 25 of them new, against 484 before. The local test server now answers as ESI did in the
    downtime, 502 and 504 with the bodies and headers seen, or by dropping the connection, a listing
    204 s older than the others, `X-Ratelimit-Used` of 2 for an answer and 5 for a refusal, and the
    error-limit headers on the average prices only. The view's tests, and the engine's tests of a
    stop, send a failed request again once.
  - 59 mutations of the new code: the counts by route, the turn kept and its wait for a hold, what is
    unanswered, the threshold and what counts as an answer, the downtime's window and text, each job's
    stop, the unreplaced types and items in full, the mark, its style and texts, the token lines, and
    the error-limit and refetch lines. All are caught, each by a failing test, and none by the time
    limit. One did not compile as first written, and was caught once written again. A first run of all
    of them did not build, since the copy lacked the README that a test reads; that run says nothing
    either way. The wait of a kept turn for a hold had no test until one was added for this pass.
  - Driven in tmux at 120x40 and 80x24 on 2026-12-02, in a copy of the program that asks a local
    stand-in for ESI and keeps its files in a scratch directory, checked with `--verbose`. During a
    scan the error-limit line said "Not known until an order request is answered" and then "ESI sends
    none with the order requests", and so it did during `u` after the average prices had sent 100
    errors left. The refetch line said "The Forge sell: 1 page is from an older snapshot, fetching it
    again". The log said 10 tokens over 5 responses for the scan, the 5 order requests the stand-in
    logged, 28 over 14 for `r`, and 8 over 4 for `i`. A re-check with 2 types' listings 204 s older
    than the book was marked `~`, "Re-checked 5 of 7 items, nothing changed in them. 4 listings
    could not be replaced", and `i` with both books older said "Fetched 7 items of interest, 0 of
    them in full". With the stand-in answering 504 after 1.2 s, `u` stopped about 23 s after it was
    pressed, by the stand-in's log, with "Stopped: ESI looks unavailable. Nothing was changed. See
    w", 12 requests, the list as it was, and 0 tokens over 12 responses in the log. With connections dropped, `r` stopped after 23 of the 84 requests
    its 14 listings would have taken with every retry, and the row had no mark. A scan from the form
    with 502 opened the form again with the whole text. `--report` and `--interest` wrote their tokens
    to standard error, and `--interest` against 504 ended with the error after 16 s.
  - Not driven: the downtime named in the view, since the drive began after its window. Its text
    is held by a test at 11:00:00, 11:05:41, and 11:29:59, and not at 10:59:59 and 11:30:00.
  - Not run against ESI: any of this. The live items of phases 4 and 5 and the item under *To verify
    against ESI* stay open.

### Phase 8: A browser demo

Chosen by the user on 2026-12-05: the view in the browser, linked as **demo** in the README's first
paragraph, on eve_lpstore's decisions as they stand (0027). Publishing the repository on GitHub is
not part of this plan; P8-10 and P8-11 need it. Tasks follow `docs/orchestration.md`.

Done on 2026-12-06. The user published the repository that day as `colsen665/eve_trader`.

Found before any code, on 2026-12-05: `tui` is already in the library (`src/lib.rs`), so
eve_lpstore's move of the view out of `main.rs` has no counterpart here. `rayon` is used in
`src/deals/search.rs` and `src/tui/row.rs`; `spawn_blocking` in `src/engine.rs` (`blocking`),
`src/esi/cache.rs`, `src/static_data/sde.rs`, and `src/tui/mod.rs`; tokio's `Handle` in
`src/tui/session.rs`; flate2 in `src/esi/cache.rs`. The kept `static_data.json` is 2,565,582
bytes, 413,177 after `gzip -9`; `interest.json` 212,545 and `station_names.json` 103,860, in one
user's data directory. The browser tests need `wasm-bindgen-test-runner`, a browser, and a
WebDriver.

- [x] P8-1 The library builds for `wasm32` (0027)
      Depends on: none. Areas: `Cargo.toml`, a new `src/rt.rs`, `src/engine.rs`, `src/esi/`,
      `src/market/fetch.rs`, `src/static_data/sde.rs`, `src/deals/search.rs`, `src/tui/row.rs`,
      `src/lib.rs`, `docs/orchestration.md`, `README.md`. Model: Opus/high.
      Acceptance: `cargo test` passes natively with no test removed; `cargo build --lib --target
      wasm32-unknown-unknown` and clippy for that target are clean; a native test names the
      user-agent header for each target. The profile's quick CI and the README's check commands
      gain the two `wasm32` commands.
      Marks: full CI. Decision: none.
      Dependencies split by target as in 0027. `JoinSet`, `spawn_blocking`, `sleep`, `Instant`, and
      `SystemTime` go through `src/rt.rs`, adapted from eve_lpstore's; on `wasm32` the blocking work
      runs inline. Whether `rayon` builds and runs on one thread there is found by building, and
      its parallel iterators go behind `cfg` if not. reqwest's `gzip` feature is native only, since
      the browser decompresses. `User-Agent` is sent as `X-User-Agent` on `wasm32`. `tui`, which
      needs crossterm, is left out of the `wasm32` build until P8-5.
  - 510 tests, 1 new: the user agent goes in `X-User-Agent` on `wasm32`. The `wasm32` build and its
    clippy are clean; they took 17.5 s and 6 s from a cold `target/`, and about 1 s warm.
  - `src/rt.rs`, public: `JoinSet`, `spawn_blocking` (inline on `wasm32`), `MaybeSend`,
    `rt::time::{Instant, sleep, sleep_until}`, `rt::clock::{Instant, SystemTime, UNIX_EPOCH}`.
  - Correction to ADR 0027: tokio keeps `macros` on `wasm32` as well, for the `select!` of ADR
    0026's job stop; without it the library did not build. That `select!` runs in a page is
    inferred.
  - Observed by building: getrandom 0.2 needs `js`; chrono, directories, zip, flate2, and rayon
    build. rayon, in a separate crate run under node, ran its sort, sum, collect, and flat map on
    one thread with correct results. Inferred from the source: rayon-core falls back to one thread
    when it cannot start one; `directories` gives no paths on `wasm32`; `std::fs` fails and
    `SystemTime::now()` and `std::process::id()` panic there, so the page runs without a file cache
    until P8-3 and P8-4. The request timeout is now set per request, since reqwest's browser client
    builder has none.
- [x] P8-2 Static data from text, extracted by a Cargo example (0027)
      Depends on: none. Areas: `src/static_data/`, a new `examples/extract_static_data.rs`,
      `README.md`. Model: Sonnet/medium.
      Acceptance: a public constructor from the text of `static_data.json` gives the same
      `StaticData` as `load`; a test extracts the in-memory archive of `sde.rs`'s tests and loads
      the result through that constructor. Not run against the real archive by an agent.
      Marks: none. Decision: none.
      `examples/extract_static_data.rs <out-dir>` downloads the archive, runs the existing
      extraction, and writes `static_data.json`, which the page fetches gzipped, about 0.4 MB.
  - `StaticData::from_text(&str) -> Result<StaticData, StaticDataError>`, through the same parse as
    `load`, refusing a damaged text (`Text`) or another layout version (`Version`); and
    `StaticData::extract_to(dir)`, which the example runs. 512 tests, 3 of them new.
  - Not run against the real archive. The 0.4 MB is the kept file of one user's data directory
    after `gzip -9`, 413,177 bytes, not the example's output.
  - Run against the real archive on 2026-12-06, into `web/data/`: 23 s in a release build,
    `static_data.json` of 2,565,585 bytes, 413,179 after `gzip -9`. `trunk serve --release` served
    the page and the file locally, both answering 200; not yet opened in a browser.
- [x] P8-3 The ESI cache behind a store trait (0016, 0027)
      Depends on: P8-1. Areas: `src/esi/cache.rs`, `src/esi/mod.rs`. Model: Opus/high.
      Acceptance: the existing cache tests pass unchanged through the file store; an in-memory store
      passes the same tests of reading, writing, ETag, `Last-Modified`, page count, pruning after 7
      days, and clearing.
      Marks: full CI. Decision: none.
  - `esi::cache::CacheStore` keeps bytes by key, with `read`, `write`, `prune(limit)`, and `clear`,
    as boxed futures, `Send` natively only. `Cache` does the gzip and the 7-day rule over it.
    `FileStore` (native only) keeps today's files; `MemoryStore` builds on both targets.
    `EsiConfig::cache_store` takes a store, in place of `cache_dir`, which is native only.
    `engine::blocking` is bounded by `rt::MaybeSend`, since on `wasm32` the client and the engine
    are not `Send`.
  - 525 tests, 12 new: 5 store-agnostic checks run against both stores, and 2 of the client over
    a given store. The existing file tests are unchanged but for an `.await` on `clear`.
  - Observed: `cargo check --lib --tests --target wasm32-unknown-unknown` fails in native-only test
    modules, so `wasm-bindgen-test` cannot build until those are gated (P8-4).
- [x] P8-4 The Cache API store (0016, 0027)
      Depends on: P8-3. Areas: a new `src/esi/browser_store.rs`, `Cargo.toml`. Model: Opus/medium.
      Acceptance: the store-agnostic tests of P8-3, run with `wasm-bindgen-test` in a browser or in
      Deno if the tools are there; otherwise P8-9 covers it, and the task says which.
      Marks: full CI; needs `wasm-bindgen-cli` installed by the user to run the tests. Decision:
      none.
  - `esi::CacheApiStore::open(name)` on `wasm32`: entries under
    `https://cache.invalid/eve_trader/esi?key=..`, the time of writing in an `x-written` response
    header, in milliseconds. `open` fails with `Unsupported` without the Cache API, outside a
    secure context, and with `Other` when the browser refuses; the page then falls back to
    `MemoryStore` (P8-7).
  - 535 tests, 4 new, native, of the entry URL and the time value. The 5 store-agnostic checks
    are built under `wasm-bindgen-test` against `CacheApiStore` and `MemoryStore`: 10 browser
    tests, compiled and clippy-clean, not run, since `wasm-bindgen-test-runner`, a browser, and a
    WebDriver are missing. Native-only test modules are gated off `wasm32`.
  - Not observed: that a read sees a whole write or none, which rests on the Cache API's
    specification of `put`; and how long `prune` takes, at one `match` per entry, over the
    1,600 or so entries of a wide scan.
- [x] P8-5 The view without crossterm and tokio's runtime (0027)
      Depends on: P8-1. Areas: a new `src/tui/keys.rs`, `src/tui/app.rs`, `src/tui/session.rs`,
      `src/tui/mod.rs`, `src/tui/` modules that name crossterm's types, `src/lib.rs`.
      Model: Opus/high.
      Acceptance: every existing test passes natively with no behaviour change; `tui` builds for
      `wasm32` without crossterm; the key types are crossterm's natively.
      Marks: full CI. Decision: none.
      `tui::keys` as in 0027. `Session` spawns through `src/rt.rs` rather than tokio's `Handle`.
      The terminal setup, the panic hook, and Ctrl-C stay native.
  - `tui::keys` re-exports crossterm's key types natively and defines them on `wasm32`.
    `rt::spawn` returns an `rt::Task` whose `abort` stops it at its next await: tokio natively,
    `spawn_local` raced with a stop signal on `wasm32`. `tui::clipboard::copy` is the clipboard's
    one call, with a stand-in on `wasm32` that says the clipboard is not available yet (P8-7). The
    terminal loop moved unchanged to `src/tui/terminal.rs`, native only. ratatui builds for
    `wasm32` with no features; crossterm is not in that build, by `cargo tree`.
  - 519 tests by themselves, 6 new, of the spawn and the stop; 531 with P8-3. The stop in a page is
    not observed.
  - On `wasm32` `tui` allows dead code until P8-6's loop uses it: 114 warnings without.
  - Correction at integration: P8-3 and P8-5 each built for `wasm32`, and together did not, since
    the rows of `src/tui/row.rs` were made by rayon over an engine that is not `Sync` there after
    P8-3. They are made one after another on `wasm32`.
- [x] P8-6 The page: a `web/` crate and Ratzilla's loop (0027)
      Depends on: P8-2, P8-5. Areas: a new `web/` workspace crate (`Cargo.toml`, `index.html`, its
      entry point), `Cargo.toml` (workspace), `src/tui/mod.rs`. Model: Opus/high.
      Acceptance: a native test maps every key the view's help lists through the layer from
      Ratzilla's key events; the render tests pass unchanged; `trunk build` in `web/` writes a site
      that loads the static data, with an in-memory cache store until P8-4.
      Marks: full CI. Decision: none; updates 0027 if WebGL2 cannot be used.
      The page fetches `static_data.json`, builds the engine with the browser store, and runs the
      loop on Ratzilla's key callback and draw loop, with WebGL2.
  - `tui::web::View` (library, `wasm32`) and the `web/` crate, `eve_trader_web`, a workspace member
    outside the default members. Keys come from a window `keydown` listener, which can stop the
    browser's own action, rather than Ratzilla's callback, which listens on the focused canvas
    only, as eve_lpstore found. The page fetches `data/static_data.json` relative to its address.
    `rt::process_id` gives 0 on `wasm32`, where `std::process::id()` panics.
  - 539 tests, 4 new, of the key layer against every key in the help. Release site by `trunk`:
    wasm 3,073,864 bytes, 1,771,406 after `gzip -9` as measured by the task; JS 65,777 and 11,243.
  - Correction to the brief: trunk 0.22.2's `--offline` looks for its tools on `PATH` only, not in
    its cache. Without `--offline` trunk uses its cache and downloaded nothing.
    `wasm-bindgen` is pinned to 0.2.129, the version trunk has cached, and at integration
    `wasm-bindgen-test` to 0.3.79, the release that goes with it.
  - The web crate turns on ratatui's `std`, since Ratzilla's `layout-cache` needs it on `wasm32`
    (the release link failed without it).
  - Observed under node, in a throwaway build of the library, not in a browser: the clock,
    `process_id`, a failed save of the settings as an error, the items of interest kept in memory,
    `View::new`, drawing, and keys, without a panic. Not covered: WebGL2, the listener, the fetch,
    and a job on `spawn_local`. Inferred: a resized window keeps the canvas's first size.
  - Correction at integration: the view's test helpers and the key tests are gated off `wasm32`,
    where the runner does not run `#[test]`; with P8-4's gating, the helpers were unused there.
  - Correction on 2026-12-06: this entry was written at integration and not saved to the file, so
    P8-6 stayed unchecked until the review of the run found it.
- [x] P8-7 Saved files and the clipboard in the browser (0021, 0023, 0025, 0027)
      Depends on: P8-6. Areas: `src/saved.rs`, `src/interest.rs`, `src/names.rs`, `src/tui/order.rs`,
      `src/tui/station.rs`, `src/tui/app.rs`. Model: Sonnet/medium.
      Acceptance: round trips of the settings, the items of interest, and the station names against
      an in-memory stand-in for `localStorage`; the text sent by `c` and `C` in the list and `c` in
      the order window is the same as natively, to the byte.
      Marks: none. Decision: none; updates 0023 and 0025 for the browser.
      The three files go to `localStorage` under the same names. OSC 52 becomes
      `navigator.clipboard.writeText`, from the key press. The window's text stays "sent to the
      clipboard", which the browser may also refuse.
  - `text_store::TextStore` (`get` and `set` by name): files natively, as before, `LocalStorage` on
    `wasm32`, and `MemoryTextStore` with a quota for tests. `saved`, `interest`, and `names` load
    from a store; `Engine::with_store` and `Session::with_store` take one. The page opens
    `LocalStorage` and `CacheApiStore::open("eve_trader_esi")`, each falling back to memory with a
    line in the log, and prunes the response cache once after the first draw.
  - The clipboard in the page: `writeText` called from the key press through `js_sys::Reflect`,
    since web-sys has `Clipboard` only behind `web_sys_unstable_apis`. The message says "Sent ... to
    the clipboard; the browser may refuse it" at once, and a later refusal replaces it in red in the
    next frame. The text is the same as natively, held by a test that decodes the OSC 52 payload.
  - 556 tests by themselves, 17 new; 558 with P8-8. ADRs 0023 and 0025 have a section on the
    browser.
  - At integration with P8-8: where no settings are kept, or none usable, the page opens on
    `Settings::page_default`. Inferred: settings saved equal to the native defaults open on the
    page's default too.
  - For P8-9: settings kept across a reload; `settings.json`, `interest.json`, and
    `station_names.json` in `localStorage`; the cache `eve_trader_esi`; the fallback lines in a
    private window; the late refusal of the clipboard.
- [x] P8-8 The demo's opening form and what a scan costs (0027)
      Depends on: P8-6. Areas: `web/`, `src/tui/form.rs`, `src/saved.rs`. Model: Sonnet/medium.
      Acceptance: with nothing saved, the web build's form is The Forge to Domain, and the native
      form is unchanged; the page's text beside the view states what the first visit fetches and,
      as measured in phase 2, what a scan of any to any costs: 1,617 pages, 3,255 tokens, 375 MB
      of JSON.
      Marks: none. Decision: none.
  - `Settings::page_default(statics)`: The Forge to Domain and, chosen by the user on 2026-12-06,
    a hold of 60k, so Enter on the opening form scans; the native defaults where the static data
    lacks either place. The text beside the view says what the first visit loads and the
    any-to-any figures of phase 2, with no links.
  - The page has no quit (user, 2026-12-05): `keys::page_action` drops Ctrl-C, which stays the
    browser's, and turns a quit into nothing, in every state of the view, not only the opening
    form, since the help and footer no longer name it there. Esc still stops a job and closes the
    form. In the list, `q` still clears the status line before its quit is dropped.
  - 541 tests, 2 new. The site after `gzip -9`: wasm 1,768,966 bytes, JS 11,240, HTML 1,385, so
    about 1.78 MB, against "about 1.8 MB" in the page's text. The 0.4 MB of static data is not
    measured from the example's output.
- [x] Review of P8-1 to P8-8 across tasks, on 2026-12-06, by a reader of the whole diff
  - Fixed: a panic left the page's last frame with no message; it now shows a banner with the panic
    and says a reload starts the page again. The fallback notes of the stores were in the log only,
    which the opening form cannot open; they are now in the form's note as well. The static data
    fetch had no limit; it ends after 60 s, the body included. The page's help and footer were
    chosen by `cfg`, so no test reached them; `ui::IN_PAGE` now chooses them, and tests hold both.
    561 tests, 3 new. Not observed in a browser: the banner, the time limit, and the notes at
    80x24, where about 6 rows are left for them.
  - Fixed: in the page, a stopped job, or one stopped by the check of ADR 0026, left its book and
    page tasks running, spending the visitor's tokens and holding the client's turns, since the
    `wasm32` `JoinSet` started its tasks with no way to stop them. It now stops every task it has
    not joined when it is dropped, in cascade through the sets of those tasks. Read in reqwest
    0.12.28's source: dropping a fetch aborts it. 4 new tests, native, on a `LocalSet`.
  - Fixed: the page's ESI requests could be answered from the browser's HTTP cache, with an old
    `X-Ratelimit-Used` counted as spent; they now use the fetch cache mode `no-store`. 565 tests
    with both fixes. Not observed in a browser: that a stop ends the fetches and frees the turns.
  - Documents brought in line: the profile's check time, measured on 2026-12-06 at 10 s warm and
    89 s from an empty `target/`, 565 tests; ADRs 0021, 0026, and 0027 for the page; the README's
    secure context, which only the Cache API needs, and `X-User-Agent`; and what of the browser's
    behaviour the README takes from documentation rather than observation.
- [x] P8-9 The demo checked in a browser (0027)
      Depends on: P8-4, P8-7, P8-8. Areas: `TODO.md` (the orchestrator records it). Model: n/a.
      Acceptance: the checks under Marks, with what was seen recorded here.
      Marks: user-run, in a desktop browser on the built page: the box drawing and the flags, every
      key in the help, a scan of the default, `u` and `r`, a reload served from the cache with
      revalidation, `c`, `C`, and `e` then `c` pasted into the game, the station names, the peak
      memory and the time of the default scan, and the CORS item under *To verify against ESI*.
      Decision: none.
  - Reported by the user on 2026-12-06, at a local `trunk serve --release` of the tree before this
    record, with the extracted static data: the page works, and a scan ran. Inferred from that:
    ESI's CORS rules let the page send `X-User-Agent` and read the page count, since a scan needs
    both. Not reported: the keys, `u`, `r`, a reload from the cache, the clipboard, the station
    names (the one `POST`), the peak memory, and a request with `If-None-Match`.
  - Checked with what was seen, chosen by the user on 2026-12-06. What was not reported stays
    unverified, and the README's *Unverified* list is to name it (P8-11).
- [x] P8-10 The Pages workflow (0027)
      Depends on: P8-2, P8-6. Areas: a new `.github/workflows/pages.yml`. Model: Sonnet/medium.
      Acceptance: the workflow parses; its build steps run locally as written and give the site;
      a run on a branch builds without deploying.
      Marks: security review; needs the repository published and GitHub Pages enabled, both by
      the user. Decision: none.
      Builds with `trunk`, runs the extraction example, and deploys on a push to `master`, with only
      the permissions the deploy job needs.
  - Written on 2026-12-06 as `.github/workflows/pages.yml`: it builds on a push to any branch and
    deploys on a push to `master` only (`if: github.ref == 'refs/heads/master'`, checked by
    reading); only the deploy job has `pages: write` and `id-token: write`. trunk 0.22.2 and
    wasm-bindgen-cli at the `Cargo.lock` version (0.2.129) come from `cargo install --locked`,
    wasm-opt version_131 from its tarball, checked by SHA-256; actions are pinned by commit. The
    base path is `--public-url /<repository name>/`, and the page joins `data/static_data.json`
    onto its own address: served locally under `/eve_trader/`, the page, JS, wasm and data answered
    200 and `/data/static_data.json` 404. The build steps ran locally as written, except the
    extraction, which ran under P8-2 and whose file was reused: `trunk build --release --locked
    --offline --public-url /eve_trader/`, 24 s cold, giving `index.html` 2,909 bytes, the JS
    71,001, the wasm 3,078,741 (1,775,975 with `gzip -9`), and the data 2,565,585. Checked with a
    YAML parse in Python and a reading, since `actionlint` is not installed. Not yet seen: a run on
    GitHub, on a branch or on `master`.
  - Repository settings, set by the orchestrator with `gh api` on 2026-12-06 and read back: Pages
    with GitHub Actions as its source, and the `github-pages` environment, which GitHub created,
    allowing deployments from `master` only.
  - Security review of the workflow on 2026-12-06, reviewer on Fable at `high`: no high findings.
    Fixed in two commits:
    - M1: the `github-pages` environment's branch rule is the one control a pushed branch cannot
      change; README and ADR 0027 name it and Pages' source as required settings (set as above).
    - L1: the workflow-level concurrency cancelled a running `master` deploy on a newer push; now
      `cancel-in-progress` holds off `master` only, and the deploy job keeps its group.
    - L2: `defaults: run: shell: bash`, so steps run with `pipefail`.
    - L3: `timeout-minutes` 45 for the build and 10 for the deploy. A step after the extraction
      fails when `static_data.json` is outside 1,000,000 to 16,000,000 bytes, is not JSON, or has
      fewer than 50 regions, 4,000 systems, 7,000 gates, 2,500 stations, or 10,000 types; the file
      of 2026-12-06 has 2,565,585 bytes, 114, 8,490, 13,982, 5,211, and 27,515. Run locally on that
      file (passes) and on a truncated, a shorter, and a 9,000-type copy (each fails).
    - L3, code: the archive download is HTTPS only, redirects included (read in reqwest 0.12.28's
      source, not tested); connect timeout 30 s; a stall timeout of 60 s and no total limit; at
      most 512 MiB of archive, by `Content-Length` and counted; 1 GiB per file unpacked, by the
      archive's directory and counted; 16 MiB per line, a bound not measured against the archive.
      The errors name what was over. The download is built natively only. 8 tests, 573 in all;
      mutations disabling `https_only` and stretching the stall timeout were each caught.
    - L4: checked by the orchestrator on 2026-12-06: the pins of checkout v7.0.1, rust-cache
      v2.9.3, upload-pages-artifact v5.0.0 and deploy-pages v5.0.1 are their tags' commits,
      rust-toolchain's is the head of its `stable` branch, and the binaryen version_131 tarball
      matched the workflow's SHA-256.
    - I2: binaryen is fetched with `curl --proto '=https' --tlsv1.2 --retry 3`.
    - I8: the profile's threat model covers forks, other branches, and the deployed page.
    - Not fixed: I1 the floating runner image and toolchain, I3 repository Actions settings, I4
      the cache's small benefit, I5 the breadth of `~/Library/Application$` in `.betterleaks.toml`,
      I6 no Content-Security-Policy, I7 pull requests from forks, which are not built.
    - Unverified until a run on GitHub: the concurrency, the timeouts, and the branch rule's
      refusal, taken from GitHub's documentation.
  - Run on GitHub on 2026-12-06. Run 47672005484, `master` at `a6e77b6`: the build took 11 min 12 s
    and the deploy 11 s, both succeeded; the extraction on the runner wrote 2,565,585 bytes and the
    data check passed with the counts above. Run 47673401340, the branch `check-branch-build` at
    `decd9be`, pushed for this check and deleted after it: the build succeeded in 8 min 4 s and the
    deploy job was skipped; the repository's only deployment is that of `master`. Fetched over
    HTTPS after the deploy: the page, the script (71,001 bytes), the wasm (3,088,902), and the data
    answered 200, and `/eve_trader` redirected with 301 to `/eve_trader/`. Still unverified: the
    concurrency, the timeouts, and the branch rule's refusal, which the branch run did not reach.
- [x] P8-11 The README's demo link (0027)
      Depends on: P8-9, P8-10. Areas: `README.md`. Model: Sonnet/medium.
      Acceptance: the README's first paragraph links the Pages URL as **demo**; the README says how
      to build the page and what it fetches; the browser's open items are under *Unverified*; the
      README tests pass; the link opens the deployed page.
      Marks: exit; needs the Pages URL from the user. Decision: none.
  - Written on 2026-12-06: the README's first paragraph links
    https://colsen665.github.io/eve_trader/ as **demo**, the address GitHub gave when Pages was
    enabled, with what the first visit fetches and that the token budget is the visitor's own.
    *The page* says how to build the page and what it fetches; *Unverified* names the P8-9 items
    not reported, the CORS and `no-store` items, and the deployed demo. README tests pass. Not yet
    seen: the link opening the deployed page.
  - Reported by the user on 2026-12-06: the README's **demo** link on GitHub opened the deployed
    page, and a scan ran there.

### Phase 9: Both ways

Chosen by the user on 2026-12-06: `b` sets From and To to the selected deal's two systems, each way,
so the trip back shows beside the trip there (0028). Tasks follow `docs/orchestration.md`.

- [x] P9-1 Lists of places in From and To (0028, 0007)
      Depends on: none. Areas: `src/market/query.rs` (`Place`, `Query`, `Ends`), `src/options.rs`,
      `src/cli.rs` (the option table and `--help`), the filters form's hints, `README.md` (options,
      the form), ADR 0028 if the design moves. Model: Opus/high.
      Acceptance: tests for reading a list (names, `region:` and `system:`, `any` in a list,
      spaces, one place as before, an empty place, a mistake that names the place), for `Ends`
      with a list at each end (the union of places, the systems and regions the plan fetches), and
      for options read from the command line and from saved text; the README and `--help` tests
      pass; the Quick CI row.
      Marks: full CI. Decision: may need one, 0028 pre-assigned.
      From and To each take a list separated by commas; a system passes an end when any place of
      its list holds it. `Query` is `Copy` today and is copied through the engine and the view: keep
      the change to the type small, and say in the report how a list is held and why.
      Done 2026-12-06. A list is held as `Places(Vec<Place>)` in `src/market/query.rs`, sorted,
      without repeats, and `any` alone when it holds `any`, so the same places in another order are
      the same query and the form answers them from memory. `Query` and `Options` are no longer
      `Copy`; about 9 clones were added outside the tests, none of them in the search's loops
      (observed from the call sites, not measured). A fixed-length `Copy` list was not chosen, since
      it would cap a list that ADR 0028 does not cap. `Place::text` writes a place so that
      `Place::parse` reads it back, with `system:` or `region:` where the name is also the other's;
      P9-2 uses it. The rule for a name that is both is in one helper (`by_name`), and only
      `Places::parse` decides what a blank means, both from the review. Quick CI row: 580 tests,
      7 of them added, 18 s warm in the task's worktree. The page built with `trunk` and was not
      opened. Observed in the local static data: no region or system name has a comma, so a name
      with one is not provided for. Not seen in a live view or the page (P9-3).
- [x] P9-2 `b` for both ways (0028)
      Depends on: P9-1. Areas: `src/tui/app.rs` (keys), `src/tui/session.rs` (the action and the
      scan), `src/tui/ui/popups.rs` (help), the footer, `README.md` (keys). Model: Sonnet/medium.
      Acceptance: view tests that `b` sets From to `Y, X` and To to `X, Y` from the selected deal
      and scans from the cache; that `b` again restores the earlier From and To; that `b` after
      another change of the filters starts from the selected deal; that `b` is refused during a
      search, a re-check, or `i`, and does nothing with no deal selected; that a system named as a
      region is written with `system:`; that the help and the footer list `b`, in the page too; the
      Quick CI row.
      Marks: full CI. Decision: none (0028).
      Done 2026-12-06. `Action::Both` in `src/tui/app.rs`; the session keeps what `b` set and
      replaced (`BothWays` in `src/tui/session.rs`), for the session only. `b` again restores
      while the From and To text is what `b` wrote; only a change of From or To ends that, chosen
      by the user on 2026-12-06 and written into ADR 0028. The form and `b` share `prepare` (read,
      plan) and `proceed` (save, then memory or a scan from the cache). The footer drops `F flags`
      to fit `b both` in 80 columns, chosen by the user; the help and the README keep `F`.
      Observed in a session test: the scan after `b` asked only for the two books not already
      cached. Quick CI row: 588 tests, 8 of them added, 22 s warm in the task's worktree. The page
      built with `trunk` before the review fixes and not after; it was not opened. Not seen in a
      live view or the page (P9-3).
      Review across P9-1 and P9-2, 2026-12-06, read-only on Opus: no defect where the lists, `Ends`
      and the search meet. Fixed after it in "Keep b's places until the scan answers", each
      chosen by the user: what `b` remembers becomes current only when the scan's results arrive,
      so a stopped or failed scan after `b` again no longer loses the earlier From and To; the
      settings are saved when a scan's results arrive rather than before it, for the form as well
      as `b` (a stopped or failed scan used to leave the saved file holding places the screen did
      not show, since before this phase); `b` restores with no deal selected; ADR 0028 now gives
      the order the code has (From `Y, X`, To `X, Y`, X the source). A failed scan after `b` is
      tested only through the form, since the test's books were all cached. Quick CI row: 591
      tests. The page built with `trunk` after this fix; it was not opened.
      Mutations of the phase's new code, 2026-12-06, run by an agent on Sonnet at its usual effort
      (high): 80 that compiled, in the lists of places, `Ends::find`, the options, `b`'s state, its
      restore, what is pending until a scan answers, saving, the key, the help and both footers.
      65 were caught at once. 11 survived as real gaps and are now each caught by a failing test,
      added in "Test the places b and the lists keep and say" (598 tests): the quoted text of an
      empty place, `holds` with `||`, the complaint for a system with no name (inferred
      unreachable in a real run, since the deal's systems come from the same static data), the
      first mistake after `b` and its text, `b` answered from memory keeping its state and saving,
      a form with nothing in memory still saving and saying so, a stop clearing what was pending,
      and `b both` in the page's footer. 4 survived as equivalent: an item trimmed twice, and
      `Failed`, `Unavailable` and a `Found` that leave what is pending in place, since every job
      starts through `start`, which clears it (inferred from the code). One did not compile as
      first written and was counted once rewritten.
- [x] P9-3 Both ways in a live view (0028)
      Depends on: P9-2. Areas: `TODO.md` (the orchestrator records it). Model: n/a.
      Acceptance: what was seen, recorded here.
      Marks: exit; user-run, in the terminal view and in the page: `b` on a deal, the list with both
      trips, `b` again restoring the filters, and the tokens the scan cost. Decision: none.
      Seen by the user on 2026-12-06 in the terminal view, with the release build of 8e14f18: `b`
      on a deal listed trips both ways, with Amarr and Jita at a 60,000 m3 hold, and few routes
      paid both ways; `b` again restored the earlier From and To; a change of the hold's size
      between the two presses, then `b`, also restored them, as ADR 0028 says. The scan after `b`
      on Jita to Amarr, at the 60,000 m3 hold, showed about 600 pages; its log line, named as that
      scan by the user, says 1,219 tokens by ESI's count over 611 responses. Inferred from the
      README's 2 tokens for a body and 1 for an unchanged page: 608 bodies and 3 unchanged, so the
      cached books had expired and nearly every page was fetched again, about a tenth of the
      12,000 tokens a window measured on 2026-11-30. Scans whose log line says 0 tokens over 0
      responses were answered from the cache; which presses they were is not recorded. The count is
      in the log (`w`), not on screen. The screen after that `b`, pasted by the user: From
      `Amarr, Jita` and To `Jita, Amarr`, the other filters as before (end security, route 0.1,
      60k m3, min profit 1M, accounting 5, the bid filter), "2 deals of 3 pairs": Jita to Amarr,
      95.4M profit at 8.67M per jump, and Amarr to Jita, 22.3M at 2.02M per jump, each 11 jumps
      through Ahbazon at 0.4. No deal within one system was listed; inferred, not checked, that the
      third pair had none above the 1M minimum. In the page, seen by the user on 2026-12-06: `b`
      listed both trips once the bid filters (`v`) were eased, `b` again restored From and To,
      and the footer and the help list `b`. Which build of the page was used is not recorded.

### Phase 10: NPC buy orders left out

Chosen by the user on 2026-12-08: NPC buy orders are left out by default, entirely, and
`--include-npc-orders` brings them back, once how NPC orders are identified has been checked (0029).
Tasks follow `docs/orchestration.md`.

- [x] P10-1 Order durations in `--scan-stats` (0029, 0020)
      Depends on: none. Areas: `src/main.rs` (where `--scan-stats` prints), `src/market/`
      (counting over the snapshot), `README.md` (`--scan-stats`). Model: Sonnet/medium.
      Acceptance: a test on a hand-built snapshot for each count below; the Quick CI row.
      Marks: none. Decision: none.
      `--scan-stats` adds, for buy and sell orders apart, the number of orders by duration (each
      value seen, with 90 and under summed), by location (NPC station or structure), and how many of
      those over 90 days were partly filled (`volume_remain` below `volume_total`). Up to 5 order
      IDs per duration over 90, with their type and station, are printed for P10-2 to look up in
      game. Nothing is filtered yet.
      Done 2026-12-08. Counted in `src/market/durations.rs` over the books as downloaded, before
      structure orders are left out, by the side each order states. Each sample is the order
      itself, printed with its ID, type, station (a name only where an earlier run fetched it),
      price, units left, whether partly filled, the range for buy orders, and the day issued, since
      the client finds an order by price and quantity, not by ID. Up to 5 orders of exactly 90 days
      at NPC stations are also listed per side, for P10-2. The split uses `is_long_lived`, whose
      limit `LONGEST_PLAYER_ORDER` is now public. `MarketOrder` gained `partly_filled`, worked out
      on reading (`#[serde(from = "RawOrder")]`) rather than keeping `volume_total`: 56 bytes a
      record with it, 64 with `volume_total` (measured by the agent); the 56 before the change is
      inferred from the layout. So the total volume is not printed. Quick CI row: 608 tests, 10 of
      them added. Reviews: `/simplify`'s findings acted on (one rule for 90 days, one map per
      duration, counts derived, grouped digits); `/code-review low` returned nothing after about 4
      s and one tool call, so its result is not counted (harness suspected), and a read-only
      reviewer on Sonnet/medium took its place by the user's choice of 2026-12-08: no findings. No
      live scan was run.
- [x] P10-2 How NPC orders are identified (0029)
      Depends on: P10-1. Areas: `TODO.md` (the orchestrator records it), ADR 0029 if the rule moves.
      Model: n/a.
      Acceptance: the counts and what was seen in game, recorded here and under *To verify in game*.
      Marks: user-run, a scan of at least The Forge with `--scan-stats`, and in game the issuer of
      a few of the listed orders over 90 days and of a few at 90 days. Decision: may need one, 0029
      updated.
      If a duration over 90 days holds player orders, or NPC orders appear at 90 days or less, the
      rule changes before P10-3 and the change is put to the user in a dialog.
      Done 2026-12-08. Run by the user with the release build of 38234a1: `--scan-stats --from
      "The Forge" --to "The Forge"`, 419 pages, 838 tokens. Observed: only two durations, 90 days
      or fewer and 365 days. 26,322 sell and 3,010 buy orders last 365 days, the same counts as on
      2026-12-01; all at NPC stations, none partly filled; the 365-day buy orders sampled were
      issued that day. Of the rest, 256,515 sell and 132,871 buy orders. In game, by the user: a
      365-day buy order (Soil, Jita IV - Moon 6 - Hyasyoda Corporation Refinery) and a 365-day sell
      order (Small Remote Shield Booster I Blueprint, Jita IV - Moon 6 - Ytiri Storage) were issued
      by NPC corporations; a 90-day sell order (Osprey Navy Issue, Jita 4-4) and a 90-day buy
      order (Gravimetric ECM I, Niyabainen VIII - Moon 16) by players.
      The static data export of 2026-12-07 has `corporationTrades` in `npcCorporations.jsonl`, a
      type ID and a number, for 184 of 283 corporations; it is not extracted by this program.
      Matched against the cached Forge books (420,754 orders, against 418,718 printed by the scan;
      the difference is not explained): every 365-day order is at a station whose owner lists its
      type, every sell with a positive number and every buy with a negative one. In game, by the
      user: Hyasyoda Corporation's Market Activity lists Soil under demand (its number −0.54) and
      Ytiri's lists the blueprint under supply (+0.25), so a positive number is supply and a
      negative one demand. 596 buy and 1,706 sell orders of 90 days or fewer are also of types their
      station's owner trades, so the list confirms an NPC order and does not find one by itself.
      Order IDs of 365-day orders run from 911,203,230 to 7,487,406,294; a low block seen in the
      samples is not a rule. Also observed: The Forge's region orders held no sell order in a
      structure and 32,868 buy orders in structures; why there are no sell orders is not known.
- [x] P10-5 Corporations' trades in the static data (0029, 0018)
      Depends on: P10-2. Areas: `src/static_data/` (`sde.rs` reads `npcCorporations.jsonl` and the
      owner of each station in `npcStations.jsonl`; `file.rs` and its `VERSION`; `mod.rs` a lookup),
      `examples/extract_static_data.rs` if it needs a change, `README.md` (*Files*, what the static
      data holds, its size). Model: Sonnet/high.
      Acceptance: tests that the archive of `sde.rs`'s tests with corporations and stations gives
      each station's owner and each corporation's trades with their sign; that a type is supply or
      demand of a station's owner, or neither, for a station whose owner has no trades, and for a
      structure; that a kept file of the old version is refused, so the export is downloaded again;
      that the extracted file's size is measured and reported; the Quick CI row.
      Marks: full CI. Decision: none (0029).
      Added on 2026-12-08 after P10-2, when the user chose the rule of over 90 days and in the
      owner's trades. Keep only the sign or the number per type, whichever is smaller in the kept
      file, and say which. A lookup such as `StaticData::trade(station, type) -> Option<Trade>`
      (supply or demand) for P10-3. Not run against the real archive by an agent; the user's next
      start downloads it.
      Done 2026-12-08. The kept static data (version 3) holds each NPC station's owner and, per
      corporation with trades, two sorted lists of type IDs, supply and demand; only the sign is
      kept, the number is not. `StaticData::trades_as_npc(station, type_id, buy)` says whether the
      owner lists the type as demand for a buy order or supply for a sell order; static data does not
      know `MarketOrder`, so P10-3 combines it with the duration. A kept version-2 file fails to
      parse and is downloaded again at start (read in `src/main.rs`, tested); the page refuses it
      too. Counted by the orchestrator in the export of 2026-12-07: 17,874 trade entries, 2,866
      demand, none zero, no type twice in one corporation; all 5,211 stations name an owner (186
      owners). The real file's growth is estimated from those counts at about 150 KB on 2.6 MB,
      not measured. The deploy workflow's check gains a floor of 60 corporations with trades (ADR
      0027 updated). Quick CI row on the task's branch: 688 tests and the example's 4. Reviews:
      read-only correctness on Sonnet/medium: none; `/simplify`'s findings acted on (one lookup
      with the side, one station map, sorted lists for about 75 KB instead of a map of about 420 KB
      by the reviewer's estimate).
- [x] P10-3 `--include-npc-orders` (0029, 0020)
      Depends on: P10-2, P10-5. Areas: `src/esi/markets.rs` (`is_long_lived` or its successor),
      `src/market/durations.rs` and `src/main.rs` (`--scan-stats`),
      `src/deals/steady.rs`, `src/deals/search.rs`, `src/options.rs`, `src/cli.rs` (the option
      table and `--help`), `src/saved.rs`, the filters form, `README.md` (options, the form,
      *Unverified*), ADR 0020 (what holds only with the flag). Model: Sonnet/high.
      Acceptance: search tests that an NPC bid is not sold to and is not counted by `--min-bids`,
      `--min-volume`, `--max-spread` or `--min-imbalance` without the flag, and is with it, as ADR
      0020 has it; that an NPC sell order is bought from either way; that a long-lived order
      outside its owner's trades counts as a player's; option tests from the command
      line, the form and saved text, and a saved file without the key keeping the default; that a
      change of the flag searches memory and does not scan; the README and `--help` tests; the Quick
      CI row; mutations of the new code, each caught by a failing test, recorded here.
      Marks: full CI. Decision: none (0029).
      The NPC buy orders are taken out where the search reads a book, not when the snapshot is
      built, so the flag can change without a scan. An NPC order is one lasting over 90 days whose
      type its station's owner lists as demand (buy) or supply (sell), through P10-5's lookup; the
      rule replaces `is_long_lived` wherever the program takes an order to be an NPC's, ADR 0020's
      filters included (chosen by the user on 2026-12-08, the rest plan). `--scan-stats` counts the
      long-lived orders outside their owner's list, so the check can be run again.
      Done 2026-12-08. Each order is classified once, in `Snapshot::admit` (`MarketOrder.npc`, set
      by `is_npc_on(statics, side)` from the book's side; the record stays 56 bytes); the search
      only reads it. `Index::new` builds the usable buy list once per kind through
      `Params::sells_to`, and the best-bid bound, `wanted`, the `1` flag's count and `items()` read
      only that list. `steady.rs` reads `npc` in place of `is_long_lived`, which stays for the
      duration split of `--scan-stats`. The flag is `--include-npc-orders`, saved as
      `include-npc-orders` (off where the file lacks it), on the display form (`v`) as "NPC buy
      orders"; a change searches in memory with no request (session test). Chosen by the user on
      2026-12-08: the flag on `v`, not the filters form (it is applied to the orders in memory, as
      the bid filters are); NPC buy orders, when left out, not counted for the `1` flag; and the
      re-check's "Left out by" notice names them (`NPC buy orders left out (v)`, alone or joined
      with the flags and bid filters), counted from the books in memory with no request (one extra
      fill when only the NPC exclusion applies). `--scan-stats` prints per side the orders over 90
      days in NPC stations outside their owner's trades. Correction, in the agent's first report:
      the randomized tax oracles were said to leave NPC bids out in a quarter of the rounds; they
      always let them in. Fixed; they now do. Quick CI row on the task's branch: 710 tests and the
      example's 4; `trunk build` (dev, empty `web/data`) passed. Mutations: 26 of the first version
      caught; 23 after the review fixes caught (a test-input mutant of `random_params` survives,
      since the oracles apply the same `sells_to`); 17 of the notice, 16 caught, one equivalent
      survivor (trying a cause that does not apply). Reviews: read-only correctness on
      Sonnet/medium: none; `/simplify`'s findings acted on (one usable list in `Index::new`, the
      side from the book, shared test worlds and helpers). The notice was added after both reviews
      and is left to the cross-task review. ADRs 0020 and 0029 and `docs/design/order-matching.md`
      updated.
- [x] P10-4 NPC buy orders in a live view (0029)
      Depends on: P10-3. Areas: `TODO.md` (the orchestrator records it). Model: n/a.
      Acceptance: what was seen, recorded here.
      Marks: exit; user-run, in the terminal view and the page: the list without and with the flag
      in the form, and a deal that changed between the two. Decision: none.
      Done 2026-12-08, run by the user on a release build of `c11a629`. The first start downloaded
      the static data again (version 3): 2,712,775 bytes, 147,193 (5.7%) more than version 2's
      2,565,582, against the estimate of about 150 KB; 427,752 bytes gzipped at level 9; 184
      corporations with 17,874 trade entries, and all 5,211 stations with an owner (measured by the
      orchestrator on the written file). `--scan-stats --from "The Forge" --to "The Forge"`: 26,322
      sell and 3,010 buy orders over 90 days, all at NPC stations, none partly filled, and 0 on
      either side outside their owner's trades, so the rule of P10-2 held on a second scan. The
      view: reported by the user as working ("P10-4 works") after the list was compared without
      and with "NPC buy orders" on `v`; which deal changed, and whether the page was tried, was not
      said, so the page's form is unverified here.

### Phase 11: Contracts as a source

Chosen by the user on 2026-12-08: public item-exchange contracts are bought whole and their items
sold to buy orders; items no buy order takes are valued at 0; only the items that pay are carried,
and the details show every item, with the volume that pays and the total (0030). Tasks follow
`docs/orchestration.md`.

- [x] P11-1 Contract routes in the ESI client (0030, 0003, 0016)
      Depends on: none. Areas: a new `src/esi/contracts.rs`, `src/esi/mod.rs` (route keys),
      `src/esi/cache.rs`, `src/esi/test_server.rs` and `src/esi/test_market.rs`, a new
      `examples/count_contracts.rs`, `README.md` (*What it asks ESI for*). Model: Opus/high.
      Acceptance: tests against the local test server for a region's contract pages, a contract's
      items, a 204 or 404 for an expired contract taken as gone, the items kept in the cache until
      the contract's expiry and not asked for again, the route keys of both routes, and the tokens
      summed as for orders; the Quick CI row.
      Marks: full CI. Decision: none.
      Typed contracts and items, with the fields of ADR 0030's context. The example counts, for
      the regions named, the contract pages, contracts by type, item-exchange contracts not for a
      corporation, and the tokens the item requests for those would cost, and with `--items N`
      fetches the items of N of them and prints the response headers of one of each route. It runs
      against the test server in its test; against ESI only in P11-2.
      Done 2026-12-08. `src/esi/contracts.rs`: `Contract` and `ContractItem` with only the fields
      ADR 0030 uses, read leniently since they are recalled; `contract_items` gives `Listed` or
      `Gone` (a 204, 403 or 404), which is an answer and does not count towards the job stop of
      ADR 0026. A contract's items are kept until it expires, at most 90 days: the cache entry
      records `keep_until` beside ESI's own expiry, `--expire` and revalidation do not ask again
      before it, and the entry's write time is set to up to 7 days before it, so the prune by age
      keeps it without opening any file (natively the file's modification time, which can lie in
      the future; in the page the `x-written` header, compiled and not run). An items body that
      cannot be read is not kept. An empty body is an empty page on that path only; on every other
      route it is still a failed page, as a re-review found it had stopped being, now tested.
      Route keys gave each route its own rate-limit group entry without new code (tests pin it).
      `EsiConfig.on_response` lets the example see headers at no cost when unset.
      `format::printable` replaces control characters in what the example prints of ESI's text,
      and `src/tui/order.rs` uses it. `examples/count_contracts.rs` counts pages, contracts by type,
      open item exchanges and the tokens their items would cost, and with `--items N` fetches N
      and prints the headers of the first response of each route. Quick CI row on the task's
      branch: 652 tests plus 4 of the example, 18 of them added. Reviews: `/simplify`'s findings
      acted on (one stored fact for keeping, shared paging, `Watch`, shared parsers, fewer
      fields); read-only reviewers on Sonnet/medium in place of `/code-review`: terminal text
      from ESI not cleaned (fixed), empty order pages taken as complete (fixed). Not run against
      ESI. For P11-2, with `XDG_CACHE_HOME`, `XDG_DATA_HOME` and `XDG_CONFIG_HOME` set to a scratch
      directory and `--data-dir` naming the data directory that holds the static data:
      `cargo run --example count_contracts -- --data-dir <data dir> "The Forge" --items 20`, the
      same for `Domain` without `--items`, and for `all`.
- [x] P11-2 What contracts cost (0030)
      Depends on: P11-1. Areas: `TODO.md` (the orchestrator records it), ADR 0030 (the cost, the
      default of `--contracts`, the page size). Model: n/a.
      Acceptance: the counts and headers, recorded here and under *To verify against ESI*.
      Marks: user-run, `examples/count_contracts.rs` for The Forge, Domain, and every region, with
      `--items 20` for The Forge. Decision: may need one, 0030 updated.
      The results go to the user in a dialog: `--contracts` on or off by default, and which
      contracts are worth fetching items for.
      Done 2026-12-08, run by the user at about 18:58 UTC with the release build of 9c8adf1, in
      the order given above. Observed:
      - Every region: 114 regions, 154 pages, 48,505 contracts (47,652 item exchanges, 527
        auctions, 326 couriers), 36,268 item exchanges not for a corporation. The Forge 34 pages,
        33,570 contracts, 26,245 such item exchanges; Domain 4 pages, 3,010, 2,557; then Heimatar
        1,551 (626), Sinq Laison 1,400 (1,211), Providence 1,270 (371), Metropolis 1,045 (754),
        each on 2 pages; every other region on 1 page, 37 of them with no contract.
      - No response of either route had an `X-Ratelimit-*` header: 34 + 4 + 154 pages and 20 item
        lists, so the example counted 0 tokens. Domain's first page came from ESI's origin
        (`x-esi-cache-status: MISS`), the other first responses shown from its cache (`HIT`).
        `x-esi-error-limit-remain` was 100 throughout.
      - Pages: `Expires` 30 minutes after `Last-Modified` (18:45:30 to 19:15:30 in The Forge).
        Items: 1 hour (18:26:54 to 19:26:54). `x-pages` gives the page count.
      - The items of the first 20 of The Forge's item exchanges: 19 with one line and one unit, one
        with 3; 2 blueprint copies; none asking for items; prices from 3M to 550M ISK. The 20 were
        answered within the same second as the last page, by the `date` headers.
      Inferred: the routes are in no token-limited group; a page holds 1,000 contracts; the
      example's "would cost N tokens at 2 a request" is the README's plan for a page, not what ESI
      would count, which by these headers is 0. Not measured: how long thousands of item requests
      take, and how many contracts are issued per hour.
      Chosen by the user on 2026-12-08, written into ADR 0030: `--contracts` stays off by default
      until P11-5 measures the time of a scan with contracts; a scan fetches items for the
      contracts that pass ADR 0030's rules, at most a set number per scan, newest issued first, the
      rest in later scans. Correction to the question put to the user: it listed "nothing asked in
      return" among the rules that choose which contracts to fetch, but that is known only from the
      items, so such a contract is fetched and then left out; ADR 0030 now says so.
- [x] P11-3 Contracts in the search and the fill (0030, 0012, 0013, 0020)
      Depends on: P11-2. Areas: `src/market/` (contracts in the snapshot, by start location),
      `src/deals/search.rs`, `src/deals/fill.rs`, `src/deals/mod.rs` (`Line`, a contract lot),
      `src/deals/steady.rs`, `src/deals/flags.rs`, `src/engine.rs` (fetching items for contracts
      that could pay), ADR 0030, `README.md` (*How a haul is found*). Model: Opus/high.
      Acceptance: search tests that a contract whose items sell above its price is found, whole,
      and one that does not pay is not; that an item no bid takes, and a blueprint copy, count at
      0 and are left behind; that only the items that pay are carried, in order of sale value per
      m³, until the hold is full; that a contract is found when its viable volume (price plus
      `--min-profit`) fits the hold and not when only its total does; that the viable volume is the
      smallest in that order; that a contract over the budget is left out; that
      auctions, couriers, contracts for a corporation and contracts asking for items are left
      out; that a contract and market goods of the same type share the bids without selling a unit
      twice; that the bound of ADR 0012 still holds with contracts; that a scan asks for the
      items of at most the cap's number of contracts, newest issued first, that the next scan asks
      for the next ones and not again for those cached, and that a contract whose items are not
      known is not searched; the Quick CI row; mutations of the new code, each caught, recorded
      here.
      Marks: full CI. Decision: may need one, 0030 updated.
      The cap's number is the agent's to propose with the reason, from P11-2's counts; whether it
      is an option is put to the user with it.
      How a lot that cannot be split competes in the greedy fill is the open design question;
      the agent proposes it in its report with the reason, and the orchestrator puts it to the user
      before integration if it changes ADR 0013.
      Done 2026-12-08, on Opus at high effort. Contracts are reachable through `Query.contracts`,
      off by default, with no option yet (P11-4). New: `src/market/contracts.rs` (listing, the
      rules, newest first, items fetched 4 at a time, at most `ITEMS_PER_SCAN = 500`), contracts in
      the snapshot, `Lot` and `LotItem` in `Deal.lots`, and `Step::Contracts` and `ContractScan`
      in the engine. Chosen by the user on 2026-12-08, from the agent's proposals, and written into
      ADR 0013 and 0030: a contract's items are asks at no cost in the same fill as market goods, so
      they share the bids and the hold; each place is filled with market goods alone, then with
      each of at most 20 contracts (`MOST_LOTS`), and those that raise the profit are added by gain
      while it rises; each pays its own price plus `--min-profit` from its own sales after tax;
      the cap of 500 stays a constant until P11-5 has measured a scan.
      Reviews: `/code-review low` read about 800 of the diff's lines and stopped, so two read-only
      reviewers on Sonnet at their usual effort read the rest, one for `src/deals/`, one for the
      engine, market and client. Found, and fixed in the same commit with a test that failed
      before each fix, each chosen by the user: contracts were chosen by profit alone and a
      contract that broke `--min-roi` removed the whole deal, the market-only one included
      (confirmed by a run); a contract is now kept only while the deal meets every minimum, else
      the best set that does, down to market goods alone. At ESI's error limit, a 403 or 404 for
      items counted as a failure and was asked again; a 4xx other than 420 or 429 is now its own
      answer there, on every route, and the hold is still set. With contracts on, a budget above
      the last scan's is no longer answered from memory. A re-check (`r`) lists the source
      region's contracts again and reports a contract's change in profit, units or bids, or that
      it came or went. A page count over 10,000 (`MOST_PAGES`) is an error for that listing, for
      order books too, and page sums saturate. A contract whose item pages stop partway is gone
      and none of its pages is kept. Correction to a reviewer's finding: a contract at no price,
      whose return is endless, does not keep the early stop of ADR 0012 from firing; a test
      observed it fill 2 of 4 pairs; no code change. `/simplify` was run by the task's agent and its
      findings acted on, with the rest left for reasons given in its report.
      Mutations, by hand: 69 that compiled in the first pass, 48 caught at once, 12 survivors made
      caught by new tests, 9 equivalent or differing only on ties (a prefilter, three caps that
      only loosen the bound, `>` and `>=` at ties, a redundant `max`); then 38 on the review fixes,
      32 caught, 5 made caught, 1 equivalent; then 13 on the partway rule, 11 caught, 2
      equivalent, one of them a redundant guard since removed. Correction within the run: an
      engine test compared the order in which item requests arrived, which with 4 in flight is
      not fixed, and made 6 mutants of the first pass look caught; it now compares them sorted.
      Quick CI row on a8d1fdd, run by the orchestrator with `pipefail`: 846 library tests, 52 more
      than at b759449, plus 4 of the example, 25 s warm. Not run against ESI. Unverified: the time
      of a scan with contracts, and that contract IDs grow with time (the order of contracts with
      the same issue time). Inferred from the code, not checked in the view: a refresh of the items
      of interest (`i`) keeps no contracts, so a search with contracts after one scans again.
- [x] P11-4 Contracts in the view and the options (0030, 0023)
      Depends on: P11-3. Areas: `src/options.rs`, `src/cli.rs`, `src/saved.rs`, the filters form,
      `src/tui/ui/details.rs`, `src/tui/order.rs` (the export leaves contracts out and says so),
      `src/tui/row.rs`, `README.md` (options, the details, the export). Model: Sonnet/high.
      Acceptance: view tests that a deal with a contract names it in the details with its price,
      title, issuer (by ID, see below), expiry, and two volumes, what pays and the total; that its
      items are listed in order of sale value per m³, those needed for the viable volume in one
      colour, the other carried items in a second, and those left behind dimmed, items valued at 0
      among them; the same in the page's buffer; that `c` copies the market lines
      only and says a contract is left out; option tests from the command line, the form and saved
      text; the README and `--help` tests; the Quick CI row.
      Marks: full CI. Decision: none.
      From P11-3, also to show: the `--contracts` flag sets `Query.contracts`; the progress of
      `Step::Contracts`; the counts of `Loaded.contracts` (`ContractScan`: listed, kept, asked,
      failed, stopped, not asked, pages), so that a stopped item fetch is seen; a re-check's
      contract changes (`Checked.lots`) in the details. `Lot` gives the viable and total volume,
      and each `LotItem` whether it is carried and needed, already in the order to show.
      Done 2026-12-08, on Sonnet at high effort. `--contracts` is a flag in the option table after
      `--structures`, in the filters form after Structures (16 fields, so a preset holds 16), and
      in the saved settings; saved text and presets from before it leave it off or as it is. The
      details list each contract after the market goods: number, price, title, issuer, expiry,
      what pays and the total in m³, and its items in green (needed), cyan (other carried) and dark
      gray (left behind, items valued at 0 and blueprint copies among them), with the use in words
      too. The scan's progress names the item requests; the log, `--report` and the search's
      warnings give the contract scan's counts, a stopped item fetch included. A re-check shows a
      contract's changes. `c` copies market lines only and says how many contracts were left out.
      The footer is unchanged. The issuer is shown by ID, chosen by the user on 2026-12-08: a name
      would need a request per issuer and a store of other players' names; the acceptance above is
      amended to match.
      Reviews: two read-only reviewers on Sonnet at their usual effort, one for the view and the
      export, one for the rest, read the whole diff. Found and fixed in the same commit, each with
      a test that failed before the fix: `e` on a deal of contracts alone opened an empty window
      and `c` then sent an empty OSC 52, which clears most clipboards (confirmed by a run); now no
      window opens and says why, chosen by the user, and `c` never sends an empty sequence. The
      order window's title counted the contracts' prices as the order's cost. A title of wide
      characters overflowed the details at 80 columns (confirmed): the view's text helpers now
      measure, cut, wrap and pad by display width, through `unicode-width`, which ratatui already
      used at that version and is now a direct dependency; chosen by the user. `printable` passed
      the characters that reorder text (U+202E and the like); it now replaces U+200E-200F,
      U+202A-202E, U+2066-2069 and U+061C in every text it cleans, chosen by the user. A re-check
      counted no contract items. The contract scan's log line counted contracts never asked as both
      asked and waiting, and a stop's warning left out the failed ones. ADR 0033 said 15 fields and
      the README named `structures` as the only flag of the presets file. `/simplify` was run by
      the task's agent before and after the reviews, and its findings acted on where the agent
      judged them worth it.
      Mutations, by hand: 58 that compiled in the first pass, 46 caught at once, 12 made caught;
      then 37 on the review fixes, 33 caught at once, 2 made caught, 2 equivalent (widths of
      cells that hold only ASCII digits and flag letters). Quick CI row on 9557969, run by the
      orchestrator with `pipefail`: 881 library tests, 35 more than at P11-3, plus 4 of the example,
      11 s warm. The page built with `trunk` (build only) and was not opened. Not run against ESI.
      Unverified: the page drawing the three colours and wide characters as the terminal does
      (tested in the buffer only); the deal list's alignment with a structure name of wide
      characters, since `src/tui/ui/table.rs` still pads by characters (inferred from the code);
      the `--interest` and `--scan-stats` warnings in `src/main.rs`, which no test runs.
- [x] P11-6 Deals with contracts marked in the list (0030, 0014)
      Depends on: P11-4. Areas: `src/tui/ui/table.rs`, `src/deals/mod.rs`, `src/deals/flags.rs`
      (the legend), `src/report.rs`, the help, `README.md`, ADR 0030. Model: Sonnet/medium.
      Acceptance: view tests that a deal with a contract shows `C` in the flags column and its row
      in purple, in the terminal's and the page's buffer, at 80 columns; that a selected, gone,
      filtered or struck-out row keeps its marking; that `--hide-flagged` keeps a deal whose only
      letter is `C`; the legend, help and README tests; the Quick CI row.
      Marks: full CI. Decision: none (0030 updated).
      Found by the user during P11-5 on 2026-12-09: the deal list did not show which deals buy a
      contract; P11-4's task had not asked for it and its reviews did not catch it. Chosen by the
      user on 2026-12-09: the letter `C` and the whole row in purple.
      Done 2026-12-09. `Deal::letters` adds `C` to the flags' letters at display time; it is not
      in `Flags`, so `--hide-flagged` and the details' flag line ignore it. A colour a row has for
      another reason wins over purple (gone, filtered, below the minimum, a favorite found gone);
      the selection reverses it. The flags column, as wide as its title, holds `P1NSC` at 80
      columns (observed in the test buffer at 80x24 and 120x40). Mutations, by hand: 11, 10
      caught at once, 1 made caught. Quick CI row on ad89b5f, run by the orchestrator with
      `pipefail`: 887 library tests, 6 more than at P11-4, plus 4 of the example, 11 s warm. The
      page built with `trunk` and was not opened; how the purple looks in a real terminal theme
      and in the page is not checked.
- [x] P11-7 Why a contract item is left behind (0030)
      Depends on: P11-4. Areas: `src/deals/search.rs`, `src/deals/mod.rs` (`LotItem`), `src/format.rs`,
      `src/tui/ui/details.rs`, `src/report.rs`, `README.md`, ADR 0030. Model: Sonnet/medium.
      Acceptance: tests that no left-behind item shows `-0.00` in the details, the page's buffer or
      the report; that the use column says "no buy order", "no room" or "blueprint copy" for an item
      left for that reason, in the terminal, the page and the report; a partly carried item; the
      details at 80 columns; the Quick CI row.
      Marks: full CI. Decision: none (0030 updated).
      Found by the user during P11-5 on 2026-12-09, in the details of contract 238981469: every
      left-behind item sold for `-0.00`, and "left behind" did not say why, with about 9,200 m³ of
      the hold free. Chosen by the user on 2026-12-09: no negative zero, and the reason in words.
      Done 2026-12-09. Observed by the agent: an empty `f64` sum is -0.0 with this toolchain, so an
      item with no usable bid sold for -0.0; its sale now starts from +0.0, and `format_number` and
      `short` drop the sign of any figure that rounds to nothing. `LotItem.left` holds the reason,
      set by the search: a blueprint copy, else "no room" where a usable bid exists, else "no buy
      order". The best bid of an item is now taken from the bids the fill may count on after the
      filters of ADR 0020, so an item whose bids the filters drop is valued at 0, as the ADR says.
      A partly carried item keeps "needed" or "carried", and its units and carried columns show
      the rest. Mutations, by hand: 15, 14 caught at once, 1 made caught. Quick CI row on 38355ff,
      run by the orchestrator with `pipefail`: 890 library tests, 3 more than at P11-6, plus 4 of
      the example, 11 s warm. The page built with `trunk` and was not opened. Not seen in a live
      view: which reason the items of contract 238981469 now get (inferred: "no buy order").
- [x] P11-8 Assembled ships and fitted rigs in contracts (0030, 0018)
      Depends on: P11-7. Areas: `src/static_data/` (a kind per type from the groups, version 4),
      `src/deals/search.rs`, `src/deals/mod.rs` (`Left::RigLost`), `src/deals/change.rs`,
      `src/report.rs`, `src/tui/ui/details.rs`, `README.md`, ADR 0030. Model: Sonnet/high.
      Acceptance: tests that an assembled ship in a contract is marked and counted at its packaged
      volume; that an assembled rig beside an assembled ship other than a T3 cruiser is valued at
      0, left behind with its reason, and the contract must pay without it; that the same rig keeps
      its value with a T3 cruiser, a packaged ship, or packaged itself; the words in the terminal,
      the page and the report; an older static data file replaced without a manual step; the
      bound of ADR 0012; the details at 80 columns; the Quick CI row.
      Marks: full CI. Decision: none (0030 updated).
      Found by the user during P11-5 on 2026-12-09: contract 238981469 holds an assembled
      Rattlesnake, counted at its packaged 50,000 m³. Chosen by the user on 2026-12-09: repackage
      at the source, so an assembled ship keeps its packaged volume and is marked; rigs fitted to a
      ship other than a T3 cruiser are marked, and valued at 0.
      Done 2026-12-09. The static data keeps a kind per type, from the export's groups: a ship
      (category 6), a T3 cruiser (category 6, group "Strategic Cruiser"), a rig (category 7, a group
      named "Rig ..."); only types that are not other carry it. Its version went from 3 to 4, so an
      older file is downloaded again once, at the next start. The mark is for ships only, T3
      cruisers included, since only a ship's packaged volume differs from its assembled one
      (recalled). An assembled rig beside an assembled ship other than a T3 cruiser is a part of
      its own, valued at 0, "rig, lost when repackaged"; a re-check leaves such rigs out.
      Checked by the user on 2026-12-09 with this build's `--update-static` in a scratch directory,
      the counts read by the orchestrator: 114 regions, 8,490 systems, 13,982 gates, 5,211 NPC
      stations, 27,673 market items; 426 ships, 4 T3 cruisers (Tengu, Legion, Proteus, Loki) and 673
      rigs; the Rattlesnake a ship at 50,000 m³, Large Core Defense Field Purger II a rig, the
      Caldari Navy Large Shield Extender and the Mobile Tractor Unit neither; the file 2,738,388
      bytes. Mutations, by hand: 31, 29 caught at once, 2 made caught. Quick CI row on 481c550,
      run by the orchestrator with `pipefail`: 898 library tests, 8 more than at P11-7, plus 4 of
      the example, 11 s warm. The page built with `trunk` and was not opened. Inferred, not checked:
      contract 238981469 no longer pays once its 3 rigs count at 0 (1.11B less 210M against a
      price of 1.00B), if ESI lists them as assembled.
      Correction, 2026-12-09: the rule above never fired. ESI's public items of contract
      238945311, asked for by the orchestrator at the user's request, carried only `is_included`,
      `item_id`, `quantity`, `record_id` and `type_id` on all 18 items, the Hulk included, so no
      item was ever taken as assembled; the tests passed because their fixtures set
      `is_singleton`. Seen by the user the same day: contract 238945311 listed its rigs as needed,
      in green. Replaced by P11-9.
- [x] P11-9 Ships and fitted rigs without `is_singleton` (0030)
      Depends on: P11-8. Areas: `src/deals/search.rs`, `src/deals/mod.rs`, `src/report.rs`, the
      test fixtures of `src/esi/` and `src/deals/`, `README.md`, ADR 0030. Model: Sonnet/medium.
      Acceptance: tests that a ship in a contract without `is_singleton` is marked; that a rig
      record of quantity 1 beside a ship other than a T3 cruiser is left behind and the contract
      must pay without it; that a record of quantity 2, a rig beside only a T3 cruiser, and a rig
      with no ship keep their value; contract 238945311 as ESI gave it; the words in the
      terminal, the page and the report; the bound of ADR 0012; the Quick CI row.
      Marks: full CI. Decision: none (0030 updated).
      Chosen by the user on 2026-12-09: every ship in a contract, T3 cruisers included, is marked
      "may be assembled: repackage at the source" and counts at its packaged volume; a rig record
      of quantity 1 beside a ship other than a T3 cruiser is taken as fitted, valued at 0, "rig,
      taken as fitted: lost when repackaged"; a record of more, or no such ship, keeps its value.
      That a fitted rig is a record of quantity 1 is a guess.
      Done 2026-12-09. `is_singleton` is still read when present and used by no rule. The test
      fixtures now have the shape ESI gave: `is_included`, `item_id`, `quantity`, `record_id`,
      `type_id`, and `is_blueprint_copy` where true. Mutations, by hand: 9, 8 caught, 1 equivalent
      (`== 1` against `<= 1`, which differ only for a quantity ESI does not give, inferred). Quick
      CI row on ef50dfc, run by the orchestrator with `pipefail`: 899 library tests, 1 more than at
      P11-8, plus 4 of the example, 16 s warm. The page built with `trunk` and was not opened. The
      groups that give the kinds were read from the real export in P11-8's check; the game rules
      behind both marks are under *To verify in game*.
      Seen by the user on 2026-12-09 in the terminal view, with the release build of 0f60515:
      contract 238945311's rigs dimmed and said to be taken as fitted, and the Hulk marked as may
      be assembled.
- [x] P11-5 Contracts in a live view (0030)
      Depends on: P11-4, P11-6, P11-7, P11-8, P11-9. Areas: `TODO.md` (the orchestrator records it). Model: n/a.
      Acceptance: what was seen, recorded here.
      Marks: exit; user-run, a scan with `--contracts`, the tokens it cost in the log, and one
      contract deal checked in game: its price, items, volume, and the sale of one item. Decision:
      none.
      Seen by the user on 2026-12-09, three scans with `--contracts` in the terminal view, release
      build of 0f60515, their `w` log lines:
      | scan | order tokens / responses | pages / regions | kept | known before | asked | gone | left |
      |---|---|---|---|---|---|---|---|
      | 1 | 2,910 / 1,532 | 63 / 24 | 29,853 | 6,365 | 500 | 1 | 22,988 |
      | 2 | 892 / 480 | 63 / 24 | 32,641 | 8,408 | 500 | 0 | 23,733 |
      | 3 | 2,123 / 1,643 | 63 / 24 | 32,641 | 8,908 | 500 | 0 | 23,233 |
      Every scan listed 33,192 item exchanges, with 0 pages and 0 items failed. The settings changed
      between scans 1 and 2 (the hold went from 524,288-1,048,575 m³ to 8,192-16,383 m³, and the
      kept count moved, which only the budget, the From filter, `--structures` or the time can
      move); scan 3 had the settings of scan 2. Observed: from scan 2 to 3 the known count rose by
      exactly the 500 asked and the count left fell by 500, so a scan moves on to the next 500 and
      the items of the last stay known. Each line adds up: kept - known - asked = left. The contract
      routes cost no tokens by the program's count, as measured in P11-2; the tokens above are the
      order requests'. Inferred: the 6,365 known at scan 1 came from the scans of P11-8 and P11-9.
      Correction, 2026-12-09: this line first said "within the hour items are kept"; the code
      keeps a contract's items in the cache until the contract expires (`contract_items` and
      `kept_page`), not for an hour. Not measured: how long a scan with contracts takes. The user
      reported item requests at about 100 a second in one scan, then rates varying from 10 to 100 a
      second; at those rates 500 requests take 5 to 50 s (inferred).
      Contract 238981469 was checked by the user: its price and items matched, and its Rattlesnake
      is assembled (P11-7, P11-8). Not checked in game: its volume, and the sale of one item.
      Checked by the user's choice on 2026-12-09 with the time and the two game checks left open.
      Chosen by the user on 2026-12-09, written into ADR 0030: `--contracts` stays off by default;
      the number of contracts a scan asks items for becomes an option, a flag and a field of the
      filters form kept in presets, 500 by default (P11-10).
- [x] P11-10 Contracts asked per scan as an option (0030, 0033)
      Depends on: P11-5. Areas: `src/market/contracts.rs` (`ITEMS_PER_SCAN` becomes the default),
      `src/engine.rs`, the options and the saved settings, the filters form of the terminal and the
      page, the presets (`src/presets.rs` or where they are kept), `README.md`, ADR 0030, ADR 0033.
      Model: Sonnet/medium.
      Acceptance: tests that the option sets how many contracts a scan asks items for, newest
      first, and that 500 is the default; that the flag and the form field take the same values
      and refuse the same ones; that the field is kept with the saved settings and in a preset, and
      that an older preset without it keeps the form's value (ADR 0033); the filters form at 80x24
      with the added field; the Quick CI row.
      Marks: full CI. Decision: none (0030 and 0033 updated).
      Chosen by the user on 2026-12-09, after P11-5: the number of contracts whose items a scan asks
      for becomes an option, a command-line flag and a field of the filters form, saved with the
      settings and in presets, 500 by default. `--contracts` stays off by default. Chosen by the
      user on 2026-12-09: the flag is `--contract-scan-count`, and it takes 1 to 50,000, above the
      48,505 contracts P11-2 listed in all regions.
      Done 2026-12-09 (bc8f83a), with the log's "1 items" made "1 item" and "1 is" in its own
      commit (2cf29f0). `Query.contract_scan_count`, 500 by default (`ITEMS_PER_SCAN`), at most
      `MOST_PER_SCAN` = 50,000; the flag and the form field go through `Options::set`, so they take
      and refuse the same values (0, 50,001, `x`, `1.5`, `-1`, `1e3`, `1,000` refused; a blank
      field is 500). The field is the 17th of the filters form and of a preset, labelled
      "Contract count" since labels have 16 columns, and saved as `contract-scan-count`. Not in the
      brief: a changed count with `--contracts` off does not make the view scan again
      (`Session::in_memory`); with it on, a changed count does, as the query differs (inferred
      from the code and one test, not seen in a running view). Chosen by the user on 2026-12-09:
      the label, and no warning for the option without `--contracts`. Observed by the agent in the
      80x24 render: the fields take rows 1 to 17, and a note and a mistake fill rows 19 and 20,
      leaving no row spare, where there was one before. Mutations, by hand: 12, all caught. Quick
      CI row on bc8f83a, run by the orchestrator with `pipefail`: 908 library tests, plus 4 of the
      example. `trunk build --release` passed, run by the orchestrator with `web/data/` empty.
      Correction to the agent's report: it said the page could not be built without the static
      data in `web/data/`; the build does not need it. Reviews: `/code-review low` found nothing;
      `/simplify` was not run; one doc line rewrapped by the orchestrator. Not seen: the field in
      a running terminal or page.
- [x] P11-11 Contract items fetched in the background (0030, 0026)
      Depends on: P11-10. Areas: `src/engine.rs`, `src/market/contracts.rs`, `src/esi/mod.rs` (the
      error limit, if it must be read), the view's session in `src/tui/session/` and the page's,
      `README.md`, ADR 0030. Model: Sonnet/high.
      Acceptance: tests that with `--contracts` on, the view asks for the items of the contracts
      the last scan's rules keep and whose items are not known, newest first, between scans; that
      none is asked while a scan runs, and the fetch resumes after; that the listing is asked for
      again once its pages have expired; that the fetch holds when ESI says few errors are left and
      stops after 2 server errors in a row, as a scan does; that a gone contract is not asked for
      twice; that a scan after a background fetch finds those items known and asks for none of
      them; that nothing is fetched with `--contracts` off or in `--report`; the Quick CI row.
      Marks: full CI; user-run, a view left open with `--contracts` between scans, its log.
      Decision: none (0030 updated).
      Chosen by the user on 2026-12-09, after P11-5: between scans the view fetches the items of
      contracts not yet known, those the current filters and budget keep, newest first; it pauses
      while a scan runs, asks for the listing again when ESI's 30 minutes have passed, and holds
      when ESI says few errors are left. A contract's items stay in the cache until it expires, so
      what is fetched stays of use. Plan: where the progress is shown, the number of errors left
      at which it holds, and whether the page does the same; the agent proposes them.
      Chosen by the user on 2026-12-09: it starts once the first scan has finished, and follows the
      listing and the rules (budget, From filter, `--structures`) of the last scan, not the form's
      fields before they are applied; nothing is fetched on the filters screen at start.
      Done 2026-12-09 (39012de). `Engine::fetch_between_scans` in `src/engine/background.rs`,
      started by the view's session when no job runs and a scan with contracts has left its rules
      (`Loaded.wanted`); any job but a search of what is in memory stops it. It reads the listing
      through the cache, asks in chunks of 40 (`BACKGROUND_CHUNK`), 4 in flight, newest first,
      reads the listing again once its earliest page has expired but not within 60 s, holds below
      20 errors left (`ERRORS_KEPT`) until the window resets, and stops after 2 server errors in a
      row until the next scan. A lock (`Engine.fetching`) that a scan holds for its contract step
      and the fetch for each chunk keeps the two from asking for one contract together. Observed
      in tests against the local test server: each rule above, including that a scan after the
      fetch asks for none of what it got, and that nothing is fetched before a scan, without
      `--contracts`, or by a scan alone as `--report` runs one; a test running a scan beside the
      fetch saw no contract asked twice, and failed 3 of 3 runs with the lock removed from either
      side. Observed in a session test: the requests in flight when the fetch is stopped are lost
      and asked again later, up to 4 at each stop. Not in the brief: Esc on a scan resumes the
      fetch with the rules of the scan on screen. Chosen by the user on 2026-12-09, from the
      agent's proposals: the progress as a line above the list, with a log line only when the
      listing is read, it holds, nothing is left, or it stops; the 20; the page left out (its one
      thread, inferred, not measured); and the up to 4 asked twice at each stop accepted.
      Not observed: whether the contract routes send the error-limit headers; without them the
      hold at 20 never applies and only the client's hold on a 420 does. Mutations, by hand: 11,
      all caught. Quick CI row on 39012de, run by the orchestrator with `pipefail`: 927 library
      tests, 19 more than at P11-10, plus 4 of the example. `trunk build --release` passed, run by
      the agent. One session test failed 1 run in 8 before the agent widened its bound to
      `ITEMS_AT_ONCE + 1` requests during a pause; it then passed 8 of 8. Reviews:
      `/code-review low` found nothing; `/simplify` was not run; a broken doc comment in
      `src/engine.rs` fixed by the orchestrator. Not seen in a running terminal: the user-run
      mark, a view left open with `--contracts` between scans and its log, is open.
      Closed by the user on 2026-12-09: the user reported the live checks of P11-11 to P11-14
      done, each issue seen being either fixed or a user error; the steps were not reported one by
      one, so what is above as not seen stays unobserved by the orchestrator.
- [x] P11-12 Contracts found in the background added on a key (0030)
      Depends on: P11-11. Areas: `src/engine/background.rs`, `src/engine.rs` (adding to a
      `Loaded`'s snapshot), `src/tui/session.rs`, `src/tui/app.rs`, the keys and help in
      `src/tui/`, `README.md` (the keys table, contracts), ADR 0030. Model: Sonnet/medium.
      Acceptance: tests that the progress line counts the contracts the fetch has found with
      items, not gone, that are not in the list's data, and offers `a`; that `a` puts them into
      the data of the scan on screen and searches again in memory with the settings on screen,
      asking ESI for nothing, and the count goes back to 0; that `a` with none found says so and
      changes nothing; that a new scan starts the count again; that a contract added is not
      added twice; that the page, which has no fetch between scans, neither shows nor takes `a`;
      the help and the README keys table; the Quick CI row.
      Marks: full CI. Decision: none (0030 updated).
      Chosen by the user on 2026-12-09, after P11-11: the deal list does not change while the
      fetch runs; the progress line says how many contracts it has found since the scan, and
      `a` adds them and searches again from memory, so the list changes only when asked.
      Done 2026-12-09 (8e070d3). `Finds` in `src/market/contracts.rs`, held in `Loaded.found`:
      the fetch inserts each contract it gets listed items for, open and asking nothing in return;
      `Loaded::add_found` takes them, applies the scan's rules again at that time, and adds them to
      the snapshot; `Session::add_found` is `a`. Observed in tests against the local test server:
      the count leaves out gone contracts and those in the scan's data; `a` sends no request, adds
      them, searches again, and the count goes back to 0; a second `a` says none and changes
      nothing; a new scan starts the count at 0; a contract reported again after `a` is not held
      again (engine level only, since the fetch reads the listing at most once a minute); the page
      does not take `a`, and its help has no `a` row. Observed by the agent: a running scan takes
      no keys, so `a` never reaches the view during one. Chosen by the user on 2026-12-09: the count
      and the key first in the line, the counts shorter, so that 80 columns show the key; the
      agent had put them last, which a line under about 124 columns cut. The orchestrator made
      that change on the branch, with a test at 80 and 120 columns, which failed with the count
      put last again. Inferred, not stress-tested: `a` empties `found` and adds to the snapshot
      under the data's write lock, and `found` refuses an ID it has handed out, so a contract is
      neither lost nor added twice. Mutations, by hand: 4 by the agent and 1 by the orchestrator,
      all caught. Quick CI row on 8e070d3, run by the orchestrator with `pipefail`: 933 library
      tests, 6 more than at P11-11, plus 4 of the example. `trunk build --release` passed, run by
      the agent before the line change, which touched no page code. Reviews: `/code-review low`
      found nothing; `/simplify` was not run. Not seen in a running terminal.
      Closed by the user on 2026-12-09: the user reported the live checks of P11-11 to P11-14
      done, each issue seen being either fixed or a user error; the steps were not reported one by
      one, so what is above as not seen stays unobserved by the orchestrator.
- [x] P11-13 A minimum return for each unit carried (0035, 0013, 0012, 0030, 0033)
      Depends on: P11-12. Areas: `src/options.rs` and `src/cli.rs` (the option, its field, the
      option table, `--help`), `src/presets.rs` (`FIELDS`, 18 fields), `src/tui/form.rs` and
      `src/tui/ui/forms.rs` (the field, its hint, the notes made shorter), the page's filters form,
      `src/deals/` (`Params`, the units given to the fill, a contract's check in `search.rs`, the
      search's bounds), the items of interest's scoring if it fills apart, the re-check, the
      settings line in `src/tui/ui/mod.rs` and `--report`, `README.md` (options, the form,
      *Limitations*), ADR 0035, ADR 0033 (18 fields). Model: Opus/high.
      Acceptance: tests that `--min-item-roi` and the form field take percent as `--min-roi` does
      and refuse the same values, are none by default, are kept with the saved settings and in a
      preset, and that an older preset without the field keeps the form's value (ADR 0033); that a
      unit earning less than the minimum after tax is not carried while the item's better units
      still are, with figures checked by hand (a 52M ask sold at 54.03M after a 3.375% tax earns
      0.40% and is left out at 1%, kept at 0.3%); that a contract is held to it as a whole, what it
      carries sold after tax less its price over its price, and is left out below it; that a change
      of the field searches in memory with no scan; that the search's randomized oracle tests (ADR
      0012, 0013) pass with a random minimum per unit, so the bounds stay bounds; that the settings
      line names it when it is set; the filters form at 80x24 with a note and a mistake on the
      focused field both shown in full; the option table against `--help` and the README; the
      Quick CI row; the page built with `trunk`.
      Marks: full CI; user-run, in the terminal: a search with and without the field set, a deal
      whose thin lines leave, a preset with it, and the form at the terminal's size. Decision: one
      needed, 0035, written with the plan.
      Chosen by the user on 2026-12-09, after the Pith A-Type Shield Boost Amplifier line of a deal
      from Irmalin VIII - Moon 13 to Jita (2 units, 104M, 423k): a minimum return for each unit,
      `--min-item-roi`, named after `--min-roi` and the other `--min-` options; per unit rather
      than per item line; a contract held to it as a whole; on the filters form, kept in a preset,
      and the form's notes made shorter so that 80x24 still shows them. Placed in Phase 11 by the
      user's choice, though it applies to every deal. Plan: how the notes are made shorter, the
      field's label and hint, whether the re-check applies the minimum (it fills with no minimums,
      ADR 0016), and how the items of interest see it; the agent proposes them. The figures in the
      acceptance are worked by the orchestrator: 54,030,000 x 0.96625 = 52,206,487.50, less
      52,000,000 is 206,487.50 a unit, 0.397% of the ask.
      Done 2026-12-09 (c51d7c8). `Params.min_item_roi` and `returns` in `src/deals/mod.rs`; the
      fill's walk of asks against bids stops at the first unit below the minimum, the same as
      leaving each such unit out since a unit's return falls along the walk (checked by the
      orchestrator in the code); `pays` holds a contract to it as a whole, and its volume that pays
      covers the price and the larger of the minimum profit and the minimum return; the pair bound
      leaves out an offer whose cheapest unit at the best bid falls short. `--min-roi` and the
      option share one reading (`least_return`), so `0` is refused by both. The field is the 14th
      of 18, "Min item ROI %", hint "of each unit carried. Blank: none". Chosen by the user on
      2026-12-09, from the agent's proposals: the focused field's hint or mistake is repeated under
      the form only where it is cut beside the field, and the empty row above the notes is left out
      only where it would push a note out; the re-check keeps the minimum per unit, so a thin line
      does not come back in it; the items of interest are scored with it. Observed in the render
      tests: at 80x24 the fields take rows 1 to 18 and a note and a mistake rows 19 and 20 in full.
      Observed in tests: the hand-worked figures above in the fill and the search (left out at 1%,
      kept at 0.3%, a 50M unit at 4.41% still carried at 1%); the randomized oracles with a random
      minimum (471 fill cases held units back; 72 search rounds changed rows); 861 contracts checked
      as a whole; a preset round-trip and an older preset; no request after a change of the field.
      Inferred, not proved: the bounds stay bounds. Mutations, by hand: 14, all caught, 2 after the
      agent added tests (the contract check in the random test, and an assertion on the pairs the
      bound leaves). Quick CI row on c51d7c8, run by the orchestrator with `pipefail`: 945 library
      tests, 12 more than at P11-12, plus 4 of the example. `trunk build --release` passed, run by
      the agent. Reviews: `/code-review low` found nothing; `/simplify` was not run. Corrections to
      the plan: labels are at most 15 columns (the test is `len() < 16`), not 16; ADR 0035 said the
      fill never sees a unit below the minimum, where the fill itself leaves it out. Open, not
      chosen: at 80 columns the settings line is cut and can lose "min item ROI" with budget,
      collateral and min ROI set, as other long settings are cut. Not seen in a running terminal or
      page: the user-run mark is open.
      User-run, 2026-12-09, in the terminal, on the release build of 6370f5d: the user reported
      that presets work with the new fields (P11-10's contract count and the minimum per unit).
      What was saved and loaded was not reported in detail. Not yet seen: the form at the
      terminal's size with a note and a mistake.
      Closed by the user on 2026-12-09: the user reported the live checks of P11-11 to P11-14
      done, each issue seen being either fixed or a user error; the steps were not reported one by
      one, so what is above as not seen stays unobserved by the orchestrator.
      Follow-up, chosen by the user on 2026-12-09 (7b55f70): with `--min-item-roi` set, the details
      pane and `--report` say a contract's volume "pays its price and the minimums", since it then
      covers the minimum return too; unset, the text is as before. The pane reads the option from
      the options the rows were searched with (`Results.options`). Observed in tests: both texts,
      on the pane, the full screen and the report; 3 hand mutations, all caught. Quick CI row on
      7b55f70, run by the orchestrator with `pipefail`: 946 library tests, plus 4 of the example.
      No page code changed; trunk was not run.
      Follow-up, chosen by the user on 2026-12-09 after a mistake seen in the form (64b940f): a bad
      Min ROI % or Min item ROI % reads "'1X' is not a percentage above zero, such as 5 or 2.5"
      (with the option's name on the command line), where it gave the ISK amounts' wording; and the
      two percent options refuse a value ending in a letter, so `5k`, `1.5M`, `2b`, `1t` and `5k%`,
      which `parse_amount` read as 5,000% and more, are mistakes. Plain numbers are read as before
      (`5`, `2.5`, `5%`, `1,000`). Observed in tests, on the command line and in the form; 2 hand
      mutations, both caught. Quick CI row on 64b940f, run by the orchestrator with `pipefail`: 969
      library tests, 1 ignored, plus 4 of the example. No saved setting, preset test or README
      example used a suffix for these fields (checked by the agent).
- [x] P11-14 A deal that fails the minimum return filled again (0035, 0013, 0012, 0016, 0019)
      Depends on: P11-13. Areas: `src/deals/search.rs` (`deal` and where a deal is checked against
      the minimums), `src/deals/mod.rs` (`Deal`, if it keeps the minimum per unit it was found
      with), `src/engine.rs` (the re-check, `without_minimums`; the items of interest's scoring),
      `src/tui/ui/details.rs` and `src/report.rs` if the details say it, `README.md` (how hauls are
      found, `--min-roi`, *Limitations*), ADR 0035, ADR 0013. Model: Opus/high.
      Acceptance: tests that a pair whose fill fails `--min-roi` is filled again under minimums per
      unit between `--min-item-roi` (0 when unset) and `--min-roi`, and is listed with the lowest
      that meets every minimum found by the search; a case built after the user's deal (a fill at
      the lower minimum above the minimum profit but below the minimum return, one at a middle
      minimum meeting both, one at `--min-roi` below the minimum profit) listed at the middle one;
      that a deal that meets the minimums at the first fill is unchanged, as is every search
      without `--min-roi`; that the retry applies to each other place of a row (ADR 0019) and with
      contracts (their greedy choice runs inside each fill); that the re-check (ADR 0016) holds the
      cargo the list found, not the larger one of the original minimum per unit; that the
      search's randomized oracle tests (ADR 0012, 0013) pass, with an oracle for the retry over a
      fine grid of minimums, and say how often the search's choice falls short of the grid's best;
      how much longer a search takes on a test market where many pairs fail `--min-roi`; the Quick
      CI row.
      Marks: full CI; user-run, in the terminal: the Jita to Amarr VIII search with min item ROI 4
      and min ROI 7 lists a deal. Decision: none (0035 updated).
      Chosen by the user on 2026-12-09, after P11-13's live use: lowering min item ROI from 5 to 4,
      with min ROI 7 and min profit 100M, dropped a Jita to Amarr VIII deal, since the fill took
      4-5% units and made 161M at 5.9%; with min ROI blank it was listed at 161M (both observed by
      the user). The orchestrator's first inference, a single retry at `--min-roi`, was corrected
      before the plan: it leaves out Life Support Backup Units at about 5.1% and Burned Logic
      Circuits at about 5.9% after the 1.6875% tax at Amarr VIII, 31M of the 110M deal found at
      5%, and could fall below the minimum profit (arithmetic from the user's paste, not run). The
      user chose the search between the two minimums, and the retry with or without
      `--min-item-roi`. Plan: the number of fills (about 6 by bisection was proposed) and whether
      bisection or a grid, the upper end with extra costs, how the re-check keeps the cargo (for
      instance a minimum per unit kept on the deal), and whether the details and `--report` say
      the minimum per unit a deal was found with; the agent proposes them.
      Done 2026-12-09 (e00dbf8). `Index::deal` fills once under `--min-item-roi`; where that deal
      fails the minimum return and meets the minimum profit, `retried` in `src/deals/search.rs`
      fills at `--min-roi` (rounded up to a hundredth of a percent) and, where that meets the
      return, halves the range at most 8 times (`HALVINGS`), upwards where the return falls short
      and downwards where it is met or nothing is carried, and keeps the deal under the lowest
      minimum found that meets every minimum. `Deal.min_item_roi` keeps the minimum a deal was
      found with; the re-check fills under it. Chosen by the user on 2026-12-09, from the agent's
      proposals: the bisection steered by the return alone, since a deal at `--min-roi` can be
      below the minimum profit, as in the user's case; minimums in whole hundredths of a percent,
      so that the one shown typed as `--min-item-roi` gives the same deal (tested); 8 halvings; the
      upper end at `--min-roi` with extra costs too; the re-check under the deal's minimum; and the
      details and `--report` saying "Min item ROI raised to 4.51% to meet min ROI" where it was
      raised. The items of interest are not filled again, since their scoring lifts the minimum
      return (confirmed in the code by the agent). Observed in tests: a case built after the
      user's deal (4%: 3,400 at 5.67%; 7%: 1,000, below the minimum profit) listed at 4.51%, 1,600
      at 8%, and nothing with a minimum profit of 1,700; deals that meet the minimums at once, and
      searches without `--min-roi`, unchanged; other places of a row filled again; a contract
      returning 4.48% left out at 4.51%; the re-check holding the raised cargo. Observed by the
      agent in a grid oracle of 300 rounds: 4,602 pairs filled again, 495 with a deal, the same
      cargo as the best of a grid of minimums in all 495 with 8 halvings, and none needing a
      minimum above `--min-roi`; with 6 halvings 5 of 495 differed, the worst 20.7% below in
      profit. Inferred, with the randomized oracles passing: the bounds stay bounds, since a deal
      filled again carries a subset of the units its pair's bound counts. Timings observed by the
      agent, release, medians of 7, on a test market of 400 types and 24,000 orders with returns
      near a 5% minimum: 121 ms before and 41 ms after for 50 rows (8 rows listed before, 50
      after); 41 and 32 ms with a 2% minimum per unit; 121 and 483 ms with 10,000 rows asked (8
      and 1,244 listed; 352 ms for the same search without `--min-roi`). Mutations, by hand: 13;
      12 caught, 2 of them after the agent strengthened tests; 1 not caught, left as equivalent
      unless a unit returns within it: the upper end one hundredth below `--min-roi`. Quick CI row on
      e00dbf8, run by the orchestrator with `pipefail`: 957 library tests, 11 more than before,
      1 ignored (the timing test), plus 4 of the example. `trunk build --release` passed, run by
      the agent. Reviews: `/code-review low` found nothing; `/simplify` was not run. Corrections to
      the plan: a bisection on "meets every minimum" cannot find the lowest that does, where the
      deal at `--min-roi` is below the minimum profit; the proposed 6 fills fell short in about 1%
      of the deals found; ADR 0035 left open a need to go above `--min-roi` with extra costs, which
      by the agent's inference does not arise without a binding limit, and did not in the tests.
      Noted, not changed: a re-check lifts the minimum profit, so a contract's volume that pays can
      differ from the listed deal's (9 against 10 units in a test); whether that marks a row as
      changed was not checked. Not seen in a running terminal: the user-run mark is open.
      User-run, 2026-12-09, on the release build of 6370f5d (the same code as f42edc0), in the
      terminal: with min profit 1M and min ROI 5%, a deal from Onnamon IV - State Protectorate
      Logistic Support to Jita IV - Moon 4 (8.37M at 7.4% under a minimum per unit of 5%) stayed
      listed when the minimum per unit was lowered from 4% to 1%; the user reported that it works.
      Before, the user saw it leave the list at 1%; the user's inference is that the older build
      was still installed, which the absence of a "raised" line in that paste is consistent with.
      Not yet seen: the planned check, Jita to Amarr VIII with min item ROI 4, min ROI 7 and min
      profit 100M, nor the "raised" line on a screen.
      Closed by the user on 2026-12-09: the user reported the live checks of P11-11 to P11-14
      done, each issue seen being either fixed or a user error; the steps were not reported one by
      one, so what is above as not seen stays unobserved by the orchestrator.

### Phase 12: Favorites

Chosen by the user on 2026-12-08: favorites are station pairs, listed in their own window, struck
out in red while their deal is gone until removed (0031). Tasks follow `docs/orchestration.md`.

- [x] P12-1 Favorites kept and checked against a search (0031)
      Depends on: none. Areas: a new `src/favorites.rs`, `src/text_store.rs` (if a key is added),
      `src/lib.rs`. Model: Sonnet/high.
      Acceptance: tests that favorites are saved and read back through a `TextStore`, in order; a
      damaged or missing file gives none with a note, as `src/saved.rs` does; a search that covers
      both stations updates a favorite's figures or marks it gone; one that does not cover them
      leaves it as it was; a favorite marked gone is no longer gone when its deal comes back;
      marking a pair twice keeps one; the Quick CI row.
      Marks: full CI. Decision: none (0031).
      A favorite holds the two station IDs, their names as last known, the figures last seen
      (profit, per jump, jumps, volume) and when, and whether it is gone. Covered means that From
      and To of the search hold the stations' systems and their regions' books are complete.
      Done 2026-12-08. `src/favorites.rs`: an ordered list kept as `favorites.json` through a
      `TextStore`, each entry read on its own so a bad or repeated one is dropped and counted in a
      note. Correction to the plan's rule for covered: the first version re-derived coverage from
      `Ends` and the books, and lost the route between the two stations, since `Ends` only says
      each source has some destination in range; a pair beyond `--max-jumps` or joined only below
      the route floor would have been struck out. Coverage is now one rule in
      `src/market/coverage.rs`, shared with the items of interest (ADR 0015), whose behaviour a
      read-only review found unchanged case by case. It does not ask for the sell book where goods
      land, as the engine's rule did not. Chosen by the user on 2026-12-08: a covered favorite
      not in the list, as one ranked below `--depth`, gets its own deal from `between`, and is
      struck out only if that finds none (ADR 0031 updated). A pair met as another delivery place
      of a row (ADR 0019) takes that place's profit and jumps and the row's volume, an inference.
      `text_store::read_object` is shared with `src/saved.rs`, whose behaviour is unchanged.
      Quick CI row on the task's branch: 624 tests, 26 of them added. Reviews: `/simplify`'s
      findings acted on; a read-only reviewer on Sonnet/medium in place of `/code-review`: no
      findings. Names from the file are not cleaned; P12-2 strips control characters before
      they reach the terminal. Not wired into the view until P12-2.
- [x] P12-2 The favorites window and its keys (0031)
      Depends on: P12-1. Areas: `src/tui/app.rs` (keys, an overlay), `src/tui/session.rs` (saving
      after each change and after a search), `src/tui/ui/` (the window, red and crossed out for a
      gone favorite), the footer, the help, `README.md` (keys). Model: Sonnet/high.
      Acceptance: view tests that the mark key adds and removes the selected deal's pair and the
      list shows which deals are favorites; that the window lists them in order with their figures;
      that a gone favorite is drawn red with the crossed-out modifier, in the terminal and in the
      page's buffer; that remove, move up and move down change the order and are saved; that
      selecting a favorite selects its deal when the list has it; that the help and the footer list
      the keys, in the page too; the Quick CI row.
      Marks: full CI. Decision: none (0031).
      The keys are chosen from those free in `src/tui/app.rs` (proposed: `m` to mark, `M` for the
      window) and reported. The footer is full at 80 columns since P9-2; what gives way is put to
      the user. Whether the page's renderer draws the crossed-out modifier is found by building it.
      Done 2026-12-08. `m` marks or unmarks the selected deal's station pair, shown as `+` beside
      the re-check mark; `M` opens the window: `d` removes, `K` and `J` move, `Enter` selects the
      pair's deal in the list, Up, Down, `j`, `k`, PgUp, PgDn, Home and End move the cursor, and any
      other key closes it, a Ctrl chord included (a review found Ctrl-D removing a favorite). `m`
      and `M` are not refused during a re-check or `i`, since they start no search; a favorite
      marked after a search started is not checked by it. Footers as chosen by the user: `s/S sort`
      gives way to `m/M fav`, 76 and 69 columns; the help keeps `s` and `S`. Each search answers the
      favorites from its own index (`deals::search::search_with`, `Engine::search_with`), so a
      covered pair outside the list costs no second pass over the snapshot; a randomized test checks
      that the search's list is unchanged and that each extra pair's deal equals `between`'s, and a
      read-only review found none that differs. The job returns findings per pair, applied on the
      main thread to the list as it then is. `favorites.json` is saved after `m`, `d`, `K`, `J`, a
      rename by station names, and a search that changed a figure; a failed save goes to the log.
      Names are cleaned of control characters wherever shown. Correction to the brief: the window
      opens from the list only, so not before a first search, since `M` types into the opening form.
      `Enter` and `+` match a row's own pair, not its other delivery places. Crossed-out red in the
      page: by reading Ratzilla 0.3.1's WebGL2 backend and beamterm's shader it is drawn, not seen
      in a browser (README, *Unverified*).
      Quick CI row on the task's branch: 679 tests and the example's 4, 27 of them added (a first
      count here said 23, from subtracting a total with the example's tests from one without);
      the page built with `trunk build --release`. Reviews: `/simplify`'s findings acted on;
      read-only reviewers on Sonnet/medium in place of `/code-review`: the Ctrl chord (fixed),
      then none after the rework. Not run against ESI, in a terminal or a page (P12-3).
      Review across P10-1, P11-1, P12-1 and P12-2, 2026-12-08, read-only on Opus/high: no defect
      where the tasks meet. Fixed after it in "Clean printed names and guard a favorite's age":
      `--scan-stats` and `--report` printed station and type names and ESI's error text without
      taking out control characters (in `--report` since before this run); a far-negative `seen`
      in a hand-edited `favorites.json` overflowed the window's age; the comment on a favorite's
      names; and the README and `--help` now say `--expire` leaves a contract's items cached.
      682 tests and the example's 4.
- [x] P12-4 The favorites as the list, with the deal keys (0031)
      Depends on: P12-2. Areas: `src/tui/app.rs` (a favorites mode of the list in place of the
      window's overlay, its keys), `src/tui/session.rs` (the jobs: `r` on a favorite, saving),
      `src/tui/ui/` (the table and details for favorite rows, the not-covered mark, the footer),
      `src/engine.rs` (fetching the books a pair lacks and `between` on them; the re-check),
      `src/favorites.rs` (what a favorite keeps), the help, `README.md` (keys, favorites),
      `web/` only if the page needs it. Model: Opus/high.
      Acceptance: view tests that `M` switches the list to the favorites in their order and back;
      that a favorite's row shows the deal last found between its stations, with its items in the
      details, and a gone one red and crossed out; that `e`, `r`, `c`, `C`, `/`, `n`, `N`, `Tab`
      work on a favorite's row as on a deal's, `m` takes the mark off, `d`, `K` and `J` remove and
      move it and are saved, `Enter` selects its deal in the search's list when there is one, and
      `f`, `v`, `u`, `s`, `S`, `F`, `b`, `i` go back to the search's list and act there; that a
      favorite the last search did not cover is marked so and shows its last figures; engine or
      session tests with the test server that `r` on an uncovered favorite fetches only the books
      it lacks (counted requests), finds `between`'s deal under the same parameters, strikes it out
      when there is none, keeps the figures in `favorites.json`, and that Esc stops the fetch; that
      `r` on a covered favorite re-checks as in the list; the help and the footer, in the page too;
      the Quick CI row; the page built with `trunk`.
      Marks: full CI. Decision: none (0031, updated by the user's choices of 2026-12-08).
      The use case, from the user: search The Forge to anywhere, mark Jita to Amarr, search The
      Forge to The Forge, press `M`, and act on Jita to Amarr as on a deal in the list. Today the
      window can only remove, move and select a favorite, and a favorite keeps its figures, not
      its deal; a search that does not cover a pair has no deal for it in memory (here Domain's buy
      orders are not fetched). Plan: the rows keep the `Deal` each favorite got from the last
      search (`search_with`'s findings) or from `r`, until the next search that covers it; where
      the fetched books are kept (with the books in memory or apart) and how a later search treats
      them is for the agent to decide and report, with the rule that the search's places still
      decide what the search's list shows. The window's overlay goes; its tests move to the mode.
      Done 2026-12-08. `M` switches the list to the favorites (`Listing::Favorites`) and back, each
      list keeping its selection; before a first search `M` still types into the form. On a
      favorite's row `Tab`, `e`, `r`, `c`, `C`, `/`, `n`, `N` and the moves work as on a deal; `m`
      and `d` remove it, `K` and `J` move it, each saved; `Enter` selects its deal in the search's
      list; `f v u s S F b i` go back to the search's list and act there; `Esc` stops a fetch;
      Ctrl chords do nothing. Footer: `M deals Enter in list r check e order c/C name d/m remove
      K/J move ? help q quit` (80 columns; 73 in the page). A row is the search's own row for the
      pair, else `between`'s deal; one with no deal found in this run shows its last figures with
      `?` for cost and ROI. `?` in the re-check mark's column marks a favorite the last search did
      not cover. `r` on it checks that the search's route security, jumps and structures allow the
      way, puts the pair in `Loaded::fetched_for`, fetches through `Engine::refresh` (as `i`) only
      the whole books not held in full (source sells, destination buys, destination sells when
      the bid filters need them), then runs the search in memory, which answers fetched pairs from
      one index over all their ends (`deals::search::between_each`) and only when their books are
      complete; the search's places still decide its list (tested); a scan drops the books and
      pairs. The footer counts its requests, the total corrected from the first pages, as for `i`
      (whose count now takes the same correction). A re-check of a deal whose stations are a
      favorite updates and saves it, from either list (beyond the brief; ADR 0031 as plan).
      Known gap, by inference and not tested: a covered favorite can be answered from a sell book
      whose later page failed, since `Engine::missing` counts a book present unless its first page
      failed (ADR 0031, consequences). Quick CI row on the task's branch: 732 tests and the
      example's 4; `trunk build --release` passed. Mutations: 24 of the first version caught; 27
      after the review fixes, 25 caught, one survivor removed as redundant code
      (`Coverage::reaches`) and one where no test world separates the list's figures from
      `between`'s for an `others` match (inference). Reviews: read-only correctness on
      Sonnet/medium found a fetched pair answered without its destination's sell book once a bid
      filter was set (fixed, with a test that failed first); `/simplify`'s findings acted on (one
      route through the search, the fetch shared with `i`, one index for all fetched pairs, one map
      of answers, removed favorites forgotten), except the figures-only row as a `Deal` and the
      favorites' own rows; a second correctness review after the rework: none, and the footer's
      missing count for `r` (fixed). Not run against ESI, in a terminal or a page (P12-3).
- [x] P12-5 A favorite's test that failed once under load (0031)
      Depends on: P12-4. Areas: `src/tui/session/tests.rs` (the test and its helpers), the code
      under test in `src/tui/session.rs` and `src/engine.rs` if the cause is there. Model:
      Sonnet/high.
      Acceptance: the cause found and stated, observation or inference named; the test reproduced
      failing under load before the fix (for example many runs beside a busy build) and passing as
      often after it; the assertion not loosened; the Quick CI row.
      Marks: full CI. Decision: none.
      Observed on 2026-12-08 by an agent of the P14-1 comparison: the test
      `r_strikes_a_favorite_out_where_no_deal_is_left_and_keeps_that` failed once in a full
      `cargo test` while other builds ran, and passed 6 times alone and in the next full run.
      Whether the test or the program is at fault is not known.
      Done 2026-12-08. Reproduced under load: 1 failure in
      200 runs of the test, and 1 in 100 runs of the 117 session tests, in its sibling
      `r_on_a_favorite_the_search_did_not_cover_fetches_only_the_books_it_lacks`; the status
      named the stations by system and ID where the test expected their names. Observed: station
      names are fetched beside the jobs and arrive as their own event, and the helper `uncovered`
      waited only for the job; with the test server's names held back 300 ms, four tests failed
      every time. Inferred: the test was at fault, not the program, which words the status from
      the names it has when `r` is pressed. Fix, in the tests only: `View::named` takes in events
      until the names are fetched, and `uncovered` (eight callers) waits for it; no assertion
      loosened, no retry. After: 0 failures in 200 and in 100 runs under the same load, and 64 of
      64 with the names held back. Quick CI row: 794 tests and the example's 4. Review: the 15
      lines read by the orchestrator, no agent review for a change to tests alone.
- [x] P12-3 Favorites in a live view (0031)
      Depends on: P12-4. Areas: `TODO.md` (the orchestrator records it). Model: n/a.
      Acceptance: what was seen, recorded here.
      Marks: exit; user-run, in the terminal view and the page: marking deals, the favorites list
      (`M`) and its keys, `r` on a favorite the last search did not cover, a favorite struck out
      after a search, and the favorites after a restart. Decision: none.
      Done 2026-12-08 for the terminal, user-run on the release build of `3d05a8b`, by the steps
      given for it (`m` on Jita to Amarr after a search from The Forge to anywhere, a search from
      The Forge to The Forge, `M` with that favorite marked `?`, `r` fetching what it lacked, the
      deal keys on a favorite, `Esc` during `r`, a favorite struck out, and a restart): the user
      reported that it works. The page was not tried: its favorites, and its crossed-out text,
      stay unverified.

### Phase 13: EVE login and waypoints

Chosen by the user on 2026-12-08: an EVE login sets the autopilot through ESI, a deal's from and to
as one entry, and the favorites as a list of waypoints (0032). Needs from the user before P13-1: an
application registered on EVE's developer site with the scope `esi-ui.write_waypoint.v1` and a
loopback callback, and its client ID. Chosen by the user on 2026-12-08: the client ID is kept in a
local, gitignored file, not in the repository; the application is to be registered later, so the
phase waits on it. Tasks follow `docs/orchestration.md`.

- [ ] P13-1 EVE login in the terminal (0032)
      Depends on: none. Areas: a new `src/sso.rs` (PKCE, the authorize URL, the loopback callback,
      the token exchange and refresh, the character from the token), `src/main.rs` (`--login`,
      `--logout`), `src/cli.rs`, the data directory, `README.md` (*Login*, options, *Unverified*).
      Model: Opus/high.
      Acceptance: tests against a local stand-in for the SSO: the verifier and challenge, the
      `state` checked, a callback with the wrong `state` or an error refused, the code exchanged,
      a refresh when the access token has expired, a refused refresh asking to log in again, the
      refresh token file written readable by the user alone and deleted by `--logout`; the README
      and `--help` tests; the Quick CI row.
      Marks: full CI, security review, needs the client ID and the callback's port from the user
      (kept in a local, gitignored file, chosen by the user on 2026-12-08; where the program looks
      for it, and what it says when it is missing, is plan).
      Decision: may need one, 0032 updated.
      Text from the SSO is untrusted: the character's name goes to the screen only after control
      characters are taken out. The callback listener binds the loopback address only, answers one
      request, and ends. No request goes to the real SSO in tests.
- [ ] P13-2 Waypoints from a deal and from the favorites (0032, 0031)
      Depends on: P13-1, P12-4. Areas: `src/esi/` (the authorized `POST`), `src/tui/app.rs` and
      `src/tui/session.rs` (keys, the job), the favorites list (P12-4 replaced the window), the help,
      the footer, `README.md`
      (keys). Model: Sonnet/high.
      Acceptance: tests against the local test server that a deal sends its source with the other
      waypoints cleared and then its destination; that the favorites send every station in order,
      with a repeat of the one before left out; that a refused or failed request is said and stops
      the rest; that without a login the key says how to log in; that the keys are listed in the
      help and the footer; the Quick CI row.
      Marks: full CI. Decision: none (0032).
      Keys chosen from those free and reported (`w` is taken by the log; proposed: `g` in the list
      and in the favorites list).
- [ ] P13-3 Login and waypoints in the page (0032, 0027)
      Depends on: P13-2. Areas: `web/src/`, `src/sso.rs` (the redirect flow), `src/esi/browser_store.rs`,
      `README.md` (*The page*). Model: Opus/high.
      Acceptance: browser tests compiled as the Quick CI row does; a test of the redirect's
      `state` and verifier kept across the page load; the Quick CI row; the page built with `trunk`.
      Marks: full CI, security review, needs a callback for the page's address from the user.
      Decision: may need one, 0032 updated.
      Whether the SSO's token endpoint and the waypoint route answer a page across origins is
      found by P13-4, not assumed.
- [ ] P13-4 Login and waypoints in the game (0032)
      Depends on: P13-3. Areas: `TODO.md` (the orchestrator records it). Model: n/a.
      Acceptance: what was seen, recorded here and under both *To verify* lists.
      Marks: exit; user-run, a login in the terminal and in the page, a deal's route and the
      favorites' route set in game, a waypoint set with the character not in game, and `--logout`.
      Decision: none.

### Phase 14: Filter presets

Chosen by the user on 2026-12-08: the filters form's fields saved as named presets and loaded again
instead of typed (0033). Tasks follow `docs/orchestration.md`.

- [x] P14-1 Presets in the filters form and `--preset` (0033)
      Depends on: P12-4 (both change the keys and overlays of `src/tui/app.rs`), P15-1 (the
      footer's keys are written as P15-1 draws them). Areas: `src/presets.rs` (new: the presets, `presets.json` through `text_store`, as `src/saved.rs`
      and `src/favorites.rs`), `src/tui/form.rs` and `src/tui/app.rs` (Ctrl-S, Ctrl-O, the name
      prompt, the list, the overwrite question), `src/tui/session.rs` (saving), `src/tui/ui/`
      (the prompt and the list), `src/options.rs` and `src/cli.rs` (`--preset`, the option table,
      `--help`), `src/main.rs` (the order: saved settings, then the preset, then the command line),
      the help, `README.md` (keys, options, *Files*). Model: Sonnet/high.
      Acceptance: tests that a preset keeps the 13 fields of the filters form as typed, empty ones
      included, and not the bids form's; that Ctrl-S saves under a typed name and asks before
      overwriting one that exists, and that No keeps the old one; that Ctrl-O lists the presets in
      the order saved, `Enter` loads one into the form and leaves the bids form as it was, and `d`
      deletes one; that a loaded value that does not hold is shown as the form's mistake; that
      `presets.json` round-trips, a damaged one is not used and is said, and a missing field keeps
      its value; that `--preset` gives the preset's fields, a command-line option overrides one, and
      an unknown name is an error that names the presets; that names are drawn cleaned of control
      characters; the option table against `--help` and the README (the existing test); the help
      and the footer; the Quick CI row; the page still builds and offers no presets.
      Marks: full CI. Decision: none (0033).
      The use case, from the user: save the filters form's fields under a name and load them again
      instead of typing every field. Ctrl chords do not type into a field today (`form_key`), so
      Ctrl-S and Ctrl-O are free there; whether a terminal passes Ctrl-S is an inference from raw
      mode turning flow control off, to be seen in P14-2.
      Done 2026-12-08. In the filters form, Ctrl-S opens a name prompt (Enter saves the 13 fields
      as typed, a blank name stays, names up to 40 characters and trimmed); a name that is taken
      asks, `y` overwrites in place, `n` or `Esc` keeps the old one and ends the save. Ctrl-O lists
      the presets in the order saved in the popup window of the other lists; `Enter` types one into
      the form without checking it (a value that no longer holds is the field's mistake on apply),
      `d` deletes at once; the bids form is untouched, and Ctrl-S and Ctrl-O do nothing there.
      `presets.json` holds `{"presets": [{"name", "fields"}]}`, fields keyed as in `settings.json`;
      a damaged file, an unnamed or repeated entry and a wrong-typed field are left out and said.
      `--preset NAME` (view and `--report`): saved settings, then the preset, then the command line
      (`presets::starting`; `--report` starts from the defaults as before); an unknown name is an
      error listing the presets, checked before the static data loads; with `--scan-stats`,
      `--update-static` or `--clear-cache` it is an error (the agent's addition). The page offers no
      presets (`App.offers_presets`, false in the page; the browser keeps Ctrl-S and Ctrl-O). To fit
      80 columns the terminal's filters footer says `Tab move` for `Tab, Up, Down move` and the
      opening form `Esc quits` for `Esc or Ctrl-C quits` (Ctrl-C still quits); ADR 0033 and the
      README record it. Shared on the way: `Field::key`, `Field::said`, `Settings::set_typed`,
      `text_store::read_list`/`not_used`/`left_out` (favorites use them), `edit_line` (the find and
      name prompts), `Options::read_settings`. Quick CI row on the task's branch: 774 tests and the
      example's 4; `trunk build --release` passed. Mutations: 54 of the first version, all caught
      after two tests were fixed or added; 31 after the review fixes, all caught but one that only
      the wasm build reaches (`offers_presets = false` in `src/tui/web.rs`); `main.rs`'s wiring has
      no unit test. Reviews on Sonnet/medium: correctness none but a name with spaces that
      `--preset` could not pick (fixed, tested); `/simplify`'s findings acted on, except
      `Option<Presets>` for the page (a bool kept). Run by hand with scratch directories: the error
      paths of `--preset`; not against ESI or in a terminal (P14-2).
- [x] P14-2 Presets in a live view (0033)
      Depends on: P14-1. Areas: `TODO.md` (the orchestrator records it). Model: n/a.
      Acceptance: what was seen, recorded here.
      Marks: exit; user-run, in the terminal: saving two presets, loading each and searching,
      overwriting one, deleting one, `--preset` with an option that overrides it, and the presets
      after a restart. Decision: none.
      Done 2026-12-08, user-run on the release build of `3d05a8b`, in a terminal. Reported working:
      Ctrl-S (so the terminal passed it), Ctrl-O, the question before overwriting, moving in the
      list with the arrows and `j`/`k`, `d`, `--preset`, and `--min-profit` over the preset's
      value, as expected. The presets after a restart are inferred from `--preset`, which starts a
      new run that read the saved file; a restart of the view was not reported on its own.
- [x] P14-3 The fields an older preset lacks marked on loading (0033)
      Depends on: P14-2, P11-13. Areas: `src/tui/form.rs` (`Form::load`, the marks, what clears
      them), `src/tui/ui/forms.rs` (the labels, the note), `src/tui/app.rs` or the session where
      the form is applied and a preset saved, `README.md` (presets), ADR 0033.
      Model: Sonnet/medium.
      Acceptance: tests that loading a preset without some of the filters form's fields marks
      exactly those, their labels red, with a note naming them by label as kept as they were and
      Ctrl-S to save them; that a preset with every field marks none and shows no note; that a
      marked field's mark goes when it is typed in or toggled, and every mark and the note go when
      the form is applied (also where it has mistakes), when a preset is saved, and when another
      preset is loaded, which marks its own; that a marked field is not a mistake and the form
      applies with it; that a mistake still reads as one beside a marked field; the filters form at
      80x24 and 120x40 with two fields marked; the Quick CI row.
      Marks: full CI; user-run, in the terminal: loading a preset saved before P11-13 shows the
      marks and the note, and saving it again clears them. Decision: none (0033 updated).
      Chosen by the user on 2026-12-09, after loading presets saved before P11-10 and P11-13: the
      fields a preset lacks shown in red on loading, with a note; the marks go on typing in the
      field, on applying the form, on saving a preset, and on loading another. Plan: the note's
      wording (proposed: "Not in the preset, kept as they were: Min item ROI %, Contract count.
      Ctrl-S saves them into it."), how a marked label and a mistake are told apart (a mistake
      also reddens the value and the text beside the field), and whether the page, which offers
      no presets, needs anything; the agent proposes them. `--preset` on the command line is left
      as it is.
      Done 2026-12-09 (15cb2ae, the agent's 67e67c5 put after the P15-2 plan). `Form.unsaved` in
      `src/tui/form.rs`: `load` marks each field of `FIELDS` the preset lacks; typing in a field or
      toggling it takes its mark off; `apply` in `src/tui/session.rs` takes all off once
      `prepare` accepts the form, and `save_preset` does too. A marked label is red; a mistake
      reddens the label and the text beside the field and wins where a field has both. The note,
      after the form's own note: "Not in the preset, kept as they were: Min item ROI %, Contract
      count. Ctrl-S saves them into it." Chosen by the user on 2026-12-09: the marks stay when
      applying is refused, after `/code-review low` found that the first version, which followed
      the plan's "also where it has mistakes", took them off then; the agent's proposals (the
      wording, the label alone red, nothing in the page, which offers no presets) accepted with
      the landing. Observed in the render tests: at 80x24 the 18 fields take rows 1 to 18 and the
      note rows 19 and 20, the empty row left out; at 120x40 the note is one line after an empty
      row, and only the two marked labels are red. Inferred, not rendered: a third note row at
      80x24 would be cut (P15-2 addresses the layout). Correction to the brief: a mistake does not
      redden the field's value, which is drawn plain. Not covered by a test: a successful apply
      closes the form, so marks left after it could not be seen; a mutation that never clears on
      success is not caught. Mutations, by hand: 6, 5 caught. Quick CI row on 15cb2ae, run by the
      orchestrator with `pipefail`: 962 library tests, 5 more than at P11-14, 1 ignored, plus 4 of
      the example. No page code changed; trunk was not run. Reviews: `/code-review low`, the
      finding above, acted on; `/simplify` was not run. Not seen in a running terminal: the
      user-run mark is open. The note says "Ctrl-S saves them into it", while Ctrl-S asks for a
      name and saving into the loaded preset means typing its name and confirming the overwrite.
      User-run, 2026-12-09, in the terminal, on the release build of a5a562f (with P15-2), by the
      steps given for it (an older preset loaded, the red labels and the note, a mark taken off by
      typing, a refused apply keeping the marks, an accepted one, and the preset saved again under
      its name): the user reported that it works as expected, with no step differing.

### Phase 15: Footer legibility

The user on 2026-12-08: the key line at the bottom, drawn dark gray, is hard to read; it is to use
the main view's white and yellow, with the keys in yellow. Tasks follow `docs/orchestration.md`.

- [x] P15-1 The footer's keys in yellow, the rest in white
      Depends on: P12-4 (it adds the favorites list's footer to `src/tui/ui/mod.rs`). Areas:
      `src/tui/ui/mod.rs` (`footer_keys`, `draw_footer`), `src/tui/ui/tests.rs`, `README.md` if it
      describes the footer's look. Model: Sonnet/medium.
      Acceptance: tests that in every footer line (the `footers()` table of the UI tests, the page's
      lines included) each key is drawn yellow and each word that says what it does in the default
      white, no part of the key line is dark gray, and the text is unchanged; that a line cut at a
      narrow width keeps the styles of what is left; the status line keeps its own colours (cyan,
      red, bold); the Quick CI row; the page built with `trunk`.
      Marks: full CI. Decision: none.
      The footer's text is one string per state today, keys and words mixed in two forms
      ("f filters v bids" and "Tab, Up, Down move  Enter runs"); writing each line as pairs of keys
      and words, and drawing the pairs as spans, is the plan, rather than guessing keys from the
      text. Seen by the user in the next live check (P12-3 or P14-2).
      Done 2026-12-08. Each footer line is data, `Footer { pairs, gap }` in `src/tui/ui/mod.rs`:
      `dense` (one space between pairs) for the two lists, `spread` (two) for the rest, and
      `quits` adds the quit pair outside the page. `Footer::spans` draws each key yellow and its
      words and the gaps in the default style; `text::cut_spans` cuts a line keeping the styles,
      the ellipsis taking the style of the span the cut falls in. Keys of several words are drawn
      whole as keys ("Up, Down, PgUp, PgDn", "any other", "Esc or Ctrl-C"). The text of every line
      is unchanged (the existing literal table of the UI tests). Quick CI row on the task's
      branch: 735 tests and the example's 4; `trunk build --release` passed; 7 mutations, all
      caught. Review on Sonnet/medium, correctness and cleanups in one pass: no defect; cleanups of
      low confidence not acted on (the test-only `footer_keys`, a second char count in
      `cut_spans`, small allocations per frame). The page's drawing of the default colour is
      inferred from Ratzilla mapping `Color::Reset` as for other text, not seen.
- [x] P15-2 Forms that scroll where their fields do not fit (0035, 0033)
      Depends on: P14-3. Areas: `src/tui/ui/forms.rs` (the layout of a form, the scroll, the
      hidden-field lines), `src/tui/form.rs` if the form keeps an offset, `src/tui/ui/tests.rs`,
      `README.md` (the forms), ADR 0035 and ADR 0033 (what they say of the 80x24 layout).
      Model: Sonnet/medium.
      Acceptance: tests that where a form's fields and notes do not fit, the fields scroll so the
      focused one is always in view, moving by Tab, Up, Down and Shift-Tab, the first and the last
      field included and wrapping from the last to the first; that the notes (a note, a mistake,
      the marks of a loaded preset, the focused field's hint, the bids form's text) keep their
      rows at the bottom; that a dim line says how many fields are hidden above and below where
      some are, and nothing where all fit; that nothing scrolls at 120x40; that the empty row above
      the notes and the focused field's full hint under the form are always shown again, as before
      P11-13; the filters form and the bids form at 80x24 with a note and a mistake, and the
      filters form at 80x24 with the marks of a loaded preset; the page's forms, which draw
      through the same code; the Quick CI row; the page built with `trunk`.
      Marks: full CI; user-run, in the terminal at 80x24: moving through the filters form, a
      mistake, and loading an older preset. Decision: none (0035 and 0033 updated).
      Chosen by the user on 2026-12-09: the fields scroll with the focused one kept in view, the
      notes pinned at the bottom, a dim line where fields are hidden; P11-13's shorter notes undone
      (the empty row and the full hint shown again); both forms, in the terminal and the page;
      run after P14-3, which changes the same code. Plan: the wording of the hidden-field lines
      (proposed "↑ 3 more" and "↓ 2 more"), whether they take a row of their own or share one, and
      how few rows a form may have before it shows nothing but the focused field; the agent
      proposes them.
      Done 2026-12-09 (975c119). `draw` in `src/tui/ui/forms.rs` works out per frame which fields
      are shown (`window`, from the focus alone; no offset kept in the form): the notes keep their
      rows at the bottom after an empty row, the fields take the rows left, at least 3 (`LEAST`),
      and the notes are cut from their end where even that does not fit; the window is centred on
      the focused field as far as the ends allow, with "↑ N more" and "↓ N more" in dark gray on
      rows of their own where fields are hidden. The focused field's full hint or mistake is under
      the form again at every size, and the empty row always. Chosen by the user on 2026-12-09,
      from the agent's proposals: the centred window, which moves on most steps and by two fields
      where it loses a field to a hidden-field line, the lines' wording and rows, and the least of
      3 rows. Observed in the render tests: at 80x24 the filters form with a note and a mistake
      shows 16 of 18 fields and "↓ 2 more" with the focus at the top, "↑ 2 more" with it on the
      last; with a loaded older preset's marks, 15 fields and "↓ 3 more"; the bids form with a
      short note and a mistake fits; at 120x40 nothing scrolls. Observed in a unit test: for 1 to
      20 fields in 1 to 24 rows, the focus is always shown. Inferred, not rendered: the fallback
      below 3 rows, the focused field alone. Mutations, by hand: 8, all caught; the least of 3
      rows by one test only. A doc comment that said the window moves by at most one field was
      corrected by the orchestrator to two. Quick CI row on 3ae207f, run by the orchestrator with
      `pipefail`: 968 library tests, 6 more than at P14-3, 1 ignored, plus 4 of the example; the
      comment's correction rechecked with `cargo fmt --check` and clippy. `trunk build --release`
      passed, run by the agent. Reviews: `/code-review low` found nothing; `/simplify` was not
      run. Correction to the P11-13 and P14-3 records: from P15-2 on, the filters form at 80x24
      with a note and a mistake scrolls, with 16 of its 18 fields shown, rather than fitting.
      Not seen in a running terminal or the page: the user-run mark is open.
      User-run, 2026-12-09, in the terminal, on the release build of a5a562f, at 80x24: moving
      through the filters form, all 18 fields fit with the focused field's hint under them and the
      empty row, since a mistake takes the hint's row and does not add one; the orchestrator's
      steps had said wrongly that a mistake alone would make the form scroll. With a From of a
      long name that does not exist, whose mistake takes two rows, the user reported that the
      fields scroll. The pasted screen was of the form before Enter; the scrolled form was not
      pasted. Not seen: the page.

### Phase 16: Extra costs of a haul

Chosen by the user on 2026-12-08: a fixed extra cost and an extra cost per jump, as options and on
the filters form, counted in each haul's profit and return (0034). Tasks follow
`docs/orchestration.md`.

- [x] P16-1 `--extra-cost` and `--extra-cost-per-jump` (0034, 0033, 0012, 0013)
      Depends on: P14-1. Areas: `src/options.rs` and `src/cli.rs` (two fields, the option table,
      `--help`), `src/presets.rs` (`FIELDS`, 15 fields), `src/tui/form.rs` (the filters form),
      `src/deals/` (where profit, return and profit per jump are worked out for a deal and its
      others, `Params`, the search's bounds), `src/engine.rs` and the items of interest's scoring if
      they compute profit apart, `src/tui/ui/` (the cost column, the details pane), the help,
      `README.md` (options, the form, the list's columns, *Limitations*), ADR 0033 (15 fields).
      Model: Opus/high.
      Acceptance: tests that the two options parse ISK amounts as the others do, default to 0, are
      on the filters form after the collateral, are saved with the settings, and are in a preset
      (an older preset without them keeps the form's values); that a deal's profit is sales minus
      goods, tax and extra, its return profit over goods plus extra, its cost column goods plus
      extra, and its per-jump extra the per-jump amount times its own jumps (0 in one system),
      for a row and for each of its other places; that `--budget` limits the goods alone; that
      `--min-profit`, `--min-roi` and the sorts see the net figures; that a change of either field
      searches in memory without a scan; that the search's randomized oracle tests (ADR 0012, 0013)
      pass with random extra costs, so the bounds stay bounds; the details pane's lines; the option
      table against `--help` and the README; the Quick CI row; the page built with `trunk`.
      Marks: full CI. Decision: none (0034).
      The use case, from the user: add a fixed amount and an amount per jump to the total cost of
      a haul, with the route settings in force. A fixed extra does not change which goods fill a
      pair, nor does a per-jump extra on one route, so the fill should need no change (inference,
      to be confirmed in the code). Whether a change of the two fields is searched in memory follows
      ADR 0021: they change no query.
      Done 2026-12-08. `Extra { fixed, per_jump }` is in `Params.extra` and on each `Deal`; a deal's
      profit is the lines' profit minus `extra.of(jumps)`, made in one place where the search builds
      the deal, and each other place (ADR 0019) is charged its own jumps; `total_cost()` (goods and
      extra) gives the cost column, the details, `--report` and the re-check totals, and `roi()` is
      profit over it; `--budget` limits the goods alone. The details pane and `--report` show
      goods, fixed extra and per-jump extra apart when an extra is set (`Deal::cost_parts`). The
      pair bound of `bounded` has the extra of the pair's jumps taken off, exact since every deal of
      a pair has its jumps; the ROI and per-m³ bounds stay upper bounds, looser. The fill is
      unchanged, confirmed by the code and by a random test (the same lines, cost and sale over 484
      deals). Items of interest are scored net, with a profit floor of 0 stated in `score`; a
      favorite's figures come from the deal. The form has 15 fields, the two after Collateral; it
      fits 80x24 with 2 rows to spare; presets hold 15 fields (ADR 0033). Quick CI row on the
      task's branch: 794 tests and the example's 4; `trunk build --release` passed; 34 mutations,
      all caught. Reviews: read-only correctness on Sonnet/medium found the re-check marking a haul
      that earns less than its extra as gone, since `without_minimums` zeroed minimums that a net
      profit can fall below (fixed: minimums of minus infinity there, three tests that failed
      first; the row now reads below the minimum with its figures); `/simplify`'s findings acted
      on, except moving the extra off `Deal`. The program was not run (the harness refused the
      scratch directories): P16-2.
- [x] P16-2 Extra costs in a live view (0034)
      Depends on: P16-1. Areas: `TODO.md` (the orchestrator records it). Model: n/a.
      Acceptance: what was seen, recorded here.
      Marks: exit; user-run, in the terminal: a search without and with each extra cost, the order
      of the list changing, the cost column and the details, `--min-profit` with an extra cost, a
      preset with the two fields, and the options on the command line. Decision: none.
      Done 2026-12-08, user-run on the release build of `3d05a8b`, in the terminal, by the steps
      given for it (a search without extras, then 5M and 500k on `f` searched in memory, the cost
      column, the details' goods and extra lines, `--min-profit` above a haul's net profit, `r`'s
      totals, and `--report` with both options): the user reported that it works, with no step
      differing.
      Correction (2026-12-08, after P14-2): the line above said a preset with the two fields was
      covered by P14-2's check. Neither check's steps saved or loaded a preset with them, so that
      stays tested against key events only, and unverified.
      The user also ran `--cargo 130 --depth 1 --report` with and without `--extra-cost 2M
      --extra-cost-per-jump 150k`; the same haul came first (10 jumps, the same 8 lines), and its
      figures agree with ADR 0034, checked by hand by the orchestrator: profit 8.71M without, and
      8.71M - 2M - 10 x 150k = 5.21M with (521k per jump); cost 2.75M, and 2.75M + 3.5M = 6.25M;
      return 5.21 / 6.25 = 83.4%. Each other place paid its own jumps: 11 jumps 5.06M, 12 jumps
      4.91M, 13 jumps 4.76M, each 8.71M less 2M and its jumps at 150k. With the extras, 540 pairs
      could be profitable against 2,857 without (the pair bound net of the extra), and 3 items
      paid alone in the hold against 1,229 (scored net, with the floor of 0).
