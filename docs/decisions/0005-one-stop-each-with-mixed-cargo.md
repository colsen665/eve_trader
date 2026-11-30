# 5. One stop each, with mixed cargo

- Status: Accepted
- Date: 2026-11-30
- Chosen by: user

## Context
A single item with a thin book leaves most of a hold empty.

## Decision
A deal is one source station, one delivery station, and the mix of items that fills the hold within
the limits (ADR 0011). Volumes are packaged volumes from the static data.

## Consequences
- Each deal needs a cargo fill (ADR 0013).
- Collecting from several stations is not found, even where they lie on the route.

## Alternatives
- Single item only: simple, but the hold is mostly empty.
- Several pickups: a larger search and a routing problem.
- Round trips: ranks a loop, and needs both directions profitable.
