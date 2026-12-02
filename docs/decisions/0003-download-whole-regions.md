# 3. Download whole regions

- Status: Accepted
- Date: 2026-11-30, corrected and updated 2026-12-02
- Chosen by: plan; the error-limit line of the order requests: user on 2026-12-02

## Context
A deal can involve any item, so the items worth pricing are not known before the prices are.
Measured on 2026-11-30: 57 of the 70 k-space regions have orders, 1,617 pages in total. A 200 costs
2 tokens, so all of them cost about 3,234 of the 12,000 tokens per 15 minutes of the `market-order`
group. The Forge is 419 pages and Domain 196. One page was 237 KB of JSON, so a full scan is
estimated at 380 MB.

## Decision
- A scan downloads whole regions: `order_type=sell` where goods can be bought and `buy` where they
  can be sold.
- Pages are fetched in parallel and deserialized straight into typed orders.
- Every first page is read before the rest, so the scan's token cost is shown up front. A scan that
  costs more than is left says so and is paced.
- A region with a failed page is reported as incomplete. If `Last-Modified` differs between a
  region's pages, the differing ones are fetched again once, orders are deduplicated by ID, and the
  region is marked as a mixed snapshot.
- A 404 ends pagination on page 2 or later only.

Chosen by the user on 2026-12-02, after the live scan of that day:
- The error-limit line of the progress view shows only what the order requests send. When they send
  no error limit, it says so: "ESI sends none with the order requests". Before any of them is
  answered it says that this is not known yet. It no longer shows the values of the average prices,
  `/markets/prices/`, which it did, since it showed the last error-limit headers of any route.
- Chosen by the plan with it: a response without the headers keeps what an earlier one of the same
  route said, and the hold for no errors left is unchanged: whichever route says so holds every
  request. Of the routes the program uses, only the average prices were seen to send the headers, in
  the scan and `u` of 2026-12-02. The order route sent none there, nor with its 504s in the downtime
  that day (ADR 0026). That it never sends them is an inference from those, and from ESI's
  rate-limiting page, which says its headers and the error-limit headers are exclusive.
- The refetch line says "1 page is from an older snapshot, fetching it again" for one page, which
  said "1 pages are".

## Consequences
- Every item is priced in every scan, with no list of items to maintain.
- The quota is per address and shared with any other ESI program running there.
- The hold for no errors left can, by the inference above, only be started by the average prices,
  which a scan reads after its books. It then holds every request until the window resets.
- A job whose first pages ESI does not answer stops (ADR 0026).

## Alternatives
- One request per item and region: about 19,000 market types would cost more than a whole region.
  The count is an estimate. Single-item requests are used where the items are known: by `r`, `i`,
  and `--interest` (ADR 0015, 0016, 0021). Corrected on 2026-12-02: this said re-checks only, which
  `i` and `--interest` of phase 5 contradict.
