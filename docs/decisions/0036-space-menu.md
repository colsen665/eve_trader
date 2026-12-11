# 36. A space menu

- Status: Accepted
- Date: 2026-12-10
- Chosen by: user on 2026-12-10 for a menu on the space key in the style of vim's leader key, its
  reach (the bids dialog, the filters form, their fields, and opening and storing a preset), a
  letter tree grouped by concept, a popup of the keys at each level with no timeout, and Enter in
  a one-field dialog applying the value and searching again; plan for the rest

## Context
The filters form has 18 fields and the bids dialog (`v`) 7. Changing one of them, the route's
security for one, means opening the whole form and moving to the field. Space is bound nowhere in
the view.

## Decision
- In the list of deals and in the favorites list, space starts a menu. A letter goes down one level
  of the tree below; space opens the level reached as a whole; a letter with nothing below it opens
  what it names at once. A letter that leads further down never also opens something itself.
  Chosen by the user.
- The tree, chosen by the user, grouped by concept so that a letter means one thing within its
  group. Changed by the user on 2026-12-10 (built in P18-3): each letter narrows the domain of the
  one before (`f r` is ROI, then `d` the deal's or `i` an item's), instead of groups such as
  minimums that held measures of different domains.

  | Keys after space | Opens |
  |---|---|
  | `f` then space | the filters form, whole |
  | `f f` `p` / `s` | from: place, security |
  | `f t` `p` / `s` | to: place, security |
  | `f w` `s` / `j` | way, the route: security, max jumps |
  | `f h` `v` / `b` / `c` | hold: volume (Cargo m3), budget, collateral |
  | `f c` `f` / `j` / `a` | costs: fixed, per jump, accounting (the skill that lowers the tax) |
  | `f p` | min profit, of a deal |
  | `f r` `d` / `i` | ROI: of the deal (Min ROI %), of an item (Min item ROI %) |
  | `f s` `s` / `c` / `n` | sources: structures, contracts, contract count |
  | `v` then space | the bids dialog, whole |
  | `v b` `s` / `m` / `n` | bids: skip, min bids, NPC buy orders |
  | `v m` `v` / `s` / `i` | market: min volume, max spread, min imbalance |
  | `v d` | depth, the deals to list |
  | `p o` | presets: open, as Ctrl-O in the filters form |
  | `p s` | presets: store, as Ctrl-S in the filters form |
  | `/` | search the actions of the tree (below) |

  The earlier tree, built in P18-1 and P18-2 until P18-3: `f p` f/t/j places, `f s` f/t/r
  security, `f h` c/b/l hold, `f x` f/j extra costs, `f m` p/r/i minimums, `f a` accounting,
  `f o` s/c/n sources, `v b` s/m/n bids, `v m` v/p/i/d market, and the presets as above.

  A group followed by a space opens the group's fields together (`f c` space: the costs fields; in
  the earlier tree, `f s` and the security group). Built (P18-2): a dialog with the group's fields
  only, in the tree's order, and `Tab` goes round them. In P18-1 it opened the whole form with
  the focus on the group's first field.
- After space and after each letter, a small popup lists the keys of the level reached and what
  each opens. There is no timeout. Esc leaves the menu; a key not in the level is said, and the
  menu stays open. Chosen by the user. Tab and Backspace go up one level, and at the top level close
  the menu; in a dialog Tab keeps moving to the next field. Chosen by the user on 2026-12-10
  (built in P18-3).
- `/` at the top level searches the tree (chosen by the user on 2026-12-10, built in P18-3): a
  query line, and below it every action (a field, `p o`, `p s`) as its whole path from the top,
  as `spc f filters > r ROI > i item`, that the query matches, updated at each key. A space in the
  query matches any text and is the only wildcard (`*` is a plain character); the match is
  case-insensitive, may start anywhere, and takes the parts in order, so `ro item` finds the
  item's ROI, `way` both actions under way, and `way jumps` max jumps alone. Up and Down select,
  Enter opens the action as its letters would, Backspace on an empty query and Tab go back to the
  top level, Esc leaves the menu. Groups and whole forms are not entries: their letters reach
  them in one or two keys.
- A letter that names one field opens a dialog with that field alone, its note and its current
  value. Enter applies the value and searches again, as the filters form does; a value that does
  not read is said and the dialog stays open; Esc discards it. Chosen by the user. Built (P18-2):
  a field that is on or off (structures, contracts, NPC buy orders) changes with Space as in its
  form. In P18-1 the letter opened the whole form with the focus on the field.
- In a one-field dialog, Tab goes back one level: it discards the value and reopens the menu level
  the field was chosen from, or the search with its query where the field was found by `/`. A
  group's dialog keeps Tab for its next field. Chosen by the user on 2026-12-10 after trying the
  WASM build (built in P18-4).
- The help's Space row reads `open menu >`, as a tree entry does, chosen by the user on
  2026-12-10 (built in P18-3).
- `f` and `v` keep working as before. Built (P18-1): the help lists the tree, generated from the
  tree's data, after the rows of the keys, where the `Space` row is the last, and the footers of
  the list and the favorites name the menu (`spc menu`).
- `p o` and `p s` open the filters form and act as Ctrl-O and Ctrl-S do there (ADR 0033). Built
  (P18-1): they call the form's own key handling for Ctrl-O and Ctrl-S, so with no preset saved
  `p o` says so over the open form. The WASM build, which has no presets, leaves `p` out of its
  tree, its popup, and its help, by the view's `offers_presets` that already turns off the keys of
  ADR 0033.
- The menu also works in the WASM build (the page's key layer already stops the browser's action
  for Space). In a text field of a form, space is typed as text, so the menu is reached from the
  lists only.

## Built in P18-1
- `src/tui/menu.rs` holds the tree as data: a `Level` has a name, what Space opens there, and its
  `Item`s; an `Item` is a letter, its label in the popup, and either a level below or a `Leaf`
  (`Form`, `Field` of a form, `OpenPreset`, `StorePreset`). The popup, the help and the keys read
  it. `App::menu_act` matches the leaf, and a field leaf goes through `App::open_field`, which
  P18-2 changes; a new leaf is a new variant.
- State is `Overlay::Menu(Menu)`: the level reached (the resolved level, not looked up again per
  key or frame), the letters that led to it for the title, and what was said of the last key the
  level did not have. That message is shown in the popup, not in the footer's status, and Space
  does not clear the status, so that Esc leaves the screen as it was before Space.
- A leaf acts as `f` and `v` do: in the favorites it first returns to the deals' list, and while a
  job runs it says so and opens nothing. Space at the top level has nothing to open and is said as
  not in the menu.
- The popup lists, one row each, `Space` and what it opens (where it opens anything), the letters
  with their labels (`>` where the letter leads further down), and `Esc leaves the menu`. Its
  footer reads `a letter goes on  Space opens this level  Esc leaves`, without the middle pair at
  the top.
- To make room for `spc menu` in the 80 columns of the list's footer (which was 80) and the
  favorites' (79), chosen by the user on 2026-12-10: both lines drop `q quit` (the help lists `q,
  Ctrl-C` as quit), and `r check` is `r chk` in both. The list's line is 80 columns and the
  favorites' 79; with the labels in full and no quit they would have been 82 and 81.

## Built in P18-2
- A dialog is a `Form` limited to given fields (`Form::field`, `Form::group`), not a second
  editor: the form's key handling, its `settings`, and the one `Session::apply` that reads the
  values, reports a `Mistake`, and searches are used as they are. A `Form` holds the fields it
  shows; those of its kind that it does not show keep the settings' values, and a mistake in one
  of them is put in the dialog's note. A Filters dialog applies as the filters form does (a search
  in memory, or a scan where the places are not in memory); a Display dialog searches in memory.
- `Leaf::Field` opens a dialog titled with the field's label; `Leaf::Group` one titled
  `Filters: <group>` or `Bids dialog: <group>`, as the form's `title` derives it. `App::menu_act`
  builds the form in place of `open_field`.
- The dialog is drawn over the list, as wide as the screen up to 80 columns, with the fields, an
  empty row, and the notes of the form: the focused field's hint or mistake in full, and for the
  bids dialog the paragraphs that explain what the fields shown do (each filter blank is off, NPC
  buy orders, and `*`). Where the fields and notes are taller than the screen, the fields scroll as
  in the form (ADR 0035).
- Its footer reads `Enter applies and searches  Esc discards`, with `Tab next field` where there
  are several fields and `Space toggles` or `Ctrl-U clears` for the focused field. Ctrl-S and
  Ctrl-O do nothing in a dialog, since a preset holds the whole filters form.
- Corrected after the drive of P18-3: a dialog opened in the favorites is drawn over the favorites
  and Esc returns to them. Before, `menu_act` switched to the deals' list first, so the list of
  deals showed behind it. Enter applies and searches, and the view then shows the deals' list, as
  Enter in the filters form opened from the favorites does. The whole forms and `Space f Space`
  still open in the deals' list.

## Built in P18-3
- The old paths (`f x`, `f m`, `f o`, `f a`, and the places and security groups) are gone, and a
  test holds every field of both forms to exactly one leaf. A last help row, `Space /`, explains
  the search and the way back, in place of the sentence the Space row held.
- `Menu` keeps the letters that led to the level; Tab and Backspace drop the last one and find the
  level again from the top by the path (`Menu::up`), or close the menu at the top. Its popup's
  footer reads `Tab/Backspace up a level` (`close` at the top, with `/ searches`).
- The search is a state of the menu (`Menu::search`: the query, at most 40 characters, and the
  selected entry), not an overlay of its own. Its entries are computed from the tree (`entries`):
  every leaf with its path from the labels of the levels, left out for presets where the view has
  none. One function (`fits`) filters them. The popup keeps the size of the whole list so that
  it does not change with the query, and scrolls under the query line to keep the selected entry
  in view.

## Built in P18-4
- A field leaf keeps the menu it was reached from (`Form::back`: path, level and, where `/`
  found it, the search with its query and selection). Tab in a one-field dialog (`Form::take_back`)
  drops the form and reopens `Overlay::Menu` with that menu; the value typed is discarded. Esc
  still closes; a group's dialog and the whole forms keep Tab for their fields. The listing is not
  touched, so a dialog from the favorites goes back over the favorites.
- The one-field dialog's footer reads `Tab back  Ctrl-U clears  Enter applies and searches  Esc
  discards` (`Space toggles` for a flag), at most 80 columns, checked by a test. The WASM build
  has the same keys; the browser check of this key is not made yet.

## Consequences
- Every field of both forms has one path in the tree; a test keeps the tree and the forms' fields
  in step, and keeps the letters of each level distinct.
- The browser passes space to the WASM build rather than scrolling it: checked by the user on
  2026-12-10 in a browser, on the WASM build of `2b56d3e` served by `trunk` on the local machine.
  The menu with no `p`, going back with Tab, the Route security dialog searching again with 0.7,
  the costs group with Tab between its fields, `/` search with Enter, no match and Backspace back
  to the top, and the help's `open menu >` row worked as in the terminal. Before that check this
  point was unverified.

## Alternatives
- Single keys per field: too few letters are free in the list, and they would carry no grouping.
- A timeout as in vim: left out, so that a user reading the popup is not hurried.
