# 18. Which items take part

- Status: Accepted
- Date: 2026-11-30
- Chosen by: plan, found while measuring phase 2

## Context
The plan was to keep published types with a market group and a packaged volume. A full scan on
2026-11-30 found 24,970 orders of 215 types outside that rule. 206 of them are unpublished. 2 have
no market group, and still have orders. 7 have no volume in the static data, and ESI gives 0 for
the three of those that were asked about. One of the seven, Fractured Background Crate, had a bid
of 1,728,000 ISK against a lowest ask of 850,000.

## Decision
- A published type takes part, with or without a market group.
- A volume missing from the static data is 0.
- Unpublished types are left out, and how many of their orders there were is reported.

## Consequences
- Items of 0 m³ take no room in the hold, so the fill has to limit them by ISK and depth alone.
- Unpublished types, mostly expired boosters and placeholder blueprints, can have bids above asks:
  3 did. Whether they can be traded in game is **unverified**.
- An order of a type newer than the static data is counted as unlisted until `--update-static`.

## Alternatives
- Requiring a market group and a volume, as planned: loses real deals.
- Including unpublished types: shows hauls that may not be possible.
