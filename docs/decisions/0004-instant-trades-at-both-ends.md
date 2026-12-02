# 4. Instant trades at both ends

- Status: Accepted
- Date: 2026-11-30, updated 2026-12-01
- Chosen by: user

## Context
Profit from an order placed at the destination depends on future demand. Profit from orders already
on the book is known at scan time.

## Decision
- Goods are bought from sell orders at the source and sold into buy orders at the destination. Both
  books are walked order by order.
- Sales tax is `0.075 x (1 - 0.11 x Accounting level)`. The level is a remembered setting, 0 by
  default. There is no broker fee, since no order is placed.

## Consequences
- A deal's profit is exact for the books as scanned, and wrong once they change. Data age is shown.
- The tax at level 5 was checked in game on 2026-12-01: a sale at an NPC station was taxed 3.375% of
  its value, which no other level gives. The broker's fee was 0. The other levels are from sources
  dated 2025 and **unverified**.
- The sell window has a third line, "Safety tax", which was 0 at a high-security NPC station. By
  CCP's notes it concerns Exordium and orders that are not instant. That it is 0 for an immediate
  sale there is **unverified**, and it is not modelled.
- The tax is the same at every station, except at those that ADR 0022 lists with one of their own. CCP's
  notes of 2026-11-06 reduce it at Amarr VIII (Oris) - Emperor Family Academy, which is **unverified**.

## Alternatives
- Sell orders at the destination, buy orders at the source, or both: higher margins, uncertain, and
  they need a market history request per item and region.
- A tax percentage field instead of a level: stays right if the rates change.
