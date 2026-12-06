# 28. Lists of places, and `b` for both ways

- Status: Accepted
- Date: 2026-12-06
- Chosen by: user on 2026-12-06 for the key, a list of both systems at each end rather than a swap,
  listing everything the lists match, a second press restoring the filters, and a scan from the
  cache rather than a search in memory; plan for the rest

## Context
A haul ends in the system where it sells. From there the useful question is what pays on the way
back. The filters answer it only when From and To are typed again, the other way round, and only one
direction shows at a time. From and To each take one place: `any`, a region, or a system (0007).

A change of filters is answered from memory only when the query is the same as the one in memory;
any other change runs a scan, taking what the cache holds (0021).

## Decision
- From and To each take a list of places separated by commas, on the command line, in the filters
  form, and in the saved settings, which keep the text. Each place is read as a single place is now:
  `any`, a region, or a system, with `region:` or `system:` before a name that is both. A system
  passes an end when any place of its list holds it, so `any` in a list means any. An empty place
  between commas is a mistake that names the field. A single place behaves as before.
- `b` in the list, in either pane, with a deal selected, sets From to the deal's destination system
  and then its source system, and To to the source system and then the destination system. With X
  the source and Y the destination, they are `Y, X` and `X, Y`, by name, with `system:` where the
  name is also a region's. Chosen by the user, over swapping From and To, so the trip there and the
  trip back show in one list. The order was confirmed by the user on 2026-12-06.
- The list shows everything the two lists match, deals within one system included (X to X, Y to Y),
  which profit per jump counts as one jump (`src/deals`). Chosen by the user.
- `b` runs a scan from the cache, as the filters form does when the filters change, and searches
  memory instead where its places are those in memory, as `f` does. Chosen by the user, over
  answering a narrower query from memory.
- `b` again, while From and To are still what `b` set, puts back the From and To from before it.
  They are kept for the session only; a later change of From or To makes the next `b` start from
  the selected deal again. A change of the other filters, or of the sort, between the two presses
  does not. Chosen by the user; the second sentence settled on 2026-12-06, when P9-2 was built.
  With no deal selected, `b` still puts the earlier From and To back when From and To are still what
  it set, as when a filter has left the list empty; with nothing to put back and no deal it does
  nothing (the user, 2026-12-06). A scan that is stopped or fails leaves what `b` remembers as it
  was, so a later `b` still has the earlier places.
- The other filters stay as they are. The settings are saved after `b`, as after the form: when the
  scan's results arrive, not before, so that a scan that is stopped or fails leaves the saved
  settings as they were. Where memory answers, they are saved at once. The same holds for the
  filters form (the user, 2026-12-06).
- While a search, a re-check, or `i` runs, `b` is refused as `f`, `u`, and `r` are. With no deal
  selected it does nothing, as `r`. The page has the key too.

## Consequences
- The trip back must pass the buy end's security range at the destination system, and the trip
  there that of the sell end at the source system. With different ranges at the two ends, one
  direction can drop out of the list without a sign.
- Deals within one system may fill the top of the list when sorted by profit per jump.
- Lists in From and To serve any search over several places, not only `b`.
- Which requests the scan after `b` sends depends on how fresh the cached responses are, as for the
  form.

## Alternatives
- Swapping From and To on each press: one direction at a time.
- Answering a narrower query from memory, which would update the list at once and also serve the
  form: not chosen now.
- Two keys, one per direction.
