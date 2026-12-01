# 24. Stations without orders of their own

- Status: Accepted
- Date: 2026-12-01
- Chosen by: plan, confirmed by the user on review

## Context
ADR 0010 makes every NPC station a delivery point, and the search fills one place for every distinct
set of buy orders. The first station of a system, other than the source, stood for those without
orders. Where it had orders that only it fills, nothing stood for them, and the haul to them was not
found.

## Decision
- An order is a station's own if it is placed there with the range `station`. Any other can be filled
  at every NPC station of the systems it reaches, wherever it was placed.
- The station that stands for the others is the first that has the usual tax, is not the source, and
  has no order of its own. It is the first station of the system unless that one has some.
- None is added when an NPC station with the usual tax that is filled anyway has no order of its own,
  when every station has one, or when no order that reaches them all earns anything.
- It is judged over all items of a pair of a source station and a delivery system, since a cargo is
  sold at one place: an order for any of them is a station's own. An order for what the source does
  not sell, or sells for too much, is not.
- It is judged over the orders that the flag toggle leaves, since what it hides has no part in the
  fill. The same goes for an order that earns nothing at the usual tax.
- It is judged before the bid filters (ADR 0020), since what they leave out decides what else they do.
  With one, an order just below the profitable ones is a station's own too, if a profitable one that
  reaches every station is there for it to stand behind.
- A structure does not stand for a station, even with the same orders: it is flagged, and whether the
  user can dock there is not known. A station with a tax of its own is as in ADR 0022.

## Consequences
- The first station is still filled wherever it was right. A row can be named after an added station
  that scores the same, since the first in order of place is the row. Added rows move others off the
  end of the list, and added places take up room among the 20 others that are kept.
- A station with an order of its own can earn less than one without. A bid that a filter leaves out is
  still sold into first, which can leave another too few units for its minimum. It was also seen
  without a filter. That the fill is greedy (ADR 0013), and gets a worse mix then, is an inference.
- A place whose orders reach all stations of its system is filled as before, beside the station that
  stands and has the same ones.
- Two places with different orders can be filled alike, or one of them with nothing, when the limits or
  a bid filter leave orders out. Which are is known only after the fill.
- A re-check fills the place of the row itself, so it finds the haul whichever station stands by then.

## Alternatives
- Filling every station: simple, and fills the same haul again for each station without own orders.
- Judging after the bid filters: fewer fills, and wrong where an order they leave out matters.
- Judging per item: a station with an order for one item would stand for those without any.
- Not filling places whose orders reach all stations, beside the one that stands: fewer fills, and the
  list changes where nothing was wrong.
