# 15. Items of interest

- Status: Accepted
- Date: 2026-11-30, updated 2026-12-02
- Chosen by: user; half-life, cargo classes and list size: plan. The score, the rescoring, its
  coverage by the scan's settings, and `--interest`: user on 2026-12-02. What `i` says of items not
  fetched in full: user on 2026-12-02 (ADR 0021). The rest of the implementation: plan

## Context
A scan prices every item (ADR 0003), so a focus on some items saves requests only on refresh. A
single item costs 2 tokens per region.

## Decision
- After a full scan, each item is scored by the profit per jump it earns alone in the hold, on its
  best few pairs.
- `interest.json` in the data directory keeps, per cargo class (log2 of the m³), the score, the
  time, and the regions where it paid. Scores halve every 7 days.
- `i` fetches the top 100 items in their remembered regions, or the whole region where that costs
  fewer tokens, merges them into the orders in memory, and searches again.

Chosen by the user on 2026-12-02:
- The score is the mean profit per jump of the item's 3 best source and destination pairs, with the
  item alone in the hold.
- A scan counts if it completes, and only over the regions whose books it fetched. Where the scan
  covered an item's remembered regions, the new score replaces the old one, and an item that no
  longer pays there drops out. Regions the scan did not cover keep their decayed score.
- Changed later on 2026-12-02: a stored pair is covered by a scan only where that scan's own settings
  could have found it: its places, wildcards included, its securities at the source, at the
  destination, and on the route, its maximum jumps, and its structures. The sell orders of the
  pair's source region and the buy orders of its delivery region must also have been fetched without
  a page that failed. Only covered pairs are replaced or dropped. Every other pair keeps its decayed
  score, in the same regions too.
- `--interest` with `--report` fetches only the items of interest, as `i` does, by item or the whole
  region where that costs fewer tokens, instead of whole regions, and prints the report. It is the
  command-line counterpart of `i`.

Chosen by the plan:
- The pairs are the rows the search lists for the item alone in the hold, by profit per jump: a source
  station and a delivery place, with near-identical ones merged as in ADR 0019. A pair the item lacks
  counts as nothing, so the mean is the sum of the best 3 divided by 3, and an item that paid at one
  place scores below one that paid as well at three.
- The search for the score uses the scan's settings: its places, securities, jumps, structures, hold,
  budget, collateral, tax, flag toggle, and bid filters. The minimum profit and ROI are not applied,
  since an item below them can be part of a cargo that meets them. Each item is searched with every
  other item left out, which gives the same rows as a search of a market of that item alone.
- The class of a hold is the whole part of log2 of its m³: 60,000 m³ is class 15, which holds
  32,768 to 65,535 m³.
- A pair is kept with the region and the system of its source, the region and the system of its
  delivery place, whether either end is a player structure, its profit per jump, and the age of the
  oldest orders it uses. Its score halves every 7 days from that age, not from the time of the scan.
- Whether a scan could have found a pair is judged as the search judges it: both systems are among
  those its places, end securities, and structures allow at each end, and a route that meets its
  route security joins them within its maximum jumps. A pair with a structure at either end needs a
  scan with structures. A book with a page that failed does not count as fetched, and what the scan
  found with it is not kept. A book from mixed snapshots counts.
- The hold within the class, the budget, the collateral, the tax, the flag toggle, and the bid filters
  do not decide whether a pair is covered. They change what a pair earns, not where the item can be
  bought and sold, so the scan's figure replaces the stored one, and a pair they leave without a
  profit drops out.
- Each item keeps its 3 best pairs by what is left of their scores, and each class its 100 best items.
  An item past them is forgotten.
- Scans that score: `--report` without `--interest`, the filter form when it scans, and `u`. A search in
  memory, the books a filter needs fetched beside those in memory, `r`, `i`, and `--interest` do not,
  even where they fetch whole books. Nor does `--scan-stats`, which needs no hold. A scan that is
  stopped before its search, or whose books all failed, scores nothing.
- `i` and `--interest` fetch what `r` fetches of an item: the sell orders where it paid to buy, the buy
  orders where it paid to sell, and the sell orders there when a bid filter compares with them. `i`
  fetches only in the books in memory, and `--interest` only in those the settings need. An item whose
  regions are all outside them is counted as having paid elsewhere, and is not fetched.
- A listing of one type is counted as one page. A book is fetched whole when its pages are known and
  fewer than its listings, and by item on a tie, which is smaller. `i` knows the pages from the books
  in memory, and `--interest` from the cached first page of each book, current or not. When they are
  not known, it fetches by item. Nothing is asked of ESI to learn them.
- `i` asks ESI as `r` does, sending the ETag of what is cached. `--interest` takes cached responses that
  are still current, as `--report` does.
- `i` merges by the rules of `r` (ADR 0021): a listing or a book that failed, is from mixed snapshots,
  is older than what is here, or came without its age replaces nothing, and is named in the log (`w`).
  A whole book replaces every type in it, but those a re-check took after it. Since 2026-12-02 it
  says how many items were fetched in full, as a re-check does (ADR 0021): "Fetched 100 items of
  interest, 92 of them in full".
- While `i` runs, the list stays on screen, the footer counts the requests, and Esc stops it. Keys that
  start other work say that it runs. When the current class has no items, `i` says so and fetches
  nothing. `--interest` then ends with an error. `--interest` without `--report` is a usage error.
- In the details, an item of interest has an `i` before its name, in a column that only deals with one
  have. The footer has `i items` in place of `/ find`, which is in the help.
- The file is JSON, version 1: per class, each item's type and its pairs. A missing file is no items.
  One that is damaged or of an older version gives no items and a warning, and the next scan replaces
  it. One of a newer version, or that cannot be read, gives no items and a warning, and is left as it
  is. A pair without a positive, finite profit is not read. The file is written to a temporary file
  and renamed.
- What a scan scored goes to the log in the view and to standard error with `--report`. Scores that
  could not be kept, or a scan that covered nothing, are a warning.

## Consequences
- Data in one list can have different ages. A deal shows the age of the oldest order it uses.
- A partial refresh does not discover new items. Only a full scan does.
- A scan with narrower places, securities, or jumps than an earlier one keeps the pairs it could not
  reach, with their decayed scores, in the regions it fetched too.
- Scores depend on the flag toggle and the bid filters of the scan that found them. A scan that hides
  flagged orders, or has a bid filter, drops a covered pair that pays only without them.
- A pair kept from a scan with other settings can be one the current settings would not list. `i`
  still fetches its item where it paid, if those books are in memory.
- The marks are those of the class when the list was found. A scan that changes the items marks them
  in the list it finds.
- A book that `--interest` fetches whole brings every item in it, so its report can carry items that
  are not of interest.
- Measured against ESI on 2026-12-02 (`TODO.md`, phase 5): `i` made the 329 requests its plan said,
  for 626 of the 658 tokens planned, and `--interest` 329 for 342. Those tokens are inferred from the
  cache files it rewrote, at 2 for a new ETag and 1 for an unchanged one, and are **unverified**. 10
  of the 313 listings of `i` were refused as older than the orders in memory, up to 124 s older, and
  none of `--interest`, which has only the books it fetched whole to be older than. Each of the 742
  listings of `r`, `i`, and `--interest` that day fitted on one page.
- Since then, the tokens ESI says each response cost are summed, and logged after `i` and written to
  standard error after `--interest` (ADR 0016). `i` says how many of the items were fetched in full,
  when not all were (ADR 0021).

## Alternatives
- Discovery per scan with nothing remembered.
- Lists the user pins and excludes.
- A prefilter on ISK per m³.
- Covering a pair wherever the scan fetched its two books, the rule first chosen: a scan with narrower
  places, securities, or jumps in the same regions dropped the pairs it could not reach, as if they
  no longer paid. Replaced by the user on 2026-12-02.
- Covering a pair only where the hold, limits, tax, and filters were also the same: a scan with other
  limits would leave figures standing that it found otherwise, and every pair would have to keep the
  settings it was found with.
- Keeping more than 100 items per class: a later scan that covers some regions could bring one back
  without having found it again, and the file grows.
