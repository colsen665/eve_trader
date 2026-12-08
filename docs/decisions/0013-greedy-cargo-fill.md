# 13. Greedy cargo fill

- Status: Accepted
- Date: 2026-11-30, corrected 2026-12-08
- Chosen by: plan

## Context
Filling a hold under several limits with whole units is a knapsack problem.

## Decision
- Asks and bids are matched per item into segments of falling margin per unit.
- The hold is filled by profit per unit of the limits, under several weightings of m³, cost, and
  sale value, and with each single item alone. The most profitable result is kept.
- A bid whose `min_volume` cannot be met is dropped and that item is walked again.
- Corrected on 2026-12-08, from `docs/design/order-matching.md`: each single item is walked alone and
  only the most profitable of them is offered, which gives the same result as keeping each; and when
  a bid is dropped for its `min_volume`, the whole fill runs again, every item under every weighting,
  so the room it frees can go to another item, rather than that item alone being walked again.

## Consequences
- The fill is not guaranteed to be the best mix. The help and README say so.
- It is never worse than the best single item, and never exceeds a limit. Tests check both, and
  measure the gap to exhaustive search on small cases.

## Alternatives
- Exact integer programming: too slow for every pair, by estimate, and a heavy dependency.
