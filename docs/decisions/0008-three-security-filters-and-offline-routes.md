# 8. Three security filters and offline routes

- Status: Accepted
- Date: 2026-11-30, updated 2026-12-01
- Chosen by: user; endpoints exempt from the route floor, Zarzakh exclusion: plan

## Context
Systems differ in risk both where one trades and on the way. The static data has every stargate.

## Decision
- Three filters on displayed security: source, destination, and a floor for the route. All default
  to 0.5 and above.
- The route floor applies to the systems between the ends. The ends have their own filters.
- Routes are found offline, by breadth-first search from each source over the systems that meet the
  floor. Jumps are the fewest within it. Without such a route there is no deal.
- Zarzakh is never used as transit.

## Consequences
- Displayed security rounds 0.45 to 0.5, so such systems pass a floor of 0.5. The user confirmed
  that this is what the floor has to mean.
- ESI's route endpoint is not used. The user reports its `secure` route as wrong compared with the
  game and Dotlan, and it was: Jita to Amarr is 45 by ESI, and 34 both here and by Dotlan.
- eve_lpstore's `best_routes` is not copied: it keeps one route per system, and its gate counts can
  be too high.
- Wormholes, jump bridges, and jump drives are not modelled.

## Alternatives
- Filtering the endpoints only, with the lowest security shown.
- Preferring the safest route, with its lowest security as a column.
