# 23. Order export

- Status: Accepted
- Date: 2026-12-01
- Chosen by: user for the key, the lines, `c`, and the price check; plan for the rest, confirmed by the
  user on review, which deals are exported included; on 2026-12-08, the user for no window for a deal
  of contracts alone (ADR 0030) and for replacing the characters that reorder text

## Context
Buying a mixed cargo by hand takes one order per item, and a cargo can have dozens. The game's multibuy
window imports pasted lines of an item and an amount, separated by a tab. It ignores pasted prices
(checked by the user in game). What is bought there has to be compared with the deal before it is paid.

## Decision
- `e` opens a window with the selected deal's items, a line each: the item's whole name, a tab, the
  units as plain digits, and a line break. Opening it fetches nothing and sends nothing.
- `c` in the window sends exactly those lines, all of them and whatever is on screen, to the clipboard
  with the standard OSC 52 sequence, written between two frames to what the frames are written to.
  crossterm writes it, with its `osc52` feature.
- The window says what was sent, and not that it was copied: the terminal may block it and answers
  nothing. If writing fails, it says so, and the view goes on.
- The title has the deal's total cost to the hundredth and the age of its orders. Beside each line is
  its "buy up to" price, which is not sent. The places are not named.
- The window has a line above and nothing at its sides, so its rows can be selected with the mouse. A
  tab is drawn as spaces there, so only `c` gives tabs.
- A name that does not fit is cut in the window, differently from any other, and a line says how many
  are. Names and figures are drawn apart, so a name cannot reach into the figures.
- A control character in a name becomes U+FFFD, in the window and in what is sent, and so does a
  character that reorders text (U+200E-200F, U+202A-202E, U+2066-2069, U+061C), by `printable`
  since P11-4. No name in the static data has one.
- It closes as the other popups do, on every key that does not scroll or send: Esc, `e`, and `q` too.
- A deal of contracts alone opens no window, and a line says that multibuy cannot buy a contract and
  that the details list it; a mixed deal exports its market lines and says how many contracts were
  left out (ADR 0030). `c` never sends an empty clipboard sequence, which most terminals take as
  clearing the clipboard.
- A deal that a re-check found gone or left out by the filters is not exported, and a line says why. A
  re-check that fetched nothing leaves a deal as the one before it found it, here as in the list and
  the details (0021).
- A deal below the minimums is exported, since its figures are current. What the last re-check found is
  said in the window.
- The window is of the deal whose lines were read. When a search lands, or a re-check of that deal,
  whatever it found, the window closes and the footer says so. The re-check of another deal leaves it
  open.
- In the footer `e order` takes the place of `Tab pane`, which stays in the help: both do not fit in 80
  columns.

## In the browser (0027)
In the page `c` gives the same lines, to the byte, to `navigator.clipboard.writeText` while the key press is
handled, since browsers allow the call only then. The window says "Sent 3 lines to the clipboard; the
browser may refuse it" instead of naming the terminal. The browser answers later with a promise: a refusal
that comes back replaces the window's text with the browser's reason, in red, in the next frame, and a page
with no clipboard (one that is not a secure context) is told at once. That the clipboard receives the lines
in the browsers is **unverified** until the page is checked in them.

## Consequences
- In tmux, the clipboard is reached only with `set -s set-clipboard on`. With its default, `external`,
  tmux 3.8 drops the sequence of a program inside it. The sequence wrapped in tmux's pass-through needs
  another option that is off by default, so it is not used.
- A terminal outside tmux took the sequence, and the game imported what the program sent, as checked
  by the user on 2026-12-02. That it imports names with letters outside ASCII or a no-break space is
  **unverified**.
- A total at or below the cost can hide one item that got dearer and another that got cheaper, so the
  prices are there to compare item by item. Selecting with the mouse takes them along.
- The lines are from the age in the title. Nothing is fetched for them.
- In the window of a terminal that has become too small, `c` still sends the lines.

## Alternatives
- The price in the pasted lines: the game ignores it.
- A program for the clipboard, such as those of X11 and Wayland: needs one per system, and does not
  work over a remote connection.
- A file or the plain output: it would have to be opened and copied by hand.
- The window kept open with the new lines when a re-check lands: a key pressed at that moment would
  send lines that were not read.
- The window kept open when a re-check changed nothing: fewer surprises then, and one more rule.
- Refusing a deal below the minimums: it is still profitable, and its figures are current.
