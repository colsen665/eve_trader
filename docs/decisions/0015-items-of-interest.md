# 15. Items of interest

- Status: Accepted
- Date: 2026-11-30
- Chosen by: user; half-life, cargo classes and list size: plan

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

## Consequences
- Data in one list can have different ages. A deal shows the age of the oldest order it uses.
- A partial refresh does not discover new items. Only a full scan does.

## Alternatives
- Discovery per scan with nothing remembered.
- Lists the user pins and excludes.
- A prefilter on ISK per m³.
