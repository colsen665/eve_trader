# 30. Public contracts as a source

- Status: Accepted
- Date: 2026-12-08
- Chosen by: user on 2026-12-08 for contracts in the search, items no buy order takes valued at 0,
  carrying only what pays, the viable volume, and how the items are shown; plan for the rest, to be
  confirmed after P11-2's measurement

## Context
A public item-exchange contract sells a fixed set of items for one price, and can be cheaper than
the buy orders its items would sell to. Some items in contracts cannot be sold to a buy order at all:
abyssal (mutated) modules, which have no market, and blueprint copies, which the market does not
take though the blueprint's type has orders. The rest of this context is recalled from ESI's
documentation and not checked here, so it is **unverified** until P11-2: `GET
/contracts/public/{region_id}/` lists a region's public contracts in pages, without a login, with a
type, price, volume, start location, expiry, and whether the contract is for a corporation; `GET
/contracts/public/items/{contract_id}/` gives one contract's items, with quantity, whether each is
included or asked for, and blueprint-copy fields. That makes one request per contract for its items,
on top of the region's pages. A contract cannot be changed once issued, so its items stay the same
while it exists (recalled game rule, an inference for the cache).

## Decision
- Item-exchange contracts are a source: bought whole at their price, at their start location, and
  their items sold to buy orders as market goods are. Auctions and couriers are left out. A contract
  for a corporation, or one that asks for any item in return, is left out (plan).
- An item that no usable buy order takes is valued at 0, and the contract still counts if the rest
  pays its price with the profit asked for. Such items are left behind and shown in the details, as
  below. Chosen by the user. Blueprint copies count as such items whatever their type's orders
  (plan).
- A contract is bought whole, but only its items worth carrying go in the hold: items are taken in
  order of sale value per m³ until the hold is full, and the rest stay at the source. A contract is
  found when its viable volume fits. Chosen by the user.
- The viable volume is the smallest volume, taking items in that order, whose sale after tax pays
  the contract's price and `--min-profit`. Chosen by the user.
- The details list every item of the contract, sorted by sale value per m³, those needed for the
  viable volume in one colour, the other items carried in a second, and those left behind (no room,
  or no buy order) dimmed, so that an item valued at 0, such as an abyssal module, can still be
  seen and carried by choice. The contract's line gives two volumes: what pays (the viable volume)
  and the total. Chosen by the user; that "what pays" is the viable volume is the plan's reading of
  the user's answer.
- An item's volume is its type's packaged volume from the static data, as for market goods; the
  contract's own volume from ESI is shown as the total only where the items' volumes are missing
  (plan).
- Contracts at structures follow ADR 0009: left out without `--structures` (plan).
- `--contracts` turns them on; off by default until P11-2 has measured what they cost in tokens
  (plan). It is a flag in the filters form and in the saved settings.
- A contract's items are kept in the cache until the contract expires, and fetched only for
  contracts within the budget, at a place the From filter passes (plan). The hold cannot prune them
  before their items are known, since only what pays is carried.
- The flags of ADR 0014 and the bid filters of ADR 0020 apply to the items sold as they do to market
  goods (plan).

## Consequences
- A scan with contracts costs more tokens: a page per 1,000 contracts of each region (page size
  recalled, not checked) and a request per new contract worth fetching. The first scan of a region
  is the dear one.
- The fill of ADR 0013 gains a lot whose price cannot be split but whose items can be left behind;
  how it competes with market goods for the same bids and the hold is settled in P11-3, which may
  update this ADR.
- Items left at the source are paid for and not counted in the profit; their worth there is not
  estimated.
- An assembled ship's packaged volume is smaller than the room it takes assembled, so the volume of
  an assembled item is **unverified** as the static data gives it.
- The order export (ADR 0023) cannot copy a contract into multibuy; the details name it instead.
- Whether an assembled item in a contract can be sold to a buy order is **unverified**.

## Alternatives
- The whole contract in the hold, with the viable volume for information only: not chosen.
- Break-even as the viable volume: not chosen.
- Leaving out a whole contract that holds any item without a usable buy order: not chosen.
- Leaving out contracts with abyssal modules or blueprint copies only: not chosen.
- Contracts on by default: not chosen before the cost is measured.
