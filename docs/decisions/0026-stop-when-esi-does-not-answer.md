# 26. Stop when ESI does not answer

- Status: Accepted
- Date: 2026-12-02
- Chosen by: user on 2026-12-02 for stopping the whole job, what is said, the jobs covered, the window
  in which the downtime is named, and a request keeping its turn through its retries; plan for the
  threshold and what counts as an answer

## Context
EVE has a daily downtime that starts at 11:00 UTC. A server error (5xx) or a dropped connection is
sent again up to 5 times, with waits of about 0.5, 1, 2, 4, and 8 s (ADR 0003). A job that ran into
the downtime went on through every page it planned, each through its retries, and ESI's older error
limit allows at most 100 errors a minute where it applies.

Observed by the user on 2026-12-02, during the downtime, with the program's User-Agent:
- At 11:05:41 UTC, `GET /status/` answered 502 after 0.11 s, with the body
  `{"status":502,"error":"Bad Gateway"}`, `X-Ratelimit-Used: 0`, and no `X-ESI-Error-Limit-*` headers.
- A listing of one type in The Forge and a whole book of Domain each answered 504 after 10.09 s, with
  the body `{"error":"Timeout contacting tranquility","timeout":10}`, `X-Ratelimit-Group:
  market-order`, `X-Ratelimit-Used: 0`, no `X-ESI-Error-Limit-*` headers, and no `Retry-After`.
- At 11:08:12, `/status/` answered 200 with a `start_time` of 11:05:35, and the same listing answered
  200. Requests from 11:05:41 to 11:06:01 had still had 502 and 504. When normal answers came back
  between 11:06:01 and 11:08:12 is not known.

So an attempt on a market page took about 10 s, and a page with 5 retries about a minute and more.
Whether these errors count toward an error limit is not known: none was sent with them. That a 5xx
costs no tokens fits ESI's rate-limiting page, which gives 0 tokens for a 5xx.

## Decision
Chosen by the user on 2026-12-02:
- When server errors or dropped connections persist after the retries on the first pages of a job,
  the whole job stops instead of trying every page. This covers a scan from the form, `u`, the books
  a filter needs (`v`), `r`, `i`, `--report`, `--interest`, and `--scan-stats`.
- What is said is that ESI looks unavailable. When it happens from 11:00 to 11:30 UTC, the daily
  downtime is named, with the time. The half hour is a window to name it in, not a measured length:
  the downtime seen on 2026-12-02 lasted at most about 8 minutes.
- A stopped job leaves the deals, their orders, and their settings as they were, as Esc does (ADR
  0021). A re-check that stops gives its row no mark.
- Kept by the user on 2026-12-02, after review: the window of 11:00 to 11:30 UTC in which the
  downtime is named, over a shorter window or naming it whatever the time.
- Kept by the user on 2026-12-02, after review: a request that had a server error or a dropped
  connection keeps its turn through its retries, as the plan proposed below, over counting failed
  attempts instead.

Chosen by the plan:
- The first pages of a job are the first page of each book and each listing of one type. A job stops
  once 2 of them have failed, each after its retries, with a server error or a connection that dropped
  or timed out, before any of them was answered. A job with one first page stops when that one fails.
  Anything else ESI answers, a 404, a 420, a 429, or any other refusal, is an answer, and a job that
  had one goes on as before: a book or a listing that failed is named, as ADR 0003 and 0021 say.
- 2 rather than 1, so one page that fails alone does not stop a job. With 4 requests in flight, the
  second fails at about the same time as the first, so it is not slower. At 10 s an attempt, 6
  attempts and 15.5 s of waits come to about 75 s, an estimate from the observation above.
- Proposed by the plan and kept by the user: a request that had a server error or a dropped
  connection keeps its turn, its place among the requests in flight, while it waits to be sent again.
  It still waits for a hold that starts meanwhile. Before, it gave its turn up and queued behind every
  request waiting for one. With 80 books, 4 in flight, and 10 s an attempt, the first request would
  have run out of retries only after about 6 attempts of every first page, some 20 minutes by the
  same estimate. Now the first 2 do so at about 75 s, while the other first pages wait. A 420 and a
  429 still give up their turn, since the hold of every request answers them (ADR 0003).
- What is stopped is dropped with every request it has in flight, and nothing it fetched is used.
  Natively, dropping tokio's `JoinSet` aborts its tasks, and with them the requests they hold. On
  `wasm32` the `rt::JoinSet` (ADR 0027) stops the tasks it has not joined when it is dropped, in
  cascade through the sets of those tasks, as tokio's does; that rests on reqwest's wasm fetch
  aborting when it is dropped, read in reqwest 0.12.28's source. A native test on a `LocalSet`
  holds the cascade. That a stop ends the fetches and frees the turns in a page is not observed:
  no browser has run the page.
- In the view, the footer says "Stopped: ESI looks unavailable." and then "Nothing was changed. See w",
  or that the daily downtime starts at 11:00 UTC. The log (`w`) has all of it: how many first requests
  failed, the downtime and the time where it applies, and that the job was stopped and nothing was
  changed. A scan from a form shows all of it in the form, which is open again.
- `--report` and `--interest` end with the error, after the tokens the order requests spent (ADR
  0016). `--scan-stats` ends with the error.

## Consequences
- A job started in the downtime ends after its first 2 pages ran out of retries, by the estimate
  above about 75 s, rather than after every page did.
- When ESI goes down after a job's first pages were answered, the job goes on as before, each page
  through its retries.
- While one request waits to be sent again, one turn fewer is left for the others. When ESI is up and
  one page fails now and then, the others have one turn fewer for that page's waits, 15.5 s and up to
  1 s of random spread at most.
- What ESI answers during the downtime and whether those errors count toward the error limit are
  **unverified** (`TODO.md`, *To verify against ESI*). The 502 and 504 above are the user's
  observation of one downtime.

## Alternatives
- Stop after a number of failed attempts rather than of requests that ran out of retries: sooner, and
  not what was asked for.
- Stop at the first failure: a single page that failed on its own would stop a scan.
- Count failures anywhere in a job, not only on its first pages: would stop a job that ESI fails partway
  through, which the user's decision does not cover.
- Keep giving up the turn while waiting: the failures that stop a job come only once every first page
  has been tried as often, so the job tries every page, which is what this decision is to prevent.
- Count failed attempts, keeping the old turn-taking: proposed with the turn kept, and not chosen by
  the user.
- Name the downtime from 11:00 to 11:15 UTC only: closer to the downtime of about 8 minutes seen on
  2026-12-02, and not chosen by the user.
- Name the downtime whenever ESI looks unavailable, whatever the time: not chosen by the user.
