# 16. Manual scan and re-check

- Status: Accepted
- Date: 2026-11-30, updated 2026-12-02
- Chosen by: user; token estimate: plan; the tokens spent in the log: user on 2026-12-02, which jobs
  and how: plan

## Context
Market orders expire after 5 minutes. A full scan every 5 minutes would spend about 9,700 of the
12,000 tokens per 15 minutes.

## Decision
- A scan starts on a key. Another key re-checks the selected deal by fetching only its items from
  the two regions, and shows what changed.
- Expired pages are kept and revalidated with `If-None-Match`, but no plan relies on the saving.

Chosen by the user on 2026-12-02, after the live checks of that day, in which the tokens of `u`, `r`,
`i`, and `--interest` could only be inferred from the cache files:
- The program sums the `X-Ratelimit-Used` of each response, which ESI's rate-limiting page describes
  as the tokens consumed by that request. The total of a job's order requests goes to the log (`w`)
  after `r` and `i`, and to standard error for `--interest`.

Chosen by the plan with it:
- Scans log it too: the scan from the form, `u`, and the books a filter needs, and `--report` writes
  it to standard error. A job that stops since ESI does not answer (ADR 0026) logs it as well, before
  saying why it stopped. A job stopped by Esc does not.
- Only the order route, `/markets/{region_id}/orders/`, is summed, so station names fetched beside a
  job do not count toward it. Each response counts, a retry or a refusal included. The line says over
  how many responses, and how many of them did not say what they cost, when any did not. For example:
  "The order requests of the re-check spent 232 tokens by ESI's count, over 116 responses".
- The plans in the footer of `r` and `i` still count 2 tokens a request, as the most it can cost.

## Consequences
- Nothing is fetched unless asked for.
- A 304 was measured at 1 token against 2 for a 200, inside one cache window. After a refresh, most
  pages of a busy region have probably changed. That is an inference, so scans are budgeted at 2
  tokens per page.
- That `X-Ratelimit-Used` is what a response cost is ESI's statement, and is **unverified** against
  the budget that `X-Ratelimit-Remaining` reports. The program reads it as a whole number, as it does
  the other headers. `--scan-stats` already summed it over every route, and still does.
- During the downtime of 2026-12-02 a 504 had `X-Ratelimit-Used: 0` (ADR 0026), so a job that ESI
  does not answer logs 0 tokens, by that observation.

## Alternatives
- Automatic refresh, with or without alerts.
- Run once and quit.
- The total in the footer: at 80 columns the footer has no room beside what a job says.
- The sum over every route: station names, fetched beside the jobs, would be counted in whichever job
  was running.
