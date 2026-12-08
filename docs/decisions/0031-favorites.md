# 31. Favorites

- Status: Accepted
- Date: 2026-12-08
- Chosen by: user on 2026-12-08 for favorites as station pairs, a window listing them, struck out
  in red while gone until removed, and later the same day for favorites as the list, the deal keys
  on them, and `r` fetching what an uncovered favorite lacks; plan for the rest

## Context
A haul worth repeating is found again only by searching with the same filters and finding it in the
list. Its figures change with every scan, and it can drop out of the list without a sign.

## Decision
- A favorite is a pair of stations, source and destination, kept between runs until the user removes
  it. Chosen by the user. The file is `favorites.json` beside the saved settings, through the same
  store, so the page keeps favorites too (plan).
- `m` in the list marks or unmarks the selected deal's pair, and `M` opens the favorites window,
  which lists each pair with the figures last seen and when. The keys were chosen by the user on
  2026-12-08, from those free. A `+` after a row's re-check mark says its pair is a favorite. `m`
  and `M` work while a re-check, a search in memory, or `i` runs, since they start no search and
  change no row; a search that is running does not check a favorite marked after it started.
- A search covers a pair by the rule of the items of interest (ADR 0015): its places, security
  ranges and structures allow both stations, its route security and jump limit allow the way
  between them, and it fetched the sell book of the source's region and the buy book of the
  destination's in full. A search that does not cover a pair leaves its favorite as it was (plan).
- After a search that covers both stations, a favorite with a deal between them in the results
  shows the new figures and is no longer struck out. A favorite with none in the results is
  checked with the deal that the search would find between the two stations under the same query
  and parameters, whether or not it lists it (`deals::search::between`), and shows that deal's
  figures; it is struck out in red only when there is none either. Chosen by the user on
  2026-12-08 for the second step, so that a deal ranked below `--depth` (ADR 0012) does not strike
  a favorite out; the red strike-out until removal is as chosen above.
- A deal that is one of a result's other places to deliver (ADR 0019) counts as a deal between its
  source and that place (plan).
- The favorites window removes a favorite (`d`), moves it up or down (`K`, `J`), and selects its
  deal in the list when the list has one between the pair's stations (`Enter`); `Up`, `Down`, `j`,
  `k`, `PgUp`, `PgDn`, `Home`, and `End` move the cursor, and any other key closes it, as in the
  other popups (plan). Each change is kept at once. Replaced by the favorites list below (P12-4).
- Favorites as the list, chosen by the user on 2026-12-08 so that a favorite can be acted on as a
  deal in the list is: `M` switches the list to the favorites, one row per favorite in their order,
  with the same table, details pane and keys, and `M` goes back to the search's list. The keys that
  act on the selected deal work on a favorite's row: the details (`Tab`), `e`, `r`, `c` and `C`, `m`
  (which takes the mark off), and `/`, `n`, `N`; `d`, `K` and `J` remove and move it as in the
  window. The keys that change the search (`f`, `v`, `u`, `s`, `S`, `F`, `b`, `i`) go back to the
  search's list and do there what they do (chosen by the user: deal keys only). `Enter` selects the
  favorite's deal in the search's list and shows that list when it has one, and otherwise says so
  and stays (plan). `Esc` stops a fetch as in the list, and otherwise does nothing; `?`, `w`, and
  `q` are as in the list; a key with Ctrl does nothing, so Ctrl-D removes nothing (plan). Each list
  keeps its own selection when the other is shown (plan).
- A favorite's row shows the deal the last search found between its stations, or `between`'s deal,
  with its items in the details; a gone favorite is struck out in red as in the window (plan). The
  row is the list's own where the list has a deal between the same two stations. A search that
  finds no deal, or does not cover the pair, leaves the row of the deal found before, which is
  then struck out or marked as not covered; a favorite with no deal found in the run shows its
  figures last seen, with no cost, return, or items (plan, P12-4).
- A favorite the last search did not cover is marked `?` where the re-check mark stands, which no
  re-check mark uses (`= ~ * - f x !`), and its details say that `r` fetches what it lacks (plan,
  P12-4).
- A favorite the last search did not cover, such as Jita to Amarr after a search of The Forge to
  The Forge, shows its last figures and is marked as not covered. `r` on it fetches the books it
  lacks, the sell orders of the source's region and the buy orders of the destination's (and that
  region's sell orders where the bid filters need them), whole, and finds the deal between the two
  stations under the same parameters (`between`), as a re-check does; nothing is fetched before
  `r` (chosen by the user on 2026-12-08, over fetching on `M` and over fetching only the item
  types the favorite last had). On a covered favorite with a deal, `r` re-checks it as in the
  list. The figures found are kept in `favorites.json` (plan).
- Chosen by the plan in P12-4: the books `r` fetches for a favorite go into memory with the books
  the search fetched, through the rules of `i` (a book that failed, is from mixed snapshots, or is
  older than the one here replaces nothing), since `between` fills from one market that must hold
  both of the pair's books, and keeping them apart would copy the book of the other end that is in
  memory already. Only a book not in memory in full is fetched. `r` then searches what is in memory
  again with the settings on screen, as `i` does, and that search answers for the favorite, so its
  row and figures come by the one route of a search. Later searches of what is in memory answer for
  that favorite too, wherever their places are, while the books it needs under their settings are
  there in full (the destination's sell orders too where a bid filter compares with them) and the
  route security, jumps, and structures allow the way (`Loaded::fetched_for`). Otherwise it is not
  covered and is left as it was, so a bid filter set after `r` that compares with sell orders `r`
  did not fetch does not strike it out, and `r` fetches them. The search's ends still decide what
  its list shows, since its index holds only the sources and destinations its places allow; the
  pairs outside them are filled from one index of their own ends. Taking the mark off a favorite
  forgets its pair. A scan builds new memory, which leaves those books and the pair out. Before
  fetching, `r` checks that the route security, jumps, and structures of the search allow the way
  between the two stations, and fetches nothing where they do not, so that a favorite is not struck
  out for a limit of the search. A pair whose books could not all be fetched is left as it was.
- Chosen by the plan in P12-4: a re-check, in either list, of a deal whose two stations are a
  favorite gives the favorite its row and its figures as a search would: the figures of the new
  deal where it holds, gone where it is below the minimums, left out by the filters, or gone, and
  nothing where nothing could be fetched.

## Consequences
- A pair can be struck out because the filters (a minimum profit, the bid filters) leave its deal
  out, not only because the market changed. A favorite's row does not tell the two apart until `r`
  re-checks a deal kept on it, which says which filter leaves it out (ADR 0021). A deal ranked
  below `--depth` no longer strikes a favorite out.
- The sell book where goods land is not part of the rule, as for the items of interest, so a
  bid filter that compares with it may be answered from a book that is not complete.
- The order of the favorites is the order of the waypoints of ADR 0032.
- The books `r` fetched for a favorite count among those in memory: in the number of books of the
  list's warnings, in the age of the data, and in what `i` refreshes. A search of memory fills such
  pairs from one more index, of their ends, which goes over the whole of memory once more; the time
  this takes on a scan of every region is not measured.
- `r` on a favorite says what it fetched, and the favorite's row says what the search found; the
  status line does not say whether the favorite was struck out.
- The footer of the list gives `s/S sort` up for `m/M fav` (the user, 2026-12-08); the help keeps
  `s` and `S`.
- The names in `favorites.json` are not cleaned when it is read. A control character in one is
  replaced where it is drawn or said.

## Alternatives
- The exact orders of a haul, struck out when they are gone: not chosen.
- A single market order: not chosen.
- Keeping the window and adding the deal keys to it: not chosen, as a second set of keys to keep
  in step with the list's.
- Keeping the books `r` fetches apart from those of the search: not chosen by the plan; `between`
  would need a copy of the book in memory of the other end, and later searches would not answer for
  the favorite.
- Answering every favorite whose books are in memory, wherever the search's places are: not chosen
  by the plan; it would change the rule of coverage above for favorites `r` was not asked for.
- Fetching the books of every uncovered favorite on `M`: not chosen; it costs tokens and time each
  time the list is switched with other places searched.
- Fetching only the item types a favorite's deal last had: not chosen; cheaper, but it misses goods
  that started paying since.
- Every list key on the favorites, sorting them included: not chosen; their order is the order of
  the waypoints of ADR 0032.
