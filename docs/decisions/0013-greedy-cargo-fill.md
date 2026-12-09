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
- With contracts (ADR 0030; chosen by the user on 2026-12-08): a contract's items are asks
  at no cost before the sell orders of their type, in the same fill. The hold is filled for each
  place with market goods alone and with each contract alone; the contracts that raise the profit,
  net of their prices, are added in order of that gain, each kept when the profit is higher with it.
  Each kept contract has to pay its price and the minimum profit from its own sales, and the budget
  of the fill is less the prices. A contract is kept only while the deal meets every minimum, down
  to the market goods alone, as ADR 0030 says.
- The fill takes the most profit, and the minimums are checked on its result. A deal that falls
  short of `--min-roi` and meets the minimum profit is filled again under a higher least return of
  each unit, from `--min-item-roi` up to `--min-roi`, at most 10 fills for a place in all, and the
  lowest found that meets both is kept (ADR 0035, P11-14). The fill itself is unchanged: it is
  given fewer units, and each fill makes its own choice of contracts.

## Consequences
- The fill is not guaranteed to be the best mix. The help and README say so.
- It is never worse than the best single item, and never exceeds a limit. Tests check both, and
  measure the gap to exhaustive search on small cases.

## Alternatives
- Exact integer programming: too slow for every pair, by estimate, and a heavy dependency.
