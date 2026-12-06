# 25. Station name to the clipboard

- Status: Accepted
- Date: 2026-12-02
- Chosen by: user on 2026-12-02 for the keys, the text, the stations covered, a late `c` after the
  order window closes, and names with `(` left as they are; plan for what is said, a name not known,
  a deal found gone or left out, and the footer

## Context
Finding a deal's stations in the game means typing their names into its search. A name such as
`Jita IV - Moon 4 - Caldari Navy Assembly Plant` is long to type. The order window sends lines to the
clipboard with OSC 52 (0023). Station names are fetched beside the jobs and may arrive after the list
(0021). Structures have no name without a login, and none is fetched for them.

## Decision
- In the list, in either pane, `c` sends the selected deal's source station name to the clipboard, and
  Shift-C (`C`) its destination station name. Chosen by the user. It works while a search, a re-check,
  or `i` runs, since it fetches nothing and changes no deal.
- What is sent is the station's whole name alone, with no line break. Chosen by the user. It is sent
  as the lines of an order are: the standard OSC 52 sequence, written between two frames by crossterm.
  A control character in a name becomes U+FFFD, as in the order window (0023).
- The other delivery stations, the "or to" lines of the details, are not covered. Chosen by the user.
- In the order window `c` still sends its lines, and `C` closes the window as any other key does. With
  Ctrl, `c` still quits. In a form and in the text to look for, both are letters.
- The footer says "Sent the source station's name to the clipboard; the terminal may block it", or
  "destination" for `C`, and not that it was copied: the terminal answers nothing. The order window's
  "through the terminal, which may block it" does not fit in 80 columns here. If writing fails, the
  footer says so in red. Chosen by plan.
- A name that is not known is not sent, and nothing in its place: neither the system and ID shown in
  its place, nor the ID. The footer says in red "Nothing sent: the source station's name is not known
  yet" for a station, and "Nothing sent: the source is a structure, and its name is not known" for a
  structure. Chosen by plan.
- A deal that a re-check found gone or left out by the filters has its station names sent, unlike its
  order (0023): its stations still exist, and only its figures are from before the re-check. Chosen by
  plan.
- The footer does not name the keys: at 80 columns the keys of the list already fill it. The help and
  the README do. Chosen by plan.

## Consequences
- Whether a row's names are known is kept with the row, and changes when names arrive, so `c` sends a
  name that arrived after the list without another key.
- The order window closes when its deal's re-check or a search lands (0023). A `c` meant for the window
  and pressed after that sends the source station's name, and the footer says so. It no longer sends
  nothing there. Kept by the user on 2026-12-02 over ignoring the next `c` or `C` once, or for about a
  second, after the window closes by itself.
- In tmux the sequence needs `set -s set-clipboard on`, as for the order (0023).
- Checked by the user on 2026-12-02 in a terminal outside tmux: `c` and `C` send the names, and the
  game's search takes them. It finds no name with a `(` in it, such as `Amarr VIII (Oris) - Emperor
  Family Academy`. The start of such a name, up to before the `(`, finds the station among other
  matches. That the search treats `(` as a pattern is not supported by anything found on 2026-12-02,
  so this is taken as the game's behaviour, and the whole name is still sent: chosen by the user on
  2026-12-02. Whether it takes a name with letters outside ASCII is **unverified**.
- While a re-check or `i` runs, the footer adds its progress after what was said, as it does after a
  match of `/`.

## In the browser (0027)
In the page `c` and `C` give the same name to `navigator.clipboard.writeText`, as the order window does
(0023). The footer says "Sent the source station's name to the clipboard; the browser may refuse it", with
"destination" for `C`, and a refusal that the browser reports afterwards replaces it, in red, in the next
frame. The name of a structure is not known in the page either, since no login is made there. That the
clipboard receives the name in the browsers is **unverified**.

## Alternatives
- Sending a name with `(` only up to before it: the search then lists other stations beside it, and
  the whole name may be found once the game's search takes `(`.
- Sending the system and ID where the name is not known: the game's search does not find a station by
  that text, which is an inference not checked in game.
- Waiting for the name and sending it when it arrives: a later key could then be overtaken by the
  clipboard.
- Refusing the stations of a deal found gone or left out, as its order is: the stations are still
  there, and finding them is the reason to send them.
- `c` and `C` in the footer: one of the keys there would have to go, as `Tab pane` went for `e order`.
- Ignoring the next `c` or `C` once, or for about a second, after the order window closes by itself: a
  deliberate copy right after would need a second press, and a time limit is harder to predict.
- The name in what is said: at 80 columns it would be cut, and the details show it.
