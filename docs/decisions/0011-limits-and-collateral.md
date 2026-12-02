# 11. Limits, and what collateral means

- Status: Accepted
- Date: 2026-11-30, updated 2026-12-01
- Chosen by: user

## Context
Cargo capacity alone lets the best deals need more ISK, or carry more value, than wanted.

## Decision
- Limits: cargo m³, ISK budget, collateral, maximum jumps, minimum profit, and minimum ROI.
- The budget caps what the cargo costs to buy.
- Collateral caps the cargo's sale value at the destination, before tax, on every route, high
  security included, since ganks happen there.
- The minimum profit is 1M unless set, and 0 is none. Added on 2026-12-01 by the user: without it, a
  sort by ROI or per m³ was led by hauls such as 0.02 ISK returning 991,372,400%.
- There is no EHP option. Sale value per EHP was first decided on, and the user removed it on
  2026-12-01. It only displayed a figure and limited nothing, which collateral does.

## Consequences
- The fill has three limits at once: m³, cost, and sale value.

## Alternatives
- Collateral only below 0.5, or on the purchase cost.
- A default minimum profit for the ROI and m³ sorts only, or none.
