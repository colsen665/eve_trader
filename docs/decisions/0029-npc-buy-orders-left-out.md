# 29. NPC buy orders left out unless asked for

- Status: Accepted
- Date: 2026-12-08
- Chosen by: user on 2026-12-08 for leaving NPC buy orders out by default, entirely, behind
  `--include-npc-orders`, and for checking how NPC orders are identified first; plan for the rest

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
  flag in the filters form and in the saved settings, as `--structures` is (plan).
- Sell orders taken to be NPC orders are always used. Chosen by the user.
- How an NPC order is identified is checked before the flag is built (P10-1, P10-2), chosen by the
  user. Until then the rule stays: an order lasting over 90 days.
- Changing the flag searches the orders in memory again, as the bid filters do (plan, inferred
  from ADR 0021: the books in memory hold every order).

## Consequences
- Deals that relied on an NPC bid drop out of the default list, and the bid figures of the other
  items change where an NPC bid stood behind player bids.
- An NPC order not told apart by the rule, or a player's order the rule takes for an NPC's, is
  treated wrongly; P10-2 measures how far the rule holds.
- ADR 0020's statements about long-lived orders hold only with `--include-npc-orders`.

## Alternatives
- Buy and sell orders both left out by default: not chosen.
- NPC bids left out as a place to sell but still counted in the figures: not chosen.
