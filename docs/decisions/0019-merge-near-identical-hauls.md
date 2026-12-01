# 19. Merge near-identical hauls

- Status: Accepted
- Date: 2026-12-01
- Chosen by: user

## Context
ADR 0010 merged deals that fill exactly the same buy orders. A live any-to-any list of 100 rows was
then mostly one cargo, taken from Jita to one station after another, with a trifle different each
time. Some buyers also have a separate order at each station at the same price, such as 600M for an
Astrahus core. That these are NPC orders is an inference.

## Decision
- A deal joins a better row from the same source station when at least 80% of its profit comes from
  items that the better row sells at the same price. It is then listed as another delivery place.
- Deals are taken best first, each once no better one can still come. Which deals are rows is then
  the same as if every deal had been found first.

## Consequences
- It replaces the exact matching of ADR 0010.
- Measured on 2026-12-01 in 100 rows: 36 source stations, 19 rows from Jita 4-4, and 90 rows with a
  cargo of their own by the items they carry. Merging on buy orders alone gave 25, 39, and 76, and
  merging on items alone 61, 19, and 98.
- The other delivery place listed need not have the orders the row fills, only others like them.
- Two hauls of one cargo to different orders at one price are shown as one, though both can be done.

## Alternatives
- Merging on buy orders: first chosen, on figures that had been measured on items instead. Keeps
  the per-station repeats.
- Merging on items: also merges the same items sold in different markets, which are separate trips.
- One row per source and destination system: hardly shrinks the list.
