# 10. Deliver anywhere in a buy order's range

- Status: Accepted. The merging of deals is superseded by 0019
- Date: 2026-11-30, updated 2026-12-01, corrected 2026-12-08
- Chosen by: user; gate distance on the full graph: plan

## Context
A buy order with a range can be filled from any station within it, in the same region. A shorter
haul can therefore end well before the order's own station.

## Decision
- Every NPC station that passes the destination filter is a possible delivery point. Its book is all
  the buy orders that reach it. Corrected on 2026-12-08, from `docs/design/order-matching.md`: the
  search fills only the places ADR 0024 picks, and a station without orders of its own is stood for
  by one with the same buy orders, as ADR 0024 records.
- Range in jumps is the gate distance on the full stargate graph, whatever the security, limited to
  the order's region.
- Deals that fill the same buy orders from the same source station are one row, the best by the
  sort key. Its details list the other delivery stations.

## Consequences
- More pairs to compare than with the orders' own stations. ADR 0012 covers that.
- Stations with the same buy orders are not each filled. ADR 0024 says which one stands for them.
- That a bid is filled from an NPC station in another system within its range was checked in game by
  the user on 2026-12-01, from 1 jump away, for ranges of 2 jumps, 40 jumps, and the region.
- Whether the game counts jumps through another region towards a range is **unverified**. TODO has
  the check.

## Alternatives
- Only stations that hold a buy order of their own: less to compute, and misses shorter hauls.
- Only the order's own station.
