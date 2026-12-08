# 20. Bids a cargo may count on

- Status: Accepted
- Date: 2026-12-01
- Chosen by: user; asks from the whole region, usable bids: plan

## Context
A single high bid can be withdrawn or filled before the cargo arrives. eve_lpstore has display
filters on the spread, the imbalance, and the volume within 10% of the best bid. Measured on the 419
items shown in 100 live deals, 64% lose ISK or cannot all be sold when their best bid goes. Items that
passed the eve_lpstore filters were still at 51% to 66%, since one large order passes them.

## Decision
- Two filters of its own: `--skip-bids N` prices an item as if its N best bids did not exist, and
  `--min-bids N` asks for N orders within 10% of the best bid. Three from eve_lpstore: `--min-volume`,
  `--max-spread`, and `--min-imbalance`. Each is off unless set.
- Figures are worked out from the bids that can be filled at the delivery place. Bids below the
  profitable ones count towards them. Asks are those of the delivery region.
- When an item fails, its best bid is left out and the next is tried, so an item with steady buyers
  stays when someone overbids. A figure that cannot be worked out fails its threshold.
- A bid the cargo leaves too few units for is neither skipped nor counted as standing behind others.
- With `--include-npc-orders`, an NPC buy order is never left out and counts towards the figures of
  the others. Without it NPC buy orders are not in the search at all (ADR 0029). An order is an NPC's
  by the rule of ADR 0029: it lasts over 90 days and its station's owner lists its type as demand.
  This ADR's first version took any order over 90 days to be one.
- What is bought is never filtered: a single cheap sell order is an opportunity.

## Consequences
- Spread and imbalance add the sell orders of the destination to a one-way scan, about 134 pages for
  Domain by the page counts of 2026-11-30.
- Prices are cautious: a better bid that is still there is a bonus. The sale can then be worth more
  than `--collateral`, which is applied to the prices shown.
- That NPC orders, as ADR 0029 identifies them, stay available is **unverified** in game, and holds
  here only with `--include-npc-orders`. The data support it: in 25 minutes none of 29,332 orders of
  over 90 days in The Forge was gone or partly filled (TODO). A price can
  move: one sale and one purchase of a unit coincided with changes of 0.19% and 0.11%, in the
  minute of the trade, with the volume full afterwards. With them, about a
  third of the items stay exposed to their best bid whatever the filter.
- The filter is part of the search and not of a list already found. Changing it searches the orders
  in memory again.

## Alternatives
- Dropping the whole item, as eve_lpstore does: loses items with many steady buyers.
- Figures from every bid in the region: a deep market elsewhere would pass a single local buyer.
- The profit within 10% of the best bid, as in eve_lpstore: not chosen.
