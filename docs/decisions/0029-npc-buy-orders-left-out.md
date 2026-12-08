# 29. NPC buy orders left out unless asked for

- Status: Accepted
- Date: 2026-12-08
- Chosen by: user on 2026-12-08 for leaving NPC buy orders out by default, entirely, behind
  `--include-npc-orders`, for checking how NPC orders are identified first, and, after that check,
  for the rule that identifies them; plan for the rest

## Context
ADR 0020 takes an order lasting over 90 days to be an NPC's, never leaves it out, and counts it
towards the bid figures of the others. That such orders are NPC orders is **unverified**: it rests on
the longest order a player can place being 90 days (recalled, not checked here), on one test sale to
a long-lived buy order whose buyer the client named as an NPC corporation, and on 25 minutes of
snapshots in which none of 29,332 such orders in The Forge was partly filled or gone (`TODO.md`,
*To verify in game*). ESI's market orders name no issuer.

## Decision
- Buy orders taken to be NPC orders are left out of the search by default, entirely: no cargo is
  sold to them, and they count towards none of the figures of ADR 0020 (`--min-bids`,
  `--min-volume`, `--max-spread`, `--min-imbalance`). Chosen by the user.
- `--include-npc-orders` brings them back, with ADR 0020's rules for them as they are now. It is a
  flag in the saved settings, as `--structures` is, and in the display form (`v`) with the bid
  filters rather than in the filters form with `--structures`: it is applied to the orders in
  memory, and the filters form holds what decides what is fetched (plan, P10-3; the first plan
  said the filters form).
- Sell orders taken to be NPC orders are always used. Chosen by the user.
- How an NPC order is identified is checked before the flag is built (P10-1, P10-2), chosen by the
  user. Until then the rule stays: an order lasting over 90 days.
- After P10-2, chosen by the user on 2026-12-08: an order is an NPC's when it lasts over 90 days and
  the corporation that owns its station lists its type in `corporationTrades` of the static data's
  `npcCorporations.jsonl`, as demand (a negative number) for a buy order and as supply (a positive
  one) for a sell order. The sign was matched to the game's Market Activity by the user. The same
  rule replaces the 90 days alone wherever the program takes an order to be an NPC's, ADR 0020's
  bid filters included (plan). A long-lived order outside its owner's list counts as a player's
  (plan).
- Changing the flag searches the orders in memory again, as the bid filters do (plan, inferred
  from ADR 0021: the books in memory hold every order).
- Each order is classified once, when it enters a snapshot, and the search reads the result. Left out
  NPC buy orders are not in the search's index of what can be sold to, in the bid figures, or in the
  count behind the `1` flag (a single buy order in the destination's region). The index and
  the bid figures are plan; leaving them out of the `1` count is chosen by the user on 2026-12-08.

## Consequences
- The kept static data gains the owner of each NPC station and the corporations' trades, so its
  format changes and the program downloads the export again once (inferred from how a kept file of
  another version is refused); the page's extracted file is built again too.
- In The Forge on 2026-12-08 the two rules picked the same orders: every 365-day order was in its
  owner's list with the matching sign (`TODO.md`, P10-2). The stricter rule guards against an order
  that lasts over 90 days for another reason; that one exists is not known.
- Deals that relied on an NPC bid drop out of the default list, and the bid figures of the other
  items change where an NPC bid stood behind player bids.
- An NPC order not told apart by the rule, or a player's order the rule takes for an NPC's, is
  treated wrongly; P10-2 measures how far the rule holds.
- ADR 0020's statements about long-lived orders hold only with `--include-npc-orders`.

## Alternatives
- An order lasting over 90 days, without the trade list: not chosen after P10-2, though it matched in
  The Forge.
- The trade list alone: 596 buy and 1,706 sell player orders in The Forge are of types their
  station's owner trades, so it does not tell NPC orders apart.
- Buy and sell orders both left out by default: not chosen.
- NPC bids left out as a place to sell but still counted in the figures: not chosen.

## Addendum 2026-12-08: the notice
- A re-check of a haul that is still profitable names what keeps it from being carried. Leaving NPC
  buy orders out is one of the causes it names, with the flag toggle and the bid filters, alone or
  together with them: "NPC buy orders left out (v)" (chosen by the user on 2026-12-08; the counting
  is plan). It is counted from the books in memory, with one fill for each cause, as the other two
  are, so nothing is fetched or scanned for it.
