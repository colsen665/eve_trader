# 12. Bound-and-prune deal search

- Status: Accepted
- Date: 2026-11-30
- Chosen by: plan

## Context
Any to any is thousands of source systems by thousands of delivery systems, and an exact cargo fill
for each pair is too slow. The need for pruning is an estimate, not a measurement.

## Decision
1. Per source system, in parallel: for each type sold there, take the delivery systems by falling
   best reachable bid until no margin is left after tax, the lowest of any place in the delivery
   system (ADR 0022). The order is by what that leaves of the bid. Add each item's upper bound, its best
   margin times the units that depth, hold, budget, and collateral allow, to the pair's bound.
   The pair's bound is at most that sum, the hold times the best ISK per m³, and the budget times
   the best ROI.
2. Take pairs by falling bound under the active sort key, run the exact fill on their station
   pairs, and keep the top K. Stop when no remaining bound can beat the K-th deal.
3. Collapse equivalent deals (ADR 0010). Pairs of the same station are left out.

## Consequences
- Pruning does not change the result: the top K equals evaluating every pair with the same fill.
  A test on small random universes checks that.
- Each sort key needs its own bound. Changing the sort, cargo, or limits searches the orders already
  in memory, with no fetch.
- Filters on deals, such as hiding flagged ones, apply during the search, so the list stays full.

## Alternatives
- A fixed shortlist of pairs or hubs: faster, and can miss the best deal without saying so.
