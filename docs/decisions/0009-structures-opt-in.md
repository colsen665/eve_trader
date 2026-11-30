# 9. Player structures are opt-in

- Status: Accepted
- Date: 2026-11-30
- Chosen by: user; range rules for structures: plan

## Context
ESI's region orders include those in player structures, with their solar system. Without a login the
structure's name and whether one can dock are not known.

## Decision
- NPC stations only by default, and orders in structures are dropped. `--structures` includes them,
  shown as unverified access and flagged.
- With structures included, a structure as a delivery point sells to its own orders only. A ranged
  order placed in a structure counts at NPC stations within its range, and is flagged.

## Consequences
- Hubs in structures are missed by default.
- Whether ranged orders work between structures and stations as assumed is **unverified**.

## Alternatives
- NPC stations only, with no toggle.
- EVE login, so names and access resolve: needs a registered application and token storage.
- Structures always included.
