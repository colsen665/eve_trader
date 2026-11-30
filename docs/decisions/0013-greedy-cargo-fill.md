# 13. Greedy cargo fill

- Status: Accepted
- Date: 2026-11-30
- Chosen by: plan

## Context
Filling a hold under several limits with whole units is a knapsack problem.

## Decision
- Asks and bids are matched per item into segments of falling margin per unit.
- The hold is filled by profit per unit of the limits, under several weightings of m³, cost, and
  sale value, and with each single item alone. The most profitable result is kept.
- A bid whose `min_volume` cannot be met is dropped and that item is walked again.

## Consequences
- The fill is not guaranteed to be the best mix. The help and README say so.
- It is never worse than the best single item, and never exceeds a limit. Tests check both, and
  measure the gap to exhaustive search on small cases.

## Alternatives
- Exact integer programming: too slow for every pair, by estimate, and a heavy dependency.
