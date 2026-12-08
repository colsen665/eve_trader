# How market orders are matched into hauls

For a developer who will change the search, such as P11-3 (contracts as a source). P10-3 (NPC buy
orders left out by default) is built since the commit below; where a passage was written before it,
it is marked. It follows the data from the downloaded books to the list of hauls.
The ADRs say why; this document says where and how. Code is cited as `path:line` or by function
name, as of 2026-12-08. Line numbers go stale; the function names are the stable reference.

Statements about the code are observations from reading it, unless marked as an inference. Where
the code and an ADR differ, the difference is stated as an observation and listed in
[Where the code and the ADRs differ](#where-the-code-and-the-adrs-differ). Game rules the results
depend on and that have not been checked are marked **unverified**, as in the ADRs and in `TODO.md`
*To verify in game*.

## Contents

1. [Overview](#overview)
2. [Terms](#terms)
3. [Inputs: books to snapshot](#inputs-books-to-snapshot)
4. [Where a buy order can be filled](#where-a-buy-order-can-be-filled)
5. [Sources and destinations](#sources-and-destinations)
6. [The index](#the-index)
7. [Pairs and their bounds](#pairs-and-their-bounds)
8. [Matching for one pair](#matching-for-one-pair)
9. [The fill](#the-fill)
10. [The search loop, ranking, and merging](#the-search-loop-ranking-and-merging)
11. [Other entry points: `search_with`, `between`, `alone`](#other-entry-points-search_with-between-alone)
12. [Flags](#flags)
13. [Invariants and the tests that pin them](#invariants-and-the-tests-that-pin-them)
14. [Sizes and timings recorded](#sizes-and-timings-recorded)
15. [Extension points (inference)](#extension-points-inference)
16. [A worked example](#a-worked-example)
17. [Where the code and the ADRs differ](#where-the-code-and-the-adrs-differ)

## Overview

A haul is one source station, one delivery place, and a mix of items bought from sell orders at the
source and sold at once into buy orders that can be filled at the delivery place (ADR 0004, 0005).
The search pairs every source station with every delivery system, bounds what each pair can score,
and fills pairs exactly in falling order of that bound until no remaining bound can beat the list
(ADR 0012). Near-identical hauls from one source are merged into one row (ADR 0019).

```mermaid
flowchart TD
    Q["Query: places, securities, max jumps, structures"] --> E["Ends::find: source and destination systems"]
    E --> B["Ends::books: region books to fetch"]
    B --> F["fetch: RegionBook per region and side"]
    F --> S["Snapshot::new: orders by type, structures and unknown types left out, each order classified as an NPC's or not"]
    S --> I["Index::new: kinds, sources with offers, wanted systems, taxes"]
    I --> P["Index::pairs: bound per source station and delivery system"]
    P --> L["search loop: pairs by falling bound, in chunks of 64"]
    L --> D["Index::deals: places of the system, one fill each"]
    D --> FB["fill_books: bid filters, then fill"]
    FB --> BE["Best: settle, merge into rows, others"]
    BE --> R["Found: rows best first, pairs, filled"]
    L -. "settled: enough rows" .-> BE
```

Callers, all in `src/engine.rs`: `Engine::search` (`:633`) for the report and the list;
`Engine::search_with` (`:345`) for the list with the favorites' pairs (ADR 0031); `Engine::score`
(`:267`) calls `alone` for the items of interest (ADR 0015); `Engine::recheck` (`:698`) calls
`between` for a re-check (ADR 0016).

## Terms

The code's names, used below.

| Term | Type | Meaning |
| --- | --- | --- |
| book | `RegionBook` (`src/market/snapshot.rs:18`) | One side of one region's orders, as downloaded |
| snapshot | `Snapshot` (`snapshot.rs:44`) | All kept orders, by type: `sells` and `buys` |
| kind | `Kind` (`src/deals/search.rs:75`) | A type with orders on both sides that passed the index's first cut |
| source | `Source` (`search.rs:67`) | A station (or structure) with at least one offer |
| offer | `Offer` (`search.rs:58`) | One type's sell orders at one source: a range of the snapshot's list |
| wanted | `Wanted` (`search.rs:90`) | What a delivery system can pay for a kind: best bid, after-tax net, units |
| pair | `Pair` (`search.rs:107`) | A source station and a delivery system, with a bound and the jumps between |
| place | `i64` location | A station or structure in the delivery system that a deal is filled for |
| deal | `Deal` (`src/deals/mod.rs:123`) | One filled haul between a source and a place |
| row | `Row` (`search.rs:951`) | A deal that is listed, with the other places merged into it as `others` |

## Inputs: books to snapshot

`Ends::books` (`src/market/query.rs:243`) names the region books to download: the sell side of each
region with a source system, the buy side of each region with a destination system, and, when a bid
filter compares with asks (`BidFilter::needs_asks`, `--max-spread` or `--min-imbalance`), the sell
side of the destination regions too. A buy order's range stays in its region (ADR 0010), so no other
region's buy book is fetched. Fetching is in `src/market/fetch.rs` and is out of scope here.

`Snapshot::new` and `Snapshot::add` (`snapshot.rs:68`, `:75`) turn the books into two maps from type
to orders:

- An order with `volume_remain` of 0 is dropped, and an order ID seen twice on one side counts once
  (pages can shift during a fetch, ADR 0003). Test: `an_order_listed_twice_counts_once`.
- `admit` (`snapshot.rs:96`) leaves out, and counts in `LeftOut`:
  - orders in player structures (`location_id >= FIRST_STRUCTURE_ID`, `src/esi/markets.rs:8`)
    unless `Query::structures` is set (ADR 0009);
  - orders of a type that `StaticData::item` does not know. Unpublished types are not in the static
    data at all: `src/static_data/sde.rs` keeps only `published` types when it extracts the export
    (ADR 0018). So an unpublished type, or one newer than the static data, ends here. Test:
    `what_is_left_out_is_counted`.
- Sell orders are sorted by location and then cheapest first; buy orders highest first, ties by
  order ID (`sort`, `snapshot.rs:218`). Test: `sells_are_by_place_then_price_and_buys_by_price`. The
  index relies on both orders: an offer is a run of one location in the sell list, and bids are
  walked highest first.
- A type's volume is its packaged volume, and a missing volume is 0 (`sde.rs`, ADR 0018).
  Items of 0 m³ take no room, and the fill limits them by ISK and depth alone (test
  `items_of_no_volume_are_limited_by_depth_and_isk_only`).

`Snapshot::replace_type` and `replace_book` (`snapshot.rs:117`, `:154`) are for re-checks and `i`
(ADR 0016, 0015); they keep the same rules. `Engine::load` (`src/engine.rs:214`) builds the snapshot
and then drops the books' orders (`drop_orders`), so the snapshot is the only copy of the orders.

## Where a buy order can be filled

`Reach` (`src/market/reach.rs:15`) answers two questions.

**Which systems a buy order reaches** (`for_each_system`, `:42`; `reaches`, `:66`, which agrees with
it by test `asking_about_one_system_agrees_with_listing_them`):

| Range | Systems reached |
| --- | --- |
| `station`, `solarsystem` | The order's own system |
| `Jumps(n)` | Systems of the order's region within `n` gate jumps on the whole graph, whatever their security |
| `region` | Every system of the order's region |

Gate distances are found once per origin system, up to `WIDEST` = 40 jumps (`reach.rs:9`), and
cached (`near`, `:102`). The path may leave the region; the end may not (test
`a_range_counts_jumps_through_another_region_but_does_not_reach_it`). Whether the game counts a path
through another region towards a range is **unverified** (ADR 0010).

**Which places in a reached system fill it** (`fills_at`, `:89`):

- A place always fills its own orders.
- An NPC station also fills every order whose range is not `station` (`is_filled_only_there`,
  `:98`), wherever the order was placed, a structure included. Filling from an NPC station in
  another system within range was checked in game on 2026-12-01 (ADR 0010). That a ranged order
  placed in a structure can be filled from an NPC station is **unverified** (ADR 0009).
- A structure fills its own orders only (ADR 0009). Test: `a_structure_fills_only_its_own_orders`.

## Sources and destinations

`Ends::find` (`query.rs:210`) gives the systems allowed at each end, as graph numbers in ascending
order (`Ends`, `:202`):

1. A system passes an end when one of its `Places` holds it (`any`, a region, or a system; lists
   per ADR 0007 and 0028), its displayed security passes that end's filter (ADR 0008), and it has an
   NPC station, unless structures are on (test `a_system_without_a_station_counts_only_with_structures`).
2. Of those, a source is kept only if some destination is within `max_jumps` on a route that meets
   the route floor, and a destination only if some source is. This is one multi-start breadth-first
   search per end (`Graph::distances`, `src/graph.rs:75`).

`Graph::distances` is a breadth-first search from the starts; it expands a system other than a start
only if its security passes the floor and it is not Zarzakh (`graph.rs:7`, `:139`). So the ends are
exempt from the floor, and Zarzakh can be an end but is never transit (ADR 0008; tests
`the_ends_are_exempt_from_the_floor`, `zarzakh_is_an_end_but_never_on_the_way`). Jumps between a
source and a delivery system are the fewest within the floor; without such a route there is no
pair. A haul within one system has 0 jumps and is ranked as 1 (`per_jump`, `src/deals/mod.rs:183`,
ADR 0006).

`Ends` says only that each source has some destination in range, not which. The per-pair distance
is found again in `Index::pairs`, one breadth-first search per source station. `Coverage`
(`src/market/coverage.rs:29`) repeats the per-pair check for favorites and items of interest; the
P12-1 record in `TODO.md` has the correction that led to it.

## The index

`Index::new` (`search.rs:312`) is one pass over the snapshot, in parallel by type. It holds
(`search.rs:300`):

- `kinds`: the types that survive the cut below, in type ID order. Each has its `sells` and `buys`
  slices of the snapshot, its packaged `volume`, the `wanted` list, `lone_buy` (regions with exactly
  one buy order of the type, for the flag of ADR 0014), and `asks` by region (`Asks`: the lowest
  ask and the units within 10% of it), built only when a bid filter needs asks (`asks_by_region`,
  `:899`).
- `sources`: one per station with an offer, each with its system number and its offers in kind
  order.
- `wanted_at`: for each delivery system, the kinds wanted there, in kind order.
- `taxes` (`Taxes`, `src/deals/tax.rs:58`) and `keeps`: for each system, `1 - the lowest tax of any
  place there` (`Taxes::lowest_in`, `tax.rs:94`).

The first cut, per type:

1. Needs a buy order and a static-data item; a type whose unit volume exceeds the hold is dropped.
2. `most` is the largest share of a sale left after tax at any destination: the larger of
   `1 - usual tax` and the destinations' `keeps`. `highest = best bid in the snapshot × most`.
3. An offer is each station's run of sell orders of the type, in a source system, whose cheapest ask
   is below `highest`. Its `units` are all the units at that station.
4. `lowest` is the cheapest ask of any offer. Buy orders are walked highest first while
   `price × most > lowest`. For each destination system an order reaches where
   `price × keeps[system] > lowest`, the system's `Wanted` gets the first (highest) such price as
   `bid` and adds the order's units.
5. `net = bid × keeps[system]`; `wanted` is sorted by falling `net`.

Every cut compares with an upper bound (the highest bid, the lowest ask anywhere, the lowest tax),
so nothing the exact fill could use is cut. That this holds is pinned by the tests that compare the
pruned search with filling every pair (see [Invariants](#invariants-and-the-tests-that-pin-them));
the reasoning here is an inference from the code.

## Pairs and their bounds

`Index::pairs` (`search.rs:460`), in parallel by source station: one breadth-first search from the
source's system within the route floor and `max_jumps`, then `Index::add` (`:482`) for each offer,
into a `Sum` per delivery system:

- For each `Wanted` in falling `net`: `margin = net - offer.ask`; stop at the first margin of 0 or
  less; skip systems out of reach.
- `room = min(cargo / volume, budget / ask, collateral / bid)` in units.
- `profit += margin × min(offer.units, wanted.units, room)`.
- `per_m3`, `per_cost`, `per_sale` keep the largest `margin / volume`, `margin / ask`,
  `margin / bid` of any item.

`bounded` (`search.rs:277`) caps and scores the sum:

```
profit = min(sum.profit, cargo × per_m3, budget × per_cost, collateral × per_sale) × ROUND_UP
roi    = per_cost × ROUND_UP
bound  = per_jump(profit, jumps) | profit | roi | per_m3 × ROUND_UP      (by sort key)
```

`ROUND_UP` is `1 + 1e-9` (`:30`), so rounding never makes a bound too low. A pair is kept only if
`profit >= min_profit` and `roi >= min_roi`; `Found::pairs` counts these. The bound uses the
cheapest ask and the best bid at the lowest tax in the system, so a station with a lower tax of its
own is still found (ADR 0022; test `a_margin_that_only_a_lower_tax_leaves_is_found`), and one with a
tax of its own does not change any other system's bound (test
`a_tax_of_its_own_leaves_the_bounds_of_every_other_system_as_they_are`).

## Matching for one pair

`Index::deals` (`search.rs:556`) fills a pair. Three steps: the items, the places, and a deal per
place.

### Items: which asks meet which bids

`Index::items` (`:517`) merges the source's offers with `wanted_at[system]`, both in kind order.
For each kind wanted there, the item is the offer (its asks at the source station, cheapest first)
and the buy orders that reach the system, highest first, down to the first with
`price × keeps[system] <= lowest_bid(ask)`. `lowest_bid` (`:891`) is the offer's cheapest ask, or
90% of it (`LOWEST_NEAR`, `src/deals/steady.rs:12`) when any bid filter is set, so that bids just
below the profitable ones can count towards a filter's figures (ADR 0020).

### Places: which stations of the system are filled

`Index::places` (`:572`, ADR 0024) picks the places of the delivery system so that every distinct
set of fillable orders has one, without filling the same set twice:

- every NPC station of the system with a tax of its own, other than the source (ADR 0022);
- every location in the system where one of the items' buy orders was placed, other than the source
  (this is how structures become places);
- the first NPC station with the usual tax, other than the source, in station ID order, if no order
  was placed there; otherwise, when some order that earns at the usual tax reaches every station
  (`only_there`, `:622`) and no place already chosen could stand for the rest, the first station
  with the usual tax and no `station`-range order of its own that takes part: one that earns at the
  usual tax, or, with a bid filter set, one just below the profitable ones that a shared order earns
  above.

`only_there` uses the usual tax and the orders the flag toggle leaves (`shown`), and runs before the
bid filters, as ADR 0024 says. The source is never a place (test `a_haul_never_ends_where_it_started`).

```mermaid
flowchart TD
    A["Stations of the delivery system, source excluded"] --> B{"Tax of its own?"}
    B -- yes --> P["Place"]
    B -- no --> U["Usual-tax stations, ID order"]
    O["Locations where an item's bid was placed"] --> P
    U --> F{"First usual station has an order placed there?"}
    F -- no --> P1["First station is a place"]
    F -- yes --> S{"An order earning at the usual tax reaches all stations, and no place stands for them?"}
    S -- yes --> P2["First usual station without a station-range order of its own is a place"]
    S -- no --> N["Nothing added"]
```

### A deal per place

`Index::deal` (`:672`) builds one `Book` per item (`:776`):

- `sells`: the offer's slice of the snapshot, cheapest first.
- `bids`: the item's bids that the flag toggle leaves (`shown`, `:651`) and that `Reach::fills_at`
  this place, highest first.
- `asks`: the item's `Asks` in the delivery region, for spread and imbalance.
- `floor = ask / (1 - tax)`: the highest bid that earns nothing at this place's tax.

The tax is the place's own (`Taxes::at`, `tax.rs:89`): the usual `0.075 × (1 - 0.11 × Accounting)`
(`sales_tax`, `src/deals/mod.rs:20`; level 5 checked in game on 2026-12-01, the other levels
**unverified**, ADR 0004), or a share of it at a station in `STATIONS` (`tax.rs:21`) before that
entry's end. The only entry is station 60008494 at 50% until 2027-05-10; its rate, its end, that it
multiplies, and that the place delivered to and not the order's station decides the tax are all
**unverified** (ADR 0022). There is no broker's fee (ADR 0004). The Exordium "Safety tax" is not
modelled (ADR 0004, **unverified**).

### Bid filters and NPC orders

`fill_books` (`:826`) calls `steady` (`steady.rs:94`) on each book's bids before the fill. With the
default `BidFilter` (all off), `steady` returns the bids above `floor` unchanged. With filters
(ADR 0020):

1. `--skip-bids N`: the N best bids that are not NPC orders are removed.
2. While the best remaining bid that is not an NPC order is above `floor` and the bids fail
   `BidFilter::passes` (`:42`), it is removed and the next is tried. `passes` counts the bids within
   10% of that best price, NPC orders and those below `floor` included:
   - `--min-bids`: at least N orders;
   - `--min-volume`: at least N units on them (a filter on the bids' depth, not the order field
     `min_volume`);
   - `--max-spread`: `(lowest ask in the region − best) / best × 100` at most the threshold;
   - `--min-imbalance`: `(units bid − units asked near the lowest ask) / (both) × 100` at least the
     threshold.
   A figure that needs asks fails when the region has none.
3. Bids at or below `floor` are dropped.

NPC orders as built for P10-3 (observation, after 2026-12-08; ADR 0029, ADR 0020):

- **Classification.** `MarketOrder::is_npc_on(statics, side)` (`src/esi/markets.rs`) is
  `is_long_lived()` (`duration > 90`, `LONGEST_PLAYER_ORDER`) and `StaticData::trades_as_npc`: the
  corporation that owns the order's station lists the type as demand for a buy order and as supply for
  a sell order. A long-lived order outside the owner's list, at a structure, or at an unknown station
  is a player's. `Snapshot::admit` (`snapshot.rs`) is the one place it is worked out, with the side of
  the book the order is filed under, and stores it in `MarketOrder::npc`. `Snapshot::add`, `new` and
  `replace_type` all go through `admit`, so a re-check classifies the orders it fetches too. The flag
  fits in the record's padding, which stays 56 bytes (test `the_record_stays_56_bytes`).
  `--scan-stats` counts the books as downloaded and calls `is_npc_on` itself (`durations.rs`).
- **The read.** `Params::include_npc` (`src/deals/mod.rs`; `--include-npc-orders`, default off) and
  `Params::sells_to(order)`, which is `include_npc || !order.npc`. `Index::new` builds each kind's
  `buys` once as a `Vec<&MarketOrder>` of the orders `sells_to` admits, and everything after reads
  that list: the best-bid bound that keeps an offer, the `wanted` systems and their units, the
  `lone_regions` count behind the `1` flag, and `Index::items`, and through it `only_there`, `deal`
  and the bid filters. So an NPC buy order is not sold to and counts towards none of the filters, nor
  towards the single-buy-order flag (the user's decision of 2026-12-08). The list costs 8 bytes per
  buy order per search (inference, from the pointer size). NPC sell orders are untouched.
- **With the flag**, `steady` keeps its rule: an NPC bid is never skipped, never removed as an
  overbid, counts towards the figures of the others, and is sold into like any other bid.
- **Search in memory.** The flag is in `Params`, not `Query`, so changing it passes
  `Session::in_memory` and searches what is held; it is on the display form (`v`).
- **The notice.** A re-check's `left_out` (`src/engine.rs`) names what keeps a haul that is still
  profitable from being carried. `Filter` is now three flags, `flags`, `bids` and `npc`, where
  `npc` applies when `include_npc` is off. It fills once with everything lifted and, where more than
  one applies, once for each one left in and once for each lifted alone, to name those the haul needs
  lifted, else those that lift it alone, else all that apply. These are fills of the books in
  memory; the re-check's requests are the same. With only the NPC exclusion applying, which is the
  default, a re-check that finds a lost haul or one below the minimums costs one more fill.

That these orders are NPC orders, outside The Forge, and that they stay available is **unverified**
(ADR 0020, ADR 0029, `TODO.md` *To verify in game*).

After a fill with a filter set, `unusable` (`:863`) finds bids the cargo leaves too few units for
(below their minimum, sold best first) and bids the fill passed over above the last it used. They
are removed from the book and the hold is filled again, until none are found. Such a bid is then
neither the one skipped nor one that stands behind the best (ADR 0020). Without a filter this loop
does not run, and the fill's own minimum handling applies.

### The order's `min_volume`

A buy order's `min_volume` always applies (ADR 0014). In the fill, `Bid::least` (`src/deals/fill.rs:27`)
is `min(min_volume, units left)`: an order with fewer units left than its minimum takes what is left
(test `the_last_units_of_an_order_are_taken_below_its_minimum`). That the game accepts such a sale is
the code's rule; no check of it is recorded in `TODO.md` (not found under *To verify in game*).

## The fill

`fill` (`fill.rs:265`, ADR 0013) takes one `Candidate` per item (asks cheapest first, bids highest
first, unit volume) and the limits.

**Segments** (`segments`, `:121`): the asks and the usable bids are walked together, each segment a
run of units with one ask and one bid, until `bid × (1 - tax) <= ask`. Segments fall in margin.

**Greedy** (`greedy`, `:161`): a heap holds each item's next segment, scored as

```
score = (bid × keep − ask) / (w_m3 × volume / cargo + w_cost × ask / budget + w_sale × bid / collateral)
```

where a term is 0 when its limit is infinite. The best segment is taken as far as the room allows
(`Room::fits`, `:98`: whole units, `room / each × (1 + 1e-12) + 1e-9` truncated, so 0.3 / 0.1 is 3;
test `a_fraction_that_rounds_badly_still_fits`). If it fit whole, the item's next segment enters the
heap; if not, that item is done. Taking a segment spends cargo by `volume`, budget by `ask`, and
collateral by `bid` (sale value before tax, ADR 0011).

**Weightings** (`weightings`, `:250`): every non-empty subset of the three limits whose limit is
finite, so 1 (hold only) to 7 greedy runs. **Single item** (`best_units`, `:303`): each item alone is
walked with the same room, and the most profitable of those is offered too. The most profitable of
all offers is kept. The fill is never worse than the best single item and not guaranteed to be the
best mix (ADR 0013).

**Minimums** (`fill`, `:278`): the units are spread over the bids in segment order (`per_bid`,
`:353`). A bid given fewer than `least()` is marked unusable and the whole fill runs again, since
what it freed may go to other items (test `what_a_refused_bid_frees_goes_to_other_items`).

**Result** (`share`, `:369`): per item, units, `cost = Σ units × ask`, `sale = Σ units × bid` (before
tax), `highest_ask` and `lowest_bid` (those of the last segment used), and the units sold into each
bid. `Index::deal` turns shares into `Line`s with `profit = sale × (1 - tax) − cost`, sorts them by
falling profit, sums the deal's `cost`, `sale`, `profit`, and `volume`, takes `as_of` as the oldest
book used (test `a_deal_is_as_old_as_the_oldest_orders_it_uses`), and keeps the deal only if
`profit >= min_profit` and `profit / cost >= min_roi` (`Deal::meets_minimums`, `mod.rs:163`).

## The search loop, ranking, and merging

`search_in_chunks_with` (`search.rs:150`):

```mermaid
flowchart TD
    A["Index::new"] --> B["Index::pairs"]
    B --> C["Sort by falling bound, then source and system"]
    C --> D["Next chunk of 64 pairs"]
    D --> E["Fill each pair in parallel: Index::deals"]
    E --> F["Best::add: deals wait"]
    F --> G["Best::settle(bound of the next chunk's first pair)"]
    G --> H{"At least depth rows?"}
    H -- no --> I{"more chunks?"}
    I -- yes --> D
    I -- no --> J["Best::finish"]
    H -- yes --> J
    J --> K["extra pairs: Index::between"]
```

- **Ranking keys** (`Deal::key`, `mod.rs:172`): profit per jump (default), profit, ROI, profit per
  m³. Ties go by `(from, to)` (`order`, `search.rs:938`), so the list is the same each time.
- **Chunks**: `CHUNK` = 64 pairs (`:21`), fixed so the result does not depend on the machine.
- **Settle** (`Best::settle`, `:1017`): waiting deals that score above the next pair's bound can no
  longer be beaten, so they are placed best first. The loop stops once there are `depth` rows;
  `finish` then places the rest of what was filled, which can only join rows as other places.
- **Depth**: `Params::depth`, at least 1 (`Best::new`). The README gives 10 by default, at most
  1,000.
- **Merging** (`Best::place`, `:1031`; ADR 0019): a deal joins the first row (the best) from the same
  source station whose sold `(type, price)` pairs account for at least `SAME_HAUL` = 80% of the
  deal's profit, a line's profit spread evenly over its units (`Row::shared`, `:968`). It is then an
  `Other` of that row: place, jumps, its own profit at its own tax. Otherwise it becomes a row while
  there is room.
- **Others** (`Best::finish`, `:1045`): sorted by profit per jump whatever the sort key, and cut to
  `MOST_OTHERS` = 20 (`:24`; test
  `the_other_places_are_in_order_of_profit_per_jump_at_their_own_taxes`). Which other places a row
  has depends on which pairs were filled beyond the last row (ADR 0022 *Consequences*).

## Other entry points: `search_with`, `between`, `alone`

- **`search_with`** (`search.rs:140`) is `search`, and then for each extra `(source, place)` pair,
  `Index::between` on the same index. `Engine::search_with` (`src/engine.rs:345`) passes only the
  pairs the scan covers (`Coverage::covers`) and answers `None` for the rest; the TUI uses it for the
  favorites (`src/tui/row.rs`, ADR 0031). The search's own result is unchanged by the extra pairs.
- **`between`** (`search.rs:197`) builds an index with the one source system and the one delivery
  system as ends, and `Index::between` (`:431`) fills the given place directly, without `places`, at
  the route distance within the floor and `max_jumps`. It is `None` without a route, an offer at the
  source station, a profitable fill, or the minimums. `Engine::recheck` calls it without the
  minimums and, where the flag toggle or the bid filters leave the haul out, again with them lifted,
  to say which of them did (`left_out`, `engine.rs`).
- **`alone`** (`search.rs:216`) runs the search once per kind, with only that kind's offer in each
  pair (`Index::deals(..., Some(kind))`), pair by pair rather than in chunks, merging as the search
  does. `Engine::score` calls it with sort by profit per jump, depth `PAIRS` = 3
  (`src/interest.rs:25`), and no minimums (ADR 0015).

## Flags

`Flags` (`src/deals/flags.rs:11`, ADR 0014), set per line in `Index::deal` and merged into the deal:

| Letter | Set when | Where |
| --- | --- | --- |
| `P` | A bid sold into is above 3 × CCP's average price (`PRICE_FACTOR`, `is_far_above`) | `order_flags`, `search.rs:913` |
| `1` | The type has exactly one buy order in the delivery region, of all its buy orders there | `Kind::lone_buy`, set for the line whatever is sold |
| `N` | A bid sold into was issued under an hour before the search (`NEW_SECONDS`) | `order_flags` |
| `S` | The source or the place is a structure, or a bid sold into is in one | `Index::deal`, `order_flags` |

The buying side is not flagged except for structures (test `the_buying_side_is_not_flagged`).
With `--hide-flagged`, `shown` (`:651`) gives an item no bids when its `1` flag applies or the source
is a structure, and otherwise drops each bid with a `P`, `N`, or `S` flag of its own, so the fill
never uses them and the list stays full (ADR 0012, 0014). `shown` is used by both `only_there` and
`deal`, so the places of ADR 0024 are judged on the same bids. Test:
`flags_are_set_and_hiding_leaves_the_orders_out`. The thresholds were chosen without data (ADR 0014).

## Invariants and the tests that pin them

Tests are in `src/deals/search/tests.rs` unless another file is named.

| Invariant | Tests |
| --- | --- |
| Pruning changes nothing: the listed rows' sources, taxes, and scores equal those from filling every pair of stations and merging, in every sort, in chunks of 1, 2, 7, and 64 | `the_pruned_search_finds_what_evaluating_every_pair_finds`, `with_taxes_by_station_the_pruned_search_finds_what_evaluating_every_pair_finds` |
| The bound is never below a deal's score: not asserted directly; follows from the test above (inference) | as above |
| `between` and `search_with`'s extra pairs give the deal the search found for that pair, other places aside, and the extra pairs do not change the search | `a_pair_filled_by_itself_is_the_deal_the_search_found`, `with_taxes_by_station_a_pair_filled_by_itself_is_the_deal_the_search_found` |
| `alone` equals a search of a market that holds only that item | `each_item_alone_has_the_deals_a_search_of_it_alone_finds` |
| The fill keeps every limit and every bid's minimum; without minimums it is never below the best single item, and its total over the random cases stays above 95% of exhaustive search's | `random_fills_keep_every_limit_and_are_compared_with_exhaustive_search` (`fill.rs`) |
| A cargo counts on no skipped bid, and the bid it counts on has the filter's figures behind it | `what_a_cargo_counts_on_does_not_depend_on_its_best_bids` |
| Every distinct set of orders in a system has a place, and no other place is added | `every_distinct_set_of_orders_has_a_place_and_no_other_place_is_added`, `every_set_of_orders_among_many_stations_has_a_place` |
| A tax of its own changes no other system's bound | `a_tax_of_its_own_leaves_the_bounds_of_every_other_system_as_they_are` |
| A haul never ends at its source station | `a_haul_never_ends_where_it_started` |
| Merging at 80% of profit, by type and price, same source only | `a_cargo_that_differs_in_a_trifle_is_the_same_haul`, `a_cargo_that_differs_in_more_is_another_haul`, `another_order_at_the_same_price_is_the_same_haul_and_at_another_price_is_not`, `the_same_orders_from_another_source_are_another_haul` |
| Reach: listing and asking agree; ranges stay in the region | `asking_about_one_system_agrees_with_listing_them`, `a_range_counts_jumps_through_another_region_but_does_not_reach_it` (`src/market/reach.rs`) |
| NPC bids are never left out and stand behind others | `an_npc_order_is_never_left_out`, `an_npc_order_stands_behind_the_others` (`src/deals/steady.rs`) |
| NPC buy orders are in none of the search's reads without `--include-npc-orders`; a long-lived order outside its owner's trades is a player's | the `an_npc_bid_*` tests, `the_index_keeps_only_the_offers_a_usable_bid_can_pay_for` and `a_long_lived_order_outside_its_owners_trades_counts_as_a_players` (`src/deals/search/tests.rs`) |

The fill's gap to exhaustive search recorded under Phase 3 in `TODO.md`, with no date given: on
1,409 small random cases without minimum volumes, 1,390 exact, 99.88% of the best profit overall,
86.2% in the worst case.

## Sizes and timings recorded

From `TODO.md`, with the dates recorded there. Not measured again for this document.

- Static data, 2026-11-30: 8,490 systems, 13,982 gates (both directions counted), 5,211 NPC stations,
  19,846 market items.
- A cold scan of any to any with every security filter open, 2026-11-30: 1,117,921 sell and 362,488
  buy orders kept, 16,942 types on both sides, 66,025 orders in structures left out.
- A `MarketOrder` is 56 bytes (P10-1, 2026-12-08, measured by the agent).
- Pairs, 2026-12-01: The Forge to Domain had 3,147 pairs and filled 64. Any to any with every filter
  open and no minimum profit had 992,182 pairs and filled 448 to 11,072 by sort key, in 0.07 to 0.10 s;
  with the 1M minimum, 126,640 pairs. Peak memory 600 to 680 MB with the search.
- Search time with the per-station tax (Phase 3.2, no date given with the figure, the phase's data
  copy being of 2026-12-01): 0.08 s, any to any with every filter open and no minimum profit. After
  ADR 0024 (Phase 3.3, no date given): medians of 9 runs before and after, 0.10 and 0.09 s, 0.16 and
  0.19 s, 0.10 and 0.10 s, for three searches any to any. In that phase's 37 reports 91,172 pairs were
  filled, and the places filled for them rose from 155,129 to 161,911.
- Scoring items alone (`alone`), on an offline copy of 25 regions of 2026-12-02: 0.02 s at 0.5 and
  above, 0.04 to 0.06 s with every security filter open.

Costs by reading the code (inference, not measured): `Index::new` walks every order once and, for buy
orders above the cut, every system they reach, which for a `region` order is the whole region;
`Index::pairs` runs one breadth-first search per source station, so a system with several source
stations is searched once for each; a filled pair costs one fill per place, each fill up to 7 greedy
runs plus the single items, repeated when a minimum or a filter removes a bid.

## Extension points (inference)

This section is inference from the code and the plans in `TODO.md` and ADR 0029 and 0030. It
proposes where changes would go; it decides nothing.

### P10-3: NPC buy orders out by default (built; observation)

This subsection was an inference before P10-3 and is now a description of what was built; see *Bid
filters and NPC orders* above. Where the plan and the build differ: `TODO.md` said the NPC buy orders
are taken out where the search reads a book, and they are, in one place, `Index::new`, which builds
the list of usable buy orders per kind that every later read uses, instead of filtering at each read
over `Kind::buys` (`Params::sells_to` is the one predicate). The classification is not in the search
but in `Snapshot::admit`, once per order, and the `1` flag excludes them.

The random oracle tests in `src/deals/search/tests.rs` share the fill and `Reach` with the search.
Their slow paths (`every_deal`, `book_of`, `has_order_alone`) apply `Params::sells_to` themselves,
and the random worlds trade types 1 to 5, so that an order of 365 days is an NPC's. `random_params`
leaves NPC orders out in a quarter of the rounds.

### P11-3: contracts bought whole

ADR 0030 makes an item-exchange contract a source: bought whole at its price, its items sold to buy
orders, an item no usable bid takes valued at 0, only the items worth carrying taken in order of sale
value per m³, and found when its viable volume fits. Where the present structure would meet it:

- **Snapshot and sources.** Contracts would be kept by start location, beside `Snapshot::sells`.
  `Source` would gain lots beside `offers`; `Ends::find` already allows a structure source only with
  `--structures`, which ADR 0030 keeps for contracts.
- **Bound.** `Index::add` bounds per unit with one ask. A lot has one price for several items, so its
  bound would be its items' sale at the best `net` of each, less its price, with the hold capped by
  the viable volume rather than `cargo / volume`. `bounded`'s caps by `per_m3`, `per_cost`, and
  `per_sale` would need a lot's ratios too, or the bound can be too low, which breaks the pruning
  invariant.
- **The first cut.** `Index::new` drops a type whose unit volume exceeds the hold, and an offer whose
  cheapest ask is above the best bid. Neither applies to a lot as such; a lot's items need bids, but
  an item without one is still carried at 0 by choice (ADR 0030).
- **Matching.** A lot's items need the same `items` step (bids that reach, filtered by `shown` and
  `steady`), and they share bids with market goods of the same type. In `fill`, each `Candidate` owns
  its bids, so a type that is both an offer and in a lot would need one candidate with both sources of
  units, or the two would sell into the same bid twice. TODO.md lists that as an acceptance test.
- **The fill.** The greedy takes divisible segments. A lot is all-or-nothing on cost and divisible on
  what is carried. TODO.md names how a lot competes in the greedy fill as the open design question for
  P11-3, to be put to the user if it changes ADR 0013.
- **Output.** `Line` (`mod.rs:89`) is one type with units, cost, and sale; a lot needs a line that
  names the contract, its price, its viable and total volume, and its items left behind (ADR 0030).
- **Engine.** Fetching a contract's items only for contracts within the budget at a From place is in
  `src/engine.rs`, before the snapshot is searched.

## A worked example

Illustrative, with made-up numbers. It was run through `search` on 2026-12-08 from a scratch
program outside the repository, and the figures below are what it printed; the arithmetic in between
follows the code as read.

**World.** One region. Systems A, M, and B in a line, all 0.9. Station S in A; M has no station; station
D in B. Item X is 1 m³, item Y is 5 m³.

| Orders | Item | Price | Units | Range |
| --- | --- | --- | --- | --- |
| Sell at S | X | 100 | 50 | |
| Sell at S | X | 110 | 50 | |
| Sell at S | Y | 200 | 20 | |
| Buy at D | X | 140 | 30 | region |
| Buy at D | X | 125 | 100 | region |
| Buy at D | Y | 300 | 20 | region |

**Parameters.** Hold 60 m³, no budget or collateral limit, Accounting 0 so the tax is 0.075 and
`keep = 0.925`, `--min-profit 0`, sort by profit per jump, default bid filters.

**Ends.** M has no station, so the sources and the destinations are A and B. A to B is 2 jumps.

**Index.** No station has a tax of its own, so every `keeps` is 0.925 and `most = 0.925`.
For X, `highest = 140 × 0.925 = 129.5`; the offer at S has its cheapest ask 100, below it, and 100
units. Both bids pass `price × 0.925 > 100` and reach every system of the region, so
`wanted` for X at B (and at A) is bid 140, net 129.5, units 130. For Y: bid 300, net 277.5, units 20.

**Bound of pair (S, B).** X: margin `129.5 − 100 = 29.5`, room `60 / 1 = 60`, adds
`29.5 × min(100, 130, 60) = 1,770`. Y: margin `277.5 − 200 = 77.5`, room `60 / 5 = 12`, adds
`77.5 × 12 = 930`. The sum is 2,700; the cap `cargo × best per m³ = 60 × 29.5 = 1,770` is lower. The
bound by profit per jump is `1,770 / 2 = 885`.

**Pair (S, A).** It has the same sum at 0 jumps, counted as 1, so its bound is 1,770 and it is filled
first. A's only station is the source, so `places` is empty and it gives no deal. The program printed
2 pairs, 2 filled.

**Segments** at D (`bid × 0.925 > ask`):

| Item | Ask | Bid | Units | Margin per unit | Score, hold only: margin / (volume / 60) |
| --- | --- | --- | --- | --- | --- |
| X | 100 | 140 | 30 | 29.5 | 1,770 |
| X | 100 | 125 | 20 | 15.625 | 937.5 |
| X | 110 | 125 | 50 | 5.625 | 337.5 |
| Y | 200 | 300 | 20 | 77.5 | 930 |

**Greedy, hold only** (the one weighting, since budget and collateral are infinite): X at 1,770 takes
30 units (30 m³ left); X at 937.5 takes 20 (10 m³ left); Y at 930 fits 2 of 20, so Y is done; X at
337.5 fits none. X 50, Y 2: profit `30 × 29.5 + 20 × 15.625 + 2 × 77.5 = 1,352.5`.
**Single items:** X alone takes 30 + 20 + 10 units for 1,253.75; Y alone 12 units for 930. The mix is
kept.

**Result printed:**

| | Units | Cost | Sale | Profit | m³ | Highest ask | Lowest bid | Sold into |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| X | 50 | 5,000 | 6,700 | 1,197.5 | 50 | 100 | 125 | 30 at 140, 20 at 125 |
| Y | 2 | 400 | 600 | 155 | 10 | 200 | 300 | 2 at 300 |
| Deal S to D | | 5,400 | 7,300 | 1,352.5 | 60 | | | |

Profit per jump 676.25, below the bound of 885; ROI 0.2505; 22.54 per m³. Line profit is
`sale × 0.925 − cost`, as in `Index::deal`.

**With a budget of 3,000.** Three weightings now run (hold, budget, both). The hold-only and the
combined runs take 30 units of X at 100, which spends the budget, for 885. The budget-only run scores
Y first (`77.5 × 3,000 / 200 = 1,162.5` against X's 885) and takes 12 units of Y, which fills the
hold, for 930. Y alone also gives 930. The program printed Y 12 units, cost 2,400, profit 930. A
better mix exists: 10 Y and 10 X cost 3,000, fill 60 m³, and earn `775 + 295 = 1,070` (worked by
hand). This is the gap ADR 0013 accepts.

## Where the code and the ADRs differ

Observations on 2026-12-08:

1. **Pair bound caps.** ADR 0012 caps a pair's bound by the item sum, the hold × best ISK per m³, and
   the budget × best ROI. `bounded` also caps it by the collateral × the best margin per ISK of sale
   (`per_sale`). The extra cap is still an upper bound by reading (inference), and the oracle tests
   pass with it.
2. **What a pair is.** ADR 0012 describes the bound per source system and README *How hauls are
   found* says "each pair of systems". The code pairs a source station with a delivery system
   (`Pair`, the module comment of `search.rs`, `Found::pairs`), with one route search per station.
3. **NPC buy orders.** This difference is closed by P10-3: the code now leaves them out by default and
   uses ADR 0029's rule (observation, after 2026-12-08).
4. **Single items in the fill.** ADR 0013 says the hold is filled "with each single item alone". The
   code walks each item alone and offers only the most profitable of them, which gives the same result.
5. **A refused minimum.** ADR 0013 says the bid is dropped and "that item is walked again". The code
   runs the whole fill again, all items and all weightings, so the freed room can go to another item.
6. **Every station a delivery point.** ADR 0010 says every NPC station that passes the filter is a
   possible delivery point. The code fills only the places of ADR 0024; the others are represented by
   a station with the same orders. ADR 0024 records this; noted here because ADR 0010's text alone
   reads otherwise.

No other difference was found between the ADRs named at the start and the code read.
