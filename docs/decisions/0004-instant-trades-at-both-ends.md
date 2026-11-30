# 4. Instant trades at both ends

- Status: Accepted
- Date: 2026-11-30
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
- The tax figures come from sources dated 2025 and are **unverified** against the current game.
  TODO has the check.

## Alternatives
- Sell orders at the destination, buy orders at the source, or both: higher margins, uncertain, and
  they need a market history request per item and region.
- A tax percentage field instead of a level: stays right if the rates change.
