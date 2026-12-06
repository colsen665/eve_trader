# 21. What the view fetches and keeps

- Status: Accepted
- Date: 2026-12-01, updated 2026-12-02
- Chosen by: user; when a form searches in memory, revalidation, the re-check's rules, and what is
  kept: plan, and kept by the user on review. A re-check with listings refused as older: user on
  2026-12-02, with the rest of it by the plan

## Context
The view of ADR 0002 starts with a form, searches what it has fetched with other settings, scans
again, and re-checks single deals (ADR 0016). Orders of different ages are then in memory at once,
and what is on screen can have been found with other settings than were typed last.

## Decision
- Started without `--report` or another action, the program opens the view with the filter form. A
  sort, the flag toggle, and the display form search what is in memory. Only the sell orders of the
  destination, when a bid filter compares with them, are fetched for it.
- The filter form searches in memory when the places, securities, jumps, and structures are those
  that were fetched. Otherwise it scans, and current cached pages answer.
- `u` scans with the settings on screen and asks ESI about every page, whatever the cache holds.
- `r` fetches the items of the selected deal, sell orders where they are bought and buy orders where
  they are sold, and the sell orders there when a bid filter compares with them. The haul between the
  same two places is filled again without the minimums, so one that falls below them is told from
  one that is gone.
- A haul that is still profitable and that the flag toggle or the bid filters leave out has a state
  of its own, chosen by the user on 2026-12-01: "still profitable, but your filters leave it out".
  "Gone" is said only when nothing is profitable without both. Which of the two leaves it out is said:
  the one that is enough to lift, or both when neither is or either would be. It is found from the
  orders in memory, with no further request.
- The row of such a haul, as that of one that is gone, keeps the figures it had, and the details say
  that they are from before the re-check. What it would be without both is one line, marked as only
  without the filters. It also says when that does not meet the minimums.
- When a later re-check of such a haul can fetch nothing, it stays as it was last found, chosen by the
  user on 2026-12-01: its mark and style in the list stay, and so does the heading over its figures.
  The details say first that nothing new could be fetched, and then what the last answer was and how
  old it is, with everything that came with it. The listings that failed come after that, under a
  heading of their own. The next re-check that can fetch something replaces all of it.
- When only a part is left out, the rest is an ordinary deal. When the rest falls below the minimums
  and the haul would meet them without the filters, it is below the minimums, and that is said.
- Station names are fetched beside the jobs, one fetch at a time. They are put into whatever list is
  on screen when they arrive, and change nothing else in it.
- A listing that fails, is mixed, is older than what is here, or comes without its age, replaces
  nothing, and is named. Each re-checked type keeps its own age, and a deal has the age of the oldest
  orders of the items it carries.
- Chosen by the user on 2026-12-02, after the live re-checks of that day: a re-check where some
  listings were refused as older than what is here is not marked `=`, nothing changed. Where nothing
  changed in the items that were re-checked and some listing was not replaced, the mark is `~`, and
  the details head it "nothing changed in the items that could be re-checked". The footer and the
  details say how many of the deal's items were re-checked: "Re-checked 1 of 2 items, nothing changed
  in them", and in the details "1 of 2 items were re-checked. The others keep the orders that were
  here". `i` says the same of the items of interest: "Fetched 100 items of interest, 92 of them in
  full".
- Chosen by the plan with it: an item counts as re-checked when every listing of it was replaced, and
  as refreshed by `i` when every listing and whole book it was fetched in was. Not only a listing
  refused as older keeps an item out of the count, but one that failed, is mixed, or came without its
  age too, since each leaves the item with the orders that were here. The mark is `~` only where
  nothing changed. A re-check that found a change, a haul below the minimums, one left out, or one
  gone keeps its mark, and the footer and the details add the count when it is not all of them. The
  style of `~` in the details is yellow, as for a change, and the row has no style of its own. A deal
  marked `~` can be ordered (ADR 0023), since its figures hold for what was re-checked.
- While a scan or a re-check runs, nothing else is started, and Esc stops it. A scan that is stopped
  or fetches nothing leaves the deals, their orders, and their settings as they were. So does a job
  that stops since ESI answers none of its first pages (ADR 0026).
- Settings are kept in `settings.json` in the configuration directory when they are used: both forms,
  the sort, and the flag toggle. What is given on the command line goes over them. The page keeps
  them in `localStorage` under the same name (ADR 0027).

## Consequences
- The report and the view share one way from settings to deals, so their figures agree.
- During `u` two scans are in memory. Its peak was measured at about 1.05 GB on 2026-12-02, in a scan
  of every region with every security filter open (`TODO.md`, phase 4, "`u` and `r` against ESI").
  This replaces an estimate of 1.2 GB, from about 600 MB measured for one scan.
- Observed on 2026-12-02: a listing of one type can be older than the region's book in memory. Of 116
  listings that three re-checks fetched, 25 were refused as older, up to 204 s older than the book.
  Their `Last-Modified` lay before the request. That ESI keeps each URL for up to 5 minutes, and that
  others had asked for these listings, is an inference. Such a re-check leaves those items with the
  orders that were here, which is why it is not marked `=`.
- The other delivery places of a re-checked deal are still those of the search.
- An item that is no longer in a re-checked cargo is said to be no longer carried, since it can be
  gone, filtered out, or worth less than others.
- A scan whose books all fail is a failure. One where some fail is shown with a warning, also where
  the list is empty.

## Alternatives
- `=` for a re-check where some listings were refused, the rule before 2026-12-02: it said nothing
  changed of items that were not re-checked.
- `~` only for listings refused as older, and `=` where one failed: a failed listing leaves its item
  with the orders that were here as well.
- Every use of the filter form scans: the list is always as new as the cache allows, and a change of
  the budget after five minutes costs a whole scan.
- `u` takes what the cache still calls current: fewer tokens within five minutes, and no newer data.
- A re-check without the sell orders a filter compares with: a third fewer requests, and the
  filter is then applied to older ones.
- A row that says only that nothing could be fetched, whatever was found before: one that is gone would
  look as if it could be counted on.
- The last answer reduced to its first line: which filter leaves the haul out, and what its items
  became, would be gone from the screen by a failure.
- A filtered-out haul shown with the figures it would have without the filters: they would stand in
  the list beside figures that can be counted on.
- Settings that are not kept, or without the sort and the flag toggle.
