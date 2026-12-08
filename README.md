# eve_trader

eve_trader finds hauls between EVE Online stations that make a profit at the prices on the market
now. It downloads the market orders of whole regions from ESI, fills a given cargo hold with goods
bought at one station and sold at another, and ranks the hauls by net profit per jump. It runs as a
full-screen view in the terminal, or prints a report. The same view runs in the browser as a
[**demo**](https://colsen665.github.io/eve_trader/). Its first visit fetches the page, about 1.8 MB
gzipped, and the static data, about 0.4 MB gzipped. Its scans fetch ESI's market data from the
visitor's browser, under the visitor's own token budget, and the browser keeps the responses for
later visits.

Goods are bought from sell orders at the source and sold into buy orders at the destination, both at
once. No order is placed, so a haul's figures hold for the orders as they were fetched, and change
when those orders do.

The design decisions are in [`docs/decisions/`](docs/decisions/), one per file, and the work done and
left to do is in [`TODO.md`](TODO.md).

## Building

```sh
cargo build --release
```

The program is `target/release/eve_trader`. It uses Rust edition 2024 and let chains, so it needs
Rust 1.88 or newer. That minimum is inferred from the language features, and only a newer toolchain
was tried.

On its first run the program downloads CCP's static data export, which it gives as about 100 MB, and
keeps what it needs of it: regions, systems, stargates, NPC stations with the corporation that owns
each, the types each NPC corporation supplies and demands (only which of the two, not the export's
number), and the items with their packaged volumes. The search reads the corporations' trades to
tell NPC orders from players' ([ADR 0029](docs/decisions/0029-npc-buy-orders-left-out.md)).
`--update-static` downloads it again.
Nothing updates it otherwise, so an item newer than the kept copy is counted as unlisted and left
out until then. A kept file from a build with another layout is not read, so the first start of a
build that keeps the corporations' trades downloads the export again.

The static data can also be extracted without running the program:

```sh
cargo run --release --example extract_static_data -- <out-dir>
```

It downloads the same export and writes only `static_data.json`, the file described under Files, as
plain JSON into `<out-dir>`, then prints its path and size. The page (below) fetches that file and
builds the static data from its text; compression is left to the server that serves it. The file
grew when the owners and the trades were added, and its real size is not measured. On 2026-12-06 the
file before was 2,565,585 bytes, and the 0.4 MB gzipped given for the page predates the addition.
Counted from the export of 2026-12-07, the addition is estimated at about 150 KB, from 5,211 station
owners and 17,874 trade entries: an estimate from counts, not a measured file.

### The page

The view also runs in a web page, the `web/` crate, as planned in
[ADR 0027](docs/decisions/0027-browser-demo.md). It is built for `wasm32-unknown-unknown` with
`trunk`, from the static data extracted into `web/data/`, which is not tracked:

```sh
cargo run --release --example extract_static_data -- web/data
cd web
trunk build --release                   # a site at the root of its address
trunk build --release --public-url ./   # a site under a path, such as a project page
trunk build --release --public-url /eve_trader/   # the site as GitHub Pages serves it
trunk serve --release                   # the site, served locally
```

The site is written to `web/dist/`: `index.html`, the page's script and wasm, and a copy of
`web/data/`. trunk writes the asset paths from the root of the site unless told otherwise, as in the
second command. The page fetches `data/static_data.json` relative to its own address, so an address
under a path needs its trailing slash, and the page says why the fetch failed when it does. A fetch
that gets no answer, body included, in 60 s ends with the page saying so.

trunk runs `wasm-bindgen` at the version `Cargo.lock` names, 0.2.129, and in a release build
`wasm-opt`, and downloads either when its cache lacks it. Observed with trunk 0.22.2: in offline
mode it looks for them on `PATH` only, not in its cache.

`.github/workflows/pages.yml` builds the page on every push to a branch and deploys it on a push to
`master`, to <https://colsen665.github.io/eve_trader/>. It installs trunk 0.22.2 with `cargo install`,
locked to trunk's own dependencies, and `wasm-bindgen-cli` the same way at the version `Cargo.lock`
names. `wasm-opt` (binaryen version_131) comes from its release tarball, fetched over HTTPS only and
checked against a SHA-256 kept in the workflow, so trunk runs offline and downloads nothing. The
workflow then runs `extract_static_data` to write `web/data/static_data.json`, and fails the build
when that file is under 1,000,000 or over 16,000,000 bytes, is not JSON, or has fewer than 50
regions, 4,000 systems, 7,000 gate records, 2,500 stations, or 10,000 types. On 2026-12-06 it had
2,565,585 bytes, 114 regions, 8,490 systems, 13,982 gate records, 5,211 stations, and 27,515 types.
It then builds with `trunk build` in release mode, locked to `Cargo.lock` and offline, with the
public URL `/<repository name>/`, as in the last command above, so the page's assets and its fetch of
`data/static_data.json` resolve under the project page's path. Every step runs in bash with
`pipefail`. A newer push to a branch other than `master` cancels that branch's run in progress; on
`master` a run in progress is not cancelled, so a deploy that has started finishes. The build job
stops after 45 minutes and the deploy job after 10. Only the deploy job has the permissions
`pages: write` and `id-token: write`.

The deployment needs two settings of the repository, which no pushed branch can change: Pages with
GitHub Actions as its source, and the `github-pages` environment with a deployment branch rule that
allows `master` alone. The rule is what keeps a push to another branch from deploying, since such a
push can also change the workflow file, its `if:` on the deploy job, and its permissions. Both
settings were set on 2026-12-06.

The five actions are pinned by commit. On 2026-12-06 each pin was checked against the action's
repository: those of `actions/checkout` v7.0.1, `Swatinem/rust-cache` v2.9.3,
`actions/upload-pages-artifact` v5.0.0, and `actions/deploy-pages` v5.0.1 are the commits of those
tags, and that of `dtolnay/rust-toolchain` is the head of its `stable` branch, a commit of
2026-11-15. The binaryen version_131 tarball was downloaded once that day and matched the SHA-256 in
the workflow. On 2026-12-06 the workflow built and deployed the page from `master`, and a run on
another branch built it without deploying.

A visit fetches `index.html`, the page's script and wasm (about 1.8 MB gzipped, as the text beside
the view says), and `data/static_data.json` (about 0.4 MB gzipped). Scans then fetch ESI from the
visitor's browser, with no server of this project between them. With nothing saved the form opens on
The Forge to Domain with a 60k hold; a scan of any to any with every security filter open fetched
1,617 pages, for 3,255 tokens and 375 MB of JSON, measured on 2026-11-30.

The page draws the view with Ratzilla's WebGL2 backend. It takes its keys from the window rather
than the canvas, and keeps from the browser the keys the view uses, such as Tab and `/`. The page has
no quit: Esc and `q` do nothing where the terminal view quits on them, such as the opening form,
Ctrl-C is left to the browser, and the help and the footer leave quitting out. The text beside the
view says what the first visit fetches and what a scan of any to any costs.

The page keeps these in the browser, for its address:

| What | Where | Name |
|---|---|---|
| The settings the view was last used with | `localStorage` | `settings.json` |
| The items of interest | `localStorage` | `interest.json` |
| The station names | `localStorage` | `station_names.json` |
| The favorites | `localStorage` | `favorites.json` |
| ESI responses | the Cache API | `eve_trader_esi` |

The names in `localStorage` are those of the files of the program in a terminal, and hold the same
texts. A browser allows about 5 MB there, by its documentation, not observed: `interest.json`
was 212,545 bytes and `station_names.json` 103,860 in one data directory, so they fit. A write the
browser refuses is said as a file that cannot be written is: the settings in the log, the items of
interest among a scan's warnings. Old ESI responses are deleted once after the start, as the program
does at its own. Where the Cache API or `localStorage` cannot be used, the view keeps that for the
visit only, and says why in the note of the opening form, with the note about saved settings that
are not used, and in the log (`w`). The Cache API exists only in a secure context, so a page served
over plain HTTP from anywhere but `localhost` has none. `localStorage` works without a secure
context, but a browser can refuse it, as some do in private windows or where site data is blocked;
both are from the browsers' documentation and the specifications, not observed. The form's note
goes when a field is edited. Where no settings are saved, the page starts on The Forge to Domain
with a 60k hold; by the code, inferred and not observed in a browser, settings saved equal to the
native defaults open on that too.

A panic stops the page's code and leaves the screen on its last frame. The page then shows a banner
with the panic's text and says that a reload starts it again; the text is also in the console.

`c`, `C`, and `c` in the order window give their text to the browser's clipboard, which by its
specification allows it only while a key is pressed (not observed), and may refuse it. The window
and the footer say "Sent ... to the clipboard; the browser may refuse it", and a refusal is said in
the next frame. A page that is not a secure context has no clipboard, and says so. The user reported
on 2026-12-06 that the page works and that a scan ran in it, at a local `trunk serve` in release
mode; the checks the page still lacks are under *Unverified*.

### Checks

```sh
cargo test --quiet
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo build --lib --target wasm32-unknown-unknown
cargo clippy --lib --target wasm32-unknown-unknown -- -D warnings
cargo clippy -p eve_trader_web --target wasm32-unknown-unknown -- -D warnings
```

The last three build the library and the page for the browser demo planned in
[ADR 0027](docs/decisions/0027-browser-demo.md), and need the target installed with
`rustup target add wasm32-unknown-unknown`. The view is part of that build without its terminal:
no crossterm, and no tokio runtime. The page's crate is in the workspace but not among its default
members, so `cargo test` and the native commands above leave it out.

In the browser the response cache is the Cache API (`CacheApiStore`). The library's tests compile
for the browser, and pass clippy there, with:

```sh
cargo test --lib --target wasm32-unknown-unknown --no-run
cargo clippy --lib --profile test --target wasm32-unknown-unknown -- -D warnings
```

The second lints the library's tests alone, through the test profile; selecting the test targets
instead would also lint the program's tests, which are native only. The tests that use tokio's runtime, the local test server, files, or crossterm are
left out of that build. Of the rest, `wasm-bindgen-test` runs only those marked
`#[wasm_bindgen_test]`: the checks every cache store passes, against `CacheApiStore` and the memory
store. Running them needs a browser, a WebDriver for it (`geckodriver` or `chromedriver`), and
`wasm-bindgen-test-runner` from `wasm-bindgen-cli` at the `wasm-bindgen` version in `Cargo.lock`:

```sh
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner
cargo test --lib --target wasm32-unknown-unknown
```

By the runner's documentation, it starts the browser headless, and `NO_HEADLESS=1` serves the tests on
a local page to open by hand instead. Neither has been observed; the runner has not been run.

## Usage

### The view

```sh
eve_trader
eve_trader --cargo 60k --from "The Forge" --to Domain
```

Without `--report`, `--scan-stats`, `--update-static`, `--clear-cache`, `--version`, or `--help`,
the program opens the view. It needs a terminal of at least 80 columns and 24 rows.

The view starts with the filter form: the places, the three securities, the hold, the budget, the
collateral, the extra cost of a haul and of each of its jumps, the most jumps, the minimum profit and
return, the Accounting level, and whether player structures take part. Enter scans, and the list of
hauls follows. The settings are kept for the next run, and options given on the command line go over
them. From and To each take one place or several separated by commas, as `--from` and `--to` do; a
list in another order counts as the same places.

The list has one row per haul: where it starts and ends, its jumps, the lowest security of its
route with its ends included (`sec`), its volume, cost, profit, profit per jump, return, flags, and
the age of the oldest orders it uses. The cost is that of the goods and the extra costs together,
and the profit and the return are net of the extra costs (see `--extra-cost`). The details under the
list have each item with the price to buy up to, the route, the tax where it is not the usual one,
and the other stations the same cargo can be delivered to, each with its profit net of the extra
cost of its own jumps. With an extra cost set, the details give the goods, the fixed extra, and the
per-jump extra on lines of their own.

Keys of the list, which `?` also shows:

| Key | What it does |
| --- | --- |
| `f` | The filter form: what is fetched and carried. With the same places, securities, jumps, and structures it searches what is in memory, and otherwise it scans |
| `v` | The display form: the bid filters, whether NPC buy orders take part, and how many hauls are listed. It searches what is in memory, and fetches only the destination's sell orders when a filter compares with them |
| `u` | Scan again with the settings on screen, asking ESI about every page |
| `r` | Re-check the selected haul: fetch only its items, and show what changed |
| `b` | Both ways: sets From to the selected haul's destination system and then its source system, and To to the source and then the destination, by name, and scans from the cache, or searches what is in memory where the places are those in memory, as `f` does. `b` again, while From and To are still what it set, puts the earlier ones back, with no haul selected too |
| `m` | Mark the selected haul's two stations as a favorite, or take the mark off. It works while a re-check, `i`, or a search in memory runs, since it only changes the favorites |
| `M` | The favorites in place of the list, and back to the list |
| `i` | Fetch only the items of interest of the hold, by item or by whole region where that costs fewer tokens, and search again in memory |
| `e` | The selected haul's items as lines to import into the game's multibuy window. There, `c` sends them to the clipboard |
| `c`, `C` | Send the selected haul's source station name to the clipboard, and with `C` its destination station name |
| `Esc` | Stop a scan, a re-check, `i`, or `r` on a favorite |
| `/` | Look for a station, system, or item. `n` goes to the next match and `N` to the one before |
| `s` | The next sort: profit per jump, profit, return, profit per m³. It searches again in memory |
| `S` | Turn the list round |
| `F` | Leave flagged orders and items out of every cargo, or let them in again |
| `w` | The warnings in full, and the log |
| `Tab`, `Shift-Tab` | To the other pane |
| `Up`, `Down`, `j`, `k` | Move in the pane |
| `PgUp`, `PgDn` | Move a page |
| `Home`, `End` | Go to the first or the last row of the pane |
| `?` | The help |
| `q`, `Ctrl-C` | Quit |

In a form, `Tab`, `Up`, and `Down` move between the fields, `Enter` runs, `Ctrl-U` clears a field,
and `Esc` closes the form, or quits from the first one. In the help, the warnings, and the order
window, `Up`, `Down`, `j`, `k`, `PgUp`, and `PgDn` scroll, `c` sends the lines of the order window,
and any other key closes it.

In the filter form, `Ctrl-S` and `Ctrl-O` keep and load presets: the form's 15 fields, as they are
typed with the empty ones too, under a name. The display form's fields are not part of a preset, and
loading one leaves them as they are. `Ctrl-S` asks for a name, up to 40 characters, and saves; if a
preset of that name is saved, it asks whether to overwrite it, `y` does and `n` or `Esc` keeps the
old one. An overwritten preset stays in its place. `Ctrl-O` lists the presets in the order they were
saved: `Up`, `Down`, `j`, `k`, `PgUp`, `PgDn`, `Home`, and `End` move, `Enter` types the selected
one into the form, `d` deletes it at once, and `Esc` closes the list. A loaded preset is run as the
form is, with `Enter`, and a value in it that does not hold, such as a place that is not known, is
then shown at its field as a mistake is. The presets are in `presets.json` (see *Files*), and
`--preset NAME` starts with one. To fit 80 columns, the form's footer line has `Tab` for `Tab, Up,
Down`, and the first form's `Esc` for `Esc or Ctrl-C`, which still quits. The page has no presets,
and `Ctrl-S` and `Ctrl-O` are the browser's there. `Ctrl-S` reached the program in the terminal it
was tried in, since flow control, which takes it, is off in raw mode; that every terminal passes it
is **unverified**.

A favorite is a pair of stations, the source and the destination, kept between runs in
`favorites.json` until it is removed. A `+` after the row's re-check mark says that its two stations
are a favorite. `M` shows the favorites in place of the list, one row each in their order, with the
same columns, details pane, and keys, and `M` again goes back to the list as it was left. A
favorite's row is the haul the last search found between its stations, or the haul a search there
would find though the list leaves it out, with its items in the details. A favorite that no search
has found a haul for in this run shows the figures last seen, with `?` for its cost and return and
no items.

The keys that act on a haul work on a favorite's row as on the list's: `Tab`, `e`, `r`, `c`, `C`,
`/`, `n`, `N`, and the keys that move. `m` and `d` remove the selected favorite, its row going with
it, and `K` and `J` move it up and down; each change is kept at once. `Enter` selects the favorite's
haul in the list and goes back to it, where the list has one between the two stations, and
otherwise says so. `f`, `v`, `u`, `s`, `S`, `F`, `b`, and `i` go back to the list and do there what
they do. `Esc` stops a fetch, as in the list, and otherwise does nothing; `?`, `w`, and `q` are as
in the list.

A favorite the last search did not cover, such as Jita to Amarr after a search of The Forge to The
Forge, is marked `?` in place of the re-check mark and keeps the haul or the figures last seen, and
its details say so. `r` on it fetches, whole, the books it lacks of the sell orders of the source's
region, the buy orders of the destination's, and the destination's sell orders where a bid filter
compares with them, and then searches what is in memory again with the settings on screen, as `i`
does. That search finds the haul between the two stations, and strikes the favorite out where there
is none; nothing is fetched before `r`. The books go into memory beside the search's: later searches
of what is in memory, such as `s`, `F`, or `v`, answer for that favorite too while the books it
needs are there in full, and the search's places still decide what the list shows. A bid filter set
later that compares with the destination's sell orders, when `r` did not fetch them, marks the
favorite `?` again until `r` fetches them. The next scan of other places leaves the books out. Where
the search's route security, jumps, or structures do not allow the way between the two stations,
`r` fetches nothing and says so. On a favorite the search
covered, `r` re-checks its haul as in the list. The figures that `r` finds, on a favorite or on a
haul of the list whose stations are one, are kept in `favorites.json`.

After a search a favorite takes the figures of the haul between its stations, when the search could
have found one: its places, securities, structures, route security, and jump limit allow both
stations, and it fetched the source's region's sell orders and the destination's buy orders in
full. A haul that the list leaves out below `--depth` counts, and the favorite shows its figures. A
favorite that such a search finds no haul for is drawn red and crossed out, with the figures it
last had, until it is removed or a later search finds a haul again. The filters count too: a haul
that a minimum profit or a bid filter leaves out strikes its favorite out. A search that does not
cover a favorite leaves it as it was. A favorite marked while a search runs is not checked by that
search.

After a re-check a mark stands before the row: `=` nothing changed, `~` nothing changed in the items
that could be re-checked and some could not, `*` it changed, `-` it no longer meets the minimums, `f`
it is still profitable and the filters leave it out, `x` it is gone, and `!` nothing could be
fetched. `f` and `x` stay until a re-check can fetch something. A listing that ESI gives older than
the orders in memory, or that fails, leaves its item with those orders: the status line and the
details then say how many of the haul's items were re-checked, and `i` how many items it fetched in
full.

After a scan, `r`, or `i`, the log (`w`) has the tokens that its order requests spent, by ESI's count.

Flags in the list: `P` a bid above 3 times CCP's average price, `1` a single buy order in the region,
`N` a buy order under an hour old, and `S` a player structure. Flags mark orders that may be bait;
they do not hide them unless `F` or `--hide-flagged` is used.

The order window of `e` has a line per item: its name, a tab, and the units. Beside each line on
screen is the price to buy up to, which is not sent: the game ignores pasted prices, so the prices
are compared by hand in the multibuy window before buying. `c` sends the lines with the terminal's
clipboard sequence (OSC 52). Whether the terminal passes it on cannot be seen by the program. In
tmux it needs `set -s set-clipboard on`.

In the list, `c` and `C` send a station's whole name alone, with no line break, in the same way, to
paste into the game's search. A name that is not known yet, or that of a structure, is not sent, and
the status line at the bottom says why. The other stations a cargo can be delivered to are not sent.

### The report

```sh
eve_trader --report --cargo 60k
eve_trader --report --cargo 60k --from "The Forge" --to Domain --sort profit --depth 20
eve_trader --report --cargo 60k --interest
```

`--report` scans with the given options and prints the best hauls to standard output, with the
progress of the scan on standard error. `--cargo` is needed, from the options or from `--preset`. Like a scan in the view, it scores the
items of interest afterwards. Standard error also has the tokens the order requests spent, by ESI's
count, as with `--interest`.

`--interest` with `--report` fetches only the items of interest for the hold's size instead of whole
regions, by item or by whole region where that costs fewer tokens, and prints the report. A book
fetched whole brings every item in it, so the report can have items that are not of interest. It
ends with an error when no items of interest are known for holds of that size. A scan without
`--interest` finds them.

Items of interest are kept per size of hold, by powers of 2 in m³: 60,000 m³ is among holds of
32,768 to 65,535 m³. An item's score is the mean profit per jump of its 3 best hauls alone in the
hold, the 100 best items are kept, and scores halve every 7 days. A scan scores again what its
settings could have found, and only a scan finds new items. In the view's details an item of
interest has an `i` before its name.

`--scan-stats` scans and prints what it fetched and what it cost, without searching.
It also counts the orders as downloaded, buy and sell apart and with nothing left out: by
duration (each value over 90 days, and the orders of 90 days or fewer together), by NPC station or
structure, and how many over 90 days are partly filled. For each duration over 90 days, and for
orders in NPC stations of exactly 90 days, it lists the five orders with the lowest IDs: type,
station, price, quantity left, issue date, and the range of a buy order, to find them in the
type's market window in game. It also counts, per side, the orders over 90 days in NPC stations that
their station owner's trades do not list on that side, which the program takes to be players'
orders, so that the check of the rule can be run again. That an order over 90 days is an NPC's is
unverified.

### Options

| Option | What it sets |
| --- | --- |
| `--from PLACES` | Where to buy: `any`, a region, or a system, or several separated by commas, such as `Jita, Amarr`, any of which will do. `region:` or `system:` before a name that is both. `any` by default |
| `--to PLACES` | Where to sell, in the same form. `any` by default |
| `--from-security RANGE` | Security where goods are bought: `0.5`, `0.5..0.7`, `0.5..`, `..0.7`, or `any`. `0.5..` by default |
| `--to-security RANGE` | Security where goods are sold, in the same form. `0.5..` by default |
| `--route-security LEVEL` | The lowest security passed through between the two ends, or `any`. `0.5` by default |
| `--max-jumps N` | The most jumps between the two ends. No limit by default |
| `--structures` | Include player structures, flagged |
| `--cargo M3` | The hold's size, such as `60k` |
| `--budget ISK` | The most the goods may cost, such as `2B`. No limit by default |
| `--collateral ISK` | The most the goods may sell for, before tax. No limit by default |
| `--extra-cost ISK` | A fixed cost of each haul, such as `2M`, for fuel, time, or a courier's fee: taken from its profit and added to the cost its return is of, but not to the budget, which limits the goods alone. 0 by default |
| `--extra-cost-per-jump ISK` | A cost of each jump of a haul, source to destination, as the route security and structures settings count them, counted as `--extra-cost` is. A haul within one system adds nothing, and each other delivery place of a row is charged its own jumps. 0 by default |
| `--min-profit ISK` | The least profit of a haul. `1M` by default, and `0` for none |
| `--min-roi PERCENT` | The least profit in percent of the cost. None by default |
| `--accounting LEVEL` | The Accounting skill, 0 to 5, for the sales tax. 0 by default |
| `--skip-bids N` | Price each item as if its N best bids did not exist |
| `--min-bids N` | The least buy orders within 10% of an item's best bid |
| `--min-volume UNITS` | The least units on the buy orders within 10% of an item's best bid |
| `--max-spread PERCENT` | The most the lowest ask may be above the best bid, in percent of the bid |
| `--min-imbalance PERCENT` | The least units bid less units offered, each within 10% of the best, from -100 to 100 |
| `--include-npc-orders` | Let NPC buy orders take part: sell to them, and count them in the bid filters. Left out by default |
| `--hide-flagged` | Leave flagged orders and items out of every cargo |
| `--sort KEY` | `jump`, `profit`, `roi`, or `m3`. `jump` by default |
| `--depth N` | How many hauls to list. 10 by default, at most 1000 |
| `--preset NAME` | Start with the filter form's fields that were saved as `NAME` with `Ctrl-S`. Options given go over them, and they over the view's saved settings. `--report` does not use saved settings. A name no preset has is an error that lists the presets |
| `--report` | Scan, and print the best hauls |
| `--interest` | With `--report`: fetch only the items of interest |
| `--scan-stats` | Scan, and print what was fetched and what it cost |
| `--update-static` | Download the static data again. Alone, print what it holds |
| `--clear-cache` | Delete the cached ESI responses, and nothing else |
| `--cache-dir DIR` | Keep the cached ESI responses in `DIR` |
| `--cache-minutes N` | Use cached responses up to N minutes past their expiry. 0 by default |
| `--expire` | Ask ESI even when a cached response is current |
| `--max-inflight N` | Requests sent at once. 4 by default, at most 64 |
| `--verbose` | Log to standard error, and print where files are kept |
| `--version` | Print the version |
| `--help` | Print the help |

Amounts take `k`, `M`, `B`, and `T`, such as `1.5M`. The bid filters, from `--skip-bids` to `--min-imbalance`, are off
unless set. They leave an item's best bid out of its price until the bids behind it pass, and never
look at what is bought. `--max-spread` and `--min-imbalance` also fetch the destination's sell orders.

An order is taken to be an NPC's when it lasts over 90 days and the corporation that owns its
station lists its type in its trades, as demand for a buy order and as supply for a sell order
([ADR 0029](docs/decisions/0029-npc-buy-orders-left-out.md)). A buy order that lasts over 90 days and
is outside its owner's trades counts as a player's. NPC buy orders are left out of the search
entirely by default: no cargo is sold to them, and they count towards none of the bid filters, the
`1` flag, or the spread and imbalance figures. `--include-npc-orders`, or *NPC buy orders* in the
display form (`v`), brings them back: they are then never left out by a bid filter, and count towards
the figures of the other bids. NPC sell orders are always bought from. Changing the setting searches
what is in memory and fetches nothing, and it is kept with the other settings, off where a saved file
lacks it. A re-check that finds a haul left out by it says so, as "NPC buy orders left out (v)", alone or
with the flag toggle and the bid filters; the figures it shows for the haul are those with them let in.
That the rule picks NPC orders outside The Forge, and that NPC buy orders stay available
to sell to, are **unverified**.

A displayed security rounds as the game shows it, so a system of 0.45 passes a floor of 0.5.

### Files

The program keeps its files in the platform's directories for an application named `eve_trader`.
`--verbose` prints them.

| | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Cache | `$XDG_CACHE_HOME/eve_trader`, or `~/.cache/eve_trader` | `~/Library/Caches/eve_trader` | `%LOCALAPPDATA%\eve_trader\cache` |
| Data | `$XDG_DATA_HOME/eve_trader`, or `~/.local/share/eve_trader` | `~/Library/Application Support/eve_trader` | `%LOCALAPPDATA%\eve_trader\data` |
| Configuration | `$XDG_CONFIG_HOME/eve_trader`, or `~/.config/eve_trader` | `~/Library/Application Support/eve_trader` | `%APPDATA%\eve_trader\config` |

The Linux paths were printed by the program. Those of macOS and Windows are read from the
`directories` crate that the program uses, and were not tried on those systems. On Linux an
`XDG_*_HOME` that is not an absolute path is ignored, and the default under the home directory is
used.

- The cache holds ESI's responses, one gzipped file per URL. A file that has not been rewritten for
  7 days is deleted at startup. `--cache-dir` moves the cache alone.
- The data directory holds `static_data.json`, what is kept of the static data; `station_names.json`,
  the names of stations as ESI gives them, kept for good; and `interest.json`, the items of
  interest. A damaged or older `interest.json` is replaced by the next scan, and one of a newer
  version is left as it is.
- The configuration directory holds `settings.json`, the view's settings, and `favorites.json`, the
  favorites, with the names of their stations as last known. A damaged `favorites.json` is not used
  and is overwritten by the next change of the favorites, and the view says so as it does for the
  settings; an entry in it that cannot be read is left out, and so is lost at the next write.
  `presets.json` holds the presets of the filter form, `{"presets": [{"name": ..., "fields":
  {"from": ..., "cargo": ..., "structures": false, ...}}]}`, in the order saved, each field named as
  its option is without the dashes, with the text as typed (`""` for an empty field) or, for
  `structures`, `true` or `false`. It is not read in the page. A damaged one is not used and is said,
  as for the favorites, and is overwritten by the next save or delete; an entry without a name, or
  that repeats one, is left out; a value of the wrong type is left out of its preset, which then
  keeps the form's value for that field, as a field it lacks does.

## How hauls are found

- A haul is one source station, one delivery station, and the mix of items that fills the hold within
  the limits: the hold's m³, the budget, the collateral, and the minimum profit and return. Volumes
  are packaged volumes.
- The extra costs, `--extra-cost` and `--extra-cost-per-jump` times the haul's jumps, are taken from
  the profit after the hold is filled: they are the same for any cargo between two places, so they
  change no choice of goods, only the figures and the order of the list. The minimum profit and
  return, the sort, and the profit per jump see the net figures.
- The hold is filled greedily, under several weightings of m³, cost, and sale value, and with each
  item alone, and the most profitable result is kept. It is never worse than the best single item,
  and it is not guaranteed to be the best mix.
- A buy order with a range can be filled at any NPC station within it, so every station that passes
  the destination's filter is a possible delivery place. A bid's minimum volume always applies.
- Routes are found from the static data's stargates, with the fewest jumps over systems that meet the
  route's security. A haul within one system counts as 1 jump. Zarzakh is never passed through.
- Hauls from the same source station that earn at least 80% of their profit from items sold at the
  same prices are one row, with the others listed as other delivery places.
- The search bounds what each source station can earn in each delivery system, and fills pairs
  from the highest bound down until none can beat the last listed haul. A test compares it with filling every pair.
- The sales tax is `0.075 x (1 - 0.11 x Accounting level)`. At Amarr VIII (Oris) - Emperor Family
  Academy it is half of that before 2027-05-10, by CCP's notes. There is no broker's fee, since no
  order is placed.

## Limitations

- Jumps are not time. Warp distances, align times, and docking are left out, and so is the way to the
  source, since the ship's position is not known.
- Only one pickup and one delivery: collecting from several stations on a route, and round trips, are
  not found.
- The extra costs are the same for every haul of a given length. They are not the hauler's real
  costs, which the program does not know: fuel, time, and risk differ by ship and by route, and the
  per-jump cost is not charged for the way back.
- Orders placed at the destination are not considered, only those already on the market.
- Wormholes, jump bridges, and jump drives are not used for routes.
- Player structures are left out unless `--structures` is given. Without a login their names, and
  whether one can dock there, are not known.
- The thresholds of the flags were chosen without data.
- Types that the static data does not publish, mostly expired boosters and placeholder blueprints,
  are left out, and their orders are counted.
- Data in one list can have different ages after `r` or `i`. A haul shows the age of the oldest orders
  it uses. A partial fetch does not find new items.
- A scan of every region uses several hundred MB of memory: from 376 MB for the scan alone to 680 MB
  with the search, as measured on 2026-11-30 and 2026-12-01. During `u` two scans are in memory at
  once, and its peak was about 1.05 GB on 2026-12-02.
- EVE has a daily downtime that starts at 11:00 UTC. In the one of 2026-12-02, ESI answered market
  requests with server errors (504). When ESI answers none of the first pages of a scan, `u`, `r`,
  `i`, `--report`, or `--interest`, and 2 of them have failed after their retries, the job stops,
  changes nothing, and says that ESI looks unavailable, naming the downtime from 11:00 to 11:30 UTC.
  At about 10 s an attempt, as ESI took in the downtime of 2026-12-02, that is about 75 s, by
  estimate. When ESI goes down partway through a job, every page that is left goes through its
  retries.

### Unverified

These are assumptions the results depend on that have not been checked in the game or against ESI.
`TODO.md` lists them with what is known so far.

- The sales tax at Accounting levels other than 5. Level 5 was checked in game. The others are from
  sources dated 2025, and are **unverified**.
- That an immediate sale in Exordium pays no "Safety tax". It is not modelled, and is **unverified**.
- The half tax at Amarr VIII (Oris) - Emperor Family Academy, its end on 2027-05-10, which is
  inferred from the release date, and that the half multiplies the tax of the Accounting level: all
  taken from CCP's text and **unverified**.
- That the tax of the delivery station applies when a bid placed elsewhere is filled there, and not
  that of the station where it was placed: **unverified**.
- That orders lasting over 90 days at a station whose owner lists their type are NPC orders, outside
  The Forge: **unverified**. It was checked in The Forge on 2026-12-08, where every order lasting 365
  days was in its owner's list, and a few by their issuer in game. Where a long-lived order is outside
  its owner's list the program takes it to be a player's. Whether NPC buy orders stay available to sell
  to is **unverified** in game; with `--include-npc-orders` the bid filters never leave them out.
- Whether a buy order's range in jumps counts a path through another region: **unverified**. The
  program counts the gate distance on the full stargate graph, limited to the order's region.
- Whether a ranged buy order placed in a structure can be filled from an NPC station: **unverified**.
- Whether an unpublished item with orders can be bought: **unverified**, and such items are left out.
- That the game imports lines whose names have letters outside ASCII or a no-break space:
  **unverified**. Lines with a tab, sent from a terminal outside tmux, were imported in game.
- That the game's search finds a station by a name with characters outside ASCII that `c` or `C`
  sends: **unverified**. It found the names sent from a terminal outside tmux, except names with a
  `(`, such as `Amarr VIII (Oris) - Emperor Family Academy`. Typing the start of such a name, up to
  before the `(`, finds the station among other matches.
- What `u`, `r`, `i`, and `--interest` cost against ESI in tokens: **unverified**. They were run live
  on 2026-12-02, when their tokens could only be inferred from the cache files. The sum of what ESI
  says each response cost, which the log and standard error now have, was tried only against a
  local stand-in for ESI. That day a listing of one type had one page each time, 25 of 116 listings
  of `r` were older than the region's book in memory, by up to 204 s, and `u` peaked at about
  1.05 GB.
- The pacing line of the progress view for a plan over the budget, and the error-limit line as it now
  stands, showing only what the order requests send: **unverified** in a live scan. The budget and
  refetch lines were seen live on 2026-12-02.
- What ESI answers during the daily downtime, beyond the 502 and 504 seen once on 2026-12-02, and
  whether those errors count toward ESI's error limit: **unverified**.
- The page in a browser, checked only in part: on 2026-12-06 the user reported, at a local `trunk
  serve` in release mode, that the page works and that a scan ran. Not reported, so **unverified**:
  every key in the help, `u` and `r`, a reload served from the cache with revalidation, the
  clipboard (`c`, `C`, and `e` then `c`), the station names (the one `POST`), the peak memory and
  the time of the default scan. The fallbacks of the page's stores (a private window, no Cache API)
  and the page's `select!` and `rt::JoinSet` that stop a job when ESI does not answer are by code
  only.
- What ESI's CORS rules allow a page: `X-User-Agent` passing the preflight and the page count being
  readable are inferred from that scan. That `If-None-Match` and `POST /universe/names/` pass their
  preflights, and that `Last-Modified`, `X-Ratelimit-Used`, and the error-limit headers can be read,
  are **unverified**. So is how ESI answers requests sent with the fetch cache mode `no-store`,
  whether a 304 still comes back for `If-None-Match`, and what it costs.
- The favorites: marking, the favorites in place of the list, `r` on a favorite the search did not
  cover, a favorite struck out after a search, and the favorites after a restart were seen in a
  terminal on 2026-12-08, and in the page they are tested against a stand-in for ESI only. That the
  page draws crossed-out text is by the code of its renderer (Ratzilla 0.3.1 and beamterm 1.0.0 set
  the strikethrough bit of the cell for the modifier), and has not been seen in a browser:
  **unverified**.
- The presets: `Ctrl-S`, `Ctrl-O`, saving, overwriting, loading, deleting, and `--preset` with an
  option over it were seen in one terminal on 2026-12-08; that other terminals pass `Ctrl-S` is
  **unverified**.
- The extra costs: the list, the cost column, the details, `--min-profit`, the re-check, and
  `--report` were seen in a terminal on 2026-12-08. A preset holding `--extra-cost` and
  `--extra-cost-per-jump` is tested against key events only: **unverified**.
- The deployed demo: the workflow's concurrency, its timeouts, and the deployment branch rule's
  refusal of another branch are from GitHub's documentation and **unverified**. That it builds and
  deploys from `master`, builds without deploying from another branch, and that the link at the
  start of this file opens the page were seen on 2026-12-06. The action pins and the binaryen
  checksum were checked on 2026-12-06 (*The page*).

## ESI use

The program reads the public, unauthenticated market routes of ESI, CCP's API for EVE Online, at
`https://esi.evetech.net`. Its documentation is at
<https://developers.eveonline.com/docs/services/esi/overview/>.

- **Whole regions.** A scan downloads the market orders of whole regions,
  `GET /markets/{region_id}/orders/` with `order_type=sell` where goods can be bought and `buy` where
  they can be sold, page by page. It reads every first page before the rest, so the number of pages
  and the most tokens it can cost are known before the rest is fetched. Pages are fetched in parallel,
  up to `--max-inflight` at once. When a region's pages come from different snapshots of ESI, those
  that differ are fetched again once and the orders are deduplicated by ID. A region with a page that
  failed is reported as incomplete.
- **Listings by type.** `r`, `i`, and `--interest` ask for single items, the same route with
  `type_id`, in the regions where they are bought and sold. `i` and `--interest` fetch a region whole
  where its pages are known and fewer than the listings it would take, counting a listing as one
  page. A listing that failed, comes from mixed snapshots, is older than what is in memory, or has no
  age replaces nothing.
- **Other requests.** CCP's average prices, `GET /markets/prices/`, one request for all items, for the
  flags; and station names, `POST /universe/names/`, which are kept on disk for good.
- **Token budget.** ESI limits requests by tokens per rate-limit group and window, counted per address
  for routes without a login, as its
  [rate-limiting documentation](https://developers.eveonline.com/docs/services/esi/rate-limiting/)
  describes. Any other program at the same address draws on the same budget. The program reads the
  budget from the `X-Ratelimit-*` headers, shows what is left during a scan, and says when a scan
  needs more than is left. Once under a tenth of a group's budget is left, its requests are spaced
  out at the window's rate. A scan is planned at 2 tokens a page: a response with a body costs 2 and
  one that has not changed costs 1. On 2026-11-30 ESI gave its `market-order` group 12,000 tokens per
  15 minutes, and a scan of every region with every security filter open fetched 1,617 pages for
  3,255 tokens. The program sums `X-Ratelimit-Used`, which ESI gives as the tokens a response cost,
  over the order requests of each scan, `r`, and `i`, and writes the total to the log, and to
  standard error for `--report` and `--interest`.
- **Errors.** A 429 holds every request for the time ESI gives. ESI's older error limit was seen only
  on the average prices, not on the order requests, whose rate-limit headers exclude it by ESI's
  documentation. When it says no errors are left, every request is held until it resets. So, by
  inference from those, only the request for the average prices, which a scan makes after its books,
  can start that hold. The progress view shows the error limit of the order requests alone, and
  says when they send none. Dropped connections and server errors are retried up to 5 times, with a
  growing wait, and the request keeps its place among those in flight while it waits. When 2 of a
  job's first pages have failed so, before any was answered, the job stops: ESI looks unavailable,
  as in its daily downtime. A 404 ends a region's pages from page 2 on, and on page 1 is an error.
- **Caching.** Every GET response is kept on disk with its `ETag`, `Last-Modified`, page count, and
  expiry. A response that is still current answers without asking ESI, unless `--expire` is given,
  and `--cache-minutes` extends that past the expiry. An expired one is revalidated with
  `If-None-Match`, so an unchanged page comes back as a 304. The filter form and `--report` take
  current responses from the cache; `u`, `r`, and `i` ask ESI about every page and listing.
- **User-Agent.** Requests to ESI and the static data download send
  `eve_trader/<version> (+https://github.com/colsen665/eve_trader)`, such as
  `eve_trader/0.1.0 (+https://github.com/colsen665/eve_trader)`: the program, its version, and the
  repository, as the contact ESI asks clients for, and nothing about a person (ADR 0017). The page
  sends it as `X-User-Agent`, since a browser does not let a page set
  `User-Agent` (ADR 0027); that ESI's CORS preflight allows that header is
  **unverified**, and listed in `TODO.md` under *To verify against ESI*.
- **Static data.** The export is downloaded from CCP at
  <https://developers.eveonline.com/static-data/eve-online-static-data-latest-jsonl.zip>, over HTTPS
  only, redirects included. The download gives up when no connection is made in 30 s or when nothing
  arrives for 60 s; with no limit on its total time, a slow link still finishes it. It refuses an
  archive over 512 MiB, by its `Content-Length` or as it arrives, a file in it over 1 GiB unpacked,
  and a line over 16 MiB, and the error says which was over its limit. CCP gives the archive as
  about 100 MB, and its largest file was about 156 MB unpacked; no line length was measured.

## Licence

MIT or Apache-2.0, at your option. See `LICENSE-MIT` and `LICENSE-APACHE`.

## EVE Online

© 2014 CCP hf. All rights reserved. "EVE", "EVE Online", "CCP", and all related logos and images
are trademarks or registered trademarks of CCP hf.

eve_trader is not made by, affiliated with, or endorsed by CCP hf.
