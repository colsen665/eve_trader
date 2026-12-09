# 35. A minimum return for each unit carried

- Status: Accepted
- Date: 2026-12-09
- Chosen by: user on 2026-12-09 for a minimum return per unit, `--min-item-roi`, a contract held
  to it as a whole, the field on the filters form and in a preset, and the form's notes made
  shorter so that they fit 80x24; on 2026-12-09, after P11-13, for a deal that fails the minimum
  return filled again under a raised minimum per unit, searched between the two, with or without
  `--min-item-roi`; the rest settled in P11-13 by the implementing agent's proposal, accepted
  by the user on 2026-12-09; the plan points of the retry settled in P11-14 by the implementing
  agent's proposal

## Context
The fill (ADR 0013) takes every unit that earns anything after tax while room is left, so a deal
can carry items that earn a fraction of a percent of what they cost. In a deal seen on 2026-12-09,
2 Pith A-Type Shield Boost Amplifiers cost 104M and earned 423k, 0.4%: a fall of about 110k in
each unit's sale price takes the line's profit away. The bid filters (ADR 0020) price the cargo as
if the best bids were gone and ask for several bids near the best, which guards against a bid
leaving; they do not guard against a margin that small. `--min-roi` applies to the deal as a whole,
which such a line hardly moves.

## Decision
- `--min-item-roi PERCENT` is the least return each unit carried must make: the sale price after tax
  less the unit's price, over the unit's price. A unit below it is not carried: the fill leaves it
  out before it chooses any unit; the other units of the item, which pay more, still can be. Taken
  in percent as `--min-roi` is, and none by default. Chosen by the user: per unit, rather than per
  item line, since a line's return depends on how many units the fill takes, and a line held to it
  as a whole lets well-paid units carry thin ones. Settled in P11-13: a unit is one sold from an ask
  into a bid, and it is kept when (bid × (1 − tax) − ask) ≥ ask × minimum, so one that returns
  exactly the minimum is kept. The fill walks the asks cheapest first against the bids highest
  first, so each unit returns no more than the one before it, and the walk stops at the first unit
  below the minimum, before any unit is chosen (`segments` in `src/deals/fill.rs`); the units left
  out are the item's last. The option goes through the same reading as `--min-roi` (`least_return`
  in `src/options.rs`), so both take and refuse the same text; none is a minimum of 0, which every
  unit the fill takes already passes.
- A contract is bought whole at one price, so its units have no price of their own. It is held to
  the minimum as a whole: what it carries, sold after tax, less its price, over its price. Chosen
  by the user. A contract below it is not carried. Settled in P11-13: this is a third test of
  `pays` in `src/deals/search.rs`, beside the price and the minimum profit, so it applies where
  `pays` does: to the most a contract could sell for, which leaves out one that cannot meet it
  anywhere, and to what the fill sold of it. Its units are asks at no cost in the fill, so the
  minimum per unit lets them all through. The volume that pays (`viable`, ADR 0030) is the volume
  whose sale pays the price and the larger of the minimum profit and the minimum return on it.
  Settled: where `--min-item-roi` is set, the details and the report say that this volume pays its
  price and "the minimums"; where it is not set, they say "the minimum profit", as before.
- A field of the filters form (`f`), after Min ROI, kept with the saved settings and in a preset,
  which then holds 18 fields; an older preset without it keeps the form's value (ADR 0033). Chosen
  by the user, over the bids form (`v`), which is not part of a preset. The form's notes are made
  shorter so that the form still fits 80x24 with a note and a mistake shown. Chosen by the user.
  Settled in P11-13: the label is *Min item ROI %*, after the option, and the hint "of each unit
  carried. Blank: none". The focused field's hint or mistake was repeated under the form only where
  it was cut beside the field, and the empty row between the fields and the notes left out where
  it would push a note out; at 80x24 the 18 fields then took rows 1 to 18 inside the border and a
  note and a mistake rows 19 and 20, with no row spare (observed in the render tests).
  Settled in P15-2, replacing that: the empty row and the focused field's full hint or mistake are
  always shown under the form, and where the fields and the notes do not fit the fields scroll (see
  below).
- Forms that scroll (P15-2, chosen by the user on 2026-12-09: the focused field kept in view, the
  notes pinned at the bottom, a dim line where fields are hidden; both forms; the details are the
  agent's proposals). The notes (a note, the marks of a loaded preset, the focused field's hint or
  mistake, the bids form's text) keep their rows at the bottom after an empty row. The fields take
  the rows the notes leave, and at least three of them, so the notes are cut from their end before
  the focused field leaves the view. A line "↑ N more" above, and "↓ N more" below, each in a row of
  its own and dim, counts the fields hidden there; a form that fits shows neither. The window is
  worked out in each frame from the focus alone, centred on it as far as the ends allow, so the form
  keeps no scroll offset; the widest window that fits with its lines is used, so the window shrinks
  by a field where a line appears and the list can move by two fields in one step. With room for
  fewer than three rows the focused field is shown alone, without the lines. At 80x24 the filters
  form scrolls with a note and a mistake (two hidden), with a loaded preset's marks (three), and
  the bids form scrolls only under a long note; nothing scrolls at 120x40.
- A change of the field searches what is in memory, as a change of `--min-roi` does (ADR 0021):
  it changes no query. Settled in P11-13: the field is a part of `Params` and not of the query,
  which is what `Session::in_memory` compares; a test sees no request after the change.
- The settings line above the list names it, as "min item ROI" and the text as typed, after the
  minimum return, and `--report` opens with a line that gives it, when it is set. Settled in P11-13.

- A deal that fails `--min-roi` is filled again under a raised minimum per unit (P11-14). The
  fill takes the most profit and the minimums are checked after it (ADR 0013), so allowing more
  units can lower a deal's return below `--min-roi` and drop a deal that a stricter minimum per
  unit keeps. Observed by the user on 2026-12-09, Jita to Amarr VIII with min profit 100M and min
  ROI 7%: at a minimum per unit of 5% the deal made 110M at 7.5%; at 4% the fill took 4-5% units
  such as 4 Torrents and made 161M on 2.72B, 5.9%, and the deal was dropped; with min ROI blank it
  was listed at 161M. The search then tries minimums per unit between `--min-item-roi` (0 when it
  is not set) and `--min-roi`, and keeps the lowest whose deal meets every minimum, as a lower
  minimum usually leaves more profit. Chosen by the user: the search of the threshold rather than
  one retry at `--min-roi`, which leaves out units between the two (5.1% and 5.9% in that deal)
  and can fall below the minimum profit; and the retry with or without `--min-item-roi`, so that
  every search with `--min-roi` gains it. Settled in P11-14:
  - Only a deal that fails the minimum return and meets the minimum profit is filled again, since a
    higher least return leaves fewer units, which raises the return and lowers the profit; one that
    fails the minimum profit, or both, is not. A search without `--min-roi` is unchanged, and so is
    a deal that meets the minimums at its first fill (`retried` in `src/deals/search.rs`).
  - The scheme is a bisection on the minimum return, not on every minimum: after the first fill,
    the one at `--min-roi` comes, and the range between them is halved upwards where the deal falls
    short of the minimum return and downwards where it meets it or carries nothing. Of the deals filled, the one
    under the lowest least return that meets both minimums is kept, so that the deal at `--min-roi`
    falling below the minimum profit, as in the user's deal, does not end the search. The least
    returns tried are whole hundredths of a percent, `--min-roi` rounded up, so that the one a deal
    was found with is shown exactly and, typed as `--min-item-roi`, gives the same deal.
  - At most 8 halvings, which ends the search at one hundredth of a percent for a range up to 2.56
    points, and at most 10 fills for a pair: the first, the one at `--min-roi`, and 8 more. Chosen
    over the proposed 6 from the randomized comparison with every hundredth of a percent
    (`the_retry_is_compared_with_every_hundredth_of_a_percent`, observed on 2026-12-09): over 4,602
    pairs filled again, both found a deal for the same 495; with 6 halvings 5 of them had another
    cargo than the lowest, with less profit, 0.06% of it on average over the 495 and 20.7% at most;
    with 8 and with 10, none. 4 halvings gave 10. The fills of the search over those pairs were
    12,798 with 6 and 13,995 with 8, since most pairs filled again find no deal at `--min-roi` and
    stop there. A grid of every hundredth was not chosen: it takes hundreds of fills for a pair.
  - The upper end stays at `--min-roi`, also where an extra cost (ADR 0034) keeps a deal there
    below it. Inference: with every unit returning at least the minimum return r and the deal
    returning less, each unit returns more than the deal, so taking units out lowers the deal's
    return further; a higher least return can help only where a limit binds and the room freed goes
    to other units. In the comparison above, which went to 10 points above `--min-roi`, the lowest
    least return that met the minimums was never above it.
  - The re-check fills under the least return the deal was found with, which the deal keeps
    (`Deal.min_item_roi`); without the minimum return it is not filled again.
  - The details and `--report` say it where it is above `--min-item-roi`, after the deal's figures:
    "Min item ROI raised to 4.51% to meet min ROI" in the details, the same in lower case in the
    report, in the names of the settings line. A contract's volume that pays then says "the
    minimums", as with `--min-item-roi` set.

## Consequences
- The fill is given fewer units and is otherwise unchanged. The search's bounds (ADR 0012) stay
  bounds: a bound from all units is one of the units that can be carried too, only looser
  (inference, and the randomized tests of the search against every pair filled the slow way, and of
  the fill against an exhaustive search, run with a random minimum per unit). So it is with a deal
  filled again (P11-14): it carries a part of the units that the pair's bound counts, so its profit
  is no more than the bound of the profit, and its return and its profit per m³ are no more than
  the largest of its units', which the bounds of the return and the profit per m³, and the pruning
  by the minimum return, take. Contracts are counted in the bound under `--min-item-roi`, which
  lets through every contract that a higher least return does. A pair the bound leaves out can therefore have no deal filled again either
  (inference; the randomized search tests run the slow way with the same retry, in a market whose
  returns are near the minimums, and pass). The bound of a pair
  from its market goods counts an offer only where its cheapest unit, sold at the best bid after
  the lowest tax of the system, meets the minimum, since no other unit of the offer does better
  there; a contract is counted only where the most it could sell for meets it.
- The items of interest (ADR 0015) are scored with the scan's settings, with the minimum profit and
  return lifted, and the minimum per unit stays: confirmed in the code (`Engine::score` keeps
  `min_item_roi`, and `alone` fills through the same `hold`) and by a test in which an item whose
  units all return less than the minimum is not scored. With the minimum return lifted, no item
  alone is filled again (P11-14, confirmed in the code: the retry needs a minimum return above 0).
- A pair filled again costs up to 10 fills instead of one. Observed on 2026-12-09 on a test market
  of 400 types and 24,000 orders whose returns are near a minimum return of 5% (the ignored test
  `timing_of_the_retry`, in release, medians of 7 runs): 41 ms against 121 ms before P11-14 for the
  50 best, since the deals filled again let the search stop after 448 of 4,800 pairs where before
  it filled all of them and found 8; and 483 ms against 121 ms with 10,000 rows asked for, where
  every pair is filled, 1,244 rows are listed against 8, and the same search without a minimum
  return, 1,280 rows, takes 352 ms.
- A re-check (ADR 0016) fills with no minimum profit or return, so that a haul that no longer meets
  them shows its figures, and keeps the minimum per unit (`without_minimums` in `src/engine.rs`):
  it decides what is carried, as the bid filters do, so the haul re-checked holds what the list
  would, and a thin line the search left out does not come back in the re-check. Settled in P11-13.
  Since P11-14 the minimum per unit is the one the deal was found with, so that a deal filled again
  keeps the cargo the list found rather than the larger one of `--min-item-roi`.
- Each unit is held to the bid it is sold into now. A bid that falls before the sale is not
  foreseen; the bid filters guard against one that leaves. A contract can carry items that return
  less than the minimum, paid for by the others (README *Limitations*).
