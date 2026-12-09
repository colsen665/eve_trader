# 30. Public contracts as a source

- Status: Accepted
- Date: 2026-12-08
- Chosen by: user on 2026-12-08 for contracts in the search, items no buy order takes valued at 0,
  carrying only what pays, the viable volume, how the items are shown, and the issuer shown by its
  ID; after P11-2's measurement, also on 2026-12-08, for `--contracts` off until P11-5 and a cap on
  the item requests of a scan, newest contracts first; plan for the rest. The cap's number, how a
  contract competes in the fill, and that a contract is kept only while the deal meets every
  minimum: chosen by the user on 2026-12-08, after P11-3's proposal. Assembled ships and the rigs
  taken as fitted to them: chosen by the user on 2026-12-09, after contract 238981469, and again on
  2026-12-09, after contract 238945311, with the inferences marked where they are made; after
  P11-5's scans, on 2026-12-09, for `--contracts` staying off by default, the cap as an option, and
  items fetched in the background for the current filters; for the terms of that fetch (when it
  starts, which rules it follows, when it pauses, holds and stops, and that it is kept in the cache
  a scan reads) also on 2026-12-09, for P11-11; and, after P11-11, also on 2026-12-09, for its
  progress line, the 20 errors kept, the page left out, and the requests a pause drops

## Context
A public item-exchange contract sells a fixed set of items for one price, and can be cheaper than
the buy orders its items would sell to. Some items in contracts cannot be sold to a buy order at all:
abyssal (mutated) modules, which have no market, and blueprint copies, which the market does not
take though the blueprint's type has orders. The rest of this paragraph was recalled from ESI's
documentation; P11-2's measurement follows it. `GET
/contracts/public/{region_id}/` lists a region's public contracts in pages, without a login, with a
type, price, volume, start location, expiry, and whether the contract is for a corporation; `GET
/contracts/public/items/{contract_id}/` gives one contract's items, with quantity, whether each is
included or asked for, and blueprint-copy fields. That makes one request per contract for its items,
on top of the region's pages. A contract cannot be changed once issued, so its items stay the same
while it exists (recalled game rule, an inference for the cache).

Measured by the user on 2026-12-08 with `examples/count_contracts.rs` (P11-2 in `TODO.md`), with
both routes answering 200:
- Neither route sent `X-Ratelimit-*` headers: none of 154 contract pages across 114 regions and none
  of 20 item requests, including a page ESI answered from its origin (`x-esi-cache-status: MISS`).
  The program counts tokens from those headers, so it counts 0 for contracts. Inferred, not
  checked: the routes are outside the token-limited groups, and only ESI's error limit (100) applies.
- The contract pages expired 30 minutes after their `Last-Modified`, the items 1 hour after.
- 48,505 public contracts in all: 47,652 item exchanges, 527 auctions, 326 couriers; 36,268 item
  exchanges not for a corporation. The Forge had 33,570 on 34 pages (26,245 such item exchanges),
  Domain 3,010 on 4 pages (2,557). Page counts against contract counts imply 1,000 contracts a page
  (inferred).
- The fields the client requires (`contract_id`, `date_expired`; `type_id`, `quantity`,
  `is_included`) read on every page and item list, and `type` took only the values
  `item_exchange`, `auction` and `courier`; the optional fields were not checked one by one.
- Of the first 20 item exchanges not for a corporation in The Forge, 19 held one unit, 2 of them
  blueprint copies; none asked for items; prices ran from 3M to 550M ISK. They are the first 20 in
  the list's order, not a sample of it.

So the cost of contracts is the item requests and their time, not tokens: a first scan from The
Forge would ask for the items of up to about 26,000 contracts. How long that takes is not measured.

## Decision
- Item-exchange contracts are a source: bought whole at their price, at their start location, and
  their items sold to buy orders as market goods are. Auctions and couriers are left out. A contract
  for a corporation, or one that asks for any item in return, is left out (plan). Whether a
  contract asks for items is known only from its items, so such a contract is fetched and then
  left out.
- An item that no usable buy order takes is valued at 0, and the contract still counts if the rest
  pays its price with the profit asked for. Such items are left behind and shown in the details, as
  below. Chosen by the user. Blueprint copies count as such items whatever their type's orders
  (plan).
- A contract is bought whole, but only its items worth carrying go in the hold: items are taken in
  order of sale value per m³ until the hold is full, and the rest stay at the source. A contract is
  found when its viable volume fits. Chosen by the user.
- The viable volume is the smallest volume, taking items in that order, whose sale after tax pays
  the contract's price and `--min-profit`. Chosen by the user.
- The details list every item of the contract, sorted by sale value per m³, those needed for the
  viable volume in one colour, the other items carried in a second, and those left behind (no room,
  or no buy order) dimmed, so that an item valued at 0, such as an abyssal module, can still be
  seen and carried by choice. The contract's line gives two volumes: what pays (the viable volume)
  and the total. Chosen by the user; that "what pays" is the viable volume is the plan's reading of
  the user's answer.
- An item's volume is its type's packaged volume from the static data, as for market goods; the
  contract's own volume from ESI is shown as the total only where the items' volumes are missing
  (plan).
- **Correction of 2026-12-09.** The rules of the two paragraphs below were first keyed on ESI's
  `is_singleton`, and that rule never fired against ESI. Contract 238945311's items, requested on
  2026-12-09, came with exactly `is_included`, `item_id`, `quantity`, `record_id`, and `type_id`
  on each of 18 items: no `is_singleton`, the Hulk included (observed on that one contract;
  `is_blueprint_copy` does appear where it applies). The tests of the first version passed because
  their fixtures set `is_singleton`. ESI's items therefore cannot say that a ship is assembled or
  that a rig is fitted. The program still reads `is_singleton` where it is given and no rule uses
  it. Chosen by the user on 2026-12-09:
- Every ship in a contract (a type of the category Ship in the static data, T3 cruisers included)
  is marked `may be assembled: repackage at the source` after its name in the details, the page and
  the report. It keeps its packaged volume and its value. An undamaged, unfitted assembled ship can
  be repackaged in a station (recalled game rule, unverified). Found on 2026-12-09, when contract
  238981469 held an assembled Rattlesnake, counted at its packaged volume of 50,000 m3; assembled
  it takes about 486,000 m3 (recalled, not checked). The mark is for ships alone: the packaged
  volume is smaller than the assembled one for ships (recalled for the export, not checked for
  other types), so for any other item the volume the program counts is the one it takes.
- A rig record of quantity 1 in a contract that also holds a ship that is not a T3 cruiser (group
  Strategic Cruiser) is taken as fitted to that ship, and as destroyed when the ship is
  repackaged (recalled game rule, unverified; a T3 cruiser is left out of it by the user's
  choice). That a fitted rig shows as a record of quantity 1 is a **guess**, not an observation:
  ESI does not say whether a contract item is fitted. The rig is valued at 0 and left behind with
  the reason `rig, taken as fitted: lost when repackaged`, so the contract has to pay without it.
  A rig record of quantity above 1, and any rig in a contract with no such ship (none, or only T3
  cruisers), keeps its value. Rigs of one type, some taken as fitted and some not, are two
  entries. A rig that is loose with a ship in the same contract is taken as fitted wrongly, and
  the guess leaves it behind.
- The static data keeps a kind for each type: ship, T3 cruiser, rig, or none (`ItemKind`), set from
  the type's group when the export is read, so the file holds a word for those types alone and not
  the group table. A group is a ship's by its category (Ship, ID 6), a T3 cruiser's by the name
  Strategic Cruiser in that category, and a rig's by the category Module (ID 7) and a name that
  begins with `Rig ` (so the group of a rig blueprint, of the category Blueprint, is not one). This
  needs `groups.jsonl`, whose records have `categoryID` and `name.en`, and each type's `groupID`;
  those names are recalled from the export's layout and **unverified** until a download is read.
  The stored file is version 4. A file of an older version is refused, as every change of layout has
  been, and the program downloads the export again at its next start with nothing for the user to
  do; without that, a file of version 3 would read as having no ships or rigs. The download stays
  bounded as before: `groups.jsonl` is read with the same limits on the archive, on a file
  unpacked, and on a line as the other files (`Limits` in `src/static_data/sde.rs`). Its size was
  not measured (plan).
- Contracts at structures follow ADR 0009: left out without `--structures` (plan).
- `--contracts` turns them on. It is off by default until P11-5 has measured how long a scan with
  contracts takes, since P11-2 found the cost in item requests, not tokens. Chosen by the user. It
  is a flag in the filters form and in the saved settings (plan). After P11-5 it stays off by
  default, chosen by the user on 2026-12-09. P11-5 did not measure a scan's time; the user saw
  item requests answered at 10 to 100 a second, so 500 take 5 to 50 s (inferred).
- A contract's items are kept in the cache until the contract expires, and fetched only for
  contracts within the budget, at a place the From filter passes (plan). The hold cannot prune them
  before their items are known, since only what pays is carried.
- A contract whose item pages stop partway is gone: an earlier page answered, and a later one is a
  204, a 403, a 404, or a page with no items where the first announced more. None of its pages is
  kept in the cache, and it is not searched. A later run asks for its items again once ESI's own
  expiry of the pages has passed; within a run it is remembered as gone, as any contract gone is,
  until it expires (read from the code). Chosen by the user on 2026-12-08, after a review found that such a contract was
  searched with the items of the pages before.
- A scan asks for the items of at most a set number of contracts, newest issued first; the others
  wait for later scans, which find the earlier items in the cache. Chosen by the user. A contract
  whose items are not known is not searched.
- The number is 500 a scan by default, chosen by the user on 2026-12-08. The reason, from P11-2's
  counts: The Forge's 26,245 item exchanges not for a corporation would take about 53 scans, and Domain's 2,557
  six, before every contract's items are known; at 4 requests in flight, 500 requests are 125
  rounds, about 12 to 40 s if a request takes 0.1 to 0.3 s, which is an estimate, not a
  measurement. It becomes an option only after P11-5 has measured a scan, chosen by the user on
  2026-12-08. After P11-5, chosen by the user on 2026-12-09: it is an option, `--contract-scan-count`
  and a field of the filters form, *Contract count*, kept with the saved settings and in presets,
  500 by default. Settled in P11-10: the values are whole numbers from 1 to 50,000, and 0, anything
  above, and anything that is not a whole number are refused alike by the flag and by the field;
  50,000 is above the 48,505 contracts P11-2 listed across all regions (the user's choice of the
  bound on 2026-12-09). Without `--contracts` the option changes nothing, and is taken without a
  warning, chosen by the user on 2026-12-09. P11-5 observed that a scan moves on: from one scan to
  the next with the same settings, the contracts with items known rose by the 500 asked.
- Between scans, with `--contracts` on, the view asks for the items of the contracts that the
  last scan's rules keep (its budget, From filter and `--structures`) and whose items are not
  known, newest first. It starts once the first scan has finished, not on the filters screen at
  start, and edits to the form count only once applied. It pauses while a
  scan runs, asks for the listing again once ESI's 30 minutes have passed, and holds when ESI says
  few errors are left. Chosen by the user on 2026-12-09, after P11-5 (plan, P11-11). The reason: a
  contract's items stay in the cache until it expires, so a scan then finds them known. A contract
  gone since the listing answers 204, 403 or 404 (recalled); a 403 or 404 counts toward ESI's error
  limit (recalled). P11-5 saw 1 gone in 1,500 asked; at that rate the 23,233 left after P11-5's
  third scan would give about 15 to 46 gone over the whole fetch (inferred), far below 100 in a
  window.
  - Settled in P11-11, chosen by the user on 2026-12-09, and built: it stops after 2 server errors
    or unanswered requests in a row, as a scan's item requests do (`UNANSWERED`); a contract once
    seen gone is not asked for again; what it fetches goes into the memory and the cache a scan
    reads (`known_items` and the files kept until the contract expires), so the next scan finds
    those contracts known and asks for none of them; nothing is fetched with `--contracts` off, in
    `--report`, or before the first scan has finished; `--contract-scan-count` caps a scan's own
    item requests and not this fetch, which goes on through everything left, 4 requests in flight
    (`ITEMS_AT_ONCE`).
  - Proposed in P11-11 and chosen by the user on 2026-12-09: (1) the progress shows as a line above the
    list, `Contract items: 1,200 left to fetch`, then `1,160 left, 40 asked for, 1 gone, 0 failed`
    (shortened in P11-12, chosen by the user), and the log (`w`) has a line
    when the listing is read, when it holds, when it has nothing left, and when it stops, and none
    for each answer; the footer, which holds what the last job said, is left to that. (2) It holds
    while ESI says fewer than 20 errors are left (`ERRORS_KEPT`; a fifth of the 100 of ADR 0026, kept
    for what the user starts), by the last item response's `X-ESI-Error-Limit-Remain`, until that
    window's reset plus a second; with none left the client's own hold applies as always. (3) The page
    does not do it: it has one thread, and reading a listing of tens of thousands of contracts and
    looking each up in the browser's cache would run on it at every start of the fetch (an
    inference, not measured). It is one test of `cfg!(target_arch = "wasm32")` to lift.
  - What the fetch finds is not in the deal list until asked for: the progress line says how
    many contracts it has found since the scan, and `a` puts them into the scan's data and
    searches again in memory, asking ESI for nothing. Chosen by the user on 2026-12-09, after
    P11-11. Settled in P11-12: the fetch puts each contract it gets the items of into
    `Loaded.found` when the items are listed, the contract is an open item exchange, and no item
    is asked for in return; gone contracts are not kept there, and contracts already in the
    scan's data are never asked for. The count and the key come first in the line,
    `Contract items: 12 found since the scan, a to add; 1,200 left, ...`, so that a terminal of 80
    columns cuts the counts after them and not the key; with none found the line leaves the count
    out (chosen by the user on 2026-12-09, after the agent had put them last, where a line
    shorter than about 124 columns cut them). `a` puts the contracts into the data of the scan on
    screen by the rules of `Loaded.wanted` applied again at that time, so a contract that has
    expired since is left out, and searches again in memory with the settings on screen, as `s`
    does; the fetch goes on. The count is of contracts with items, not of deals, so `a` can add
    contracts of which none pays. With none found it says so and changes nothing. A contract
    taken once is not held again. A new scan has its own `Loaded` and starts the count at 0,
    since it includes what was known. `a` is refused while a re-check, `i`, or `r` on a favorite
    runs, and replaces a running search, as `s` does; a scan takes no keys. The scan's log line is
    unchanged, and a separate line records what `a` added. The page has no fetch between scans
    and neither shows the count nor takes `a`.
  - Built as the plan, accepted by the user on 2026-12-09 with the up to 4 contracts asked twice
    at each stop: it runs as one task of the view, started when no
    job runs, and stopped when a job starts, except a search of what is in memory, which asks ESI for
    nothing. It follows the rules of the scan whose results are on screen (`Loaded.wanted`, which
    holds a scan's regions, budget, structures, From systems and structure systems). It reads the
    listing with the client's cache, so the first reading right after a scan asks for nothing, and
    it reads again once the earliest of the cached pages has expired, but not within 60 s of the last
    reading. It asks in chunks of 40, newest first, each under a lock that a scan also takes while it
    asks for items, so the two never ask for one contract together and what a chunk fetched is in
    `known_items` before a scan looks. Each answer is kept as it arrives. A request in flight when
    the task is stopped is lost with it, and its contract asked for again, up to 4 at each stop
    (observed in a session test). When it stops on its own, after 2 failures in a row, or when ESI
    answers none of the listing's first pages (ADR 0026), it does not start again until another scan
    has run. Contracts that failed other than by a server error are asked for again at the next
    reading of the listing.
- Before their items are asked for, contracts pass these rules, in this order: an item exchange
  not for a corporation, with a price, not expired, a price within the budget of the search the
  scan is for, and a start location in a system the From filter passes. A station's system comes
  from the static data; a structure is taken only with `--structures`, and its system is known only
  where the scan holds an order there, so a contract at a structure without orders is left out
  (plan).
- "Newest issued first" orders by `date_issued`, falling. A contract without it comes after those
  with one; contracts issued at the same second, and those without a time, go by falling
  `contract_id`, which is taken to grow with time (an inference, not checked) (plan).
- The items of at most 4 contracts are asked for at a time, the client's default number of
  requests in flight, which all requests share. The contract routes are in no rate-limit group, so
  their requests are not paced and spend no tokens the program counts (P11-2); the error limit and a
  hold for `Retry-After` apply to them as to all requests; a 403 or 404 for a contract's items that
  says no errors are left starts the hold and is still taken as the contract gone (plan). A page
  that says a listing has more than 10,000 pages is an error for that listing (plan). When 2 item
  requests in a row fail with a server error or no answer, as for the first pages of ADR 0026, no
  more are asked for in that scan; the scan goes on with what it has, and the rest wait for the
  next. A region's contract pages are among the first pages ADR 0026 counts, so a scan that ESI does
  not answer still stops (plan).
- In the fill, a contract's items are asks at no cost placed before the sell orders of their type,
  so market goods of the same type share the bids and the hold with them in one fill of ADR 0013,
  no unit is sold twice, and a contract's units take the best bids first. For each delivery place,
  the hold is filled with market goods alone, then with each contract alone; the contracts that
  raise the profit, net of their prices, are taken in order of that gain, each kept when the profit
  with it and those already kept is higher still. Every contract kept has to pay its price and the
  minimum profit from what is sold of it, after tax, and the budget left for market goods is the
  budget less the contracts' prices. At most 20 contracts of a pair are tried, those that could
  earn the most first. Chosen by the user on 2026-12-08.
- A contract is kept only while the deal meets every minimum (`--min-profit` and `--min-roi`).
  Contracts are still chosen by profit: once the deal meets the minimums, a contract that would take
  it below them is not taken. Where the contracts taken by profit end below the minimums, the
  greedy choice runs again taking only contracts that keep the deal at the minimums, down to the
  market goods alone. Chosen by the user on 2026-12-08, after a review found that a dear contract
  could take a deal below `--min-roi` and lose the market goods' deal with it.
- The bound of ADR 0012 adds, for each contract, what it could earn at most in the delivery system:
  each item's units at the best bid there after the lowest tax there, as far as those bids' units
  go, capped by the hold at the best sale value per m³ among its items and by the collateral, less
  its price; only the 20 largest of these are added, since a pair tries no more contracts than
  those. Any set of contracts the fill keeps earns at most the sum of their gains, and its
  return is at most the highest of theirs and the market goods', so the bound holds for the deal
  the minimums leave as for the one chosen by profit alone (an inference). A random test, with random
  minimums, checks that no deal earns more than its pair's bound and that pruning changes no result
  (plan).
- A contract at no price has a return without end, and so do the bound of its pairs. Those pairs
  come first; the search stops early once the next pair's bound is finite and the rows are full, as
  for any other. A test observes it stop after 2 of 4 pairs; ties among returns without end are
  broken by place, as for any equal returns (plan).
- The flags of ADR 0014 and the bid filters of ADR 0020 apply to the items sold as they do to market
  goods. A row of one item alone (ADR 0015) holds no contract (plan).
- A deal that buys a contract is marked in the list (chosen by the user on 2026-12-09): the
  letter `C` after the flags' letters, which the legend, the help, `--help`, the README and the text
  report explain, and its row in purple (`Color::Magenta`), in the terminal and in the page. `C` is
  a marker and not a flag of ADR 0014: it is added where the letters are shown (`Deal::letters`)
  and is not in `Flags`, which `--hide-flagged`, the flag toggle and the flag line of the details
  read, so a deal is not hidden or warned about for its contract alone. Precedence of the row's
  colour: a colour that the row has for another reason wins over purple (gone, filtered, below the
  minimum, and a favorite found gone, which stay dark gray, yellow or red, the first two and the
  last crossed out), and the selection's reversed video applies over any of them. Purple is
  thus the colour of a contract's row where nothing else colours it, including after a re-check
  that found it the same, partly, or changed. The flags column is 5 wide, as its title, so all
  five letters fit at 80 columns.
- A re-check (`r`) fetches the buy orders of a contract's items as it does those of market lines,
  and lists the source region's contracts again: one no longer listed leaves the deal. A listing
  with a page that failed leaves the contracts as they were and is named among the re-check's
  problems. A contract's change is reported as an item's is: its profit, the units carried of each
  item and what they sell to, or that it came or went (plan).
- With contracts, a search is answered from memory only when the scan in memory left out contracts
  by a budget at least as high as the search's, since a dearer one had no items asked for (plan).
  A refresh of the items of interest (`i`) keeps no contracts, so a search with contracts after one
  scans again (an inference from the code, not checked in the view).

## Consequences
- A scan with contracts makes more requests: a page per 1,000 contracts of each region (inferred
  from P11-2's counts) and a request per new contract worth fetching, up to the cap. By P11-2 they
  cost no tokens the program can count. The first scans of a hub region are the slow ones, and
  until the cache holds a region's contracts, a scan searches only part of them.
- The fill of ADR 0013 gains a lot whose price cannot be split but whose items can be left behind;
  P11-3 chose how it competes, above, and ADR 0013 says so. Trying contracts one by one and then
  greedily costs a fill per contract and one per contract kept, for each place: inferred to be the
  search's added cost, not measured. The greedy choice is not guaranteed to be the best set of
  contracts, as the fill is not the best mix.
- A contract fetched in a scan for a larger budget is still searched under a smaller one only when
  its price is within it; one left out by the budget at a scan has its items asked for once a scan
  is run with a budget it fits.
- Items left at the source are paid for and not counted in the profit; their worth there is not
  estimated.
- An assembled ship takes more room than its packaged volume, which the program counts; every ship
  is marked, and carrying it assembled is not what the profit assumes (see the decisions above).
  Where an assembled item that is not a ship takes more room than the static data gives is
  **unverified**.
- The order export (ADR 0023) cannot copy a contract into multibuy: the order window and `c` leave
  it out and say so, and the details list its items (P11-4). The window's cost is that of its lines,
  not the deal's, which holds the price of each contract. A deal of only contracts has no lines: `e`
  opens no window and says the deal has only contracts, which the details list, and `c` never writes
  an empty clipboard sequence, which would clear the clipboard of most terminals. The details show a
  contract with its price, title, issuer, expiry, and the two volumes; its items are green where
  needed for the viable volume, cyan where carried beyond it, and dimmed where left behind, with the
  same said in words. The issuer is shown by its ID, chosen by the user on 2026-12-08: the only name
  lookup is of stations, and one for a character would be a request per issuer and a store of other
  players' names, which the user did not want.
- An item none of which is carried says why in the use column, in the details of the terminal and
  the page and in the report: `no buy order` where no usable buy order takes it at the place (bid
  filters of ADR 0020 included), `no room` where one does and the hold was full, `blueprint copy`
  for a copy. The search sets it (`LotItem.left`) and the views do not work it out. An item of which
  only some units are carried stays `needed` or `carried`, its units and carried columns showing the
  rest, and `left` says why the rest stay. An item is ranked among those left by the best bid a cargo
  may count on, so one whose bids the filters leave out ranks with those valued at 0. A sum of no
  amounts is 0, not -0 (the sum of `f64` starts at -0.0), and a number that rounds to nothing is
  shown without a sign. Chosen by the user on 2026-12-09.
- What a scan did with contracts (`Loaded.contracts`) is in the log, the progress of the item
  requests is on the scan screen, and failed pages and a stop of the item requests are warnings;
  the contracts a re-check found changed (`Checked.lots`) are in the details (P11-4).
- A contract's title is text from ESI: its control characters and the characters that reorder
  text (U+200E-200F, U+202A-202E, U+2066-2069, U+061C) are replaced, `printable` does both for
  every text it cleans, and the details wrap it by the columns its characters take.
- A scan's counts give each contract once: those with an item request sent (`asked`, of which
  `gone` and `failed`) and those left for later scans (`waiting`). A stop of the item requests
  warns of the contracts that failed before it as well as of those left waiting.
- Whether an assembled item in a contract can be sold to a buy order without repackaging, and the
  game rules of repackaging (an assembled ship at an NPC station, the destruction of fitted rigs
  and not those of a T3 cruiser), are **unverified**, as is whether a rig fitted to a ship in a contract is listed as a record of
  quantity 1, which the rule of the rigs guesses (observed: ESI gives no `is_singleton`).

## Alternatives
- The whole contract in the hold, with the viable volume for information only: not chosen.
- Break-even as the viable volume: not chosen.
- Leaving out a whole contract that holds any item without a usable buy order: not chosen.
- Leaving out contracts with abyssal modules or blueprint copies only: not chosen.
- Contracts on by default: not chosen before the cost is measured, and after P11-2 not chosen
  until the time of a scan is measured.
- Fetching the items of every contract that passes the rules, without a cap: not chosen, for the
  first scan's request count.
- Leaving out contracts whose total volume exceeds the hold: not chosen, since a contract of which
  only part is carried can pay.
- A contract as one item of the fill, all its units or none: not proposed, since its items can be
  left behind and share bids with market goods of their type (P11-3).
- A contract's items in a fill of their own, beside the market goods': not proposed, since both
  would count on the same bids and sell some units twice (P11-3).
- Asking for the items of every contract in parallel without a limit: not proposed, since ESI's
  error limit of 100 is the only limit known for those routes (P11-3).
