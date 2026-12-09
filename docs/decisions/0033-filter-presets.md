# 33. Filter presets

- Status: Accepted
- Date: 2026-12-08
- Chosen by: user on 2026-12-08 for presets of the filters form's fields, saved and loaded with
  Ctrl-S and Ctrl-O in that form, a question before one is overwritten, and `--preset`; on
  2026-12-09 for marking the fields an older preset lacks when it is loaded; plan for the rest

## Context
The filters form (`f`) has 18 fields: the places, the three securities, the cargo, the budget, the
collateral, the extra cost and the extra cost per jump, the maximum jumps, the minimum profit and
ROI, the least return of each unit, the accounting, the structures, the contracts, and the contract
count. It had 13 when this was decided; ADR 0034 added the two extra costs on 2026-12-08, ADR
0030's `--contracts` made it 16, its `--contract-scan-count` (P11-10) made it 17, and ADR 0035's
`--min-item-roi` (P11-13) made it 18. The view keeps
the last values used (`settings.json`), but going between a few searches the user runs often, such
as one ship's hold and budget from one hub and another's from another, means typing them again each
time.

## Decision
- A preset is a name and the values of the filters form's 18 fields as typed, an empty field
  included, so that loading it gives the same form. The bids form (`v`) is not part of it and keeps
  its values when a preset is loaded. Chosen by the user.
- In the filters form, Ctrl-S asks for a name and saves the fields as they are typed; Ctrl-O opens
  the list of presets, where `Enter` loads one into the form and `d` deletes one. A loaded preset
  is applied as the form is, on its usual key, and is checked as typed values are; a value that no
  longer holds, such as a place the static data does not know, is shown as the form's mistake.
  Chosen by the user: the keys; plan: the list's other keys and when it is applied. Settled in
  P14-1: the list moves with `Up`, `Down`, `j`, `k`, `PgUp`, `PgDn`, `Home`, and `End`, and `Esc`
  closes it; `d` deletes at once, without a question; loading types the values into the form and
  nothing is checked until `Enter` applies the form, so a value that no longer holds is shown then,
  at its field, as any typed value is.
- Saving under a name that is taken asks before it overwrites. Chosen by the user. Settled in
  P14-1: `y` overwrites, and `n` or `Esc` keeps the old one and ends the save, with no return to
  the name; an overwritten preset keeps its place in the order. Names are compared exactly, after
  trimming, in the file as well, and have at most 40 characters; a blank name is not saved.
- `--preset <name>` starts the view, or `--report`, with the preset's fields; options given on the
  command line override them, and the preset overrides the saved settings. Chosen by the user: the
  option; plan: the order.
- The presets are kept in `presets.json` beside `settings.json`, through the same store, by name,
  in the order saved (plan). A damaged file is not used and is said, as for the favorites (plan).
  Settled in P14-1: `{"presets": [{"name": ..., "fields": {...}}]}`, each field under its option's
  name without the dashes, a text field as the typed string and the flags, `structures` and
  `contracts`, as booleans (the contract count is text, under `contract-scan-count`, and the least
  return of each unit under `min-item-roi`). An entry without a name or repeating one is left
  out, and a value of the wrong type is left out of its preset, each said.
- `--preset` takes the saved settings, puts the preset's fields over them (an empty field or a
  flag that is off is the default, not the saved value), and puts the options given over that.
  `--report` has no saved settings, so the preset is over the defaults. With `--scan-stats`,
  `--update-static`, or `--clear-cache` it is an error. Settled in P14-1.
- The page does not offer presets: the user did not choose it on 2026-12-08, and Ctrl-S and Ctrl-O
  are the browser's own keys there (plan). Settled in P14-1: the page sets the view's
  `offers_presets` off, which the keys, the footer, and the help read, and it loads no presets;
  its key layer does not take Ctrl+S and Ctrl+O from the browser.

## Consequences
- The footer of the filters form in the terminal adds `Ctrl-S save` and `Ctrl-O load`. To stay
  within 80 columns it writes `Tab` for `Tab, Up, Down`, and the first form's quit as `Esc` for
  `Esc or Ctrl-C`, which still quits. Settled in P14-1.
- A name is text the user types; it is shown cleaned of control characters, as other names are.
- A preset made before a field is added to the form lacks it; the field then keeps its value (plan).
  Tested for the contract count (P11-10) and the least return of each unit (P11-13).
- Loading such a preset in the filters form marks the fields it lacks: their labels in red, and a
  note under the form naming them as kept as they were, with Ctrl-S to save them into it (P14-3).
  They are not mistakes: the form applies as before. A field's mark goes when it is typed in or
  toggled; all go when the form is applied without mistakes (they stay where nothing runs), when a preset is saved, and when another is loaded,
  which marks its own. Chosen by the user on 2026-12-09, after loading a preset from before
  P11-13; the note's wording and how a marked field and a mistake are told apart: plan.
  Settled in P14-3: the note reads "Not in the preset, kept as they were: Min item ROI %, Contract
  count. Ctrl-S saves them into it.", in red like the form's other notes, wrapped at the form's
  width (two rows at 80 columns). Settled in P15-2: at 80x24 the eighteen fields scroll above the
  notes, which stay at the bottom, with the marks note and the focused field's hint always shown
  (ADR 0035). A marked field
  has its label alone in red (bold while focused); a mistake reddens the label
  and the text beside the field, not the value, and wins where a field has both. The page offers no presets and
  needs nothing. The marks are cleared in `apply` after the form is accepted and before the run
  starts; a refusal, a mistake or an unusable plan, keeps them. The bids form is never marked, since a preset holds none of its fields.
- Ctrl-S reaches the program in a terminal in raw mode, where flow control is off: seen in P14-2
  in the terminal it was tried in; not checked in every terminal.

## Alternatives
- The bids form's fields in a preset too: not chosen.
- The filters form without its places, so one preset works with any places: not chosen.
- A preset field at the top of the form, typed or cycled: not chosen.
- Presets in the page: not chosen.
