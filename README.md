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
number), and the items with their packaged volumes and, for ships, T3 cruisers, and rigs, their kind
([ADR 0030](docs/decisions/0030-contracts-as-a-source.md)). The search reads the corporations' trades to
tell NPC orders from players' ([ADR 0029](docs/decisions/0029-npc-buy-orders-left-out.md)).
`--update-static` downloads it again.
Nothing updates it otherwise, so an item newer than the kept copy is counted as unlisted and left
out until then. A kept file from a build with another layout is not read, so the first start of a
build that keeps the corporations' trades or the kinds downloads the export again, by itself, at its
next start.

The static data can also be extracted without running the program:

```sh
cargo run --release --example extract_static_data -- <out-dir>
```

It downloads the same export and writes only `static_data.json`, the file described under Files, as
plain JSON into `<out-dir>`, then prints its path and size. The page (below) fetches that file and
builds the static data from its text; compression is left to the server that serves it. The file
was 2,565,585 bytes on 2026-12-06. With the station owners and the trades it was 2,712,775 bytes on
2026-12-08, 427,752 gzipped at level 9, and with the kinds of ships and rigs 2,738,388 bytes on
2026-12-09.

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

The five actions are pinned by commit, each checked on 2026-12-06 against the tag it names, or for
`dtolnay/rust-toolchain` the head of its `stable` branch (ADR 0027), and the binaryen tarball matched
the workflow's SHA-256 that day. On 2026-12-06 the workflow built and deployed the page from
`master`, and a run on another branch built it without deploying.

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
the next frame. A page that is not a secure context has no clipboard, and says so. What of the page
has been checked in a browser, and what has not, is under *Unverified*.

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
return, the least return of each unit carried, the Accounting level, whether player structures take
part, whether the market's sell orders are a source (*Market*, on by default), whether public
contracts are, whether the logged-in characters' assets are (*Assets*, off by default, not in the
WASM build, which has no login), and how many contracts a scan asks the items of. Beside each
field is what it takes or, in red, what is wrong with it; under the form are a note that belongs to
no field and the focused field's hint or mistake in full, after an empty row. Where the fields and
these notes do not fit, as the 20 fields do not at 80x24, with or without a note (the 19 did
not either, the 18 did without one, before *Market*), the fields
scroll with the focused one always in view, the notes stay at the bottom, and a dim line at the
top or the bottom of the fields says how many are hidden ("↑ 2 more", "↓ 3 more"). Nothing
scrolls at 120x40. Enter scans, and the list of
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
per-jump extra on lines of their own. A haul filled again to meet `--min-roi` says the least return
of each unit it was found with, as "Min item ROI raised to 4.51% to meet min ROI"; the report says
the same.

A haul that buys a contract (`--contracts`, ADR 0030) lists it in the details after the market
goods, with its number, its price, its title, its issuer, and when it expires, then two volumes:
what pays, the smallest volume of its items, taken in order of sale value per m³, whose sale after
tax pays the price and the minimum profit, and the least return of `--min-item-roi` on the price
where it is set, or the one the haul was filled again under (the line then says "the minimums"),
and the total of all its items. Then follow its items in
that order, with the units in the contract and the units carried, what the carried ones sell for,
and their volume. An item needed for the volume that pays is green, one carried beyond it is cyan,
and one left at the source, for lack of room or because no buy order takes it, is dimmed, such as an
abyssal module or a blueprint copy, which count at 0. The last column says it in words too: `needed`,
`carried`, or, for an item none of which is carried, why: `no buy order` where no usable buy order
takes it (the bid filters of `v` included), `no room` where buy orders take it but the hold was full,
`blueprint copy`, and `rig, taken as fitted: lost when repackaged` (below). An item of which only some units are
carried stays `needed` or `carried`, and its units and carried columns show the rest. An amount that
is nothing reads 0, never -0. ESI does not say whether a contract's ship is assembled or its rig
fitted (its items had no `is_singleton` in the contract observed on 2026-12-09), so every ship has
`(may be assembled: repackage at the source)` after its name. It is counted at its packaged
volume, which is smaller than the room it takes assembled, and an undamaged, unfitted ship can be
repackaged in a station.
The mark is for ships only, since only their packaged volume differs. A rig record of quantity 1
in a contract that also holds a ship that is not a T3 cruiser is taken as fitted to it, which is a
guess, and as destroyed when the ship is repackaged, so it counts at 0 and is left behind as `rig,
taken as fitted: lost when repackaged`, and the contract has to pay without it. A T3 cruiser (group
Strategic Cruiser) does not lose its rigs, so a rig beside only T3 cruisers, or with no ship, or in
a record of more than 1, keeps its value. These game rules, and that a fitted rig shows as a record
of quantity 1, are **unverified** (below). The
issuer is shown by its ID: the program has no lookup of character names, which would be a request
for each one. A title is text from ESI, shown with its control characters replaced, and so are the
characters that reorder the text around them (the left-to-right and right-to-left marks,
embeddings, overrides, and isolates, and the Arabic letter mark); it is wrapped by the columns its
characters take, so a title in Chinese or Japanese does not push the issuer and expiry out of the
pane. A deal of only contracts has nothing to copy: `e` says so and opens no window. After a
re-check, the details list the contracts that changed, as they do the items.

A haul that carries a character's assets (`--assets`, *Assets*, ADR 0037) lists them in the details
after the market goods, under a line that names the character and says what the assets count as
costing, the best bid at the source after tax, which is not paid, and what they sell for and earn.
Then each type has a row: its units, its cost at the source and what it sells for, its profit and
volume, and its flags. Where the character holds more of the type at the source than the haul
carries, the units read "3 of 1,200". After a re-check, the details list the types of assets that
changed, are gone, or are new, as they do the items; a re-check that could not read the
character's assets again says so, and the haul keeps what the scan read, also where only some of
the pages arrived. A deal of only assets has
nothing to copy: `e` says so and opens no window, and with market goods `e` and `c` leave the
assets out of the lines and say how many were left out.

Keys of the list, which `?` also shows:

| Key | What it does |
| --- | --- |
| `f` | The filter form: what is fetched and carried. With the same places, securities, jumps, and structures it searches what is in memory, and otherwise it scans |
| `v` | The display form: the bid filters, whether NPC buy orders take part, and how many hauls are listed. It searches what is in memory, and fetches only the destination's sell orders when a filter compares with them |
| `Space` | The menu: a letter goes down one level of a tree, `Space` opens the level reached as a whole, `Tab` and `Backspace` go up one level, and `/` searches it (*The space menu*). `Esc` leaves it |
| `u` | Scan again with the settings on screen, asking ESI about every page |
| `a` | With `--contracts`, add the contracts the fetch between scans has found since the scan on screen, the count in the line above the list, to that scan's data, and search again in memory with the settings on screen, asking ESI for nothing. With none found it says so and changes nothing. A re-check, `i`, and `r` on a favorite refuse it, and a scan takes no keys. Not in the page, which has no fetch between scans |
| `r` | Re-check the selected haul: fetch only its items, and show what changed. For a haul with a character's assets it also reads that character's assets again, which ESI serves from a cache of about an hour (observed on 2026-12-11), so an earlier re-check finds what the scan did |
| `b` | Both ways: sets From to the selected haul's destination system and then its source system, and To to the source and then the destination, by name, and scans from the cache, or searches what is in memory where the places are those in memory, as `f` does. `b` again, while From and To are still what it set, puts the earlier ones back, with no haul selected too |
| `m` | Mark the selected haul's two stations as a favorite, or take the mark off. It works while a re-check, `i`, or a search in memory runs, since it only changes the favorites |
| `M` | The favorites in place of the list, and back to the list |
| `g` | Set the autopilot's waypoints for a character logged in with `--login` (*Waypoints*). In the list: the selected haul's source station with the other waypoints cleared, then its destination. In the favorites: every favorite's source and destination in their order. It opens the character dialog first, which lists each character with its jumps to the first waypoint and whether it is in game. Without a login it says how to log in. `Esc` stops it. Not in the page |
| `i` | Fetch only the items of interest of the hold, by item or by whole region where that costs fewer tokens, and search again in memory |
| `e` | The selected haul's items as lines to import into the game's multibuy window, those of its market goods and not of a contract or of a character's assets. There, `c` sends them to the clipboard |
| `c`, `C` | Send the selected haul's source station name to the clipboard, and with `C` its destination station name |
| `Esc` | Stop a scan, a re-check, `i`, or `r` on a favorite. It also stops `g` between two of its requests |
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

#### The space menu

In the list and in the favorites, `Space` starts a menu in the style of vim's leader key. A popup
lists the keys of the level reached and what each opens. A letter goes down one level, `Space` opens
the level reached as a whole, and a letter with nothing below it opens what it names at once. `Esc`
leaves the menu with nothing changed, `Tab` and `Backspace` go up one level and at the top level
close the menu, and a key that is not in the level is said in the popup, which stays; there is no
timeout. In a text field of a form, `Space` is typed, so the menu starts from
the lists only. `f` and `v` keep working. In the favorites the menu opens its whole forms over the list,
as `f` and `v` do; a dialog for one field or group is drawn over the favorites, and Enter searches
and shows the deals' list. While a scan or fetch runs it says so, as they do.

| Keys after `Space` | Opens |
| --- | --- |
| `f` then `Space` | the filters form, whole |
| `f f` `p` / `s` | from: place, security |
| `f t` `p` / `s` | to: place, security |
| `f w` `s` / `j` | way, the route: security, max jumps |
| `f h` `v` / `b` / `c` | hold: volume (Cargo m3), budget, collateral |
| `f c` `f` / `j` / `a` | costs: fixed, per jump, accounting |
| `f p` | min profit, of a deal |
| `f r` `d` / `i` | ROI: of the deal, of an item |
| `f s` `s` / `m` / `c` / `a` / `n` | sources: structures, market, contracts, assets, contract count; the WASM build has no `a`, as it has no login |
| `v` then `Space` | the bids dialog, whole |
| `v b` `s` / `m` / `n` | bids: skip, min bids, NPC buy orders |
| `v m` `v` / `s` / `i` | market: min volume, max spread, min imbalance |
| `v d` | depth, the deals to list |
| `p o` | presets: open, as `Ctrl-O` in the filters form |
| `p s` | presets: store, as `Ctrl-S` in the filters form |
| `/` | search the actions of the tree (below) |

A letter that names one field opens a dialog over the list with that field alone, its note, and its
current value; `Tab` there discards the value and goes back to the menu level the field was chosen
from, or to the search with its query and selection; a group followed by `Space` opens a dialog
with the group's fields only, which `Tab` moves between. The dialogs are the form's own editor
limited to those fields, so `Enter` applies the value and searches again as the filters form or the
bids dialog does, a value that does not read is said at its field and the dialog stays open, `Esc` discards the change, and a field that is on or
off (structures, market, contracts, assets, NPC buy orders) is turned by `Space` as in its form. `Ctrl-S` and `Ctrl-O`
do nothing in a dialog; the whole-level `Space` at `f` and `v` still opens the full form. The footer
of a dialog names its keys. The WASM build has the same dialogs. `p o` and `p s` open the filters form and
then do what `Ctrl-O` and `Ctrl-S` do there, so `p o` with no preset saved says so over the open form. The WASM build has no presets,
so its menu has no `p` and its search lists no preset. The footers of the list and of the favorites name the menu as `spc menu`; to keep them
within 80 columns they no longer list `q quit` (the help does) and write `chk` for `check`. A browser passes
`Space` to the WASM build and does not scroll it (checked by the user on 2026-12-10).

`/` at the top level searches the tree. A query line is shown with, below it, every action of the
tree as its whole path from the top, as `spc f filters > r ROI > i item`, that the query matches,
updated at each key. The query is split at spaces into parts that must come in that order, each
anywhere in the path and with case ignored: `ro item` finds the item's ROI, `way` finds both actions
under `w way`, and `way jumps` finds max jumps alone. A space matches any text, and no other
wildcard exists (`*` is a plain character). `Up` and `Down` select an entry and `Enter` opens it as
its letters would; `Backspace` edits the query and on an empty one goes back to the top level, as
`Tab` does; `Esc` leaves the menu. The entries are the actions (the fields, `p o`, `p s`), not the
groups or the whole forms.

In a form, `Tab`, `Shift-Tab`, `Up`, and `Down` move between the fields, space turns a flag such as
*Structures* on or off, `Enter` runs, `Ctrl-U` clears a field, and `Esc` closes the form, or quits
from the first one. In the help, the warnings, and the order
window, `Up`, `Down`, `j`, `k`, `PgUp`, and `PgDn` scroll, `c` sends the lines of the order window,
and any other key closes it.

In the filter form, `Ctrl-S` and `Ctrl-O` keep and load presets: the form's 19 fields, as they are
typed with the empty ones too, under a name. The display form's fields are not part of a preset, and
loading one leaves them as they are. `Ctrl-S` asks for a name, up to 40 characters, and saves; if a
preset of that name is saved, it asks whether to overwrite it, `y` does and `n` or `Esc` keeps the
old one. An overwritten preset stays in its place. `Ctrl-O` lists the presets in the order they were
saved: `Up`, `Down`, `j`, `k`, `PgUp`, `PgDn`, `Home`, and `End` move, `Enter` types the selected
one into the form, `d` deletes it at once, and `Esc` closes the list. A loaded preset is run as the
form is, with `Enter`, and a value in it that does not hold, such as a place that is not known, is
then shown at its field as a mistake is. A preset saved before a field was added lacks it, and the
field keeps what it held; loading such a preset shows the label of each field it lacks in red, with
a note under the form that names them as kept as they were and says `Ctrl-S` saves them into it.
They are not mistakes, and the form is run as before. A field's mark goes when it is typed in or
toggled, and all of them and the note go when the form is run without mistakes (they stay when
it finds some), when a preset is saved, and when another is loaded, which marks its own. The presets are in `presets.json` (see *Files*), and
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
`/`, `n`, `N`, and the keys that move; `g` sets all the favorites as waypoints, not the selected one alone
(*Waypoints*). `m` and `d` remove the selected favorite, its row going with
it, and `K` and `J` move it up and down; each change is kept at once. `Enter` selects the favorite's
haul in the list and goes back to it, where the list has one between the two stations, and
otherwise says so. `f`, `v`, `u`, `s`, `S`, `F`, `b`, `i`, and `a` where the view offers it go back
to the list and do there what they do. `Esc` stops a fetch, as in the list, and otherwise does nothing; `?`, `w`, and `q` are as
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
A scan with `--assets` (or *Assets*) logs one line of what it read of the characters' assets, such
as "Assets: read for 1 of 2 characters, 650 units at 2 places at the sources", with a count of
the units kept elsewhere, those at structures that were left out, and the regions whose buy orders
were fetched to value them where there are any, and a line "warning: ..." for each character
skipped, each failed read, and no character being logged in. The scan screen shows the first line
as *Assets* and each warning under it in red once the assets are read, and the warnings are among
those that `w` shows and the line above the list counts.
A scan with `--contracts` also logs what it did with them: the pages listed, the item exchanges
listed and kept by the rules, those whose items were known, those asked for with how many were gone
or failed, and how many were left for later scans, and the scan screen shows the item requests as
they are answered. Failed contract pages, and item requests that stopped because ESI did not
answer, are among the warnings. Between scans the view fetches the items that are left (see *How
hauls are found*) and shows how that stands in a line above the list; the log has a line only when
the fetch reads the listing, holds for ESI's error limit, has nothing left, or stops. The line
starts with how many contracts the fetch has found since the scan on screen, with items, not gone,
and not in that scan's data, and offers `a` to add them, so that a narrow terminal cuts the counts
after it: `Contract items: 12 found since the scan, a to add; 1,200 left, 40 asked for, 1 gone, 0
failed`. With none found the line leaves the count out. The list changes only when `a` is pressed,
and a new scan starts the count again, since it includes what was known.

Flags in the list: `P` a bid above 3 times CCP's average price, `1` a single buy order in the region,
`N` a buy order under an hour old, and `S` a player structure. Flags mark orders that may be bait;
they do not hide them unless `F` or `--hide-flagged` is used. A haul that buys a public contract
also has `C` after them, and its whole row is purple (magenta in the terminal's palette), in the
terminal and in the page. `C` marks and does not warn: it is not a flag of that kind, so `F` and
`--hide-flagged` leave the haul in. A haul that carries a character's assets has `A` after the
flags and after `C`, which marks and does not warn either, and its row is cyan where nothing else
colours it (purple, for a contract, wins where it has both, ADR 0037). A row already
coloured for another reason (gone, no longer meeting a minimum or the filters, or a favorite no
longer found) keeps that colour, and the selected row is shown reversed, so a selected contract
haul is a purple bar. The flags column is as wide as its letters, six at most (`P1NSCA`).

The order window of `e` has a line per item: its name, a tab, and the units. Beside each line on
screen is the price to buy up to, which is not sent: the game ignores pasted prices, so the prices
are compared by hand in the multibuy window before buying. `c` sends the lines with the terminal's
clipboard sequence (OSC 52). Whether the terminal passes it on cannot be seen by the program. In
tmux it needs `set -s set-clipboard on`.

A haul with a contract has its items in the details and not in the order window: the game's
multibuy window cannot buy a contract. The window says that a contract is left out, and `c` sends
the market goods' lines only and says so again.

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

With `--contracts`, a haul that buys a contract lists it under its items, with the same figures and
items as the view's details. The scan's counts of contracts are on standard error, and `--interest`
and `--scan-stats` fetch none.

With `--assets`, a haul that carries a character's assets lists them under its items, after a line
naming the character and what they count as costing: each type with the units carried, the units
the character holds at the source, the cost of a unit there (the best bid after tax, 0 with none),
the price to sell down to, the profit, and the m3. The units read "3 of 1,200" where the character
holds more of the type than is carried, and are the units carried alone where it holds no more.
Standard error says how many characters' assets
were read and how many units at the sources, a warning for each character skipped or whose assets
failed, or that no character is logged in, and the tokens the asset requests spent by ESI's
count.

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

### Login

```sh
eve_trader --login
eve_trader --list
eve_trader --logout N
eve_trader --logout all
```

The program logs in to EVE's SSO to set the autopilot's waypoints, which `g` in the terminal view
does (*Waypoints*), and to read the characters' assets; the WASM build has no login. It asks for
four scopes, with OAuth 2.0's authorization code flow and PKCE, so it holds no secret
([ADR 0032](docs/decisions/0032-eve-login-and-waypoints.md)): `esi-ui.write_waypoint.v1` to set
waypoints, `esi-location.read_location.v1` and `esi-location.read_online.v1` to read where a
character is and whether it is in game, for the character dialog, and `esi-assets.read_assets.v1`
to read a character's assets ([ADR 0037](docs/decisions/0037-assets-and-a-choice-of-sources.md)).
A scan with `--assets` uses them (*Options*); `examples/count_assets.rs` reads them, to measure
what ESI answers. Several characters can be logged in at once.

It needs an application registered on EVE's developer site,
<https://developers.eveonline.com/>, by the user, with those four scopes and the callback
`http://localhost:PORT/callback`, where `PORT` is a free port of your choice, written exactly so. Its client ID and that port go in `sso.json` in the configuration directory (*Files*):

```json
{"client_id": "the application's client ID", "port": 8642}
```

The file is not part of the repository, so a build from the published code needs an application of
its own. Without it, or with a value it cannot use, `--login` says where it looked and how to write
it, exits with an error, and writes nothing.

`--login` prints the address of EVE's login page for the application and waits up to 5 minutes for
the browser to come back to the callback. It does not open a browser itself. The callback is
answered at the port of `sso.json` on `127.0.0.1` and `::1`, the two addresses `localhost` can be
taken to, and on no other; a host without IPv6 listens on `127.0.0.1` alone, and `::1` taken by
another program is an error, as `127.0.0.1` is. A browser on another machine reaches it only
through a forwarded port, such as one of `ssh -L`.

Only a request for `/callback`, naming one of those addresses or `localhost` at the port as its
host, and carrying the `state` of the printed address, is the login's callback. Any other request
is answered with an error, said on standard error, and the login goes on waiting; after 32
requests it ends. A request that has not arrived whole in 10 seconds is answered so too, and holds
up no other. The callback ends the login: one with an `error`, or without a code, is refused and
nothing is saved. Otherwise the code is exchanged for tokens, at the token endpoint alone and over
HTTPS only, with no redirect followed, and the refresh token is kept in `login.json` in the data
directory with those of the other characters, created readable and writable by the user alone:
mode 0600, set as the file is created,
on Linux and other Unix systems; on Windows it has the permissions of the data directory, which was
not tried. The access token is held in memory only, and refreshed when it is within a minute of
its expiry; a lifetime under a minute or over a day is taken as the nearer of the two. A refresh
that EVE refuses with OAuth's `invalid_grant` or `invalid_token` is sent once more after about 2
seconds, unless the answer was a 429 or had `Retry-After`. Once the program quits, the pause ends
and no second request starts; one already being sent ends within its 30 seconds, inside the 31 of
the wait at the end. A refresh token refused for good is not sent again in that run: later uses
get the refusal at once. A login's code is never sent again (*Waypoints* says what each refusal
says). The expiry and `Retry-After` count from when the answer came. A new
refresh token that a refresh hands out replaces, in `login.json`, only the entry that still holds
the one it replaced, so a character logged out or logged in again meanwhile keeps what the file
says. A new refresh token that could not be saved is tried again at the login's next use and as
the program quits; the try at the next use does not wait for another program's lock. Quitting the
view stops the character dialog's checks and the waypoints being set, starts no refresh, waits for
one in flight, and saves what was not saved, all within 31 seconds and until Ctrl-C, so that a new
refresh token is saved; after half a second it says so on standard error. It also says there a
token that still could not be saved, and, where it ended before all was saved, that a new token
may be lost and that `--login` logs the character in again if its next use fails. The
character's name, from the access token, has its control characters replaced and is cut to 64
characters before it is shown. An answer of the token endpoint over 64 KiB is refused. The browser
is answered in plain text with the outcome.

Each `--login` logs in one more character and keeps the others. A character logged in again
replaces its own entry, which keeps its number. The single login that `login.json` held before
several characters could be logged in is read as character 1, and is written in the new form at
the next change. A damaged `login.json` is said by the kind of fault and where, never its text;
the next `--login` replaces it, with the new character alone, and `--logout all` deletes it;
`--list` says both. A character logged in before the two
location scopes were asked for has a token without them, and logs in again to grant them.

So it is with the assets scope: every character logged in before the program asked for it lacks
it, and needs a new `--login` once the scope is added to the application on EVE's developer site;
the waypoints and the character dialog work with such a login as before. Each login keeps in
`login.json` the scopes its access token names, from the token's `scp` claim (recalled, not
checked), and a refresh that hands out a new refresh token keeps those of the new access token. A
login that names no scopes, as every one kept before, is taken to lack the assets scope. `--login`
says when the new login lacks it. A scan with `--assets` skips such a character with a warning
in that wording, and reads the others.

`--list` prints each character logged in, a line each with its number and its name; the number is
its place in the order of login, from 1. A character whose login lacks the assets scope has
`(without the scope esi-assets.read_assets.v1: --login with the character again grants it, once
the application on EVE's developer site has the scope)` after its name, the wording `--login` and
the error for such a login use too. A `scopes` in `login.json` that is not a list of texts reads
as none, so a damaged value loses no login. With none it says how to log in.

`--logout N` logs out the character with the number `N` in that list, and only it, and says which;
the numbers of those after it go down by one. With the last one it deletes `login.json`. A number
not in the list is refused and changes nothing, and `--logout` without a number says that `--list`
gives them. Where `login.json` is damaged, `--logout N` names the file, says that `--logout all`
deletes it, and changes nothing. `--logout all` logs out every character: it deletes `login.json`
whatever it holds. Each logout also deletes the temporary files that stopped writes of
`login.json` left, which may hold a login; a directory of such a name is left, and a link is
deleted as a link. Where one cannot be deleted, the logout is done and the error names the file,
with status 1. Neither revokes the login at EVE.

Each takes no other option but `--verbose`, and they are not given together. `--login` and `--logout` were run against EVE's SSO on 2026-12-10; what is
listed under *Unverified* was not.

#### Waypoints

`g` in the terminal view sets a character's autopilot waypoints from the haul selected in the
list, or from the favorites where they are shown ([ADR
0032](docs/decisions/0032-eve-login-and-waypoints.md)). It needs a login of `--login`, and the
view does not log in itself: run `eve_trader --login` in another terminal, then press `g` again.
Without `sso.json` or a character in `login.json` it says so in one line and changes nothing else.

`g` opens the character dialog, which lists every character logged in, read from `login.json` each
time it opens, with its number and name and:

- its jumps from the system it is in to the first waypoint's system (the haul's source, or in the
  favorites the first favorite's source), by the shortest route and through systems of 0.5 and
  above only (`0.5..`, as `--route-security` writes it). They are counted from the static data on
  this machine, as the search counts its routes, with Zarzakh never passed through; `none` where
  there is no such route;
- whether it is in game, as ESI says. A character that ESI says is not in game is dimmed.

Where something cannot be read, the dialog shows `?` and a short reason under the character, such
as a login that could not be reached or a token without the location scopes; the log (`w`) has the
rest. Each character's location and status are asked once the dialog opens, one request each, off
the view's own thread, through its own login. The answers are kept in memory only, not in the
cache.

- Up and Down select a character.
- `g` or Enter on a character in game, or one whose status could not be read, sets the route for it
  and closes the dialog.
- `g` or Enter on a dimmed character asks ESI again whether it is in game. Where ESI still says it
  is not, the view says so, with the time ESI's answer stops being current (from its `Expires`),
  and whether the answer is still the one it gave before; where it now says it is, the character is
  no longer dimmed, and `g` sets the route.
- `G` sets the route for the selected character whatever ESI says of it, for when ESI's status lags,
  and the dialog stays open.
- `Esc` closes the dialog and sends nothing; while waypoints are being set, it stops them too.

A character that leaves the game between the check and `g` gets a route that the game does not set,
since ESI answers a waypoint with success either way (seen on 2026-12-10); accepted by the user.

- In the list, a request sets the haul's source station with the character's other waypoints
  cleared, and a second adds its destination station at the end.
- In the favorites, every favorite's source and then destination, in the favorites' order, are
  added in turn, the first with the other waypoints cleared. A station that is the same as the one
  directly before it, such as a favorite's destination that is the next one's source, is left out.
- The requests go one at a time. One that is refused or fails stops the rest, and the view says
  which station and why (ESI's status, or the failure), with how many were set before it. The
  waypoints already set stay set; the next `g` starts over by clearing them. `Esc` stops the rest and
  drops the request in flight, which ESI may or may not have taken.
- A waypoint request is not sent again when its answer may have been lost, since it may have been
  acted on and would be added twice (chosen by the user on 2026-12-10). A timeout, a dropped
  connection, a body cut off, or a server error (5xx) stops the rest, and the view says the last
  station may or may not be set. A request that ESI refused before acting, with a 420 or a 429, is
  sent again after the hold, as any request is; any other 4xx is a refusal and stops the rest.
- Each request that was answered is in the log (`w`), with the HTTP status of its answer, such as
  `Waypoint set: Jita IV - Moon 4 - Caldari Navy Assembly Plant (204)`, so that the answers for a
  character in game and one not in game can be compared. The access token is not. Seen on
  2026-12-11: both are answered with 204, so the status does not tell them apart.
- A saved login that EVE refuses to refresh with `invalid_grant` or `invalid_token`, twice as
  above, or that cannot be read, says to log in again with `--login`, and no waypoint request is
  sent. Only these ask for a new login (chosen by the user on 2026-12-10). A refusal of the
  application, `invalid_client` or `unauthorized_client`, says that EVE refused the client ID in
  `sso.json`. A refused request, `invalid_request` or `invalid_scope`, is a fault that lasts: it
  says "EVE's login refused the request (code), w has the log", and for `invalid_scope` the log
  adds that `--login` with the character logs it in with the needed permissions (chosen by the
  user on 2026-12-10). Any other client error of EVE's login, such as a rate limit (429), a
  timeout (408), a 403 without an OAuth answer, or `temporarily_unavailable`, says that EVE's login
  did not answer now, with the status, that `g` tries again, and, where the answer had a
  `Retry-After` of at most a day, the time after which to try, with its date where that is not
  today; the dialog says the same under each character. A longer `Retry-After`, or one that
  cannot be read, is taken as none. A refresh that gets no answer
  from the SSO, or one that is not understood, says so and points to the log (`w`) for the rest;
  none of these asks for a new login, since a new login would not mend it.

The request is `POST /ui/autopilot/waypoint/` with `add_to_beginning`, `clear_other_waypoints`, and
`destination_id` in the query and the access token as a bearer token. That the route takes the
scope `esi-ui.write_waypoint.v1` and a station as destination, and that waypoints reach the game
client, were checked in game by the user on 2026-12-10. That it answers exactly 204 with no body, the
other parameters as recalled from ESI's documentation are **unverified** (*Unverified*). With the
character not in game, ESI answers with success and the game sets nothing, so the view says the
waypoints were set (seen on 2026-12-10). The answer is 204 for a character in game and for one not
in game alike (seen in the log on 2026-12-11).

The dialog's requests are `GET /characters/{character_id}/location/`, answered with
`solar_system_id` and, where the character is docked, `station_id` or `structure_id`, and
`GET /characters/{character_id}/online/`, answered with `online`, each with the character's access
token as a bearer token. A request with an access token, these and the waypoint's, goes over HTTPS
only and follows no redirect: a redirect is an error. Both are asked at once. These routes, their
scopes, their answers, and how long ESI keeps them (about 5 seconds for the location and 60 for
the status) are recalled from ESI's documentation and **unverified** (*Unverified*).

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
| `--no-market` | Leave the market's sell orders out of the sources, so that goods come from contracts only, with `--contracts`, or from the characters' assets, with `--assets`. The buy orders are fetched and used as before, since goods are sold to them. With `--no-market` and neither `--contracts` nor `--assets`, a scan sends no request: the view refuses it on the form and `--report` stops, each saying that no source is on (exit status 1). On by default; the view's *Market* checkbox is its opposite and is kept as `market`. Used by the view and `--report`; `--scan-stats` warns that it does not apply |
| `--contracts` | Buy public item-exchange contracts at the sources too, asking ESI for the items of at most `--contract-scan-count` a scan. Off by default, since a first scan of a hub region needs many requests. Used by the view and `--report`, not by `--interest` or `--scan-stats`. The view also asks for the items that are left between scans, which `--report` does not |
| `--contract-scan-count N` | With `--contracts`, how many contracts a scan asks the items of, newest first: a whole number from 1 to 50000, and 500 by default. 0, a larger number, and anything that is not a whole number are refused, by the flag and by the form's *Contract count* field alike. It caps a scan, not the fetch between scans. Without `--contracts` it changes nothing |
| `--assets` | Haul the items in the hangars of the characters logged in too (ADR 0037): those in a station's item hangar and in a container there, not ships, their cargo, or fitted modules. At a scan, the assets of every character whose login holds the scope `esi-assets.read_assets.v1` are read, one request per page; a character whose login lacks it is skipped with a warning that `--login` with it again grants it, a failed refresh or read of one character is said and the others are read, and with no character logged in the scan says so and goes on without assets. An asset counts as costing what the best bid at its own station pays after the sales tax there, of the bids the search would sell to, and 0 with none; it is not paid, so it spends nothing of `--budget`, and it counts in the cost, the return, `--min-item-roi` and the collateral. A deal carries the assets of one character, with market goods and contracts, beside the deal without assets. Assets at a structure count only with `--structures` and where the scan holds an order there. Off by default. Used by the view and `--report`, not by `--interest` or `--scan-stats`; the view takes it from the command line and keeps it as `assets` in `settings.json`, and has the *Assets* checkbox on the filters form, just after *Contracts*, `a` in the space menu's *sources* level, and a place in presets, which mark a preset without it. The WASM build has no login and reads no assets, and no checkbox |
| `--cargo M3` | The hold's size, such as `60k` |
| `--budget ISK` | The most the goods may cost, such as `2B`. No limit by default |
| `--collateral ISK` | The most the goods may sell for, before tax. No limit by default |
| `--extra-cost ISK` | A fixed cost of each haul, such as `2M`, for fuel, time, or a courier's fee: taken from its profit and added to the cost its return is of, but not to the budget, which limits the goods alone. 0 by default |
| `--extra-cost-per-jump ISK` | A cost of each jump of a haul, source to destination, as the route security and structures settings count them, counted as `--extra-cost` is. A haul within one system adds nothing, and each other delivery place of a row is charged its own jumps. 0 by default |
| `--min-profit ISK` | The least profit of a haul. `1M` by default, and `0` for none |
| `--min-roi PERCENT` | The least profit in percent of the cost. A haul that falls short of it, and meets the minimum profit, is filled again under a higher least return of each unit, from `--min-item-roi` up to this, and listed under the lowest found that meets both (see *How hauls are found*). None by default (ADR 0035) |
| `--min-item-roi PERCENT` | The least return of each unit carried: its sale after tax less its price, in percent of its price, as `--min-roi` takes it. A unit below it is left out of the hold while the item's units that return more can still go, so a line of a few thin units leaves a haul. A contract, whose units have no price of their own, is held to it as a whole: what it carries, sold after tax, less its price, over its price. None by default (ADR 0035) |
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
| `--login` | Log in one more EVE character for setting waypoints and reading its assets, with the application in `sso.json`; the others stay (*Login*) |
| `--list` | Print the EVE characters logged in, each with its number, and whether its login lacks the assets scope |
| `--logout N` | Log out the EVE character with the number `N` that `--list` gives, and only it; `--logout all` logs out every one and deletes `login.json`, also a damaged one |
| `--cache-dir DIR` | Keep the cached ESI responses in `DIR` |
| `--cache-minutes N` | Use cached responses up to N minutes past their expiry. 0 by default |
| `--expire` | Ask ESI even when a cached response is current, except for a contract's items |
| `--max-inflight N` | Requests sent at once. 4 by default, at most 64 |
| `--verbose` | Log to standard error, and print where files are kept |
| `--version` | Print the version |
| `--help` | Print the help |

Amounts take `k`, `M`, `B`, and `T`, such as `1.5M`. The bid filters, from `--skip-bids` to `--min-imbalance`, are off
unless set. They leave an item's best bid out of its price until the bids behind it pass, and never
look at what is bought, nor at the value of an asset. `--max-spread` and `--min-imbalance` also fetch the destination's sell orders.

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
  7 days is deleted at startup, unless it is kept longer: a contract's items are kept until the
  contract expires, and their file's modification time is set up to 7 days before that, which can
  be in the future. `--cache-dir` moves the cache alone.
- The data directory holds `static_data.json`, what is kept of the static data; `station_names.json`,
  the names of stations as ESI gives them, kept for good; and `interest.json`, the items of
  interest. A damaged or older `interest.json` is replaced by the next scan, and one of a newer
  version is left as it is. After `--login` it holds `login.json`, `{"characters":
  [{"refresh_token": "...", "character": {"id": ..., "name": "..."}, "scopes": ["...", ...]},
  ...]}`, the characters
  logged in in the order of their login, readable and writable by the user alone; `--logout N`
  takes one out, and the file goes with the last or with `--logout all`. Beside it, the empty
  `login.lock`, which a change of `login.json` locks while it reads and writes it, so that a
  view's save of a new refresh token and a `--login` or `--logout` at the same time do not undo
  each other. A change waits up to 10 seconds for another program's lock, then fails and says so,
  changing nothing. `character` is `null` where the access token
  named none, and `scopes` is left out where it named no scopes. The form of a single login, `{"refresh_token": "...", "character": ...}`, is read as
  character 1. It is a credential: it lets whoever holds it set the characters' waypoints, read
  where they are and whether they are in game, and read their assets, until it is revoked at EVE.
- The configuration directory holds `settings.json`, the view's settings, with the text as typed
  under each option's name without the dashes and `true` under each of five flags that is on
  (`structures`, `contracts`, `assets`, `hide-flagged`, and `include-npc-orders`), `false` under `market`
  where the market is off, and `favorites.json`, the
  favorites, with the names of their stations as last known. A damaged `favorites.json` is not used
  and is overwritten by the next change of the favorites, and the view says so as it does for the
  settings; an entry in it that cannot be read is left out, and so is lost at the next write.
  `presets.json` holds the presets of the filter form, `{"presets": [{"name": ..., "fields":
  {"from": ..., "cargo": ..., "structures": false, ...}}]}`, in the order saved, each field named as
  its option is without the dashes, with the text as typed (`""` for an empty field) or, for the
  flags of the form, `structures`, `market`, `contracts` and `assets`, `true` or `false`; `market` is
  `false` where the form's *Market* checkbox is off, and a settings file without it has the market on,
  where a preset without it leaves the form's value as it was, as it does for `assets` (ADR 0033,
  ADR 0037). The count of contracts is text, under `contract-scan-count`. It is not read in the page. A
  damaged one is not used and is said, as for the favorites, and is overwritten by the next save or
  delete; an entry without a name, or that repeats one, is left out; a value of the wrong type is
  left out of its preset, which then keeps the form's value for that field, as a field it lacks
  does.
  `sso.json` holds the EVE application of the login, `{"client_id": "...", "port": 8642}`, written
  by the user (*Login*); the program only reads it.

## How hauls are found

- A haul is one source station, one delivery station, and the mix of items that fills the hold within
  the limits: the hold's m³, the budget, the collateral, and the minimum profit and return. Volumes
  are packaged volumes.
- With `--min-item-roi`, or *Min item ROI %* in the filter form, a unit that returns less, its sale
  after tax less its price over its price, is not offered to the fill (ADR 0035). The sell orders
  are taken cheapest first and the buy orders highest first, so the units of an item return less
  and less, and those that are left out are its last. A contract is held to it as a whole. A
  change of it searches what is in memory, as `--min-roi` does. A re-check (`r`) keeps it, or the
  higher one the haul was found with (below), though it lifts the minimum profit and return, so the
  haul it shows holds what the list did; the items of interest are scored with it.
- With `--min-roi`, a haul whose hold, filled for the most profit, falls short of the minimum return
  while it meets the minimum profit is filled again under a higher least return of each unit (ADR
  0035): units of a thin margin add profit and pull the return down. The least returns tried are
  between `--min-item-roi` (none when unset) and `--min-roi`, in whole hundredths of a percent: the
  range is halved up to 8 times, upwards where the haul still falls short of the return and
  downwards where it meets it, and the haul is listed under the lowest tried that meets both
  minimums. With every unit returning `--min-roi`, a haul falls short of it only through an extra
  cost, and a higher least return would take out units that return more than the haul, so none
  above it is tried. The lowest found is the lowest there is, to within the last range, where a
  higher least return never lowers the return or raises the profit, which a greedy fill does not
  promise; a randomized test compares it with filling at every hundredth of a percent. It applies
  to each other delivery place of a row, and contracts are held to it as a whole in each fill. A
  pair filled again takes up to 10 fills instead of one.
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
- The market's sell orders, public contracts, and the characters' assets are the sources of a
  scan (ADR 0037). *Market* in the filter form, the `m` of the space menu's *sources*, is on by
  default and `--no-market` turns it off: the sell orders then give no goods, while the buy orders
  are fetched and sold to as before, and the books are fetched whole, so the scan makes the same
  requests (inference from the routes, not measured). Turning it off on the form searches what is
  in memory, with no request. With *Market*, *Contracts* and `--assets` off, no source is on: the form
  says so and sends nothing, and `--report` prints the error and exits with status 1. `i`, `r` on a favorite that what is in
  memory does not cover, and `u` are refused with it, and a search in memory fetches nothing. A
  settings file without `market` has the market on; a preset without it keeps the form's value and
  marks the field as the other fields a preset lacks (ADR 0033). The items of interest are scored with the market's sell orders
  whatever *Market* says.
- The assets of the characters logged in can be a source too (ADR 0037) with `--assets`, off by
  default. A scan reads the assets of every character whose login holds the assets scope, in
  memory only, and keeps those in a station's item hangar and in a container there. It also fetches
  the buy orders of the source regions where the assets are, where the scan would not fetch them
  otherwise. A unit counts as costing what the best bid a cargo may count on at its own station
  pays, after the sales tax there: the bids that can be filled there, without the NPCs' unless
  they are let in, and of those exactly the ones the flag toggle shows (none where the type has a
  single buy order in the region); the bid filters (`v`) do not apply to it, since they guard against
  a bid that leaves while the cargo travels and an asset would be sold now (chosen by the user on
  2026-12-11; the first build applied them, which valued every asset at 0 in the P19-6 view with
  `--skip-bids 2`, observed in the capture, corrected); with none it costs 0. So a haul counts only what it gains over selling where the items are. Its units are
  asks at that cost, ranked with the sell orders of the type, limited to what the character holds
  there; they spend nothing of the budget, so they are carried after sell orders that the budget
  stopped, and count in the cost, the return, the least return of a unit, and the collateral. For a pair and a delivery place, each character with assets at the
  source is filled on its own, with market goods and contracts, beside the deal without assets,
  and its deal is listed only where it carries some of that character's assets: no hold carries
  two characters' assets. A character's deal is merged (ADR 0019) only with another of that
  character's, so the list can hold a row without assets and a row of a character's assets for the
  same places. A haul from a source without bids has a return without end, as a contract at no
  price does. Turning `--assets` off searches what is in memory; turning it on searches it only
  where the scan in memory read them, and else scans again. A re-check of a deal with assets also
  fetches the buy orders of its items at the source, which value them, and the deal's data age
  counts theirs, and reads the character's assets again, replacing what the scan holds of that
  character, before it fills again for the same character (ADR 0037, P19-5).
- Public item-exchange contracts can be a source too (ADR 0030) with `--contracts`, or *Contracts*
  in the filter form, which stay off by default. A contract is bought
  whole at its price, at its start location, and its items are sold to buy orders as market goods
  are, sharing the bids and the hold with them in one fill. Only the items that pay are carried, in
  order of sale value per m³ until the hold is full; an item no buy order takes, or a blueprint
  copy, counts at 0 and is left behind, and so does a rig taken as fitted to a ship of
  the contract (see the details above). A contract is kept only when what it sells pays its price
  and the minimum profit, when it raises the haul's profit, and while the haul still meets the
  minimum profit and return; otherwise the haul falls back to fewer contracts, down to the market
  goods alone. Auctions, couriers, contracts for a corporation or over the budget, and contracts
  that ask for items in return are left out. A re-check lists the source region's contracts again,
  and one no longer listed leaves the haul.
- A scan asks ESI for the items of at most a set number of contracts (`--contract-scan-count`, or *Contract
  count* in the filter form: 1 to 50000, 500 by default), newest issued first, 4 at a time, among
  those within the budget at a place the From filter passes; the rest wait for later scans, which
  find the earlier items in the cache. A contract whose items are not known is not searched. The
  default 500 is not measured against the time of a scan.
- With `--contracts`, the view asks for the rest between scans (ADR 0030). Once a scan has finished,
  and while no job runs, it asks for the items of the contracts that the last scan's rules keep
  (its budget, its From filter, and `--structures`; not fields of the form that were not applied)
  and whose items are not known, newest issued first, 4 at a time, without the cap of
  `--contract-scan-count`. A scan, a re-check, `i`, and a fetch of the books a filter needs
  stop it, and it goes on when they are done; a search of what is in memory does not. What it
  fetches is kept as a scan's items are, so the next scan finds those contracts known and asks for
  none of them. It reads the listing again once its pages have expired, which ESI sets at 30
  minutes (P11-2), and so finds the contracts issued since; the first reading is from the cache. It
  waits for ESI's error window to reset while ESI says fewer than 20 errors are left, and stops,
  until the next scan, after 2 server errors or unanswered requests in a row, or when ESI answers none of the
  listing's first pages. A contract seen gone is not asked for again. A request in flight when a job
  starts is dropped and its contract asked for again later, so up to 4 contracts are asked for
  twice at each stop (observed in a test). Nothing is fetched before the first scan, without
  `--contracts`, or in `--report`. The page does not do this: it has one thread, on which the
  listing's tens of thousands of contracts would be read and each looked up in the browser's
  cache again at every start of the fetch (an inference, not measured), so it asks for the items of
  a scan's count only. The number 20, the line, the page being left out, and the requests asked
  twice at a stop were chosen by the user on 2026-12-09. The user reported the live checks of the
  fetch done on 2026-12-09, without reporting the steps one by one.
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
- `--min-item-roi` holds each unit to the bid it is sold into now: a bid that falls before the sale
  is not foreseen, and the bid filters (`v`) guard against one that leaves. A contract's units have
  no price of their own, so a contract can carry items that return less than the least, paid for
  by the others.
- A haul that falls short of `--min-roi` is filled again under one least return of each unit for
  all its items (ADR 0035): it can leave out units that another mix would keep, and a hold with a
  limit that binds could meet the minimum return with a least return above `--min-roi`, which is not
  tried. The least return found is the lowest only where a higher one never lowers the haul's
  return or raises its profit.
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

- That the page shows a contract's items in green, cyan, and dark gray as the terminal does: the
  colours are tested in the page's buffer and the page builds with `trunk`, but it was not opened
  in a browser, so how its renderer draws them is **unverified**.
- The game rules the contract details rest on (ADR 0030): that an undamaged, unfitted assembled
  ship can be repackaged at an NPC station; that repackaging destroys the rigs fitted to a ship and
  not those of a T3 cruiser; that a rig fitted to a ship in a contract is listed as a record of
  quantity 1 (a guess); whether an assembled item in a contract can be sold to a buy order without
  repackaging; and where an assembled item that is not a ship takes more room than the static data
  gives: **unverified**.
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
- EVE's SSO (ADR 0032). Checked by the user on 2026-12-10: the login page at
  `https://login.eveonline.com/v2/oauth/authorize/` and the token endpoint at
  `https://login.eveonline.com/v2/oauth/token` took PKCE without a secret and the `redirect_uri` in
  the exchange of the code; the developer site accepted the callback
  `http://localhost:8642/callback`; the login page listed only the scope asked for; the program
  named the character from the access token, and wrote `login.json` with mode 0600. Inferred: the
  token response had an `access_token` and a `refresh_token`, since the first `g` refreshed
  successfully. Recalled and **unverified**: that the developer site checks the callback exactly,
  the token's lifetime, and whether a refresh hands out a new refresh token. `--logout` with a real
  login was run: afterwards `g` said there is no login. Several characters, `--list`,
  `--logout N`, `--logout all`, and a login with the two location scopes were tested against a
  local stand-in only: **unverified** against EVE. On 2026-12-10 a refresh with a saved token was
  answered with a 4xx and worked again in the next view; which answer EVE gave then is not known.
  Whether EVE's login sends `Retry-After`, and which OAuth codes it answers which fault with, are
  **unverified**; the sorting of its answers (P13-6) is tested against a local stand-in only.
- A character's assets (ADR 0037): P19-3 measured one character with
  `examples/count_assets.rs` on 2026-12-11: one page, the item hangar flagged `Hangar`, a
  container's contents `Unlocked`, the rate-limit group `char-asset` at `1800/15m` with 2 tokens
  for a 200, `Expires` an hour after `Last-Modified`, and the `scp` claim naming the scope. Still
  **unverified**: items at a structure (that the location is the structure's ID with the type
  `item`), deliveries, asset safety, and more than one page. Six characters' assets were read in
  one scan with no warning (seen by the user on 2026-12-11). A container is
  told from a ship by the static data's ship types alone (inferred to be enough, not checked).
  The search with `--assets` (P19-4) is tested against made-up assets and a local stand-in of
  ESI and the SSO. In P19-6 the user saw deals with real assets, from containers and the item
  hangar, with costs and sales that agree; whether a unit sells where the search says, and at
  the cost it counts, is **unverified**, accepted by the user on 2026-12-11 without following a
  deal in game. The view's rows, details and re-check of an asset deal (P19-5) are tested
  against made-up assets and the same stand-ins; that ESI's cache of a character's assets, an
  hour by the one answer seen, leaves a re-check within it with what the scan read, is inferred
  from that `Expires`, and **unverified** otherwise (accepted by the user on 2026-12-11 without a
  check). That an asset's best bid
  at its own station is what it would fetch there is an inference: the bid can be gone, or its
  minimum volume unmet, by the time the items would be sold.
- The character dialog (ADR 0032): the routes `GET /characters/{character_id}/location/` and
  `GET /characters/{character_id}/online/`, the scopes `esi-location.read_location.v1` and
  `esi-location.read_online.v1` they need, their answers (`solar_system_id`, `station_id`,
  `structure_id`, `online`), how long ESI keeps them, and what they answer for a character not in
  game are recalled, not checked: **unverified**. So is whether the dialog's jumps match the
  game's route lengths, which the user is to compare in game (P13-4). The token's signature is not checked, by design: the token comes straight from the token
  endpoint over TLS in answer to the program's request, and only its name is shown.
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
- **Contracts, with `--contracts`.** A scan with it reads the public contracts of each source
  region, `GET /contracts/public/{region_id}/`, in pages, and the items of at most 500 contracts by
  default (`--contract-scan-count`), `GET /contracts/public/items/{contract_id}/`, one request per
  contract, as a source (ADR 0030); between scans the view asks for the others (see *How hauls are
  found*). A contract's items are kept in the cache until the contract expires, at most 90 days,
  and not asked for again before, even with `--expire`; items that do not read are not kept so. A
  204, 403, or 404 for them is taken as the contract gone, and a 204 is kept the same way. So is a
  contract whose pages stop partway, a later page a 204, 403, 404, or empty where more were
  announced; none of its pages is kept then. Measured by the user on 2026-12-08 with
  `examples/count_contracts.rs` (P11-2 in `TODO.md`): neither route sent `X-Ratelimit-*` headers,
  on 154 contract pages of 114 regions and 20 item requests, so the program counts 0 tokens for
  them; whether ESI counts them elsewhere is not known. The contract pages were cached for 30
  minutes and the items for 1 hour by their `Expires`. There were 48,505 public contracts, 33,570
  of them in The Forge; the page size of 1,000 is inferred from those counts, not given by ESI.
  How long a scan with contracts takes has not been measured.
- **Login.** `--login` and the refresh of its access token go to EVE's SSO at
  `https://login.eveonline.com`, not to ESI (*Login*).
- **The character dialog.** `g` asks `GET /characters/{character_id}/location/` and
  `GET /characters/{character_id}/online/` of ESI for each character logged in, with its access
  token, and `g` on a dimmed character asks the second again (*Waypoints*). Their answers are not
  cached, and their rate-limit group and cost were not seen.
- **Assets.** `examples/count_assets.rs`, run by the user, asks
  `GET /characters/{character_id}/assets/` of ESI for each character logged in whose login holds
  the scope, with its access token, every page one after another, at most 100 (ADR 0037). The
  answers are kept in memory only, never in the cache directory, as the location's are (chosen by
  the user on 2026-12-11): within a run a page answers again until its `Expires`, and after that
  is asked for with its ETag. A later page that fails is said and the others are still read; once
  ESI does not answer a page, the rest are not asked for. What is said of a failed page names no
  character and no item: a transport error is said without its URL, a character ID in a text is
  masked, and a page that does not read is said by its kind, line and column; the example's log
  lines mask the character ID too. The example has no option to send the requests elsewhere than
  ESI. A scan with `--assets` reads them the same way, for every character whose login holds the
  scope, one character after another, while the books are fetched, and their tokens are counted
  as the order requests' are, from ESI's headers; `--report` says what they spent. P19-3 saw the
  route in the rate-limit group `char-asset`, `1800/15m`, and 2 tokens for a page answered 200.
- **Waypoints.** `g` sends `POST /ui/autopilot/waypoint/` to ESI with the access token (*Waypoints*).
  Checked in game by the user on 2026-12-10: `g` set the waypoints for a deal and for the favorites
  list, with one "Waypoint set: <station>" line in the log per station, and for a route starting at
  the station the character was in; so the route with that scope, a station as `destination_id`, and
  a 2xx answer are observed. Not checked: that the answer is exactly 204 with no body, the other
  query parameters as recalled, that clearing the other waypoints with the first request and adding
  the rest at the end gives the route in the game client in order, which rate-limit group the route
  is in and what it costs. With the character not in game, ESI answered with success and nothing
  was set in game (seen on 2026-12-10); the answer is 204 in game and out of it alike (seen on
  2026-12-11).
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
  documentation. When it says no errors are left, every request is held until it resets; the
  response that said so is still its request's answer when it succeeded or was a refusal such as a
  404, and is the limit when it was a 420, a 429, or a server error. So, by
  inference from those, only the request for the average prices, which a scan makes after its books,
  can start that hold. The progress view shows the error limit of the order requests alone, and
  says when they send none. Dropped connections and server errors are retried up to 5 times, except for a
  waypoint request (*Waypoints*), with a
  growing wait, and the request keeps its place among those in flight while it waits. When 2 of a
  job's first pages have failed so, before any was answered, the job stops: ESI looks unavailable,
  as in its daily downtime. A 404 ends a region's pages from page 2 on, and on page 1 is an error.
  A page that says its listing has more than 10,000 pages is an error for that listing, and no
  more of its pages are asked for; The Forge's orders were 419 pages in all on 2026-11-30.
- **Caching.** Every GET response is kept on disk with its `ETag`, `Last-Modified`, page count, and
  expiry. A response that is still current answers without asking ESI, unless `--expire` is given
  (a contract's items are kept until the contract expires, even then), and `--cache-minutes` extends that past the expiry. An expired one is revalidated with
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
