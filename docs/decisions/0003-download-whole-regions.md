# 3. Download whole regions

- Status: Accepted
- Date: 2026-11-30
- Chosen by: plan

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

## Consequences
- Every item is priced in every scan, with no list of items to maintain.
- The quota is per address and shared with any other ESI program running there.

## Alternatives
- One request per item and region: about 19,000 market types would cost more than a whole region.
  The count is an estimate. Single-item requests are used for re-checks only (ADR 0015, 0016).
