# 31. Favorites

- Status: Accepted
- Date: 2026-12-08
- Chosen by: user on 2026-12-08 for favorites as station pairs, a window listing them, struck out
  in red while gone until removed; plan for the rest

## Context
A haul worth repeating is found again only by searching with the same filters and finding it in the
list. Its figures change with every scan, and it can drop out of the list without a sign.

## Decision
- A favorite is a pair of stations, source and destination, kept between runs until the user removes
  it. Chosen by the user. The file is `favorites.json` beside the saved settings, through the same
  store, so the page keeps favorites too (plan).
- A key in the list marks or unmarks the selected deal's pair; another opens the favorites window,
  which lists each pair with the figures last seen and when (plan; keys chosen when P12-2 is built,
  from those free).
- After a search whose From and To cover both stations, a favorite with no deal between them in the
  results is shown struck out in red; one with a deal shows the new figures and is no longer struck
  out. A search that does not cover both stations leaves a favorite as it was. Chosen by the user
  for the red strike-out until removal; plan for what counts as covered.
- The favorites window removes a favorite, moves it up or down, and selects its deal in the list
  when the list has one (plan).

## Consequences
- A pair can be struck out because the filters (a minimum profit, the bid filters) leave its deal
  out, not only because the market changed. The window does not tell the two apart.
- The order of the favorites is the order of the waypoints of ADR 0032.

## Alternatives
- The exact orders of a haul, struck out when they are gone: not chosen.
- A single market order: not chosen.
