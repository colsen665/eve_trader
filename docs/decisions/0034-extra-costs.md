# 34. Extra costs of a haul

- Status: Accepted
- Date: 2026-12-08
- Chosen by: user on 2026-12-08 for `--extra-cost` and `--extra-cost-per-jump`, on the filters form,
  counted in the profit and the return but not the budget, the per-jump cost over the haul's own
  jumps, the cost column with the extra in it, and both fields in a preset; plan for the rest

## Context
A haul costs more than its goods and the sales tax: fuel, a hauler's time, a courier's fee, a ship
risked. The profit the list ranks by leaves these out, so a long haul of a small margin ranks above
a short one that pays as much once the trip is paid for.

## Decision
- `--extra-cost ISK` adds a fixed amount to each haul's cost, and `--extra-cost-per-jump ISK` adds
  an amount for each of the haul's jumps, source to destination, as the list counts them under the
  route security and structures settings; a haul in one system adds nothing per jump. Both are 0
  by default and take ISK as the other amounts do (`2M`, `150k`). Chosen by the user.
- Both are fields of the filters form (`f`), after the collateral (plan for the place), and kept
  with the saved settings. A preset holds them, so it holds 15 fields; an older preset without
  them keeps the form's values, by the rule of ADR 0033 for a missing field. Chosen by the user.
  Settled in P16-1: the two fields follow the collateral, as "Extra cost" and "Extra per jump",
  and `0` is taken as no extra cost, as `--min-profit 0` is; the form then has 15 rows of fields
  and at 80x24 leaves 5 rows under them, an empty row and 4 for the notes. The settings line above
  the list names them as `extra` and `extra/jump` when they are set.
- The extra counts in the profit and the return, not in the budget: profit = sales - goods - tax -
  extra, return = profit / (goods + extra). `--budget` still limits the goods alone, since the
  extra is paid apart. So `--min-profit`, `--min-roi`, the sort, profit per jump, and the ranking
  see the profit net of the extra. Chosen by the user.
- The list's cost column is the total cost, goods and extra; the details pane gives the goods, the
  fixed extra and the per-jump extra on their own lines. Chosen by the user. Settled in P16-1: the
  three lines are shown when either extra cost is set, and the per-jump line gives the jumps and
  the amount per jump; `--report` gives the three on one line, and its cost is the total.
- A delivery place among a row's others (ADR 0019) is charged its own jumps (plan). Settled in
  P16-1: an other place's profit is that of its own deal, net of the extra of its own jumps. Which
  deals are the same haul is decided, as before, by the share of the cargo's profit they have in
  common, before the extra, which is no part of what is sold.
- What the goods are does not change with a fixed extra, since it is the same for any cargo between
  two places; a per-jump extra is the same for any cargo on one route too. So the fill of ADR 0013
  is unchanged and only the figures and the ranking move (inference from the fill choosing the
  cargo per pair). Confirmed in P16-1 by the code: the fill takes the limits and the tax alone and
  keeps the cargo of most profit, and the extra takes the same amount off every cargo of a pair,
  so the order of the cargoes is the same; the search takes the extra off after the fill, and a
  test with random extra costs finds the same goods for each deal with and without them.

## Consequences
- The search's bounds (ADR 0012) must stay upper bounds of the profit per jump with the extra
  subtracted; a bound computed without it is still one, only looser (inference). Settled in P16-1:
  the bound of a pair's profit, and so of its profit per jump, has the extra of the pair's jumps
  taken off, which is exact for the extra since every deal of the pair has those jumps; a pair
  that cannot then earn the minimum profit is not filled. The bounds of the return and the profit
  per m³ are those before the extra, still upper bounds and looser, since the goods' cost is not
  known before the fill. The randomized tests of ADR 0012 pass with random extra costs.
- The items of interest (ADR 0015) are scored with the scan's settings, the extra costs included,
  so a long pair can drop out of an item's best three (plan). Settled in P16-1: the scoring passes
  the settings, the extra included, to the search of each item alone, and takes each pair's
  profit per jump from its deal; it asks for a profit of at least 0 and no other minimum, so a
  pair that earns less than its extra is not scored.
- A profit net of the extra can be below 0. Settled in P16-1: a re-check (ADR 0016), and what the
  filters leave out of it, are filled with no minimums at all, so a haul that now earns less than
  its extra is shown below the minimums with its figures, not as gone. A favorite's re-check then
  finds no figures, as for any haul below the minimums (ADR 0031).
- A favorite's figures (ADR 0031) are the figures of its deal, the extra included, with the
  settings of the search that found it (plan). Settled in P16-1: they are taken from the deal, or
  from the other place of a row, whose profits are net, and are kept as they are until a later
  search, whatever its extra costs, finds the pair again.
- The extra is the same for every haul of a given length; it is not the hauler's real cost, which
  this program does not know.

## Alternatives
- The extra in the budget too, so a long route leaves less for goods: not chosen.
- The per-jump extra over a round trip, twice the haul's jumps: not chosen.
- The cost column as the goods alone, with the extra only in the details: not chosen.
- The two fields left out of the presets: not chosen.
