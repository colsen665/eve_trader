# 37. Character assets as a source, and a choice of sources

- Status: Accepted
- Date: 2026-12-11
- Chosen by: user on 2026-12-11 for the characters' assets as a source, a checkbox for each of
  market, contracts and assets in any combination with none scanning nothing, assets valued at the
  best bid at their own station, every logged-in character's assets with one character a deal,
  the items in the item hangar and in containers there, and the market on by default with
  `--no-market` and a positive *Market* checkbox; plan for the rest

## Context
A scan has had two sources: the sell orders of the market, always, and public contracts with
`--contracts` (ADR 0030). The user asked on 2026-12-11 for a third, the assets of the logged-in
characters, and for the market to be a choice like the other two.

The rest of this paragraph is recalled from ESI's documentation and not checked here. `GET
/characters/{character_id}/assets/` lists a character's assets in pages, with the scope
`esi-assets.read_assets.v1`. Each record has `item_id`, `type_id`, `quantity`, `location_id`,
`location_type` (`station`, `solar_system`, `item` or `other`), `location_flag` (such as `Hangar`,
`ShipHangar`, `Cargo`, `Deliveries`, `AssetSafety`, a fitting slot, or a container's own flags),
`is_singleton`, and `is_blueprint_copy` where it applies. An item inside a container or a ship has
that item's `item_id` as its `location_id`. The answer is cached for an hour. Which rate-limit
group the route is in is not known.

Measured by the user on 2026-12-11 with `examples/count_assets.rs` (P19-3 in `TODO.md`), one
character, Havanice Day, logged in by the P19-2 build. Correction to the recalled paragraph above:
ships at a station were flagged `Hangar`, not `ShipHangar` (29 items were in ships whose own flag
was `Hangar`); `ShipHangar`, `Deliveries`, `AssetSafety` and `other` did not occur. Observed:
- The access token named `esi-assets.read_assets.v1` (the `scp` claim the program reads).
- One page, answered 200, `x-pages: 1`, 84 records; `Expires` one hour after `Last-Modified`.
- The route is in the rate-limit group `char-asset`, `1800/15m`, and the 200 cost 2 tokens.
- `location_type`: `station` 46, `item` 38; no structure, `solar_system` or `other`.
- `location_flag` at the top: `Hangar` 46. Inside items: `Unlocked` 9 (the contents of the one
  container), `Cargo` 6, and fitting slots (`HiSlot*`, `MedSlot*`, `LoSlot*`, `RigSlot*`) 23.
  Every item inside another sat in an item flagged `Hangar`.
- `is_singleton`: true 39, false 45.
- The resolver kept 39 records, 650 units, none at a structure; it left out 23 as fitted, 6 as
  in a ship, 1 as a container and 15 as assembled.
Still not seen: a character with assets at a structure, items in deliveries or asset safety, more
than one page, and a second character (the last seen in P19-6, *Consequences*).

Logins (ADR 0032, P13-5) ask for the waypoint and location scopes only, so no character logged in
before this phase can read its assets.

## Decision
- A scan has three sources, each a checkbox on the filters form and in the space menu, next to one
  another: *Market* (the sell orders), *Contracts* (ADR 0030) and *Assets*. Any combination can be
  on. Chosen by the user.
- *Market* is on by default and the checkbox is worded positively; on the command line
  `--no-market` turns it off. Chosen by the user. Buy orders are fetched whichever sources are on,
  since contracts and assets are sold to them; *Market* off leaves the sell orders out of the
  sources only (plan). Order pages hold both sides of a region's market (ADR 0003), so turning it
  off saves no request (inference from the routes, not measured). It is kept in the saved settings
  and presets as the other flags are (plan).
- With no source on, a scan asks ESI for nothing and says that no source is on. Chosen by the
  user; the wording and that the form takes it without a mistake are plan.
- Implemented in P19-1 (observations from its tests, not yet from the user's run):
  - *Market* is the form's checkbox, checked by default, after *Structures* and before
    *Contracts*, and the `m` of the space menu's *sources* level (`Space f s m`). It is stored
    positive, as the form shows it, under the key `market` (chosen by the user on 2026-12-11):
    `settings.json` and `presets.json` hold `"market": false` where it is off and nothing where
    it is on, so a file without it has the market on, and a settings file that says `true` reads
    as on. Only the command line is negative. A value of the wrong type is left out and said, as
    for the other flags. The market's switch is in the search's parameters (`Params::market`),
    not in the query, so turning it off on the form is a search in memory; the books are fetched
    whole whatever it says. The items of interest are scored with the market's sell orders
    whatever the checkbox says, since they measure the market and its orders are downloaded in
    any case: a scan with Market off leaves them as a scan with it on would.
  - The message is "no source is on: the market is off and contracts are not asked for. Leave
    out --no-market, or add --contracts", the same text on the form's note and in the error of
    `--report`. The status of a search in memory with no source is shorter, to fit the status
    line: "No source is on: Market and Contracts are off".
  - `--report` with no source prints it as `error: ...` and exits with status 1, as for every
    other error it stops on (`NOTHING_MATCHES` included; 2 is for a wrong command line). It
    stops before the client is made, so it sends nothing.
  - On the form, a scan with no source is refused with that note and the form stays open, as for
    places that match nothing. What is in memory is searched when the places are the same: the
    list is empty and the status says it, and the settings are kept. `u`, which fetches again, is
    refused with the message. With no source on, a search in memory fetches nothing either, even
    where a bid filter just turned on needs sell orders that are not in memory, and it says so;
    `i` (the items of interest) and `r` on a favorite that what is in memory does not cover are
    refused with the message.
  - A preset made before this phase lacks `market`. Loading it marks *Market* in red with the
    other fields it lacks (ADR 0033) and leaves the form's value as it was, so the market reads
    as on where the form had it on, which is the default, and as off where it had been turned
    off. The plan's "a preset without it reads as on" holds for the first and not the second;
    the user chose on 2026-12-11 to keep ADR 0033's rule, which is not a new one.
  - At 80x24 the form's 19 fields no longer fit with a hint under them, which the 18 did, so the
    last two are below the fold from the start ("↓ 2 more") and scroll as before.
  - `--scan-stats` warns that `--no-market` does not apply, and `--report --interest` is refused
    as `--report` is, before anything is planned.
- `--assets` turns assets on; it is off by default, as `--contracts` is (built in P19-4, below).
  The WASM build has no login (P13-3 dropped), so it has no *Assets* checkbox (plan; built in
  P19-5, below).
- With *Assets* on, a scan reads the assets of every logged-in character whose login holds the
  assets scope. A deal carries the assets of one character, with market goods and contracts as
  before, and its row and details name that character. Chosen by the user. For a pair and a
  delivery place, each character with assets at the source is filled on its own, and the deal
  without assets as before; a character's deal is listed only when it carries some of that
  character's assets (plan).
- Items count when they are in a station's item hangar, or in a container that is itself in the
  item hangar. Fitted modules, ships and their cargo, the ship hangar, deliveries, asset safety
  and corporation hangars are left out. Chosen by the user. Assembled items (`is_singleton`), the
  containers themselves among them, and blueprint copies are left out as well (plan, built in
  P19-2 as below: an assembled item's volume is not its packaged one, and a copy has no market,
  ADR 0030).
- An asset costs what the best usable buy order at its own station would pay for it after the
  sales tax there (ADRs 0020, 0022); with no such bid it costs 0. The haul thus counts only what
  it gains over selling where the items are, and its return stays finite where the source has
  bids. Chosen by the user. A unit of an asset is an ask at that cost in the fill of ADR 0013,
  limited to the character's quantity at the station and ranked with the sell orders of its type
  (plan).
- Assets spend no ISK, so they do not count against `--budget`; their cost counts in the deal's
  cost for the return and in `--min-item-roi` (plan). Collateral caps the cargo's sale value at
  the destination (ADR 0011), assets included (plan).
- Assets at a structure follow ADR 0009 as contracts do: taken only with `--structures`, and only
  where the scan holds an order at that structure, so that its system is known (plan; reading a
  structure's system would need another scope).
- A character whose login lacks the assets scope is skipped with a warning that a new `--login`
  with that character grants it (built in P19-4); every login asks for the scope from now on
  (built in P19-2, below). The application on EVE's developer site has to have the scope added
  by the user first.
- A deal that carries assets is marked in the list as a contract is (ADR 0030), with the letter
  `A` (chosen by the user, built in P19-5 below). The order export (ADR 0023) leaves assets out of
  the multibuy lines and says so, as for contracts. A re-check (`r`) reads the character's assets
  again (plan, built in P19-5).

### The scope and the reader of a character's assets (P19-2)
Built by P19-2 as the plan proposed; none of it has met ESI or EVE's SSO, only local stand-ins.
- Every `--login` asks for `esi-assets.read_assets.v1` after the three scopes of ADR 0032. A login
  keeps in `login.json` the scopes its access token names, read from the token's `scp` claim as a
  list or one string (recalled, unverified), and a refresh that hands out a new refresh token
  keeps those of the new token; a session holds those of its latest token in memory. A login that
  names no scopes is taken to lack the assets scope: every login kept before P19-2 names none and
  was asked for the three scopes alone (inferred from the code of that time), and a token without
  the claim is not as recalled, which P19-3 would show as every login lacking it. `--list` marks
  such a character, `--login` says so of a new login that lacks it, and `Saved::lacking` and
  `Session::lacking` give the error that names the character and the `--login` that grants the
  scope, for P19-4's warning. The waypoints and the character dialog do not look at the scopes,
  so older logins work for them as before.
- A `scopes` value in `login.json` that is not a list of texts reads as none, and the scopes read
  back keep only what a token's claim keeps (printable ASCII, at most 100 of 100 characters
  each), so a damaged value loses no other login (found by the security review: the first build
  failed the whole file, and a following `--login` replaced it, observed). `--login`, `--list`
  and the error of a login without the scope say what grants it in one wording.
- `src/esi/assets.rs` reads `GET /characters/{character_id}/assets/` with the character's access
  token through the client's limits, as the market's pages are read: the error limit, the hold of
  a 429's `Retry-After`, and the client's retries. Natively the token goes to ESI alone, over
  HTTPS only, with no redirect followed, as for the location (ADR 0032); the browser's fetch would
  follow a 307 or 308, but the WASM build has no login. The answers are kept in memory only, by
  their URL, which names the character, never in the cache directory, as the location's are
  (chosen by the user on 2026-12-11, after the first build wrote them to the cache): within a run
  a page answers again until its own `Expires`, and after that is asked for with its ETag.
  - Pages are read one after another, page 1 first; at most 100 pages are asked for, which bounds
    what a wrong `X-Pages` starts (a count over 10,000 is an error, as for every listing). A later
    page that fails is said with its error and the others are read; after a page ESI does not
    answer, the rest are not asked for. A 404 on a later page is a failed page, not the end. Pages
    whose `Last-Modified` differ are said.
  - A record without `item_id`, `type_id`, `quantity`, `location_id`, `location_type`,
    `location_flag` or `is_singleton` fails its page; a location type not known reads as unknown,
    and a flag that is not a name of letters, digits or `_` of at most 64 reads as `(odd)`, so
    neither fails a page and no control character from ESI reaches the screen through a flag.
  - What is said of a failed page (`problem`) names no character and no item: a transport error
    without its URL, a character ID after `/characters/` masked, a page that does not read by its
    kind, line and column, and the rest printable and cut to 400 characters (found by the security
    review of P19-2: the first build printed a character ID in a transport error and could print
    an item ID from a page that did not read, observed).
- `src/market/assets.rs` follows each record's location chain through the character's own items
  up to the first location that is not one of them, at most 8 items up. Where that top item is in
  the item hangar (`Hangar`, recalled) at a station (`location_type` `station`) or a structure
  (`item`, with an ID from 1,000,000,000,000), it keeps the top item itself where it is not
  assembled, and an item that is not assembled and sits directly in the top item where the top
  item is assembled and not a ship by the static data: a container in the item hangar. Which flag
  a container's contents carry was not known when this was written, so their own flag is not
  looked at: whether they count depends on what holds them alone. Corrected after P19-3: the
  contents of the one container read had the flag `Unlocked` (9 records, *Context*); a container
  holding other flags is **unverified**. A ship is told from a
  container by the static data's ship types alone; a ship of a type the static data does not know
  would be taken for a container (inferred, not seen). Kept units are summed by character, place
  and type; an item at a structure keeps the structure's ID. Each item left out gets the first
  reason that applies, in this order: listed twice, a blueprint copy, a quantity, type or
  location not above 0 (its own, or, after the chain is followed, that of the top of its chain),
  a chain that loops, a chain too long, the top in an item not read (an ID below the structures'),
  in space, at a location of the type `other`, of an unknown type, in the ship hangar, in
  deliveries, in asset safety, in a corporation hangar (a flag starting `Corp`), under another
  flag, fitted to a ship (a slot's flag), in a ship, in an item not in the item hangar, in an item
  not assembled, a container, assembled. An item of a page that failed has an ID in the
  structures' range (recalled of item IDs), so its contents would be taken for a structure's; the
  search keeps an asset at a structure only where the scan has an order there, which no item has
  (inferred from the plan above).
- `examples/count_assets.rs`, for the user to run in P19-3, prints for each character, by name
  only, whether its token names the scope, each response's status, `Expires`, `Last-Modified`,
  `X-Pages` and rate-limit headers, the pages, the records by `location_type`, `location_flag` and
  `is_singleton`, those in another item by that item's flag and with their own, whether that item
  is a ship by the static data, those whose location ID is above 64,000,000, and what the resolver
  kept and left out by reason. Its errors and log lines are said as `problem` says them, and it has
  no option to send the tokens elsewhere than ESI.

### Assets in the search and the report (P19-4)
Built by P19-4 on the plan above; tested against made-up assets and a local stand-in of ESI and of
EVE's token endpoint only. No deal with real assets has been seen.
- Split with P19-5 (chosen by the coordinator on 2026-12-11): P19-4 builds the field, `--assets`
  and its key `assets` in `settings.json`; the form's *Assets* row, the presets' keeping of it with
  the mark of ADR 0033, and leaving the field out of the WASM build move to P19-5, which owns the
  form row. Until then the view takes `--assets` from the command line or `settings.json` alone.
  `--assets` follows `--contract-scan-count` in `--help`, the README and the order of fields.
- Reading. With `--assets`, a scan reads, while the books are fetched, the assets of every
  character in `login.json`, one after another, with the sessions the waypoints use, so that a
  character has one refresh of its token at a time. A character whose login lacks the scope is
  skipped with the warning of `Session::lacking`; a failed refresh or first page of one character
  is said as a warning naming the character, and the others are read; a later page that fails is
  said as `esi::assets` says it. With no character logged in, the scan says "no character is
  logged in" (wording chosen in P19-4) and goes on without assets; the logins or `sso.json` not
  read are said so too. The WASM build reads none and says the same. The asset requests' tokens are
  counted by the client from ESI's headers as the order requests' are; the local stand-in answers
  in the group `char-asset` at 2 tokens a 200, as P19-3 saw.
- Placing. Units at a station whose system is a source of the query are kept; those elsewhere are
  counted and said. Units at a structure are kept only with `--structures` and where a scanned
  order is at that structure; otherwise they are counted and said as left out.
- Valuing. The buy orders of a source region with assets that the scan would not fetch, as a
  one-way scan does not fetch its sources' bids, are fetched whole for them and join the books. A
  unit costs the best bid that can be filled at its own station, of those the search would sell
  to: without the NPCs' unless they are let in, exactly those the flag toggle shows there (none
  where the type has one buy order in the region or the asset is at a structure, and no flagged
  one), and not after the bid filters (ADR 0020), which guard against a bid leaving while a cargo
  travels, where an asset would be sold now (chosen by the user on 2026-12-11); times one less the
  sales tax there (ADR 0022), and 0 with none. The first build left out the lone-bid rule of the
  toggle (found by the correctness review of P19-4, corrected). The first build also applied the
  bid filters, which valued every asset at 0 in the user's view of P19-6 with `--skip-bids 2`
  (observed in the capture, corrected).
- Filling. A unit is an ask that is not paid: it is ranked at its cost among the sell orders of its
  type, after a contract's units, and spends nothing of `--budget`, while its cost counts in the
  deal's cost, its return, `--min-item-roi`, and the collateral. The fill counts the units taken
  of each pair of an ask and a bid, and after a paid ask that did not fit whole it goes on with the
  later asks that are not paid, since the budget may be what stopped it. The first build ended the
  item there, so an asset ranked after sell orders the budget stopped was not carried (found by the
  correctness review of P19-4: 10 units where 15 fitted, observed; corrected). Each character with
  assets at the source is filled on its own beside the deal without assets, and its deal is kept
  only where it carries some of them. A character none of whose assets could sell in the delivery
  system for more than it counts as costing, at the best bid there after the lowest tax, is not
  filled there; the random test checks that this changes no deal (observed: 3,124 fills skipped in
  500 rounds). So where cheaper sell orders fill the bids first, a character's deal is not listed
  (observed in the tests).
- Merging (ADR 0019): a deal is merged only with another of the same character, or of none, so a
  pair can be listed twice, once without assets and once with a character's (chosen in P19-4: the
  alternative, one row a pair, would hide either the market's deal or the character's). Equal keys
  are ordered by character.
- Bound (ADR 0012): the bound of a pair adds, for the best character at the source, what its
  assets could earn there, capped by the hold, the collateral, and the bids, and its return per
  cost is without end where an asset costs 0. The random test of bounds and pruning runs with
  assets in 70% of its rounds and finds the same rows unpruned (observed: 1,541 deals with assets
  in 500 rounds, every bound held).
- Memory (ADR 0021): a search without assets is answered from a scan in memory whether it read
  them or not; one with assets only from a scan that read them, and else scans again. A re-check
  (`r`) fills again for the deal's character from the assets in memory, and fetches again the buy
  orders of its assets' types in the source region, which value them, whose age then counts in the
  deal's; the first build fetched only the source's sell orders and the destination's buy orders
  (found by the correctness review of P19-4, corrected). Reading the assets again at a re-check
  was left to P19-5 (below), as were the scan screen's lines, the row's letter `A`, the details
  and the order export. A favorite is the deal without assets.
- `--report` lists a deal's assets under its items: the character, their cost at the source, and
  each type's units, units held, cost of a unit, price sold down to, profit and m³; standard error
  has the counts, the warnings, and the asset requests' tokens. `--interest` and `--scan-stats`
  read no assets and say so.

### Assets in the view (P19-5)
Built by P19-5 on the plan above; tested against made-up assets and the local stand-ins, and driven
in a terminal against a copy of order data with no real login. No row with real assets has been
seen on screen (P19-6). The letter `A`, the row's colour, the details' and the report's layouts, and
the legend's wording were the agent's proposals, and the user chose them as built on 2026-12-11.
- The form. *Assets* is the filters form's 20th field, just after *Contracts* and before *Contract
  count*, off by default, with the hint "space toggles. Characters' hangars"; in the space menu it
  is `a` in *sources* (`Space f s a`). It is a field of presets, so a preset holds it, and a preset
  made before it lacks it and is marked as ADR 0033 marks a missing field, keeping the form's
  value (the same rule as for *Market*, chosen on 2026-12-11). At 80x24 the form now shows 17 of
  its 20 fields with a hint under them and scrolls ("↓ 3 more"); nothing scrolls at 120x40
  (observed in the tests). The settings line over the list says ", with assets" as it does ", with
  contracts".
- The WASM build. The filters form and the menu's *sources* level are cut by a constant of the
  target (`OFFERS_ASSETS`, false on `wasm32`): the form is `FIELDS` without *Assets*, and the menu
  leaves out the item for it, so the page has no row and no `a`. The native tests hold the cut
  list to `FIELDS` minus *Assets*; the page's side of the constant is compiled by the browser
  build and not run (a runner is needed), so what the page shows is for the user to see.
- The mark. A deal that carries a character's assets has `A` after the flags' letters and after
  `C`, added where the letters are shown (`Deal::letters`) and not in `Flags`, so `--hide-flagged`,
  the flag toggle and the flag line of the details leave it alone, as for `C`. The column holds
  its widest letters, so six (`P1NSCA`) fit at 80 columns; the tests show the whole row at 80 and
  120 columns. The legend of the help, `--help` and the report says "A: carries a character's
  assets, which are not bought. The mark is no warning." The user chose the letter `A`, as built,
  and this wording (2026-12-11).
- The row's colour. Cyan for a row with assets where nothing else colours it, with the precedence
  of ADR 0030 for purple: gone, filtered, below the minimum and a favorite found gone keep their
  colours, the selection is reversed over any, and a row with a contract as well is purple. The
  user chose this, as built (2026-12-11); the alternative was no colour of its own, with the
  letter alone, which is one line in `src/tui/ui/table.rs`.
- The details. After the market goods and before the contracts: an empty row, a line naming the
  character ("Assets of <name>, held at the source and not bought. They count as costing X, the
  best bid there after tax, which is not paid, and sell for Y, profit Z"), then a table with a row
  for each type: units, cost at the source (the type's total at the cost of a unit), what it
  sells for, the profit, the volume, and the flags. The units read "3 of 1,200" where the character
  holds more than is carried and plain where the haul carries all it holds; the same notation is
  used in the re-check's lines and in `--report`. The user chose this layout, as built
  (2026-12-11). A table that does not fit the width wraps the names above their figures, as the
  others do.
- The report. `--report`'s asset table no longer has a *held* column: its *units* column carries
  "3 of 1,200" where held differs and the plain figure where it equals, its width growing to the
  widest of them (at least 11 as before). The count of lines beyond the first ten reads "and 1 more
  asset" and "and N more assets" (the items' line likewise). The user chose this layout, as built
  (2026-12-11); the other choice was a *held* column that stays but is blank where it equals.
- Plurals. The summary line of a scan with assets (`AssetScan::text`) agrees every count with its
  noun: "read for 1 of 1 character, 1 unit at 1 place at the sources", "1 unit elsewhere", "1 unit
  at structures left out", "the buy orders of 1 more region fetched to value them" (the user's
  run found "1 more regions"). Tests pin the exact text for 0, 1 and several of each count, of the
  scan's line, the order window's note, the re-check's status and the report's block and tail.
- The scan screen and the log. When the assets are read and placed, the engine reports one step,
  `Step::Assets`, and the scan screen shows its first line as *Assets* and each warning under it
  in red: which characters failed, and that no character is logged in. The log has the same lines,
  as before. The warnings also join the results' (the line above the list, `w`), so a search in
  memory after the scan still says them.
- The order. The window's note, and what `c` says after sending, name the contracts and the assets
  left out together ("1 contract and 1 asset are left out: multibuy cannot buy them. The details
  list them"; for assets alone "N assets are left out: multibuy cannot buy what a character holds.
  The details list them"); a deal with neither market goods opens no window, and says whether it
  has only contracts, only assets, or only both; `c` never sends an empty sequence.
- The re-check. `r` on a deal with assets also reads that character's assets again, with the
  session of the character logged in (in the same request pool as the listings), and puts what
  they resolve to in the scan's data in place of that character's before it fills the deal again,
  so a search in memory afterwards finds the same. It reports as it does a contract's items: the
  types that changed, are gone (after the re-check carry none) or are new, in the details; "1
  asset changed" in the status; a deal that carried assets and finds none is gone where it had
  only assets, or shown without them.
  - If the assets cannot be read again, the details say it and the deal keeps what the scan read;
    the status says it apart from the listings ("The assets could not be read again, see the
    details"), and the deal is not "the same" but "partly". A read that is not whole is no read: a
    page that failed, pages not asked for, or pages from different times (`Last-Modified`) would
    make the types on the missing pages look gone, so the deal keeps what the scan read and the
    details give the page's error. Nothing of the character's data in memory is replaced where the
    re-check replaced no listing (the row then keeps the deal it had).
  - The start's title names the character and counts the requests of the assets at the pages the
    scan read of them ("Re-checking 1 item with 6 requests, 3 of them for the assets of NAME,
    about 12 tokens"); the pages now may differ. The problem of the assets is kept apart from
    the listings' in the details and the status.
  - ESI's answer is cached for about an hour (observed in P19-3, `Expires`), so a re-check within
    it gets what the scan read, which is **unverified** as ESI's behaviour for a changed hangar
    (accepted by the user on 2026-12-11 without a check); the stand-in used by the tests changes
    its tag with the records, as a real tag is recalled to.

## Consequences
- A scan with assets makes an authorized request per page of each character's assets. Their token
  cost and pages are measured by P19-3, not assumed.
- Assets held at a station since they were bought are valued at today's bid there, not at what was
  paid for them.
- An asset deal from a source without bids has a return without end, as a contract at no price
  does (ADR 0030), and is ordered the same way.
- What a character's assets look like through ESI was measured by P19-3 for one character
  (*Context*). Corrected after P19-3: the flag of a container's contents (`Unlocked`),
  `is_singleton` on stacked items (false 45) and one page are observed. The location of items at
  a structure, items in deliveries or asset safety, more than one page and the cost of a 304 are
  **unverified**. Corrected after P19-6: more than one character was read, six of six with no
  warning (the `w` log, seen by the user on 2026-12-11).
- What is sold can still be bought by others before the haul arrives; that is as for every source.

## Alternatives
- Assets at no cost: not chosen; every asset haul would have a return without end and rank first.
- Assets at no cost, ranked apart from the market's deals: not chosen.
- One character picked on the form: not chosen.
- Every character's assets pooled at a station: not chosen; a hold could not carry another
  character's items.
- Item hangar only, or everything at the station including ships and their cargo: not chosen.
- Market off by default with `--market`: not chosen; it would change what a run does today.
