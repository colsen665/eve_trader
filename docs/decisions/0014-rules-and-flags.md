# 14. Rules always applied, suspicious deals flagged

- Status: Accepted
- Date: 2026-11-30, updated 2026-12-01
- Chosen by: user; thresholds: plan

## Context
Some orders are bait: a minimum quantity that cannot be filled, or a price set to make a margin look
real.

## Decision
- A bid's `min_volume` and range always apply, since the order could not be filled otherwise.
- A deal is flagged when an item's bid is above 3 times CCP's average price, when it has a single buy
  order in the destination region, when a buy order is under an hour old, or when a structure is
  involved.
- The buying side is not flagged, except for structures. Until 2026-12-01 an ask's price and a single
  sell order were. The user wants to use one-off cheap sell orders, and `--hide-flagged` left them
  out.
- Flagged deals are marked and shown. `F` or `--hide-flagged` leaves the flagged orders and items out
  of every cargo. With mixed cargoes, hiding whole deals would hide nearly all of them.

## Consequences
- The thresholds are constants, chosen without data, and may need tuning.
- The average prices are one request for all items.

## Alternatives
- Rules only, or flagged deals hidden by default.
- Daily traded volume: about one request per item shown, on an error-limited route.
