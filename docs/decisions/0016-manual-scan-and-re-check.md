# 16. Manual scan and re-check

- Status: Accepted
- Date: 2026-11-30
- Chosen by: user; token estimate: plan

## Context
Market orders expire after 5 minutes. A full scan every 5 minutes would spend about 9,700 of the
12,000 tokens per 15 minutes.

## Decision
- A scan starts on a key. Another key re-checks the selected deal by fetching only its items from
  the two regions, and shows what changed.
- Expired pages are kept and revalidated with `If-None-Match`, but no plan relies on the saving.

## Consequences
- Nothing is fetched unless asked for.
- A 304 was measured at 1 token against 2 for a 200, inside one cache window. After a refresh, most
  pages of a busy region have probably changed. That is an inference, so scans are budgeted at 2
  tokens per page.

## Alternatives
- Automatic refresh, with or without alerts.
- Run once and quit.
