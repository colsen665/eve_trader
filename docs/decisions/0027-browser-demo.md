# 27. A browser demo with Ratzilla

- Status: Accepted
- Date: 2026-12-05
- Chosen by: user on 2026-12-05 for the demo, the README link, taking eve_lpstore's decisions as they
  stand, the scope a scan may have, deploying on a push to `master`, leaving publication on GitHub
  outside this plan, and the page having no quit; plan for the rest. Publication: user on
  2026-12-06

## Context
The README is to link a demo that runs in the browser. GitHub strips `<iframe>` and `<script>` from a
README, so the README can link to a page but cannot run it in place. eve_lpstore, which the ESI
client was copied from (ADR 0002), is making the same change, and its plan records decisions and
checks taken on 2026-12-05. That they carry over is an inference from the code the two projects
share; each is checked again here by building or in the browser check.

The repository is published (user, 2026-12-06), at https://github.com/colsen665/eve_trader with
`master` as its default branch, so Pages can serve the demo from it.

## Decision
- The view is built for `wasm32-unknown-unknown` with Ratzilla, hosted on GitHub Pages, and linked as
  **demo** in the README's first paragraph. The native program keeps its behaviour, its files, and
  its tests.
- The demo fetches live ESI data from the visitor's browser, under the visitor's own token budget,
  and keeps the responses in the browser between visits.
- Taken from eve_lpstore as they stand:
  - Dependencies split by target. On `wasm32`, tokio keeps only `sync`, reqwest uses the page's
    fetch, and spawning, timers, and the clock come from the browser (`wasm-bindgen-futures`,
    `gloo-timers`, `web-time`) through one module of shims (`src/rt.rs`). Here tokio also keeps
    `macros`, for the `select!` that stops a job when ESI does not answer (ADR 0026); without it
    the library did not build for `wasm32` (observed 2026-12-05). tokio's documentation lists
    `macros` among the features every Wasm target builds with; that `select!` runs in the page is
    inferred, not yet observed.
  - The browser cannot set `User-Agent`, so the client sends it as `X-User-Agent` there.
  - The page's ESI requests use the fetch cache mode `no-store`, so nothing comes from the browser's
    HTTP cache: an answer from it would carry the `X-Ratelimit-Used` of an older response, counted
    as tokens spent now. The app's own store, with its ETags, is the cache. How ESI answers those
    requests is listed in `TODO.md`, *To verify against ESI*.
  - A job stops when ESI does not answer (ADR 0026), which on `wasm32` rests on `rt::JoinSet`: a
    dropped set stops its unjoined tasks in cascade, as tokio's does natively. That rests on
    reqwest's wasm fetch aborting when it is dropped, read in reqwest 0.12.28's source. It is not
    observed in a browser.
  - The static data is extracted by a Cargo example, `examples/extract_static_data.rs <out-dir>`,
    and the page fetches the file it writes. It adds no option and is not installed.
  - The response cache goes behind a store trait. In the browser the store is the Cache API, which
    keeps request and response pairs with their headers.
  - The page's entry point is a `web/` workspace crate, so `ratzilla` and `wasm-bindgen` stay out of
    the main crate's dependencies.
  - Ratzilla's WebGL2 backend.
  - crossterm does not build for `wasm32`, observed in eve_lpstore with 0.29. A `tui::keys` module
    re-exports crossterm's key types natively and defines same-named types on `wasm32`.
- A scan may cover what it covers natively. Where nothing is saved, the form opens on a small default,
  The Forge to Domain with a hold of 60k (the hold: user on 2026-12-06), and the page says what a
  wider scan costs. Where the saved settings equal the native defaults, the page opens on its own
  default too, since it cannot tell them from nothing saved (`View::new`); inferred, not observed in
  a browser.
- The page has no quit (user, 2026-12-05). A page cannot close itself, and a tab is closed by the
  browser. Esc and `q` do nothing where the terminal view quits on them, such as the opening form,
  Ctrl-C is left to the browser, and the help and the footer leave quitting out. The stopped screen
  the page showed after a quit is removed, since nothing reaches it. The native program keeps its
  keys, its help, and its footer.
- The site is deployed on a push to `master`. A push to another branch builds it without deploying.
  `.github/workflows/pages.yml` does both. It pins trunk (0.22.2), `wasm-bindgen-cli` (the version
  in `Cargo.lock`), and `wasm-opt` (binaryen version_131, against a SHA-256), runs trunk offline,
  pins each third-party action by commit, and gives only the deploy job `pages: write` and
  `id-token: write`. It builds with the public URL `/<repository name>/`, which is where a project
  page is served, and the page's fetch of `data/static_data.json` is relative to its own address, so
  it follows. The actions' commits and the binaryen checksum came from eve_lpstore. On 2026-12-06
  each pin was checked against the action's repository: checkout v7.0.1, rust-cache v2.9.3,
  upload-pages-artifact v5.0.0, and deploy-pages v5.0.1 are the commits of those tags, and
  dtolnay/rust-toolchain's is the head of its `stable` branch, a commit of 2026-11-15. The binaryen
  version_131 tarball was downloaded once that day and matched the SHA-256.
- After the security review of 2026-12-06 the workflow also runs its steps in bash with `pipefail`;
  cancels a run in progress for a newer push to its branch, except on `master`, so a deploy that has
  started finishes; stops the build job after 45 minutes and the deploy job after 10; fetches
  binaryen with `curl --proto '=https' --tlsv1.2 --retry 3`; and fails the build when the extracted
  `static_data.json` is outside 1,000,000 to 16,000,000 bytes, is not JSON, or has fewer than 50
  regions, 4,000 systems, 7,000 gate records, 2,500 stations, or 10,000 types (on 2026-12-06: 114,
  8,490, 13,982, 5,211, and 27,515, in 2,565,585 bytes). P10-5 added a floor of 60 corporations with
  trades, since 184 were counted in the export of 2026-12-07.
- Two settings of the repository are required, since a pushed branch can change the workflow file
  but not them: Pages with GitHub Actions as its source, and the `github-pages` environment with a
  deployment branch rule that allows `master` alone. The rule keeps a push to another branch from
  deploying, even with an edited workflow. Both were set on 2026-12-06.

## Consequences
- If eve_lpstore's browser check finds a problem with one of these choices, such as gaps in the box
  drawing under WebGL2, it is revisited here too.
- The browser has one thread. The search's `rayon` work and what runs in `spawn_blocking` natively
  runs on the page's thread there, and a long step holds up the drawing.
- The Pages workflow ran on GitHub on 2026-12-06: from `master` it built and deployed the page,
  from another branch it built without deploying, and the README link opened the page (the user).
  Its concurrency, its timeouts, and the deployment branch rule's refusal of another branch are
  from GitHub's documentation and not verified. Its build steps were run locally on 2026-12-06
  with the static data extracted earlier, and the data check against that file and against damaged
  copies of it.
- What ESI's CORS rules allow for `If-None-Match` and for `POST /universe/names/` is not verified
  (see `TODO.md`, *To verify against ESI*).

## Alternatives
- Asciinema or a screenshot: shows the view, but runs nothing.
- A fixed small set of regions in the demo: bounds memory and the first load, but differs from the
  program.
- Deploying on a release tag: the demo would match a release, but there is no release process yet.
