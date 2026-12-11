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
| [0030](docs/decisions/0030-contracts-as-a-source.md) | Public contracts as a source | user on 2026-12-08 for contracts in the search, items no buy order takes valued at 0, carrying only what pays, the viable volume, how the items are shown, and the issuer shown by its ID; after P11-2, for `--contracts` off by default and a cap on a scan's item requests, newest first; after P11-3, for the cap of 500, how a contract competes in the fill, keeping every minimum, and a contract whose items stop partway taken as gone; after P11-4, for titles wrapped by display width; user on 2026-12-09 for the marks of ships and of rigs taken as fitted, the `C` mark, the reason an item is left behind, and, after P11-5 and P11-11, for `--contracts` staying off by default, the cap as an option, and the fetch between scans with its terms; plan for the rest | Accepted |
| [0031](docs/decisions/0031-favorites.md) | Favorites | user on 2026-12-08 for station pairs, the window, the red strike-out until removal, the favorites as the list with the deal keys, and `r` fetching what an uncovered favorite lacks; plan for the rest | Accepted |
| [0032](docs/decisions/0032-eve-login-and-waypoints.md) | EVE login and waypoints | user on 2026-12-08 for the login, a deal as one entry, the favorites as waypoints, and the client ID in a local file; user on 2026-12-09 for that file in the configuration directory, the callback on both loopback addresses, and `--login` and `--logout` used alone; user on 2026-12-10 for `g`, no resend of a waypoint whose answer may be lost, several characters logged in with `--list` and `--logout N`, a character dialog with the jumps to the first waypoint by the shortest and the `0.5..` route, characters not in game dimmed, `g` re-checking them and `G` sending anyway, the location and online scopes in the registration, and no login, waypoints or character dialog in the WASM build, published or served by the user; plan for the rest | Accepted |
| [0033](docs/decisions/0033-filter-presets.md) | Filter presets | user on 2026-12-08 for presets of the filters form, Ctrl-S and Ctrl-O, a question before overwriting, and `--preset`; on 2026-12-09 for marking the fields an older preset lacks; plan for the rest | Accepted |
| [0034](docs/decisions/0034-extra-costs.md) | Extra costs of a haul | user on 2026-12-08 for `--extra-cost` and `--extra-cost-per-jump` on the filters form, in the profit and return but not the budget, over the haul's jumps, the cost column with the extra, and both in a preset; plan for the rest | Accepted |
| [0035](docs/decisions/0035-minimum-return-per-unit.md) | A minimum return for each unit carried | user on 2026-12-09 for a minimum per unit, `--min-item-roi`, a contract held to it as a whole, the field on the filters form and in a preset, and the form's notes made shorter to fit 80x24 (replaced by forms that scroll, P15-2); after P11-13, for a deal that fails the minimum return filled again under a minimum per unit searched between the two, with or without `--min-item-roi`; the details of P11-13 and P11-14 by the implementing agent's proposals, accepted by the user | Accepted |
| [0036](docs/decisions/0036-space-menu.md) | A space menu | user on 2026-12-10 for the menu on space, its reach (the bids dialog, the filters form, their fields, opening and storing a preset), the letter tree by concept, regrouped by narrowing domains with Tab back one level, the key popup with no timeout, and Enter applying and searching again; plan for the rest | Accepted |
| [0037](docs/decisions/0037-assets-and-a-choice-of-sources.md) | Character assets as a source, and a choice of sources | user on 2026-12-11 for assets as a source, a checkbox each for market, contracts and assets with none scanning nothing, assets at the best bid at their station, every character with one a deal, the item hangar and its containers, and *Market* on by default with `--no-market`; plan for the rest | Accepted |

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
      error-limit and rate-limit headers; not checked here. Checked in part by P8-9 on 2026-12-06: a
      scan ran in the page, so, by inference, `X-User-Agent` passes the preflight and the page count
      can be read. `If-None-Match`, the `POST`, and the other headers are not checked.
- [ ] How ESI answers the page's requests with the fetch cache mode `no-store` (0027), which by
      the Fetch standard adds `Cache-Control: no-cache` and `Pragma: no-cache` to them, as recalled
      and not checked here: whether a 304 still comes back for `If-None-Match`, and what it costs
- [x] The public contract routes (0030). Measured by the user on 2026-12-08 (P11-2): no
      `X-Ratelimit-*` headers on either route, 30 minutes of cache for the pages and 1 hour for the
      items, the required fields present. Inferred, not checked: no token-limited group, and 1,000
      contracts a page. The optional fields were not checked one by one.
- [ ] EVE's SSO and the waypoint route (0032): the authorization code flow with PKCE for a program
      without a secret, the callback fixed at registration, the token's lifetime and refresh, and
      `POST /ui/autopilot/waypoint/` with the scope `esi-ui.write_waypoint.v1`, including what it
      answers when the character is not in game. Recalled, not checked.
      Partly checked by the user on 2026-12-10 (P13-4): the developer site accepted the callback
      `http://localhost:8642/callback`; `--login` completed with PKCE and no client secret, EVE's
      page listing only the scope asked for, and named the character from the token; the waypoint
      `POST` with that scope and a station as `destination_id` succeeded (a 2xx; whether 204 was
      not seen). Inferred: the first `g` got its access token by a refresh, so a refresh succeeded.
      With the character not in game, ESI answered with success and nothing was set in game.
      `--logout` with a real login: afterwards `g` said there is no login. Still open: the
      token's lifetime, a refresh token handed out anew, the route's rate-limit group and cost.
      Seen by the user on 2026-12-11 (P13-4): the `w` log gave `Waypoint set: … (204)` for `G` to a
      character not in game and for `g` to one in game, so the status does not tell them apart.
- [ ] A character's assets through ESI (0037): `GET /characters/{character_id}/assets/` with the
      scope `esi-assets.read_assets.v1`, its pages, its cache time, its rate-limit group and token
      cost, the `location_flag` of the item hangar and of a container's contents, `is_singleton`
      on stacked items, and the `location_type` and `location_id` of items at a structure.
      Recalled, not checked. Partly checked by P19-3, by the user on 2026-12-11, one character:
      the route answered 200 with the scope, one page of 84 records, `Expires` an hour after
      `Last-Modified`, group `char-asset` `1800/15m`, 2 tokens a 200; item hangar `Hangar`, a
      container's contents `Unlocked`, ships at a station `Hangar`. Still open: structures,
      several pages, the cost of a 304

## To verify in game

These need a person at the client. Each is an assumption the results depend on.

- [x] The sales tax at the user's Accounting level, against `0.075 x (1 - 0.11 x level)` (0004).
      Checked by the user on 2026-12-01 at level 5: 3.375% of the sale at an NPC station, with no
      broker's fee. Level 4 would give 4.2%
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
- [ ] Whether NPC orders stay available after a trade with them (0020, 0029). How they are
      identified is checked (below); whether their volume stays full is not.
  - Observed on 2026-12-01 on a 365-day sell order: between two snapshots, around a test purchase of
    1 unit, its price fell by 0.11% and it had a new issue time, under the same order ID, with its
    volume still full. It was the only one of the 59 orders of its type in the region that changed.
    Whether the purchase caused it, and whether buy orders do the same, is not known.
  - Measured on 2026-12-01 between two snapshots of The Forge 25 minutes apart. Of 26,322 sell and
    3,010 buy orders over 90 days, none was partly filled, none had a changed volume, and none was
    gone or new. 7 sell orders, all of one type, changed price by at most 0.61%, and no buy order
    did. 76 and 13 had a new issue time, 69 and 13 of them at the same price. Of the player-length
    orders, 26.7% of the sell and 39.4% of the buy orders were partly filled, volumes only fell, and
    no issue time changed without the price. It covers 25 minutes, and not the time a long haul
    takes.
  - A test sale of 1 unit into a long-lived buy order, whose buyer the client names as an NPC
    corporation: ESI then showed the order under the same order ID with its volume full, a new issue
    time, and its price up by 0.19%, all in the same minute.
- [x] How NPC orders are identified (0029). Checked on 2026-12-08 in The Forge (P10-2): only 90 days
      or fewer and 365 days occur; every 365-day order is of a type its station's owner lists as
      supply (sell) or demand (buy) in the static data, and the two looked up in game were NPC
      corporations' while two 90-day orders were players'. Whether an NPC order of 90 days or fewer
      exists was not seen either way, and other regions were not looked at
- [ ] Whether an item in a contract that is assembled, damaged, or a blueprint copy can be sold to a
      buy order, an assembled ship without repackaging it, and the room an assembled item takes
      (0030). The program values blueprint copies at 0
- [ ] That an undamaged, unfitted assembled ship bought in a contract can be repackaged at an NPC
      station, and then takes its packaged volume (0030). The program counts its packaged volume
      and marks every ship "may be assembled: repackage at the source". Seen by the user on
      2026-12-09: contract 238981469 holds an assembled Rattlesnake, which the program had counted at
      50,000 m³.
- [ ] That repackaging a ship destroys the rigs fitted to it, and not those of a T3 cruiser (0030).
      Recalled, not checked; chosen by the user on 2026-12-09 to value such rigs at 0.
- [ ] Whether a rig fitted to a ship in a contract is listed as a record of quantity 1, and a loose
      stack as more (0030). Observed on 2026-12-09: ESI's public items of contract 238945311 carry
      no `is_singleton`, so ESI cannot say an item is assembled. The program guesses that a rig
      record of quantity 1 beside a ship other than a T3 cruiser is fitted, chosen by the user.
      Check with a contract known to hold a fitted ship. Contract 238981469 lists 3 Large Core
      Defense Field Purger II, a rig, worth 210M of its 1.11B sale.
- [x] Whether a waypoint set through ESI reaches the client, for a station and for a list (0032). P13-4
      Reported by the user on 2026-12-10: `g` in the terminal view set the waypoints in game for a
      deal and for the favorites list, the log showing one "Waypoint set" line per station, and it
      worked for a route starting at the station the character was in
- [x] Whether a buy order can be filled from an NPC station in another system within its range (0010).
      Reported as correct by the user on 2026-12-01, for bids with ranges of 2 jumps, 40 jumps, and
      the region, filled from an NPC station 1 jump away in the same region
- [ ] Whether a buy order's range in jumps counts a path through another region (0010). The test
      above does not show it, since the station was next to the bids' system and in the same region
- [ ] Whether a ranged buy order placed in a structure can be filled from an NPC station (0009)
- [x] Jump counts at the same security setting (0008). Checked against Dotlan on 2026-11-30, which
      the user names as matching the game: Jita to Amarr is 34 preferring high security and 11
      fastest, and Jita to Dodixie 15 preferring high security, as here. ESI's `secure` route gives
      45 for Jita to Amarr. More than one 34-jump route is shortest
- [ ] Whether an unpublished item with orders, such as an expired booster, can be bought (0018)
- [x] The import into multibuy of lines that `c` sent from a terminal outside tmux (0023). Checked
      by the user on 2026-12-02: the import worked. The terminal was not named
- [ ] The import into multibuy of lines with a name that has letters outside ASCII or a no-break
      space (0023). Not known to have been among the lines checked on 2026-12-02
- [x] Pasting a station name that `c` or `C` sent into the game's search (0025). Checked by the user
      on 2026-12-02, outside tmux: the search took the names, but found no name with a `(` in it,
      such as `Amarr VIII (Oris) - Emperor Family Academy`; the start up to before the `(` finds the
      station among other matches. Not worked around, chosen by the user on 2026-12-02 (0025)
- [ ] Pasting a station name with characters outside ASCII into the game's search (0025). Not known
      to have been among the names checked on 2026-12-02
- [x] One top deal, end to end: prices, quantities, tax, and jumps (0004, 0012). One deal, of the
      three planned, checked by the user on 2026-12-01 between two NPC stations: the buy orders
      match with and without `--structures`; the sell order matches in price and volume; the item's
      m³ and the route of 1 jump at 0.9 match. Buying 1 unit cost the order's price with no fee;
      selling 1 unit was booked with the fraction of the price dropped and the tax of level 5 with
      its fraction dropped. The journal shows whole ISK only, and no broker's fee or Safety tax
- [x] A haul of a character's own assets (0037): that the items the program counts as in the item
      hangar and its containers are those the game lets the character move into a ship there, and
      that their sale at the destination matches the deal. Checked by P19-6 in part, 2026-12-11:
      a deal with items both in containers and loose in the item hangar was shown with costs and
      a sale that agree (the user, figures checked by the orchestrator); the step of following it
      in game was accepted by the user without the move, haul and sale reported, so the item
      itself stays open. Closed as accepted by the user on 2026-12-11, not checked: the move into
      a ship, the haul and the sale stay **unverified** where they are documented (README, ADR
      0037).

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
  - Measured against the live export on 2026-11-30: 114 regions, 8,490 systems, 13,982 gates with
    both directions counted, 5,211 NPC stations, and 19,846 market items. Download and extraction
    took 5.6 s and 226 MB at peak. The kept file is 2.0 MB and loads in under 13 ms.

### Phase 2: Scan

- [x] Compact orders and the snapshot by type and system (0003)
- [x] `any`, region, and system parsing, with `region:` and `system:` prefixes (0007)
- [x] Source, destination, and route security filters (0008)
- [x] Regions to fetch, from the filters and maximum jumps (0007)
- [x] First pages first, the most tokens the scan can cost shown, and a notice when the scan has to be
      paced (0003). What is shown is 2 tokens a page; an unchanged page costs 1 (0016)
- [x] Mixed `Last-Modified` handled, orders deduplicated, incomplete regions reported (0003)
- [x] Buy-order reach, with the structure rules (0009, 0010)
- [x] `--scan-stats`, and a cold any-to-any scan measured: pages, tokens, time, and peak memory (0003)
- [x] Tests: filters, region choice, reach on hand-built graphs, mixed and incomplete regions
  - Cold any to any with every security filter open, 4 in flight, measured on 2026-11-30: 1,617
    pages in 80 books (40 regions, both sides), 3,255 tokens, 375 MB of JSON, 33.1 s, 376 MB peak
    memory, no retries or errors. Three books had pages from an older snapshot, and all were
    consistent after the second fetch. 1,117,921 sell and 362,488 buy orders kept, 16,942 types on
    both sides, 66,025 orders in structures left out.
  - A repeat seconds later took 1.9 s and 155 tokens, with 1,517 pages from disk, and 619 MB peak:
    reads from disk are not limited by `--max-inflight`, so more pages are parsed at once.
  - Not seen: a scan long enough to span several 5-minute expiries.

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
  - The fill against exhaustive search, on 1,409 small random cases without minimum volumes: 1,390
    exact, 99.88% of the best profit overall, 86.2% in the worst case.
- [x] Live: `--from "The Forge" --to Domain`, and any to any, with the search time recorded here
  - Live on 2026-12-01: `--from "The Forge" --to Domain` had 3,147 pairs and filled 64. Any to any
    with every filter open and no minimum profit had 992,182 pairs and filled 448 to 11,072 by
    sort, in 0.07 to 0.10 s. With the minimum of 1M it had 126,640. Peak memory was 600 to 680 MB.
  - Report lines recomputed from the raw cached orders by a separate script, which reads the rules
    as the program does: 608 of 610 before the merging and 502 of 507 after it, none differing.
  - Item names are not cut: cut to 40 letters, 2,009 of them were the same as another.

### Phase 3.1: Bid filters and source flags

- [x] Flags read from the selling side only, except for structures (0014)
- [x] `--skip-bids`, `--min-bids`, `--min-volume`, `--max-spread`, `--min-imbalance` (0020)
- [x] The destination's sell orders fetched when a filter compares with them (0020)
- [x] Tests: each filter, usable bids, and cargoes checked again from the rules on random worlds
  - Live on 2026-12-01, 100 rows with the hold filled again, as the share of items with a player's
    best bid that lose ISK or cannot all be sold when it goes, and the profit summed over the rows:
    none 55% and 1,347M; `--skip-bids 1` 0% and 938M; `--min-bids 2` 15% and 1,039M; `--min-bids 3` 8% and
    967M; `--min-volume 100` 33% and 1,034M; `--max-spread 20` 37% and 1,179M; `--min-imbalance -50` 36%
    and 1,216M. Counting NPC bids as well, each stays at 33% or above. Only the first ten items of a
    deal were looked at. Correction: the 28% of the profit first given for `--skip-bids 1` was for
    cargoes that were not filled again; filled again it is 70%.

### Phase 3.2: Sales tax by station

The user chose a built-in table, and to use CCP's 50% without a check in game.

- [x] A table of stations with their own sales tax and its end date: Amarr VIII (Oris) - Emperor Family
      Academy, station 60008494, at 50% until 2027-05-10. The rate and the end date are marked as
      unverified (0022)
- [x] The station's tax in the fill, the bounds, the lowest profitable bid, and the figures shown. A
      bound has to use the lowest tax of a system's stations, or it can be too low (0012, 0022)
- [x] The tax of each deal shown where it is not the usual one (0022)
- [x] Tests: the search against evaluating every pair, with stations of different taxes in one
      system, and the end date on both sides
  - On the copy of all regions of 2026-12-01, 1,035 deals to station 60008494 in three reports were
    recomputed from the raw orders by a separate script, at Accounting 0, 3, and 5. None differs. 190
    of them lose ISK at the full tax. The script reads the rules as the program does, so it does not
    settle what is under *To verify in game*.
  - 20 reports against the program before this phase: of 3,781 rows, 2,704 are the same, 738 have
    the lower tax, 326 are new and to the station, and 328 are gone.
  - The search takes as long as before: 0.08 s any to any with every filter open and no minimum
    profit.
  - The end, the display, and the other choices were confirmed by the user on 2026-12-01.

### Phase 3.3: Stations without orders of their own

- [x] A haul to the stations without buy orders of their own, where the first station of the system has
      some (0010, 0024). That first station stood for them, so the haul to them alone was not listed
  - Correction: that the rows do not differ when every station is filled does not hold in general:
    rows differ in four of the 37 reports compared, and 5 of the 6,782 added places earn more than
    every other place filled for their pair.
  - 37 reports, 8 of them of 1,000 deals, against the program before this phase: of 10,572 rows,
    10,562 are the same. The places filled for the same 91,172 pairs go from 155,129 to 161,911,
    4.4% more, and at most 8.5% more in one report.
  - Search time, medians of 9 runs before and after, three searches any to any: 0.10 and 0.09 s,
    0.16 and 0.19 s, 0.10 and 0.10 s. The ranges overlap.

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
  - A re-check that finds a haul left out by the flag toggle or the bid filters says so, as a state
    of its own (0021), and an item no longer in the cargo is said to be no longer carried.
  - Station names are fetched beside the jobs, so a job started meanwhile does not stop them.
  - The plan of a scan is compared with the rate-limit group of the order requests.
  - Restoring the terminal was checked for quitting, Ctrl-C, an interrupt from outside, and panics of
    the UI, of a task, and of a search.
  - Driven in a terminal on an offline copy of the orders, on 2026-12-01: in six runs, 590 lines of
    80 deals in the details were those of `--report` with the same settings.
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
    under the 1.2 GB that ADR 0021 estimated. The scan from the form before it, with its search and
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
    inference.
  - Since then (phase 7), such a re-check is marked `~` and says how many items were re-checked,
    and the tokens ESI says each response cost are summed in the log. Neither was run against ESI,
    so the tokens of this task are still inferred.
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
  - Correction: the error-limit line did not show an error limit of the order requests. It said
    "ESI has not said" through the 1,619 pages of the scan, and "100 errors left, the window resets
    in 55 s" once the average prices had been read at its end. In `u` it said "resets in 54 s" for
    28 s, unchanged, and 44 s after the prices were read again. So it showed the last values of
    `/markets/prices/`. That the order route sends no `X-ESI-Error-Limit-*` headers at all is an
    inference from these two scans. ESI's rate-limiting page says its headers and the error-limit
    headers are exclusive. The hold for no errors left can then come only from the prices route.
  - Since then (phase 7), the line shows only what the order requests send, and says when they send
    none, and the refetch line has "1 page is" for one page. Not seen live yet.

### Phase 4.1: Order export

The game imports several orders at once from pasted lines of an item name and an amount. The user
chose the key, the separator, the copy by `c`, and the price check. The rest is the plan's.

- [x] `e` opens a window with the selected deal's items, one line each: the item's full name, a tab,
      and the units as plain digits. A tab is drawn as spaces there, so only `c` gives tabs
- [x] For the check by hand, chosen by the user: the title has the deal's total cost and the age of its
      orders, to compare with multibuy's total, and beside each line stands its "buy up to" price.
      The source station is not named: the user chose the details for that
- [x] `c` in the window sends those lines, without the prices, to the clipboard through the terminal
      (OSC 52). The window says "sent to the clipboard", not "copied": the terminal may block it, and
      the program cannot tell. A name wider than the screen is said to be cut in the window, and `c`
      still gives all of it
- [x] A deal that a re-check found gone or left out by the filters is not exported. A line says why,
      since its figures are from before the re-check
- [x] The keys in the help, the footer, and a new ADR with its row here (0023)
- [x] Tests: the text to the byte, names with quotes and non-ASCII letters, a long name at 80 columns,
      a deal that changed in a re-check, and what is sent to the terminal
  - Of 27,515 items in the static data, none has a tab, a line break, or two spaces in a row in its
    name, and 113 end in a number, so the amount has to be on every line. The longest is 89
    characters. 38 names have characters outside ASCII: quotation marks, dashes, and in 6 a no-break
    space.
  - Driven in tmux on an offline copy of all regions, on 2026-12-01: 114 item lines of 60 deals were
    those of `--report`, with the same names, units, prices, and costs.
  - tmux 3.8 passed the sequence on with `set-clipboard on`, and dropped it with its default,
    `external`. The same sequence in tmux's pass-through was dropped too, unless
    `allow-passthrough` was on (0023).
- [x] In game: the import of lines with a tab, and the price it buys at. Checked by the user on
      2026-12-01. Lines with a tab are imported and open a multibuy window from the item and the
      amount; pasted prices are ignored, so the "buy up to" prices are checked by hand. The window's
      station list is set to "current station", so the total is comparable with the deal's cost when
      docked at its source station, or with that station chosen
- [x] A row that was gone or left out, and that a later re-check could fetch nothing for, keeps its mark
      and style, and the details say so. Chosen by the user on 2026-12-01 (0021). Left out was not
      driven
- [x] `c` in a terminal outside tmux, and the import of what it sent into multibuy (0023). Checked
      by the user on 2026-12-02. Names with letters outside ASCII stay under *To verify in game*

### Phase 4.2: Station name to the clipboard

The user chose the keys, the text, and which stations are covered on 2026-12-02. The rest is the
plan's, and is listed in ADR 0025.

- [x] In the list, in either pane, `c` sends the selected deal's source station name to the clipboard
      and `C` its destination station name: the whole name alone, with no line break, through OSC 52
      as in the order window. The other delivery stations are not covered (0025)
- [x] A name that is not known is not sent, nor anything in its place, and the footer says why in red:
      not known yet for a station, a structure for a structure. A deal found gone or left out has its
      stations sent (0025)
  - Driven in tmux 3.8 with `set-clipboard on` on the offline copy, with a made-up name with letters
    outside ASCII, a no-break space, and `Ω`: tmux's buffers held the 9 texts written. No deal had a
    structure as its source, and no re-check was driven, so a deal found gone or left out was not.
- [x] Pasting a sent name into the game's search, and `c` and `C` in a terminal outside tmux (0025).
      Checked by the user on 2026-12-02, with the finding on `(` under *To verify in game*. Names
      with characters outside ASCII stay there

### Phase 5: Items of interest

The user chose the score, the rescoring, its coverage by the scan's settings, and `--interest` on
2026-12-02. The rest is the plan's, and is listed in ADR 0015.

- [x] Scores after a full scan, per cargo class, halving every 7 days (0015). The score is the mean
      profit per jump of the 3 best rows of the item alone in the hold, a missing one counting as
      nothing. A scan replaces the pairs its own settings could have found (places, securities,
      jumps, and structures), whose two books it fetched in full; chosen by the user on 2026-12-02
      over covering a pair wherever the scan fetched its two books. The others keep what is left of
      their scores
  - On the offline copy of 25 regions of 2026-12-02, scoring took 0.02 s after a search any to any at
    0.5 and above, and 0.04 to 0.06 s with every security filter open, in which up to 1,744 items
    paid. With the coverage by settings, scoring took 0.00 to 0.05 s in 11 reports. The peak memory
    of a report was 542 to 596 MB in two runs, against 568 to 584 MB before this phase, measured
    before the coverage by settings.
- [x] `interest.json`: load, save, and a corrupt or older file (0015). Version 1. A damaged or older
      file is a warning and is replaced by the next scan. A newer or unreadable one is a warning and is
      left as it is
- [x] `i` refreshes by item or by whole region, whichever costs fewer tokens, and merges (0015). A
      listing of one type is counted as one page. A tie goes to the listings
- [x] `--interest`, and items of interest marked in the view (0015). An `i` before an item's name in the
      details
- [x] Tests: decay, the choice by token cost, and the merge keeping other orders and their ages
  - `--interest` against a local stand-in for ESI built from the offline copy: in 9 reports, 1,220
    deals, the same to the byte as a scan's but for ages.
  - Driven in tmux on that copy: a scan from the form scored 1,361 items and kept 100; `i` fetched
    100 items with 319 requests, 296 listings and 3 books of 23 pages.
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
  - Since then (phase 7), `i` logs and `--interest` writes to standard error the tokens ESI says
    each response cost, and `i` says how many items it fetched in full. Not run against ESI yet, so
    the tokens above are still inferred.

### Phase 6: Documentation

- [x] README with usage, limitations, and ESI use (0017). Each open item under *To verify in game*,
      each unchecked live item of phases 4 and 5, and the tax levels other than 5 (0004) are marked
      as unverified there
- [x] `--help` complete, and checked against the option table by a test
- [x] `--help` wrapped at 80 columns, chosen by the user on 2026-12-02. The help of an option goes on
      under its own column
- [x] The keys in the view's help checked against the keys the list handles
- [x] `TODO.md`, its decision log, and the ADRs brought up to date (0001)
  - Run offline with every directory in a scratch location: the README's Linux paths are those
    printed. Those of macOS and Windows are read from the `directories` crate, and were not tried.
  - The form, find, and popup keys are not checked against a list: they are in the footer, not the
    help.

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
  - The local test server answers as ESI did in the downtime: 502 and 504 with the bodies and
    headers seen, or by dropping the connection.
  - Driven in tmux on 2026-12-02 against a local stand-in for ESI: the error-limit line said "Not
    known until an order request is answered" and then "ESI sends none with the order requests"; a
    re-check with listings older than the book was marked `~`, "Re-checked 5 of 7 items, nothing
    changed in them. 4 listings could not be replaced"; with the stand-in answering 504 after 1.2 s,
    `u` stopped about 23 s after it was pressed with "Stopped: ESI looks unavailable. Nothing was
    changed. See w".
  - Not driven: the downtime named in the view, since the drive began after its window; a test holds
    its text at 11:00:00, 11:05:41, and 11:29:59, and not at 10:59:59 and 11:30:00.
  - Not run against ESI: any of this. The live items of phases 4 and 5 and the item under *To verify
    against ESI* stay open.

### Phase 8: A browser demo

Chosen by the user on 2026-12-05: the view in the browser, linked as **demo** in the README's first
paragraph, on eve_lpstore's decisions as they stand (0027). Done on 2026-12-06; the user published
the repository on GitHub that day.

- [x] P8-1 The library builds for `wasm32` (0027)
      `src/rt.rs`: `JoinSet`, `spawn_blocking` (inline on `wasm32`), `MaybeSend`,
      `rt::time::{Instant, sleep, sleep_until}`, `rt::clock::{Instant, SystemTime, UNIX_EPOCH}`. The
      user agent goes in `X-User-Agent` on `wasm32`. tokio keeps `macros` there, for the `select!`
      of ADR 0026's job stop (correction to ADR 0027; that `select!` runs in a page is inferred).
      Observed by building: getrandom 0.2 needs `js`; rayon ran on one thread under node with correct
      results. The request timeout is set per request, since reqwest's browser client has none.
- [x] P8-2 Static data from text, extracted by a Cargo example (0027)
      `StaticData::from_text` and `StaticData::extract_to(dir)`, which
      `examples/extract_static_data.rs <out-dir>` runs. Run against the real archive on 2026-12-06,
      into `web/data/`: 23 s in a release build, `static_data.json` of 2,565,585 bytes, 413,179
      after `gzip -9`.
- [x] P8-3 The ESI cache behind a store trait (0016, 0027)
      `esi::cache::CacheStore` (`read`, `write`, `prune(limit)`, `clear`); `Cache` does the gzip and
      the 7-day rule over it. `FileStore` (native only) and `MemoryStore`. `EsiConfig::cache_store`
      takes a store in place of `cache_dir`.
- [x] P8-4 The Cache API store (0016, 0027)
      `esi::CacheApiStore::open(name)` on `wasm32`, the time of writing in an `x-written` response
      header; the page falls back to `MemoryStore` without it. Its browser tests are compiled and
      not run, since `wasm-bindgen-test-runner`, a browser, and a WebDriver are missing. Not
      observed: that a read sees a whole write or none, and how long `prune` takes over the 1,600 or
      so entries of a wide scan.
- [x] P8-5 The view without crossterm and tokio's runtime (0027)
      `tui::keys` (crossterm's key types natively, its own on `wasm32`), `rt::spawn` and
      `rt::Task::abort`, `tui::clipboard::copy`, and the terminal loop in `src/tui/terminal.rs`,
      native only. The stop of a task in a page is not observed.
- [x] P8-6 The page: a `web/` crate and Ratzilla's loop (0027)
      `tui::web::View` and the `web/` crate, `eve_trader_web`, a workspace member outside the
      default members. Keys come from a window `keydown` listener. The page fetches
      `data/static_data.json` relative to its address. Release site: wasm 3,073,864 bytes, 1,771,406
      after `gzip -9`; JS 65,777 and 11,243. trunk 0.22.2's `--offline` looks for its tools on
      `PATH` only. `wasm-bindgen` is pinned to 0.2.129 and `wasm-bindgen-test` to 0.3.79. Inferred:
      a resized window keeps the canvas's first size.
- [x] P8-7 Saved files and the clipboard in the browser (0021, 0023, 0025, 0027)
      `text_store::TextStore`: files natively, `LocalStorage` on `wasm32`, `MemoryTextStore` for
      tests; `Engine::with_store`, `Session::with_store`. The clipboard in the page is `writeText`
      from the key press; a later refusal is said in red in the next frame. Inferred: settings saved
      equal to the native defaults open on the page's default too.
- [x] P8-8 The demo's opening form and what a scan costs (0027)
      `Settings::page_default`: The Forge to Domain and, chosen by the user on 2026-12-06, a hold of
      60k. The page has no quit (user, 2026-12-05; `keys::page_action`). The site after `gzip -9`:
      wasm 1,768,966 bytes, JS 11,240, HTML 1,385, about 1.78 MB.
- [x] Review of P8-1 to P8-8 across tasks, on 2026-12-06
      Fixed: a panic shows a banner and says a reload starts the page again; the stores' fallback
      notes are in the opening form's note; the static data fetch ends after 60 s; `ui::IN_PAGE`
      chooses the page's help and footer; a dropped `wasm32` `JoinSet` stops its tasks in cascade;
      the page's ESI requests use the fetch cache mode `no-store`. Not observed in a browser: the
      banner, the time limit, the notes at 80x24, and that a stop ends the fetches.
- [x] P8-9 The demo checked in a browser (0027)
      Reported by the user on 2026-12-06, at a local `trunk serve --release`: the page works, and a
      scan ran. Inferred: ESI's CORS rules let the page send `X-User-Agent` and read the page count.
      Not reported, so unverified: the keys, `u`, `r`, a reload from the cache, the clipboard, the
      station names (the one `POST`), the peak memory, and a request with `If-None-Match`. Checked
      with what was seen, chosen by the user on 2026-12-06.
- [x] P8-10 The Pages workflow (0027)
      `.github/workflows/pages.yml` builds on a push to any branch and deploys on a push to `master`
      only; only the deploy job has `pages: write` and `id-token: write`. trunk 0.22.2 and
      wasm-bindgen-cli 0.2.129 from `cargo install --locked`, wasm-opt version_131 from its tarball
      checked by SHA-256, actions pinned by commit. Pages has GitHub Actions as its source and the
      `github-pages` environment allows deployments from `master` only, set on 2026-12-06. After the
      security review: steps in bash with `pipefail`; a newer push cancels a run in progress except
      on `master`; timeouts of 45 minutes for the build and 10 for the deploy; a check that fails
      the build when `static_data.json` is outside 1,000,000 to 16,000,000 bytes, is not JSON, or has
      fewer than 50 regions, 4,000 systems, 7,000 gates, 2,500 stations, or 10,000 types; the archive
      download HTTPS only, connect timeout 30 s, stall timeout 60 s, at most 512 MiB of archive, 1 GiB
      per file unpacked and 16 MiB per line. Not fixed: the floating runner image and toolchain,
      the repository's Actions settings, the cache's small benefit, the breadth of a macOS path
      pattern in `.betterleaks.toml`, no Content-Security-Policy, and pull requests from forks,
      which are not built.
      Run on GitHub on 2026-12-06: run 47672005484, `master` at `a6e77b6`, built in 11 min 12 s and
      deployed in 11 s; the branch run at `decd9be` built in 8 min 4 s and skipped the deploy. The
      page, the script (71,001 bytes), the wasm (3,088,902), and the data answered 200. Unverified:
      the concurrency, the timeouts, and the branch rule's refusal.
- [x] P8-11 The README's demo link (0027)
      The README's first paragraph links the Pages URL as **demo**; *The page* says how to build it.
      Reported by the user on 2026-12-06: the link opened the deployed page, and a scan ran there.

### Phase 9: Both ways

Chosen by the user on 2026-12-06: `b` sets From and To to the selected deal's two systems, each way,
so the trip back shows beside the trip there (0028).

- [x] P9-1 Lists of places in From and To (0028, 0007)
      Done 2026-12-06. A list is held as `Places(Vec<Place>)` in `src/market/query.rs`, sorted,
      without repeats, and `any` alone when it holds `any`, so the same places in another order are
      the same query. `Query` and `Options` are no longer `Copy`. `Place::text` writes a place so
      that `Place::parse` reads it back; `by_name` holds the rule for a name that is both. Observed
      in the static data: no region or system name has a comma.
- [x] P9-2 `b` for both ways (0028)
      Done 2026-12-06. `Action::Both` in `src/tui/app.rs`; `BothWays` in `src/tui/session.rs`, for
      the session only. Chosen by the user on 2026-12-06: `b` again restores while the From and To
      text is what `b` wrote, and only a change of From or To ends that; the footer drops `F flags`
      for `b both`; what `b` remembers becomes current, and the settings are saved, only when the
      scan's results arrive, for the form as well; `b` restores with no deal selected; From `Y, X`,
      To `X, Y`, X the source.
- [x] P9-3 Both ways in a live view (0028)
      Seen by the user on 2026-12-06 in the terminal view, with the release build of 8e14f18: `b`
      listed trips both ways between Amarr and Jita at a 60,000 m3 hold, and `b` again restored the
      earlier From and To, also after a change of the hold between the presses. The scan after `b`
      logged 1,219 tokens by ESI's count over 611 responses (inferred: 608 bodies and 3 unchanged).
      The screen: "2 deals of 3 pairs", Jita to Amarr 95.4M at 8.67M per jump and Amarr to Jita
      22.3M at 2.02M per jump, each 11 jumps through Ahbazon at 0.4. In the page, the same day: `b`
      listed both trips once the bid filters were eased, `b` again restored From and To, and the
      footer and help list `b`; which build of the page was used is not recorded.

### Phase 10: NPC buy orders left out

Chosen by the user on 2026-12-08: NPC buy orders are left out by default, entirely, and
`--include-npc-orders` brings them back, once how NPC orders are identified has been checked (0029).

- [x] P10-1 Order durations in `--scan-stats` (0029, 0020)
      Done 2026-12-08. Counted in `src/market/durations.rs` over the books as downloaded; samples
      printed with ID, type, station, price, units left, partly filled, range and issue day.
      `LONGEST_PLAYER_ORDER` is public. `MarketOrder.partly_filled` is worked out on reading
      (`#[serde(from = "RawOrder")]`): 56 bytes a record, against 64 with `volume_total`.
- [x] P10-2 How NPC orders are identified (0029)
      Done 2026-12-08, run by the user on a release build of that day: `--scan-stats --from "The
      Forge" --to "The Forge"`, 419 pages, 838 tokens. Observed: only 90 days or fewer and 365 days.
      26,322 sell and 3,010 buy orders last 365 days, as on 2026-12-01; all at NPC stations, none
      partly filled. Of the rest, 256,515 sell and 132,871 buy orders. In game, by the user: a
      365-day buy order (Soil, Jita IV - Moon 6 - Hyasyoda Corporation Refinery) and a 365-day sell
      order (Small Remote Shield Booster I Blueprint, Jita IV - Moon 6 - Ytiri Storage) were issued
      by NPC corporations; a 90-day sell order (Osprey Navy Issue, Jita 4-4) and a 90-day buy order
      (Gravimetric ECM I, Niyabainen VIII - Moon 16) by players.
      The static data export of 2026-12-07 has `corporationTrades` in `npcCorporations.jsonl` for
      184 of 283 corporations. Every 365-day order of the cached Forge books (420,754 orders,
      against 418,718 printed by the scan; the difference is not explained) is at a station whose
      owner lists its type, every sell with a positive number and every buy with a negative one; in
      game the user matched negative to demand and positive to supply. 596 buy and 1,706 sell orders
      of 90 days or fewer are also of types their station's owner trades, so the list confirms an
      NPC order and does not find one by itself. The Forge's region orders held no sell order in a
      structure and 32,868 buy orders in structures; why is not known.
- [x] P10-5 Corporations' trades in the static data (0029, 0018)
      Done 2026-12-08. The kept static data (version 3) holds each NPC station's owner and, per
      corporation, sorted lists of the types it supplies and demands; only the sign is kept.
      `StaticData::trades_as_npc(station, type_id, buy)`. A kept version-2 file is downloaded again
      at start; the page refuses it too. Counted in the export of 2026-12-07: 17,874 trade entries,
      2,866 demand; all 5,211 stations name an owner (186 owners). The deploy workflow's check gains
      a floor of 60 corporations with trades (ADR 0027).
- [x] P10-3 `--include-npc-orders` (0029, 0020)
      Done 2026-12-08. Each order is classified once, in `Snapshot::admit` (`MarketOrder.npc`, set by
      `is_npc_on(statics, side)`); `Index::new` builds the usable buy list through
      `Params::sells_to`. `is_long_lived` stays for `--scan-stats`. Saved as `include-npc-orders`,
      off where the file lacks it. Chosen by the user on 2026-12-08: the flag on `v` as "NPC buy
      orders", not the filters form; NPC buy orders, when left out, not counted for the `1` flag;
      and the re-check's notice `NPC buy orders left out (v)`. `--scan-stats` prints per side the
      orders over 90 days in NPC stations outside their owner's trades.
- [x] P10-4 NPC buy orders in a live view (0029)
      Done 2026-12-08, run by the user on a release build of that day. The static data, version 3:
      2,712,775 bytes, 147,193 (5.7%) more than version 2's 2,565,582, against the estimate of about
      150 KB; 427,752 bytes gzipped at level 9; 184 corporations with 17,874 trade entries, and all
      5,211 stations with an owner. `--scan-stats` on The Forge: 26,322 sell and 3,010 buy orders over
      90 days, all at NPC stations, none partly filled, 0 outside their owner's trades. The view was
      reported working ("P10-4 works") with "NPC buy orders" off and on; which deal changed, and the
      page, were not reported, so the page's form is unverified.

### Phase 11: Contracts as a source

Chosen by the user on 2026-12-08: public item-exchange contracts are bought whole and their items
sold to buy orders; items no buy order takes are valued at 0; only the items that pay are carried,
and the details show every item, with the volume that pays and the total (0030).

- [x] P11-1 Contract routes in the ESI client (0030, 0003, 0016)
      Done 2026-12-08. `src/esi/contracts.rs`: `Contract` and `ContractItem`, read leniently;
      `contract_items` gives `Listed` or `Gone` (a 204, 403 or 404), an answer that does not count
      towards the job stop of ADR 0026. A contract's items are kept until it expires, at most 90
      days (`keep_until`); `--expire` and revalidation do not ask again before it. An empty body is
      an empty page on that path only. `EsiConfig.on_response`; `format::printable` replaces control
      characters in ESI's text. `examples/count_contracts.rs`, with `--items N`.
- [x] P11-2 What contracts cost (0030)
      Done 2026-12-08, run by the user at about 18:58 UTC on a release build of that day. Observed:
      - Every region: 114 regions, 154 pages, 48,505 contracts (47,652 item exchanges, 527
        auctions, 326 couriers), 36,268 item exchanges not for a corporation. The Forge 34 pages,
        33,570 contracts, 26,245 such item exchanges; Domain 4 pages, 3,010, 2,557; then Heimatar
        1,551 (626), Sinq Laison 1,400 (1,211), Providence 1,270 (371), Metropolis 1,045 (754),
        each on 2 pages; every other region on 1 page, 37 of them with no contract.
      - No response of either route had an `X-Ratelimit-*` header: 34 + 4 + 154 pages and 20 item
        lists, so the example counted 0 tokens. `x-esi-error-limit-remain` was 100 throughout.
      - Pages: `Expires` 30 minutes after `Last-Modified`. Items: 1 hour. `x-pages` gives the page
        count.
      - The items of the first 20 of The Forge's item exchanges: 19 with one line and one unit, one
        with 3; 2 blueprint copies; none asking for items; prices from 3M to 550M ISK.
      Inferred: the routes are in no token-limited group; a page holds 1,000 contracts. Not
      measured: how long thousands of item requests take, and how many contracts are issued per
      hour. Chosen by the user on 2026-12-08: `--contracts` off by default until P11-5; a cap on the
      items fetched per scan, newest issued first. Correction to the question put to the user:
      "nothing asked in return" is known only from the items, so such a contract is fetched and
      then left out.
- [x] P11-3 Contracts in the search and the fill (0030, 0012, 0013, 0020)
      Done 2026-12-08. `src/market/contracts.rs` (listing, the rules, newest first, items fetched 4
      at a time, at most `ITEMS_PER_SCAN = 500`), `Lot` and `LotItem` in `Deal.lots`,
      `Step::Contracts` and `ContractScan` in the engine. Chosen by the user on 2026-12-08, from the
      agent's proposals (ADR 0013 and 0030): a contract's items are asks at no cost in the same fill
      as market goods; each place is filled with market goods alone, then with each of at most 20
      contracts (`MOST_LOTS`), and those that raise the profit are added by gain; each pays its own
      price plus `--min-profit`; the cap of 500 a constant until P11-5. Also chosen by the user: a
      contract is kept only while the deal meets every minimum; a 4xx other than 420 or 429 is its
      own answer at the error limit, on every route; with contracts on, a budget above the last
      scan's is not answered from memory; `r` lists the source region's contracts again; a page
      count over 10,000 (`MOST_PAGES`) is an error for that listing; a contract whose item pages
      stop partway is gone. Correction to a review finding: a contract at no price does not keep
      the early stop of ADR 0012 from firing. Unverified: the time of a scan with contracts, and
      that contract IDs grow with time. Inferred from the code: `i` keeps no contracts, so a search
      with contracts after one scans again.
- [x] P11-4 Contracts in the view and the options (0030, 0023)
      Done 2026-12-08. `--contracts` follows `--structures` in the option table, the filters form
      (then 16 fields) and the saved settings. The details list each contract after the market
      goods, its items green (needed), cyan (other carried) and dark gray (left behind). The scan's
      progress, the log, `--report` and the warnings give the contract scan's counts. `c` copies
      market lines only. Chosen by the user on 2026-12-08: the issuer shown by ID; no order window
      for a deal of contracts alone, and `c` never sends an empty OSC 52; text measured, cut and
      wrapped by display width (`unicode-width`); `printable` replaces U+200E-200F, U+202A-202E,
      U+2066-2069 and U+061C. Unverified: the page drawing the three colours and wide characters as
      the terminal does; the deal list's alignment with a structure name of wide characters, since
      `src/tui/ui/table.rs` pads by characters (inferred); the `--interest` and `--scan-stats`
      warnings in `src/main.rs`, which no test runs.
- [x] P11-6 Deals with contracts marked in the list (0030, 0014)
      Done 2026-12-09. Found by the user during P11-5; chosen by the user on 2026-12-09: the letter
      `C` and the whole row in purple. `Deal::letters` adds `C` at display time; it is not in
      `Flags`, so `--hide-flagged` ignores it. A colour a row has for another reason wins over
      purple. The flags column holds `P1NSC` at 80 columns. Not checked: the purple in a real
      terminal theme and in the page.
- [x] P11-7 Why a contract item is left behind (0030)
      Done 2026-12-09. Found by the user during P11-5 in contract 238981469: left-behind items sold
      for `-0.00`, without a reason. Chosen by the user: no negative zero, and the reason in words.
      An empty `f64` sum is -0.0, so a sale starts from +0.0 and `format_number` and `short` drop the
      sign of a figure that rounds to nothing. `LotItem.left`: a blueprint copy, else "no room"
      where a usable bid exists, else "no buy order". The best bid is taken after the filters of ADR
      0020. Not seen in a live view: which reason the items of contract 238981469 now get
      (inferred: "no buy order").
- [x] P11-8 Assembled ships and fitted rigs in contracts (0030, 0018)
      Done 2026-12-09. The static data keeps a kind per type from the export's groups: ship
      (category 6), T3 cruiser (group "Strategic Cruiser"), rig (category 7, a group named
      "Rig ..."); version 4, so an older file is downloaded again at the next start. Checked by the
      user on 2026-12-09 with `--update-static` in a scratch directory: 114 regions, 8,490 systems,
      13,982 gates, 5,211 NPC stations, 27,673 market items; 426 ships, 4 T3 cruisers (Tengu,
      Legion, Proteus, Loki) and 673 rigs; the Rattlesnake a ship at 50,000 m³, Large Core Defense
      Field Purger II a rig; the file 2,738,388 bytes.
      Correction, 2026-12-09: the rule, keyed on `is_singleton`, never fired. ESI's public items of
      contract 238945311 carried only `is_included`, `item_id`, `quantity`, `record_id` and
      `type_id` on all 18 items, the Hulk included; the tests passed because their fixtures set
      `is_singleton`. Replaced by P11-9.
- [x] P11-9 Ships and fitted rigs without `is_singleton` (0030)
      Done 2026-12-09. Chosen by the user on 2026-12-09: every ship in a contract, T3 cruisers
      included, is marked "may be assembled: repackage at the source" and counts at its packaged
      volume; a rig record of quantity 1 beside a ship other than a T3 cruiser is taken as fitted,
      valued at 0, "rig, taken as fitted: lost when repackaged"; a record of more, or no such ship,
      keeps its value. That a fitted rig is a record of quantity 1 is a guess. `is_singleton` is
      still read and used by no rule; the test fixtures have the shape ESI gave. Seen by the user on
      2026-12-09 in the terminal view, on a release build of that day: contract 238945311's rigs
      dimmed and said to be taken as fitted, and the Hulk marked as may be assembled.
- [x] P11-5 Contracts in a live view (0030)
      Seen by the user on 2026-12-09, three scans with `--contracts` in the terminal view, on a
      release build of that day, their `w` log lines:
      | scan | order tokens / responses | pages / regions | kept | known before | asked | gone | left |
      |---|---|---|---|---|---|---|---|
      | 1 | 2,910 / 1,532 | 63 / 24 | 29,853 | 6,365 | 500 | 1 | 22,988 |
      | 2 | 892 / 480 | 63 / 24 | 32,641 | 8,408 | 500 | 0 | 23,733 |
      | 3 | 2,123 / 1,643 | 63 / 24 | 32,641 | 8,908 | 500 | 0 | 23,233 |
      Every scan listed 33,192 item exchanges, with 0 pages and 0 items failed. The hold changed
      between scans 1 and 2; scan 3 had the settings of scan 2. From scan 2 to 3 the known count
      rose by the 500 asked and the count left fell by 500, so a scan moves on to the next 500. The
      contract routes cost no tokens by the program's count; the tokens above are the order
      requests'. Correction, 2026-12-09: a contract's items are kept in the cache until the contract
      expires, not for an hour. Not measured: how long a scan with contracts takes; the user saw item
      requests at 10 to 100 a second, so 500 take 5 to 50 s (inferred). Contract 238981469 was
      checked by the user: its price and items matched, and its Rattlesnake is assembled. Not
      checked in game: its volume, and the sale of one item. Checked by the user's choice on
      2026-12-09 with those left open. Chosen by the user on 2026-12-09: `--contracts` stays off by
      default; the number of contracts a scan asks items for becomes an option (P11-10).
- [x] P11-10 Contracts asked per scan as an option (0030, 0033)
      Done 2026-12-09. `Query.contract_scan_count`, 500 by default (`ITEMS_PER_SCAN`), at most
      `MOST_PER_SCAN` = 50,000. Chosen by the user on 2026-12-09: the flag `--contract-scan-count`,
      1 to 50,000, above the 48,505 contracts P11-2 listed; the label "Contract count"; no warning
      without `--contracts`. The flag and the field go through `Options::set` and refuse the same
      values. It is the 17th field of the form and of a preset, saved as `contract-scan-count`.
      Inferred from the code and one test: a changed count with `--contracts` off does not make the
      view scan again (`Session::in_memory`). The page builds without the static data in
      `web/data/`. Not seen: the field in the page.
- [x] P11-11 Contract items fetched in the background (0030, 0026)
      Done 2026-12-09. `Engine::fetch_between_scans` in `src/engine/background.rs`, started by the
      view's session when no job runs and a scan with contracts has left its rules (`Loaded.wanted`).
      Chunks of 40 (`BACKGROUND_CHUNK`), 4 in flight, newest first; the listing read again once its
      earliest page has expired, but not within 60 s; a hold below 20 errors left (`ERRORS_KEPT`);
      a stop after 2 server errors in a row until the next scan; a lock (`Engine.fetching`) shared
      with a scan's contract step. Chosen by the user on 2026-12-09: it starts once the first scan
      has finished and follows the last scan's rules; the progress as a line above the list; the
      20; the page left out (its one thread, inferred); up to 4 contracts asked again at each stop
      (observed in a session test). Esc on a scan resumes the fetch with the rules of the scan on
      screen. Not observed: whether the contract routes send the error-limit headers; without them
      the hold at 20 never applies.
      Closed by the user on 2026-12-09: the user reported the live checks of P11-11 to P11-14 done,
      each issue seen being either fixed or a user error, without the steps one by one.
- [x] P11-12 Contracts found in the background added on a key (0030)
      Done 2026-12-09. `Finds` in `src/market/contracts.rs`, held in `Loaded.found`;
      `Loaded::add_found` applies the scan's rules again and adds to the snapshot;
      `Session::add_found` is `a`. Chosen by the user on 2026-12-09: the list changes only on `a`;
      the count and the key first in the line, so that 80 columns show the key. A running scan
      takes no keys. Inferred, not stress-tested: a contract is neither lost nor added twice.
      Closed by the user on 2026-12-09, as P11-11.
- [x] P11-13 A minimum return for each unit carried (0035, 0013, 0012, 0030, 0033)
      Done 2026-12-09. Chosen by the user on 2026-12-09, after a Pith A-Type Shield Boost Amplifier
      line (2 units, 104M, 423k) of a deal from Irmalin VIII - Moon 13 to Jita: `--min-item-roi`,
      per unit, a contract held to it as a whole, on the filters form and in a preset.
      `Params.min_item_roi` and `returns` in `src/deals/mod.rs`; the fill's walk stops at the first
      unit below the minimum; `pays` holds a contract to it; the pair bound leaves out an offer
      whose cheapest unit at the best bid falls short. `--min-roi` and the option share
      `least_return`, so `0` is refused by both. The field is the 14th of 18, "Min item ROI %".
      Chosen by the user from the agent's proposals: the re-check keeps the minimum per unit; the
      items of interest are scored with it. Observed in tests: the hand-worked figures (a 52M ask
      sold at 54.03M after a 3.375% tax earns 0.40%: left out at 1%, kept at 0.3%). Inferred, not
      proved: the bounds stay bounds. Corrections: labels are at most 15 columns, not 16. Open, not
      chosen: at 80 columns the settings line is cut and can lose "min item ROI" with budget,
      collateral and min ROI set.
      Follow-ups chosen by the user on 2026-12-09: with `--min-item-roi` set, a contract's volume
      "pays its price and the minimums" (`Results.options`); a bad Min ROI % or Min item ROI % reads
      "'1X' is not a percentage above zero, such as 5 or 2.5", and the two percent options refuse a
      value ending in a letter (`5k`, `1.5M`, `2b`, `1t`, `5k%`).
      User-run on 2026-12-09, on a release build of that day: presets work with the new fields
      (P11-10's contract count and the minimum per unit). Closed by the user on 2026-12-09, as P11-11.
- [x] P11-14 A deal that fails the minimum return filled again (0035, 0013, 0012, 0016, 0019)
      Done 2026-12-09. Chosen by the user on 2026-12-09, after lowering min item ROI from 5 to 4,
      with min ROI 7 and min profit 100M, dropped a Jita to Amarr VIII deal (161M at 5.9%): a search
      of the minimum per unit between the two minimums, with or without `--min-item-roi`.
      `Index::deal` fills once; `retried` in `src/deals/search.rs` fills at `--min-roi` and halves
      the range at most 8 times (`HALVINGS`), steered by the return alone, and keeps the lowest
      minimum that meets every minimum. `Deal.min_item_roi` keeps it; the re-check fills under it;
      the details and `--report` say "Min item ROI raised to 4.51% to meet min ROI". Chosen by the
      user from the agent's proposals: these, whole hundredths of a percent, and the upper end at
      `--min-roi` with extra costs too. Observed in a grid oracle of 300 rounds: 4,602 pairs filled
      again, 495 with a deal, all 495 the best of the grid with 8 halvings; with 6, 5 of 495
      differed, the worst 20.7% below in profit. Timings, release, medians of 7, on a test market
      of 400 types and 24,000 orders: 121 ms before and 41 ms after for 50 rows; 121 and 483 ms
      with 10,000 rows asked (8 and 1,244 listed; 352 ms without `--min-roi`). Noted, not changed:
      a re-check lifts the minimum profit, so a contract's volume that pays can differ from the
      listed deal's; whether that marks a row as changed was not checked.
      User-run on 2026-12-09, on a release build of that day: with min profit 1M and min ROI 5%, a
      deal from Onnamon IV - State Protectorate Logistic Support to Jita IV - Moon 4 (8.37M at 7.4%)
      stayed listed when the minimum per unit went from 4% to 1%. Not seen: the planned check of
      Jita to Amarr VIII, nor the "raised" line on a screen. Closed by the user on 2026-12-09, as
      P11-11.

### Phase 12: Favorites

Chosen by the user on 2026-12-08: favorites are station pairs, listed in their own window, struck
out in red while their deal is gone until removed (0031).

- [x] P12-1 Favorites kept and checked against a search (0031)
      Done 2026-12-08. `src/favorites.rs`: an ordered list kept as `favorites.json` through a
      `TextStore`, a bad or repeated entry dropped and counted in a note. Coverage is one rule in
      `src/market/coverage.rs`, shared with the items of interest (ADR 0015); it does not ask for
      the sell book where goods land. Chosen by the user on 2026-12-08: a covered favorite not in
      the list gets its own deal from `between`, and is struck out only if that finds none. Names
      from the file are not cleaned when read.
- [x] P12-2 The favorites window and its keys (0031)
      Done 2026-12-08. `m` marks or unmarks, shown as `+` beside the re-check mark; `M` opened a
      window, since replaced by the list of P12-4. Footers as chosen by the user: `s/S sort` gives
      way to `m/M fav`. Each search answers the favorites from its own index
      (`deals::search::search_with`, `Engine::search_with`). Crossed-out red in the page: drawn by
      reading Ratzilla 0.3.1's WebGL2 backend and beamterm's shader, not seen in a browser. Fixed
      after the review across P10-1, P11-1, P12-1 and P12-2: `--scan-stats` and `--report` take
      control characters out of printed names and ESI's error text.
- [x] P12-4 The favorites as the list, with the deal keys (0031)
      Done 2026-12-08. `M` switches to `Listing::Favorites` and back; the deal keys work on a
      favorite's row; `m` and `d` remove, `K` and `J` move; `Enter` selects its deal in the search's
      list; `f v u s S F b i` go back to the search's list. `?` marks a favorite the last search did
      not cover. `r` on it fetches through `Engine::refresh` only the whole books not held in full
      (`Loaded::fetched_for`), then searches in memory (`deals::search::between_each`). A re-check of
      a deal whose stations are a favorite updates it, from either list. Known gap, by inference and
      not tested: a covered favorite can be answered from a sell book whose later page failed, since
      `Engine::missing` counts a book present unless its first page failed (ADR 0031).
- [x] P12-5 A favorite's test that failed once under load (0031)
      Done 2026-12-08. Reproduced under load: 1 failure in 200 runs. Observed: station names arrive
      as their own event, and the test's helper waited only for the job. Inferred: the test was at
      fault, not the program. Fixed in the tests only (`View::named`); 0 failures in 200 runs under
      the same load after.
- [x] P12-3 Favorites in a live view (0031)
      Done 2026-12-08 for the terminal, user-run on a release build of that day: `m` on Jita to Amarr
      after a search from The Forge to anywhere, a search from The Forge to The Forge, `M` with that
      favorite marked `?`, `r` fetching what it lacked, the deal keys on a favorite, `Esc` during
      `r`, a favorite struck out, and a restart: the user reported that it works. The page was not
      tried: its favorites, and its crossed-out text, stay unverified.

### Phase 13: EVE login and waypoints

Chosen by the user on 2026-12-08: an EVE login sets the autopilot through ESI, a deal's from and to
as one entry, and the favorites as a list of waypoints (0032); the client ID is kept in a local,
gitignored file, not in the repository; the application is to be registered later, so the phase
waits on it. Needs from the user before P13-1: an application registered on EVE's developer site
with the scope `esi-ui.write_waypoint.v1` and a loopback callback, and its client ID. Tasks follow
`docs/orchestration.md`. Chosen by the user on 2026-12-09: P13-1 and P13-2 run before the
registration, with a made-up client ID; P13-4 waits for it. Chosen by the user on 2026-12-10: the
application is registered with the scope `esi-location.read_location.v1` as well, for P13-5; the
user tries the login and the waypoints of P13-1 and P13-2 in game before P13-5 starts; the WASM
build (the browser version, published as the demo or served by the user) does not log in, so it
has no waypoints and no character dialog, and P13-3 is dropped.

- [x] P13-1 EVE login in the terminal (0032)
      Depends on: none. Areas: new `src/sso.rs`, `src/main.rs` (`--login`, `--logout`),
      `src/cli.rs`, the data directory, `README.md`. Model: Opus/high.
      Acceptance: tests against a local stand-in for the SSO (PKCE, `state`, the code exchange,
      a refresh, a refused refresh asking to log in again, the token file's mode and `--logout`),
      README and `--help` tests, the Quick CI row.
      Drive: four, named in the Done record.
      Marks: full CI, security review, needs the client ID and the callback's port from the user
      (kept in a local, gitignored file, chosen by the user on 2026-12-08; where the program looks
      for it, and what it says when it is missing, is plan).
      Decision: may need one, 0032 updated.
      Text from the SSO is untrusted: the character's name goes to the screen only after control
      characters are taken out. No request goes to the real SSO in tests.
      Done 2026-12-10. Chosen by the user on 2026-12-09: `sso.json` in the configuration directory,
      `{"client_id", "port"}`, read at run time; the callback `http://localhost:PORT/callback`
      with the listener on both `127.0.0.1:PORT` and `[::1]:PORT`; `--login` and `--logout` used
      alone or with `--verbose`, else exit 2. The refresh token is `login.json` in the data
      directory, written by `FileStore::private` (`src/text_store.rs`): a temporary file created
      new with mode 0600, renamed over. Correction to the plan (the listener bound the loopback
      address only, answered one request and ended), made after the code review and the security
      review: the listener does not end on the first request; only a request for `/callback` with
      a loopback `Host` and the login's `state` (compared in constant time) counts, any other is
      answered 400 and the login keeps listening, up to 5 minutes and 32 connections. Security
      review (Fable/high, one reviewer; no separate verifier ran, the reviewer executed four of
      its findings against loopback listeners and the fixes added tests): the token requests
      followed redirects, so a 307 or 308 resent the code and verifier to the new address (medium,
      observed); fixed with no redirects and HTTPS only. Also fixed: the `::1` gap, the first
      connection ending the login, the request path echoed before `state` matched, no limit on the
      token answer (now 64 KiB, the name 64 characters, the lifetime 60 s to 24 h), a damaged
      `login.json` printed in an error, and a stopped write's temporary file left by `--logout`.
      Not done: revoking the token at EVE on `--logout`, and a warning for a wider mode on a
      `login.json` copied in by hand. The JWT's signature is not checked (ADR 0032). Full CI on
      the commit: 991 passed, 1 ignored, clippy, fmt and wasm clean.
      Drives by the orchestrator on the release build, proxies at an unreachable port: all ten
      passed. The four planned: no client ID file (says where it is looked for and how to add it,
      exits with an error, nothing written); `--login` with a made-up client ID and port, then a
      request with a wrong `state` (the printed address carries the client ID, the scope
      `esi-ui.write_waypoint.v1`, the port and a `code_challenge`; the request is answered 400 and
      the login keeps waiting, where the plan expected it to end; `ss` shows `127.0.0.1:8642` and
      `[::1]:8642` only; no token file); the callback with the `state` from the address and a
      made-up code (the exchange fails at the unreachable proxy, is said, no token file); and
      `--logout` twice on a file put in the scratch data directory (the first deletes it and says
      so, the second says there was no login). The other six: an unusable client ID, a taken port
      on each address, the option conflicts, `--help`, a request without `state` followed by the
      callback over `localhost`, and a silent connection held open while the callback was answered
      in 0.018 s. Unverified: EVE's endpoints, the token answer's fields, the claims,
      refresh-token rotation, whether EVE accepts the localhost callback, and the file's
      permissions on Windows.
- [x] P13-2 Waypoints from a deal and from the favorites (0032, 0031)
      Depends on: P13-1, P12-4. Areas: `src/esi/` (the authorized `POST`), `src/tui/app.rs`,
      `src/tui/session.rs`, the favorites list, the help, the footer, `README.md`.
      Model: Sonnet/high.
      Acceptance: tests against the local test server (a deal sends its source with the other
      waypoints cleared, then its destination; the favorites send every station in order, a repeat
      of the one before left out; a refused or failed request is said and stops the rest; without
      a login the key says how to log in; the keys are in the help and the footer), the Quick CI
      row.
      Drive: three, named in the Done record.
      Marks: full CI. Decision: none (0032).
      Keys chosen from those free and reported (`w` is taken by the log; proposed: `g` in the list
      and in the favorites list).
      Done 2026-12-10. Chosen by the user on 2026-12-10: `g` in both lists; a waypoint request is
      not sent again when its answer may have been lost (a timeout, a dropped connection, a body
      cut off, a 5xx), only after a 420 or 429, and the view says the last station may or may not
      be set; the shorter footer labels `f filter`, `Enter list` and `d/m del`, which keep both
      footers within 80 columns. Correction to the plan for drive 3 (a refresh at the unreachable
      proxy asks to log in again), chosen by the user: a refresh that gets no answer is said as
      "could not be reached" and does not ask to log in again; only a refusal does, covered by a
      session test, since the binary has no way to reach a refusing SSO. The page leaves `g` out.
      Reviews: `/code-review low` found the retried waypoint request (important, fixed by the
      choice above); `/simplify` (four Sonnet/medium agents) led to one shared `cut` in
      `src/format.rs`, one not-logged-in text, the run's state in `waypoint::Run`, and `g` hidden on
      the page through `takes()`. Full CI on the integrated commit: 1013 passed, 1 ignored, clippy,
      fmt and wasm clean. Driven by a drive agent (Haiku/medium) on the release build, judged by
      the orchestrator from its captures: drive 1 (80x24 and 120x40, the user's order data, no
      login, one favorite; `g` on a deal, then `M` and `g` on the favorite), both lists say `Not
      logged in to EVE. Run eve_trader --login, then press g again` (64 columns) and the screen
      above the status is identical before and after `g`, no `login.json` written; drive 2 (`?`
      and the footers), `g` is in the help and both footers, the deals footer 80 columns and the
      favorites footer 79, both uncut, against 76 and 80 before; drive 3 (120x40, a saved login
      and a made-up client ID, `g` on a deal, then `w`), the status says the login could not be
      reached, the log shows the token request failing at the proxy and no waypoint request,
      `login.json` kept at mode 0600. Not checked in this drive: the `--verbose` paths (the capture
      shows the form, not the paths); observed instead, the token request went to the unreachable
      proxy and the user's data and configuration files kept their modification times from before
      the drive. Drive setup, observed: the static data, station names and interest files go in
      the scratch data directory, the order pages in the cache directory, and Enter is taken only
      after about 8 s of start-up. Unverified: the route and its parameters, the scope, a station
      as `destination_id`, the 204 answer, its rate-limit group, the route order in the game
      client, and the answer with the character not in game.
- [x] P13-5 Several characters, and a character dialog for the waypoints (0032, 0008)
      Depends on: P13-2. Areas: `src/sso.rs`, `src/sso/native.rs`, `src/main.rs`, `src/cli.rs`,
      `src/text_store.rs`, `src/esi/` (the authorized location request), `src/graph.rs` (read
      only), `src/tui/waypoint.rs`, `src/tui/app.rs`, `src/tui/session.rs`,
      `src/tui/ui/popups.rs`, the help and footer, `README.md`. Model: Opus/high.
      Acceptance: tests against local stand-ins for the SSO and ESI: the store (a login adds a
      character and keeps the others, a repeated login replaces its own entry, P13-1's file read
      as character 1, mode 0600), `--list`, `--logout N` (an `N` not in the list refused and
      nothing changed, `--logout` without a number says that `--list` gives them), the dialog (the
      jumps by the shortest and the `0.5..` route counted on a small graph with a low-security
      shortcut, `?` and a reason where a location cannot be read, in game or dimmed from the
      online answer, `g` and Enter, `g` on a dimmed one asking again with an answer still cached
      saying when ESI updates it, `G` sending to a dimmed one, Esc sending nothing), the status of
      each waypoint answer in the log, the help and footer, the Quick CI row. No request goes to
      the real SSO or ESI in tests.
      Drive: three, named in the Done record: the command line on a scratch store with two
      made-up characters (`--list`, `--logout 2`, `--list`, `--logout 5`); 80x24 and 120x40 with
      the same store and a made-up client ID, proxies unreachable (`g` on a deal: both characters
      with `?` and a reason that fits 80 columns; Esc and the log (`w`) showing no waypoint
      request; `g`, Enter on character 2 and `g`, `G` on character 1 saying the failed refresh as
      in P13-2, no waypoint request, and with `G` the dialog staying open); 80x24 with no login
      (`g` says how to log in, as in P13-2).
      Marks: full CI, security review, needs from the user the scope
      `esi-location.read_online.v1` added to the registration (the other two are registered).
      The user's run of P13-1 and P13-2 in game is reported (P13-4).
      Decision: 0032 updated (several characters and the dialog, chosen by the user on 2026-12-10).
      Chosen by the user on 2026-12-10, as recorded in ADR 0032 *Several characters and the
      character dialog*: several characters at once, `--login`, `--list`, `--logout N`; the dialog
      with each character's jumps by the shortest and `0.5..` routes, from the location with the
      scope `esi-location.read_location.v1`; after the waypoint was answered with success for a
      character not in game and nothing was set, the online status (scope
      `esi-location.read_online.v1`, recalled), dimming, and the keys `g`, Enter, `G`, Esc;
      Accepted by the user: a character that leaves the game between the check and `g`, with the
      HTTP status of each waypoint answer logged for a later live comparison. The rest is plan.
      The texts speak of characters, not of the game's accounts. Not implemented until the user has
      tried P13-1 and P13-2 in game.
      Done 2026-12-10 (Opus/high), after four review rounds. Built: `login.json` as a list of
      characters (P13-1's single login read as character 1), `--login` adding one, `--list`,
      `--logout N`, `--logout all` (deletes a damaged file too); the three scopes; the character
      dialog with jumps by the shortest and `0.5..` routes, the online status, dimming, `g`, Enter,
      `G` and Esc as chosen; location and online answers kept in memory only, never in the disk
      cache; `Waypoint set: <station> (204)` in the log. User's choice during review: a character
      whose status cannot be read is not dimmed, so `g` sends to it. Security review (Fable/high)
      and two re-checks; fixed: concurrent token saves lost (observed 3652 of 4000 in a forced test;
      now a process lock and `login.lock`, one temporary file per write), bearer requests
      following redirects (now none, HTTPS only), stale temporary files after `--logout N`, a
      damaged file that could not be logged out, a rotation overwriting a newer login of the same
      character (observed; now matched by the old refresh token), a rotated token lost on Esc, on
      quit or after a failed save (now saved off the async worker, retried at the next use and at
      quit, the quit wait bounded at 31 s with Ctrl-C), a lock wait without a deadline (now 10 s).
      Recorded as known in ADR 0032: a save that matched nothing sets the session's filed token
      anyway (harmless, inferred); on Windows a directory link named like a temporary file likely
      fails the sweep (not run). Tests: 1056 lib + 4 passed, 1 ignored; full CI passed on the
      integrated change.
      Drive (Sonnet/medium, counted run on `293af5c`, judged from the files): `--list`,
      `--logout 2`, `--logout 5` refused with the file unchanged, `--logout` without N, a stale
      temporary file deleted, a damaged file refused by `--list` and `--logout 1` and deleted by
      `--logout all`, a directory named like a temporary file left alone; the dialog at 80x24 and
      120x40 with two made-up characters and the SSO unreachable (rows with `?` and a reason, Enter
      closing with the failure said, `G` keeping the dialog open, Esc sending nothing); the help's
      `g` entry and `--help` against the base build (only the documented changes); `g` without a
      login; quit in 0.12 s with nothing on standard error. Unverified: everything against the real
      SSO and ESI (P13-4), ESI's location and online routes and cache times, a real Ctrl-C during
      the quit wait.
      Known gap, not from this task:
      `engine::tests::background::it_stops_after_two_server_errors_in_a_row_and_asks_for_no_more`
      failed once in five full runs under load and passed 8 of 8 alone (observed by the implementer;
      inferred: timing-sensitive). Fixed 2026-12-10 in the test: under load (60 processes at once,
      50 rounds) it failed 45 of 3000 runs, every time on requests for the five contracts the fetch
      had started before the stop, each asked once (observed); inferred: requests sent before the
      stop that the stand-in server, on the test's runtime, read after the fetch returned. The
      check now holds every item request of the fetch to the contracts started before the stop,
      each once, and nothing else after it returns; 0 of 3000 after. The user judged it a
      correction of the check, not a loosening.
- [x] P13-3 Login and waypoints in the WASM build (0032, 0027): dropped
      Dropped by the user on 2026-12-10: the WASM build (the browser version; the published demo
      and a copy the user serves alike) does not log in to EVE. The login, the waypoints and the
      character dialog are the terminal's only. Not implemented; nothing to remove.
- [x] P13-6 Ask for a new login only when EVE refuses it (0032)
      Depends on: P13-5. Areas: `src/sso.rs` (`token_request`, `SsoError`, `needs_login`,
      `oauth_error`), `src/sso/native.rs`, `src/tui/waypoint.rs` (`reason_of_login`, the said
      texts), `src/sso/tests.rs`, `README.md`, ADR 0032. Model: Opus/high. Drive model:
      Haiku/medium (texts of an existing dialog).
      Acceptance: tests against the SSO stand-in: a 400 `invalid_grant` (and `invalid_token`)
      tried once more after a short pause and, refused again, asking for `--login`, a refusal
      followed by success saving and saying nothing; `invalid_client` or `unauthorized_client`
      naming `sso.json`; 429 with and without `Retry-After`, 408, a 403 with a web page as body,
      and 400 `temporarily_unavailable` saying that EVE's login did not answer now, with the
      status and the time from `Retry-After` when given, and no `--login`; the dialog's reason
      and the status line for each; the investigation's tests
      (`repro_a_rate_limited_refresh_is_taken_for_a_refused_login`,
      `repro_the_file_follows_a_rotating_sso_through_logout_2`, commit `1d66a8b`) taken over, the
      first turned around; the Quick CI row.
      Drive: 80x24, two made-up characters, `tools/drive.sh`, the SSO unreachable as in P13-5's
      drive: `g` gives the same texts as on `master` (diff of the dialog's capture against a base
      build's); the help and footers unchanged against the base build.
      Marks: full CI, security review of the diff (Fable/high).
      Decision: 0032 updated.
      Seen by the user on 2026-12-10: after the view, `--logout 2` and a new view, character 1's
      refresh was answered with a 4xx and the dialog asked to log in again; a view started
      afterwards refreshed with the same saved token and worked (observed: `login.json` unchanged
      since the logout). Found by an investigation (Opus/high) on `c74e08c`: every 4xx answer of the
      token endpoint is taken for a refused login (`src/sso.rs` `token_request`), so a rate limit
      or another passing answer asks for a needless `--login`; the file follows a rotating SSO
      through the user's sequence (observed in a reproduction). What EVE answered then is lost
      (inferred, ranked: a rate limit or a 4xx of the server in front of EVE's login; a spurious
      `invalid_grant`; EVE's daily downtime). Chosen by the user on 2026-12-10: only `invalid_grant`
      (and `invalid_token`) asks for `--login`, after one retry after about 2 s;
      `invalid_client` names `sso.json`; every other 4xx says that EVE's login did not answer now,
      with the status and `Retry-After`, and `g` tries again.
      Done 2026-12-10 (Opus/high). The token endpoint's 4xx answers are sorted by OAuth code:
      `invalid_grant` and `invalid_token` are tried once more after 2 s (not on 429 and not with
      `Retry-After`), then ask for `--login`, and later callers get that refusal without a new
      request until the token changes; `invalid_client` and `unauthorized_client` name `sso.json`;
      `invalid_request` and `invalid_scope` are a lasting fault, "EVE's login refused the request",
      with no hint to try again (chosen by the user on 2026-12-10; for `invalid_scope` the log adds
      that `--login` grants the permissions); every other 4xx says that EVE's login did not answer
      now, with the status and the time from `Retry-After` (capped at 24 h; a later day shows its
      date). The `--login` code exchange is never retried; no second request starts once the
      program is quitting. Security review (Fable/high): nothing high or medium; five low points
      fixed (the cap, the clock taken at the answer, the quit wording corrected, no resend to
      queued callers, no retry on 429), and the first refusal is logged when the second try gives
      another answer. Tests: 1093 lib + 4 passed, 1 ignored, on the integrated change with P18-1;
      full CI passed. Drive (Haiku/medium, counted, on `2a4e323` against `02fcff1`, judged from the
      files): with EVE's login unreachable, the dialog and the log are identical to `master`; the
      list, the status after Enter and the favorites differ only by P18-1's footer (the branch
      predates it) and the data's age. Unverified: which answer EVE gave on 2026-12-10, whether
      EVE's login sends `Retry-After` and in which form, which OAuth codes EVE uses for which fault.
- [x] P13-4 Login and waypoints in the game (0032)
      Depends on: P13-2, and P13-5 for its second part. Areas: `TODO.md` (the orchestrator
      records it). Model: n/a.
      Acceptance: what was seen, recorded here and under both *To verify* lists.
      Drive: none; the task is the user's run in game, as its marks say.
      Marks: exit; user-run: a login in the terminal, a deal's route and the favorites' route set
      in game, a waypoint set with the character not in game, and `--logout`; after P13-5, two
      characters logged in, `--list` and `--logout N`, and the dialog's jumps compared with the
      game's route lengths.
      Decision: none.
      Terminal part, 2026-12-10, user-run on a release build of `e272ec2` with the user's
      registration: `--login` completed and `login.json` was written with mode 0600 (observed with
      `ls`); `g` set the waypoints in game for a deal and for the favorites, also from the station
      the character was in. With the character not in game, the request was answered with
      success and nothing was set in game, so the view said it was set: accepted by the user for
      this iteration. `--logout`, then `g` in a new view: "Not logged in to EVE. Run eve_trader
      --login, then press g again". The rest waits for P13-5. The WASM part was dropped with P13-3.
      Second part, 2026-12-10, user-run on a release build of `c74e08c`: after an earlier
      `--logout`, `--list` said no character was logged in; `--login` twice and `--list` gave both
      characters in login order; the character dialog, `g` on the character in game (route set in
      game, dialog closed), `g` on the dimmed one (asked again), `G` (sent anyway) and
      `--logout 2` worked as built (reported by the user, steps 1 to 8); the dialog's jumps by the
      shortest and the `0.5..` route matched the game's routes. Not read: the statuses that the
      `w` log gave for the waypoint to the character in game and to the one not in game, so
      whether ESI answers the two differently stays unverified (accepted by the user). Seen
      afterwards: a new view's refresh of character 1 was answered with a 4xx and the dialog asked
      to log in again, while the next view worked with the same saved token; see P13-6.
      Third part, 2026-12-11, user-run on a release build of `179428d`, with six characters
      logged in: the `w` log after `G` for a character not in game and then `g` for one in game
      gave four lines, `Waypoint set: Heorah VI - Moon 14 - The Scope Publisher (204)` and
      `Waypoint set: Jita IV - Moon 4 - Caldari Navy Assembly Plant (204)` for each. ESI answers
      the waypoint with 204 whether the character is in game or not, so the status cannot tell
      them apart; the dimming in the character dialog stays the only sign. Not reported: whether
      the game set the route for either character this time.

### Phase 14: Filter presets

Chosen by the user on 2026-12-08: the filters form's fields saved as named presets and loaded again
instead of typed (0033).

- [x] P14-1 Presets in the filters form and `--preset` (0033)
      Done 2026-12-08. In the filters form, Ctrl-S opens a name prompt (names up to 40 characters,
      trimmed; a blank name stays); a taken name asks, `y` overwrites in place, `n` or `Esc` keeps
      the old one. Ctrl-O lists the presets in the order saved; `Enter` types one into the form
      without checking it, `d` deletes at once. `presets.json` holds
      `{"presets": [{"name", "fields"}]}`, fields keyed as in `settings.json`. `--preset NAME` (view
      and `--report`): saved settings, then the preset, then the command line
      (`presets::starting`); an unknown name is an error listing the presets; with `--scan-stats`,
      `--update-static` or `--clear-cache` it is an error. The page offers no presets
      (`App.offers_presets`). The terminal's filters footer says `Tab move` and the opening form
      `Esc quits`. Shared: `Field::key`, `Settings::set_typed`, `text_store::read_list`, `edit_line`,
      `Options::read_settings`.
- [x] P14-2 Presets in a live view (0033)
      Done 2026-12-08, user-run on a release build of that day, in a terminal. Reported working:
      Ctrl-S (so the terminal passed it), Ctrl-O, the question before overwriting, moving in the
      list with the arrows and `j`/`k`, `d`, `--preset`, and `--min-profit` over the preset's
      value. The presets after a restart are inferred from `--preset`, which starts a new run that
      read the saved file; a restart of the view was not reported on its own.
- [x] P14-3 The fields an older preset lacks marked on loading (0033)
      Done 2026-12-09. Chosen by the user on 2026-12-09: the fields a preset lacks shown in red on
      loading, with a note; the marks go on typing in the field, on applying the form, on saving a
      preset, and on loading another; and they stay when applying is refused. `Form.unsaved` in
      `src/tui/form.rs`; `apply` in `src/tui/session.rs` and `save_preset` take them off. The note:
      "Not in the preset, kept as they were: Min item ROI %, Contract count. Ctrl-S saves them into
      it." Correction to the brief: a mistake does not redden the field's value. Not covered by a
      test: marks left after a successful apply, which closes the form. The note says "Ctrl-S saves
      them into it", while saving into the loaded preset means typing its name and confirming the
      overwrite. User-run on 2026-12-09, on a release build of that day (with P15-2): the user
      reported that it works as expected, with no step differing.

### Phase 15: Footer legibility

The user on 2026-12-08: the key line at the bottom, drawn dark gray, is hard to read; it is to use
the main view's white and yellow, with the keys in yellow.

- [x] P15-1 The footer's keys in yellow, the rest in white
      Done 2026-12-08. `Footer { pairs, gap }` in `src/tui/ui/mod.rs`: `dense` for the two lists,
      `spread` for the rest, `quits` adds the quit pair outside the page; `Footer::spans` draws each
      key yellow; `text::cut_spans` cuts a line keeping the styles. The text of every line is
      unchanged. The page's drawing of the default colour is inferred from Ratzilla mapping
      `Color::Reset` as for other text, not seen.
- [x] P15-2 Forms that scroll where their fields do not fit (0035, 0033)
      Done 2026-12-09. Chosen by the user on 2026-12-09, from the agent's proposals: the fields
      scroll with the focused one kept in view and the window centred on it, the notes pinned at the
      bottom after an empty row, "↑ N more" and "↓ N more" in dark gray on rows of their own, at
      least 3 rows of fields (`LEAST`); P11-13's shorter notes undone; both forms, in the terminal
      and the page. `draw` and `window` in `src/tui/ui/forms.rs`, worked out per frame from the
      focus. Observed in the render tests: at 80x24 the filters form with a note and a mistake
      shows 16 of 18 fields; with a loaded older preset's marks, 15 and "↓ 3 more"; at 120x40
      nothing scrolls. Inferred, not rendered: the focused field alone below 3 rows.
      User-run on 2026-12-09, in the terminal, on a release build of that day, at 80x24 (one column
      or row less and the program says the terminal is too small): all 18 fields fit with a mistake
      alone, since it takes the hint's row; correction: the steps given had said wrongly that a
      mistake alone would make the form scroll. With a From of a long name that does not exist,
      whose mistake takes two rows, the fields scroll. Not seen: the page.

### Phase 16: Extra costs of a haul

Chosen by the user on 2026-12-08: a fixed extra cost and an extra cost per jump, as options and on
the filters form, counted in each haul's profit and return (0034).

- [x] P16-1 `--extra-cost` and `--extra-cost-per-jump` (0034, 0033, 0012, 0013)
      Done 2026-12-08. `Extra { fixed, per_jump }` in `Params.extra` and on each `Deal`; a deal's
      profit is the lines' profit minus `extra.of(jumps)`, each other place charged its own jumps;
      `total_cost()` gives the cost column, the details, `--report` and the re-check totals, and
      `roi()` is profit over it; `--budget` limits the goods alone. `Deal::cost_parts` for the
      details. The pair bound has the extra of the pair's jumps taken off; the ROI and per-m³ bounds
      stay upper bounds, looser. The fill is unchanged, confirmed by the code and a random test.
      Items of interest are scored net, with a profit floor of 0. A re-check fills with minimums of
      minus infinity, so a haul that earns less than its extra reads below the minimum with its
      figures, not gone.
- [x] P16-2 Extra costs in a live view (0034)
      Done 2026-12-08, user-run on a release build of that day, in the terminal: a search without
      extras, then 5M and 500k on `f` searched in memory, the cost column, the details' goods and
      extra lines, `--min-profit` above a haul's net profit, `r`'s totals, and `--report` with both
      options. The user reported that it works. Correction (2026-12-08, after P14-2): no check saved
      or loaded a preset with the two fields, so that stays tested against key events only, and
      unverified.
      `--cargo 130 --depth 1 --report` without and with `--extra-cost 2M --extra-cost-per-jump
      150k`: the same haul came first (10 jumps, the same 8 lines); profit 8.71M without, and
      8.71M - 2M - 10 x 150k = 5.21M with (521k per jump); cost 2.75M, and 6.25M with; return
      5.21 / 6.25 = 83.4%. Each other place paid its own jumps: 11 jumps 5.06M, 12 jumps 4.91M, 13
      jumps 4.76M. With the extras, 540 pairs could be profitable against 2,857 without, and 3 items
      paid alone in the hold against 1,229.

### Phase 17: CCP's notice in the views

Chosen by the user on 2026-12-10: the page shows EVE data in public and carries no notice of CCP's
rights, which the README does (section 7.1 of EVE's developer license agreement asks for it).

- [x] P17-1 CCP's notice in the help of the page and the terminal
      Depends on: none. Areas: `src/tui/ui/popups.rs` (the help), `src/tui/ui/tests.rs`,
      `README.md` (*The page*). Model: Sonnet/medium.
      Acceptance: a test that the help, in the terminal and in the page, ends with the notice as
      the README gives it ("© 2014 CCP hf. All rights reserved. "EVE", "EVE Online", "CCP", and all
      related logos and images are trademarks or registered trademarks of CCP hf."), wrapped to
      the help's width; the Quick CI row; the page built with `trunk`.
      Drive: two, named in the Done record.
      Marks: full CI. Decision: none.
      The notice is CCP's text, copied as the README has it.
      Done 2026-12-10. The help ends with both paragraphs of the README's *EVE Online* section:
      CCP's notice and "eve_trader is not made by, affiliated with, or endorsed by CCP hf.", the
      second added by the orchestrator beyond the plan's quote, from the same README section. One
      constant in `src/tui/ui/popups.rs`; a test keeps the README and the help's text equal, another
      checks that the help ends with the notice within its width in the terminal and the page at
      80 and 120 columns. Reviews: `/code-review low` returned no findings; the simplify review
      (one Sonnet/medium agent) changed only the tests. Full CI on the integrated commit: 1015
      passed, 1 ignored, clippy, fmt and wasm clean. Driven by a drive agent (Haiku/medium) on
      release builds of the task and of `e272ec2` (80x24 and 120x40, the user's order data, `?`
      and PageDown to the end), judged by the orchestrator from its captures: `--verbose` showed
      the three scratch paths; the last help page ends with the notice whole, wrapped in 2 rows
      plus 1, no row past the frame, and the only rows not in the base's help are the notice's 3
      (compared as sets of rows, not in order); the help has 87 rows at 80x24 and 64 at 120x40.
      The page, built with `trunk build --release` and served on 127.0.0.1: the user reported the
      notice shown whole at the end of the help.

### Phase 18: A space menu

Chosen by the user on 2026-12-10: a menu on the space key in the style of vim's leader key that
reaches the bids dialog, the filters form, each of their fields, and opening and storing a preset,
through a letter tree grouped by concept (0036). Runs after P13-5, which changes the same files.
P18-0 comes first: a tracked drive helper, so that drive agents run scenarios as its calls.

- [x] P18-0 A drive helper for the driven checks
      Depends on: none. Areas: a new `tools/drive.sh`, `docs/orchestration.md` (*Driven check*
      names it). Model: Sonnet/medium. Drive model: Haiku/medium (it reruns an existing scenario).
      Acceptance: `tools/drive.sh` with subcommands `env` (scratch `XDG_*` directories and the
      proxies at an unreachable local port; the data from a source path given as an argument, never
      written to, copied once into a local copy directory also given as an argument and reused by
      later drives, each scenario's scratch directory filled from that copy so the program never
      writes into the source; chosen by the user on 2026-12-10, since copying the 37,611 files from
      the source took about 10 minutes in P13-5's
      drive, observed), `start` (the program in tmux on its own socket at a given size, standard
      error to a file, waiting for a given text with a timeout), `keys` (as `tmux send-keys` names
      them), `wait` (for a text, with a timeout and a non-zero exit when it does not come),
      `capture` (to a named file, plain and with escape codes), `check` (no row wider than the
      terminal, no panic in the standard-error file) and `stop` (by PID); no local paths in the
      file; `shellcheck` clean where it is installed (not installed is said, not failed).
      Drive (chosen by the user on 2026-12-10, since P17-1's captures were deleted after it
      landed): P17-1's help scenario on one build twice, with the helper and with plain `tmux`.
      Marks: none. Decision: none (orchestration tooling, chosen by the user on 2026-12-10).
      Done 2026-12-10: `tools/drive.sh` with `env`, `start`, `keys`, `type`, `wait`, `capture`,
      `check` and `stop` (`tools/drive.sh help`); needs tmux 3.2 or later (3.8 here). Measured: the
      first local copy of the drive data (37,611 files) took 2 min 23 s, part of it with a per-file
      copy since replaced, against about 10 min in P13-5's drive (inferred: a warm file cache;
      unverified); a fresh `env` from the copy takes 0.81 s. The counted drive (Haiku/medium) ran
      P17-1's help scenario with the helper and with plain `tmux` on one build: the captures were
      byte-identical at 80x24 (5 help pages) and 120x40 (2), CCP's notice on the last page, `check`
      ok, no panic or error in standard error. Review: `/code-review low` found that the fill copied
      top-level files only (latent: the data has no subdirectories, observed); the simplify review
      found that a still-running tmux server of the same name would have been joined without the
      scratch environment (inferred, not tried), and `env` removed a run directory without a check;
      fixed, with the environment passed per session and the run and copy directories marked.
      Correction, 2026-12-10: `keys` sent its keys in one `send-keys`, and two quick Escape keys
      reached the program as one, which failed P18-1's drive for the harness's reason. `keys` now
      sends each key by its own `send-keys` and pauses 0.3 s after it (`DRIVE_KEY_PAUSE`
      overrides). Checked by a probe (two escapes 3 ms apart before, 313 ms after) and by P18-1's
      failed step, `p s` then `Escape Escape` in one call, which now returns to the list.
- [x] P18-1 The space menu: its tree, its popup, and the whole dialogs (0036, 0033)
      Depends on: P13-5, P18-0. Drive model: Sonnet/medium with observations (a new popup and key
      mode). Model: Sonnet/high.
      Areas: a new `src/tui/menu.rs`, `src/tui/app.rs`, `src/tui/ui/popups.rs`, the footers in
      `src/tui/ui/mod.rs`, `src/tui/web.rs`, `README.md` (keys).
      Acceptance: tests that every field of `FormKind::Filters` and `FormKind::Display` has
      exactly one leaf and the letters of each level are distinct; Space in the list and the
      favorites opens the popup; Space at `f` and `v` opens the filters form and the bids dialog;
      `p o` and `p s` act as Ctrl-O and Ctrl-S; Esc leaves the menu with nothing changed; a key not
      in the level is said and the popup stays; Space in a text field is typed; no `p` in the
      WASM build; the help lists the tree and the footers `spc menu`; the Quick CI row; the WASM
      build built with `trunk`.
      Drive: five scenarios at 80x24 and 120x40 with the user's order data (the popups at the
      top and at `f`; Space at `f` and `v` against `f` and `v`; a wrong key and Esc, diffed; `p s`
      and Esc twice; the help and the footers against a base build); a sixth on the user's WASM
      build, on 127.0.0.1 (Space opens the popup without scrolling, no `p`).
      Marks: full CI. Decision: 0036.
      The tree, the popup and the keys as ADR 0036 gives them. `f` and `v` keep working.
      Done 2026-12-10 (Sonnet/high). `src/tui/menu.rs` holds the tree as data; Space in the list
      and in the favorites opens it (`Overlay::Menu`), a letter goes down, Space opens the level
      whole, `p o` and `p s` act as Ctrl-O and Ctrl-S; a field letter opens its form focused on the
      field through `App::open_field`, the one place P18-2 changes; a key not in the level is said
      in the popup; Esc leaves the screen as it was (Space no longer clears the status line). The
      WASM build's tree has no `p`. The help lists the tree after the key rows (120 rows at 80
      columns against 94; at 80x24 pages 4 and 5). Footers, chosen by the user on 2026-12-10:
      `q quit` dropped and `r check` shortened to `r chk` to fit `spc menu` (list 80 columns,
      favorites 79); `q` stays in the help. Tests: 1077 lib + 4 passed, 1 ignored; full CI passed on
      the integrated change; `trunk build --release` built. Review: `/code-review low` found
      nothing; 8 of 12 simplify findings taken (the leaf as the menu's one payload, the level kept
      in the overlay, one centring helper, one presets rule). Drive (Sonnet/medium, counted, on
      `2d7c476`, judged from the files): the popups at the top, `f` and `f s`; Esc and a wrong key
      leaving the list as it was (diff empty); Space at `f` and `v` as `f` and `v`; the menu from
      the favorites; `f s r` focused on Route security; the help with every row of the base build
      and the tree added; footers as above at 80x24 and 120x40. `p s`, Esc, Esc and `p o` first
      failed with both Esc keys sent in one burst (read as one key; inferred: the terminal library
      takes two quick escapes as one), and matched the base build with a pause after every key.
      Not run in the drive: the WASM build in a browser (whether Space reaches it rather than
      scrolling). Checked by the user on 2026-12-10 on the WASM build of `2b56d3e`: Space opens the
      menu and the page does not scroll.
- [x] P18-2 One-field dialogs from the space menu (0036)
      Depends on: P18-1. Drive model: Sonnet/medium with observations (new dialogs).
      Areas: `src/tui/form.rs`, `src/tui/app.rs`, `src/tui/ui/forms.rs`, `src/tui/menu.rs`,
      `README.md`. Model: Sonnet/high.
      Acceptance: tests that each leaf opens a dialog with its field alone, its note and the
      current value; Enter applies and searches again; a value that does not read is said and the
      dialog stays open; Esc discards; on/off fields change as in their form; a group followed by
      Space opens its fields together; the Quick CI row.
      Drive: four scenarios at 80x24 (the first also at 120x40) with the user's order data:
      Route security (blank: 0.5) with `0.7`, then the filters form; `x` refused; a group's dialog
      and Tab;
      the structures field toggled.
      Marks: full CI. Decision: 0036.
      Done 2026-12-10 (Sonnet/high). A field's letter opens a dialog with that field alone, titled
      with its label, over the list; a group followed by Space opens its fields together, titled
      "Filters: <group>" or "Bids dialog: <group>"; Space at `f` and `v` is still the whole form.
      The dialog is a `Form` of the fields shown (`Form::field`, `Form::group`, `is_part`), so
      values are applied in one place: Enter applies and searches again, a value that does not
      read is said and the dialog stays open, Esc discards, Space toggles a field that is on or
      off; Ctrl-S and Ctrl-O do nothing in a dialog. The form and the dialog share one row builder,
      so a tall dialog scrolls to the focus. The WASM build has the same dialogs. Tests: 1106 lib
      + 4 passed, 1 ignored, on the integrated change; full CI passed; `trunk build --release`
      built. Review: `/code-review low` raised one finding, judged false (the centring adds the
      borders), and its point on unchecked size arithmetic was fixed; 10 of 14 simplify findings
      taken, one of which restored the bids dialog's paragraph on blank values for its four
      filters. Drive (Sonnet/medium, counted, on `503457e`, judged from the files): `f s r` with
      `0.7` searches again (2 deals of 4 pairs became 1 of 3) and the filters form reads 0.7; `x`
      is refused with the dialog open and Esc leaves Route security blank; `f s Space` holds the
      three security fields and Tab moves between them; `f o s` toggles Structures; a bids field
      shows its note; the whole filters form and bids dialog are identical to `master`; after Esc
      the list differs only by the status line, cleared as `f` then Esc clears it on `master`.
      Not run: an 80x12 terminal (the program needs 80x24; the scrolling has a unit test) and
      the WASM build in a browser; checked by the user on 2026-12-10 on the WASM build of `2b56d3e`
      (Route security with 0.7, the costs group with Tab).
- [x] P18-3 The space menu's tree by narrowing domains, Tab back one level, and `/` search (0036)
      Depends on: P18-2. Drive model: Sonnet/medium with observations (a new search screen).
      Areas: `src/tui/menu.rs`, `src/tui/app.rs`, `src/tui/ui/popups.rs`, `src/tui/ui/` tests,
      `README.md` (*The space menu*), ADR 0036. Model: Sonnet/high.
      Acceptance: the tree and the search are ADR 0036's (chosen by the user on 2026-12-10); every
      field the old tree reached is reached once (a test against `FormKind::*.fields()`); in the
      popup, Tab and Backspace go up one level and close the menu at the top, and the footer names
      them; in the search, Backspace edits the query and, on an empty one, goes back to the top
      as Tab does, and a query with no match says so; Esc closes at once; Tab in a group dialog
      moves to the next field; the help's Space
      row reads `spc` / `open menu >` and the help lists the new tree; the WASM build's tree has
      no `p` and its search lists no preset; tests for the matching and the keys; the Quick CI row.
      Drive: four scenarios at 80x24 and 120x40 (the first and third) with the user's order data:
      the popups at `f` and `f r`, Tab back to `f`, to the top and out, diffed against the list
      before Space; the dialogs of `f w s`, `f r d`, `v d` and `f c Space` with Tab; `/` with
      `ro item`, `way`, `way jumps`, `zzz` and Backspace back to the top; the help's last page.
      Marks: full CI. Decision: 0036.
      Done 2026-12-10 (Sonnet/high). The tree is the one above, kept as data and walked once by
      `menu::walk` for the help and the search; Tab and Backspace go up one level in the popup and
      close the menu at the top; `/` lists the 27 actions (fewer in the WASM build, without the
      presets) by their whole paths, built once per build in a `OnceLock`, matched by the parts of
      the query in order, case-insensitive; Up and Down select and the list scrolls, Enter opens
      the action through the letters' own path. The help's Space row reads `open menu >` and a
      `Space /` row explains the search. Choices of the implementer: the search popup keeps the
      full list's height while typing; a query holds at most 40 characters; Tab and Backspace are
      named in the footer. Tests: 1125 lib + 4 passed, 1 ignored; full CI passed on the integrated
      change; `trunk build --release` built. Review: `/code-review low` found nothing; 10 of 12
      simplify findings taken (the entries built once, one walk of the tree, one helper that keeps
      a selection in view, used also by the presets list and the character dialog). Drive
      (Sonnet/medium, counted, on `dfe0656`, judged from the files): the popups at `f` and `f r`;
      Tab back to `f`, to the top (with `/ search`) and out to the list, which differs from before
      Space only by the status line, as in P18-2; Backspace up from `f r`; `f w s`, `f r d`, `v d`
      and `f c Space` (three fields, Tab to Extra per jump); `/` with 27 entries, `ro item` one
      entry and Enter its dialog, `way` two, `way jumps` one and Enter Max jumps, `zzz` said as no
      match, Backspace on the empty query back to the top, Down three times on the fourth entry;
      the help with `open menu >`, `Space /` and no row of the old tree; the search from the
      favorites. Observed in the drive, from P18-2: a dialog opened from the favorites showed the
      list of deals behind it.
      Correction, 2026-12-10 (fix task, Sonnet/medium): the menu switched to the deals before every
      action it opened from the favorites (observed in the code). Now only the actions that open a
      whole form or a preset switch; a field or group dialog keeps the favorites behind it, Esc
      returns to them, and an accepted Enter shows the deals, as `f` then Enter from the favorites
      does. Tests: 1127 lib + 4 passed, 1 ignored; full CI passed. Review: `/code-review low` found
      nothing; three simplify findings taken. Drive (Haiku/medium, counted, on `75fd0e0` against
      `2b56d3e`, judged from the files, 80x24 and 120x40): the Depth and Min ROI % dialogs over
      the favorites, Esc back to a screen identical to the favorites before Space; Enter, `f` and
      its Esc as on `master`.
      Not run in the drive: the WASM build in a browser; checked by the user on 2026-12-10 on the
      WASM build of `2b56d3e`: the popups and Tab back, Route security with 0.7 searching again,
      the costs group, `/` with `way jumps` and Enter, no match and Backspace to the top, and the
      help's `open menu >` row, as in the terminal.
- [x] P18-4 Tab in a one-field dialog goes back to its menu level (0036)
      Depends on: P18-3. Drive model: Haiku/medium (a key in an existing dialog).
      Areas: `src/tui/app.rs`, `src/tui/menu.rs`, `src/tui/ui/mod.rs`, `src/tui/ui/` and
      `src/tui/session/` tests, `README.md` (*The space menu*), ADR 0036. Model: Sonnet/medium.
      Acceptance (chosen by the user on 2026-12-10 after trying the WASM build): in a dialog of one
      field, Tab discards the value and reopens the menu level the field was chosen from (`f w s`
      back to the `f w` popup), or the search with its query and selection where it was found by
      `/`; Esc still closes the dialog; a group's dialog keeps Tab and Shift-Tab for its fields;
      the whole forms keep Tab; a dialog opened from the favorites goes back over the favorites;
      the one-field dialog's footer names Tab; the WASM build behaves the same; the Quick CI row.
      Drive: three scenarios at 80x24 (the first also at 120x40) with the user's order data: Tab
      from `f w s` after `0.7` back to the `f w` popup, the filters form's Route security blank
      after; Tab from Max jumps found by `way jumps` back to the search; Tab in `f c Space` to
      Extra per jump.
      Marks: full CI. Decision: 0036.
      Done 2026-12-10 (Sonnet/medium). A one-field dialog opened from the menu keeps the menu it
      came from in the form (`Form::back`, set only for a field leaf, gone with the form on Esc
      and Enter); Tab takes it, closes the dialog without applying, and reopens that menu, with
      the search's query and selection where the field was found by `/`. Group dialogs and whole
      forms keep Tab for their fields. The dialog's footer names `Tab back` exactly when Tab
      would go back (`Form::can_go_back`). Tests: 1131 lib + 4 passed, 1 ignored; full CI passed.
      Review: `/code-review low` raised one finding, a stale origin left on `App` after Esc or
      Enter, fixed with the simplify findings by keeping the origin in the form. Drive
      (Haiku/medium, counted, on `feeb097`, judged from the files): Tab from Route security with
      `0.7` back to the `f w` popup at 80x24 and 120x40, and the filters form's Route security
      blank afterwards; Tab from Max jumps found by `way jumps` back to the search with its entry
      selected; Tab in the costs group to Extra per jump, with no `Tab back` there; Tab from a
      dialog over the favorites back to the menu over the favorites, and Esc to a screen identical
      to before Space. Not run: the WASM build in a browser for this key.

### Phase 19: Character assets, and a choice of sources

Chosen by the user on 2026-12-11: the logged-in characters' assets as a source, and a checkbox for
each of *Market*, *Contracts* and *Assets* next to one another, so that a scan takes any
combination of them and none scans nothing (0037). Assets are valued at the best bid at their own
station, every logged-in character's assets are read with one character a deal, the items counted
are those in the item hangar and in containers there, and *Market* is on by default, a positive
checkbox, with `--no-market` on the command line. Needs from the user before P19-3: the scope
`esi-assets.read_assets.v1` added to the application on EVE's developer site, and a new `--login`
with each character. The space menu's *sources* level (ADR 0036) holds the three checkboxes. Tasks
follow `docs/orchestration.md`; P19-1 and P19-2 can run side by side. The design, with what each
task built, is in ADR 0037; the entries below hold what was chosen, reviewed, driven and measured.

- [x] P19-1 *Market* as a source, and a scan with no source (0037, 0033, 0036)
      Depends on: none. Drive model: Haiku/medium (a field on an existing form).
      Areas: the CLI, options, saved settings, presets, the form (*Market* just before
      *Contracts*), the space menu (`m` in *sources*), the engine, the search, `--report`, the WASM
      form's field list, `README.md`, ADR 0037. Model: Sonnet/high.
      Acceptance: tests of the default, the place before *Contracts* on the form and in *sources*,
      toggling, storage in settings and presets, and reading as on without it; `--no-market` in
      `--help` and the README before `--contracts`; Market off with Contracts on finds contract
      deals with no market line; Market off on the form searches in memory with no request; with
      no source a scan and `--report` send no request and say so; Quick CI; the WASM build with
      `trunk`.
      Marks: full CI. Decision: none (0037); its wording and the exit status of `--report` with
      no source go into it.
      Done 2026-12-11, as ADR 0037 (*Implemented in P19-1*) records. Chosen by the user on
      2026-12-11: the stored `"market": false` (not at all when on) over the agent's first
      `no-market` key; a preset without it marked as ADR 0033 marks a missing field, keeping the
      form's value (correction to the plan's "reads as on", which holds for the settings file
      only); the no-source refusal of `i` and `r` on a favorite not in memory; the results
      header's ", without the market", `--report` leaving out the column header of a deal with no
      market lines, and a warning that `--scan-stats` does not apply `--no-market`. Market off
      builds no sell offers; buy orders, bids, the bound and contracts are unchanged.
      Reviews: a correctness review (Sonnet/high) in place of `/code-review low` found one
      important fault, observed with a throwaway test: a scan with Market off rescored the items
      of interest from no sell offers and wiped every stored pair it covered (3 to 0); fixed by
      scoring them with the sell orders whatever the checkbox says, with a test; and an in-memory
      search could fetch the ask books a bid filter needs with no source on, fixed. The simplify
      review's test duplicates removed. Full CI on the integrated tree: 1170 passed, 1 ignored,
      the two examples 4 each, clippy, fmt and wasm clean. Driven by a drive agent
      (Haiku/medium) on `adcf9c6`, judged by the orchestrator from its captures, with the drive
      line's `f` left out since the form is open at start (correction to the drive line) and,
      after a first run without it, `--cargo 60k` added: at 80x24 and 120x40 the form differs
      from `b8166e7`'s only by *Market*'s row (`[x] yes`, before *Contracts*) and the scroll
      ("↓ 2 more" at 80x24); after a search (5 deals of 65 pairs), `Space f s m`, space, Enter
      gave ", without the market", "0 deals of 0 pairs" and the no-source status; `i` was
      refused with the no-source message; the log showed no request after the search;
      `settings.json` held `"market": false`; `--report --no-market` printed the error, nothing
      on standard output, exit 1. WASM build of `adcf9c6` served on 127.0.0.1: the user saw
      *Market* on just before *Contracts*, toggled by space (the first serving lacked
      `static_data.json`, which is not tracked and was copied in). Unverified: none beyond the
      live scans, which the drives do not make.
- [x] P19-2 The assets scope and a reader of a character's assets (0037, 0032)
      Depends on: none. Drive model: Haiku/medium (the command line only).
      Areas: `src/sso.rs`, new `src/esi/assets.rs`, new `src/market/assets.rs`,
      `src/esi/test_server.rs`, new `examples/count_assets.rs`, `README.md` (*Login*,
      *Unverified*), ADR 0037. Model: Opus/high.
      Acceptance: tests against local stand-ins for the SSO and ESI of the four scopes in the
      authorize URL, a login without the scope reported with the `--login` that grants it, every
      page read and a failed page said, the item hangar and its containers kept and everything
      else left out each with its reason, a structure's ID kept, loops and deep chains left out,
      the answer's size bounded; Quick CI. The example is for the user to run in P19-3.
      Marks: full CI, security review (an authorized route and untrusted answers that name
      locations). Decision: may need one, 0037 updated.
      No request goes to the real SSO or ESI in tests. The example sends requests to the live ESI,
      so it is not run by an agent.
      Done 2026-12-11, as ADR 0037 (*The scope and the reader*) records. One wording of what
      grants the scope serves `--list`, `--login` and `SsoError::LacksScope` (`sso::GRANTS_SCOPE`);
      the `scp` claim goes through one filter that drops control, bidi and non-ASCII text. Chosen
      by the user on 2026-12-11: asset answers in memory only, never in the cache directory.
      `examples/count_assets.rs` has no `--base-url`. Correction to the task text: other ESI
      answers have no byte bound, so the bound is the 100-page cap. Reviews: a correctness review
      (Sonnet/high) in place of `/code-review low`, whose two runs returned no text here, found no
      defect; the security review (Fable/high, executed probes) found no high, one medium (cached
      asset pages mode 644, closed by memory only), five low (IDs in the example's errors, item
      IDs in parse errors, `--base-url` sending tokens to any host, one bad `scopes` value failing
      the whole file and a following `--login` losing the other characters, observed) and three
      info findings, all fixed; the simplify review's four changes made. Full CI on the
      integrated tree: 1157 passed, 1 ignored, the two examples 4 each, clippy, fmt and wasm
      clean. Driven by a drive agent (Haiku/medium) on `bf46daa`, judged by the orchestrator from
      its captures: no `sso.json`, `--login` exits 1 listing the four scopes and writes nothing;
      with a made-up client ID the URL's scope holds the four and the login listens on
      `127.0.0.1` and `[::1]` only, nothing written (the login left waiting was ended by PID); a
      saved login without scopes is marked by `--list`. Unverified until P19-3: the route, its
      fields and flags, the `scp` claim, structure locations (a reviewer recalled `location_type`
      `other` for them, which the resolver would leave out), the pages, cache time and rate-limit
      group.
- [x] P19-3 A character's assets measured against ESI (0037)
      Depends on: P19-2. Drive model: none. Areas: `TODO.md`. Model: n/a.
      Acceptance: the counts `examples/count_assets.rs` printed, recorded under *To verify
      against ESI* and in ADR 0037; contradictions with ADR 0037 or P19-2's rules corrected, and
      P19-4's text changed before it starts. Drive: none; the task is the user's run.
      Marks: user-run, the scope added to the application on EVE's developer site, `--login` with
      each character again, and `cargo run --release --example count_assets` with at least one
      character that has items in a station's item hangar, in a container there, and in a ship.
      Decision: may need one, 0037 updated.
      On 2026-12-11 the user reported the application's scopes on EVE's developer site as
      `esi-location.read_location.v1`, `esi-assets.read_assets.v1`, `esi-ui.write_waypoint.v1`
      and `esi-location.read_online.v1`, the four P19-2's login asks for.
      Done 2026-12-11, user-run with the release build of `32d4b91`. EVE's login page first
      seemed to omit the assets permission; that login did not complete (`login.json` was still
      of 2026-12-10). A second `--login` showed four permissions and completed; `--list` then
      showed Havanice Day without the "without the scope" note, so the token's `scp` claim named
      the scope (observed). `--list` after it showed one character where it had shown two (Master
      jacob gone); whether the user removed it or the login dropped it was not established. The
      counts for Havanice Day, the correction (ships at a station flagged `Hangar`, not
      `ShipHangar`) and what was not seen are in ADR 0037 (*Context*). Nothing contradicts P19-2's
      rules or P19-4's text; the structure assets, deliveries, asset safety, several pages and a
      second character stay unverified for P19-4 and P19-6.
- [x] P19-4 Assets in the search and in `--report` (0037, 0013, 0012, 0011, 0019, 0030)
      Depends on: P19-1, P19-3. Drive model: Haiku/medium (the command line only).
      Areas: the CLI (`--assets`), options, saved settings, presets, the engine, `src/market/`,
      `src/deals/` (fill, bound, a deal's character, merging), `src/report.rs`, `README.md`, ADR
      0037. Model: Opus/high.
      Acceptance: tests of an asset's cost (the best usable bid at its station after the tax, 0
      with none), its units as asks ranked with the sell orders and limited to the character's
      quantity, no count against `--budget` and a count in the cost, the return,
      `--min-item-roi` and the collateral, a deal for each character with assets at the source
      and none carrying two characters' assets, structures only with `--structures` and an order
      there, a character lacking the scope skipped with a warning, the bound and pruning random
      test of ADR 0030 extended to assets, `--assets` in `--help` and the README, *Assets* only,
      *Market* only and all three over the local test server, `--report` listing asset lines;
      Quick CI.
      Marks: full CI. Decision: may need one, 0037 updated.
      Deals with real assets are seen only in P19-6, since a drive cannot reach ESI.
      Done 2026-12-11, as ADR 0037 (*Assets in the search and the report*) records. `--assets`
      sits after `--contract-scan-count` in `--help`, the README and `Field::ALL` (correction to
      the plan's "after `--contracts`"). A scan with assets reads every character whose login
      holds the scope through one `sso::SavedLogins` shared with the waypoints. The presets and
      the form row moved to P19-5 (chosen by the orchestrator on the agent's question), since
      presets hold exactly the form's fields. Chosen by the user on 2026-12-11: separate rows,
      the extra buy books, the wording, and exit 0 without a login ("no character is logged in.
      eve_trader --login logs one in, with the scope that reads its assets; the scan goes on
      without assets"). The no-source rule names all three sources. Reviews: a correctness
      review (Sonnet/high) found no important defect and three nits (the fill that a paid sell
      order ended, observed; the re-check's valuing bids; the lone-bid rule in the value), all
      fixed with tests; the simplify review's changes made, among them skipping characters that
      cannot earn (`held_pays`: a pair's fill is skipped where its assets cannot earn in the
      pair's system) and keeping the existing `Held` name. The random bound and pruning test runs
      with assets in 70% of rounds: every bound held (the counts are in the ADR). Full CI on the
      integrated tree: 1193 passed, 1 ignored, the two examples 4 each, clippy, fmt and wasm
      clean. Driven by a drive agent (Haiku/medium) on `7ea963f`, judged by the orchestrator from
      its captures: no login, `--report --assets` warns and its standard output equals the run
      without `--assets`, exit 0; two made-up characters with `--assets --no-market`, each failed
      refresh named, "read for 0 of 2 characters", no deal, exit 0, `login.json` unchanged by
      hash; a login without the scope skipped with the `--login` hint; without `--assets` the
      output equals that of `eb84d3d`. Unverified: every deal with real assets (P19-6), assets
      at structures, several pages, and that an asset's best bid is what it would fetch there.
      User-run on 2026-12-11 with the release build of `9bdbb21`: `--report --assets --cargo 60k
      --from "The Forge" --to Domain`, one character, Havanice Day. Observed: its assets read for
      2 tokens, 19 units at 2 places in The Forge and 631 elsewhere, The Forge's buy orders
      fetched to value them; the best deal was Havanice Day's (Jita 4-4 to Amarr VIII (Oris)),
      66.2M against 63.5M for the same pair without assets, listed next; the assets' 34 m3 took
      the place of 34 units of Photonic Metamaterials, the hold full at 60,000 m3. One line
      checked by the orchestrator: Ocular Filter - Standard, 17,820,000 less 3.75% = 17,151,750,
      less its cost at the source 16,187,500 = 964,250, shown as 964k; that cost is a Jita bid of
      17.5M less 7.5% (inferred from the figure, the bid not looked up). Two report faults, to
      P19-5 by the user's choice: "the buy orders of 1 more regions", and the held column
      repeating the units column.
- [x] P19-5 Assets in the view (0037, 0036, 0023, 0021)
      Depends on: P19-4. Drive model: Sonnet/medium with observations (new lines in the details
      and the scan screen).
      Areas: the form, presets (moved from P19-4), the space menu (`a` in *sources*), the row's
      mark, the details, the scan screen, the order window, a re-check reading the assets again
      (`src/deals/change.rs`, `src/tui/session.rs`), the help, the legend and the footer,
      `README.md`, ADR 0037. Model: Sonnet/high.
      Acceptance: tests of *Assets*' place just after *Contracts* on the form and in *sources*,
      its default off, its keeping in presets with ADR 0033's mark, its absence from the WASM
      form; the mark in the flags column at 80 columns with every other letter; the details
      naming the character and each asset's units, cost at the source and sale; the scan screen
      and the log saying how many characters' assets were read and which failed; `e` and `c`
      leaving assets out and saying so, a deal of only assets opening no window; `r` reporting
      assets gone or fewer as for a contract's items; the legend, help and footer; Quick CI; the
      WASM build with `trunk`.
      Marks: full CI. Decision: may need one, 0037 updated (the mark and the row's colour).
      Also, from the user's run under P19-4: the plural in "the buy orders of 1 more regions",
      and `--report`'s asset table showing *held* only where it differs from *units*.
      Done 2026-12-11, as ADR 0037 (*Assets in the view*) records. Chosen by the user on
      2026-12-11: the mark `A` after the flag letters, the row cyan where nothing else colours
      it, the legend "A: carries a character's assets, which are not bought. The mark is no
      warning." (reworded from the agent's), and the details and report layouts (units as
      "3 of 1,200", no *held* column). One noun-agreement helper in `src/format.rs`; "1 more
      region", "1 item", "1 request" now agree. Exact-text tests with counts of 0, 1 and several
      for the asset lines (the profile's rule of 2026-12-11).
      Reviews: the correctness review (Sonnet/high) found one important fault, inferred from
      the code: a partial re-read replaced the holdings and reported the missing types as no
      longer carried; fixed, with a test of page 2 of 3 failing; and two nits, fixed. The
      orchestrator read the asserted sentences and found the legend's "are no warning". The
      simplify review's changes made. Full CI on the integrated tree: 1227 passed, 1 ignored,
      the two examples 4 each, clippy, fmt and wasm clean. Driven by a drive agent
      (Sonnet/medium, with observations) on `f124719`, judged by the orchestrator from its
      captures, with the drive lines corrected (the form is open at start; `--cargo` needed;
      `?` only after a search): the form differs from `5e31a0a`'s only by *Assets* and the
      scroll; with no login, ", with assets", the warning, and the same 5 deals; with two made-up
      characters, both failed refreshes in the warnings and the log, "read for 0 of 2
      characters", the scan going on; the help's new rows are the legend, `a assets`, and `e`
      and `r`, none over 80 columns. Not drivable: the scan screen's own *Assets* step, which a
      scan from the cache passes too fast (covered by a UI test). WASM build of `f124719`
      served on 127.0.0.1: the user saw no *Assets* row and no `a` in the sources level.
      Observed in the drives and older than this task: the one-field dialog drawn over the
      list, and log lines repeated after a second scan. Unverified: real assets on screen
      (P19-6), ESI's cache at a re-check. Both accepted by the user on 2026-12-11 without a
      check, and still marked unverified in the README and ADR 0037.
- [x] P19-7 An asset's value without the bid filters (0037, 0020)
      Depends on: P19-5. Drive model: none.
      Chosen by the user on 2026-12-11, after the view of P19-6 valued every asset at 0: an asset
      costs the best bid at its own station that the flag toggle shows there (NPCs' only when let
      in, no lone bid, no flagged one, none at a structure), after the sales tax there, and 0 with
      none, but the bid filters of ADR 0020 (`--skip-bids`, `--min-bids`, `--min-bid-volume`,
      `--max-spread`, `--min-imbalance`) no longer apply to it. They guard against a bid that
      leaves while the cargo travels; a sale at the source is the alternative now.
      Areas: `src/deals/search.rs` (`held_value`), its tests, `README.md` (the valuing paragraph),
      ADR 0037 (*Valuing*, with the correction). Model: Sonnet/medium.
      Acceptance: tests that an asset at a station with 3 bids keeps the best bid's value after
      tax with `--skip-bids 2`, with `--min-bids 5`, and with a spread or imbalance threshold it
      fails; that the lone bid and a flagged bid still give 0; that the deal's cost and ROI use
      that value (exact figures); that a re-check (`r`) values the same way; the Quick CI row.
      Drive: none; no drive can read a character's assets (no login), and the change has no new
      text. Checked by the user in P19-6.
      Marks: none. Decision: none (ADR 0037 updated).
      Done 2026-12-11. `held_value` values with no bid filter; the flag toggle's rules, the NPC
      rule and the tax stay. Three tests replace the old one: 3 bids at 30, 29 and 28 give
      27.0 (30 less 10% tax) under `skip: 2`, `min_bids: 5`, and a spread and imbalance limit;
      a lone bid gives 0 and a flagged best bid is passed over for the next (10.8); a deal costs
      108 for a profit of 72 under `skip: 1`. All three failed with the old line restored (run
      by the agent). A re-check values the same way through the same index (inferred from the
      code, no test of its own). `--help`, the README and ADR 0037 say the bid filters do not
      touch an asset's value, with the correction. Reviewed by the orchestrator (one line of
      code; `--help` within 80 columns, run). Full CI on the integrated tree: 1229 passed, 1
      ignored, the examples 4 each, clippy, fmt and wasm clean. Not yet seen live: nonzero costs
      in the user's view (P19-6).
- [x] P19-6 Assets in game (0037)
      Depends on: P19-5. Drive model: none. Areas: `TODO.md`. Model: n/a.
      Acceptance: what was seen, recorded here and under *To verify in game*.
      Drive: none; the task is the user's run in game, as its marks say.
      Marks: exit; user-run, a scan with *Assets* on and two characters, one asset deal followed
      in game (the items moved from the hangar and a container into the ship, sold at the
      destination, against the details), and a scan with each combination of the three sources.
      Decision: none.
      Partly, 2026-12-11, user-run on a release build of `179428d`, from the `w` log: with six
      characters logged in, "Assets: read for 6 of 6 characters, 1,272,761 units at 113 places at
      the sources, 351,707 units elsewhere, 2 units at structures left out", no warnings. Then
      a view of assets only, `any` to `any` with `--no-market`, bid filters `--skip-bids 2` and at
      least 5 bids near the best: shown as expected (the user). Observed by the orchestrator in
      the capture: each of the 10 deals costs exactly its extras (7M plus 2M a jump), and every
      asset row's cost at the source is 0.00, so returns reach 3,817%. Inferred from
      `held_value`, not tested: the bid filters left no bid at the sources. Taken to P19-7.
      On the release build of `94e78bb` (P19-7), same filters: the deal Heorah VI - Moon 14 to
      Jita IV - Moon 4, Saulc Neslo's assets only, which holds items both in containers and loose
      in the item hangar (the user), cost 17.0M, the sum of its assets' costs at the source;
      most rows have a cost, 0.00 where no bid is shown (as `Republic Fleet Phased Plasma L`),
      and `Navy Cap Booster 400`, 14 units, 20.29, a bid of about 1.6 ISK a unit (inferred from
      the figure). The figures agree (checked by the orchestrator): profit 279M = 306M less
      17.0M less about 3.4% tax at Jita, and per row, as 55.6M less 2.44M less tax = 51.2M.
      Step 3, the deal followed in game, accepted by the user on 2026-12-11 on the view above;
      moving the items into a ship, the haul and the sale were not reported, so whether they
      match the details stays unverified. Step 4, all three sources on: a deal Podion VIII -
      Moon 15 to Jita IV - Moon 4, 31 jumps, flags `NCA`, with market goods, Saulc Neslo's
      assets (2 Navy Cap Booster 800 at a cost of 0.02, the best bid there after tax) and one
      contract, in that order in the details, the hold full at 845,000.0 m3; profit 321M from a
      sale of 3.02B and a cost of 2.60B, which agrees within rounding with about 3.4% tax at Jita
      (checked by the orchestrator). Assets only was seen in step 2. The other five
      combinations, and none, accepted by the user on 2026-12-11 without being reported; they
      rest on the tests and drives of P19-1 and P19-4. Closed 2026-12-11.
