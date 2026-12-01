# 22. Sales tax by station

- Status: Accepted
- Date: 2026-12-01
- Chosen by: user for the table and the rate; plan for the rest, confirmed by the user on review

## Context
ADR 0004 takes one sales tax for every station. CCP's notes of 2026-11-06 reduce it at Amarr VIII
(Oris) - Emperor Family Academy, station 60008494, and its article of 2026-10-28 says 50% for six
months. At Accounting 5 the difference is 1.6875% of the sale.

## Decision
- The program has a table of stations with a sales tax of their own: the station, the share of the
  usual tax, and the end. It starts with station 60008494, at 50%. CCP's text is trusted without a
  check in game, so the rate and the end are **unverified**.
- The share multiplies the usual tax of the Accounting level. That CCP's "50%" multiplies rather than
  subtracts is a reading, and **unverified**.
- The end is 2027-05-10 at 00:00 in EVE time, which is UTC, so 2027-05-09 is the last day. It is six
  months after the release on 2026-11-10, by inference. It is compared with the time of each search
  and of each re-check, not with that of the build.
- The tax is that of the place the goods are delivered to, not of the station where the buy order was
  placed. That is an inference, and **unverified**.
- A bound uses the lowest tax of any place in the delivery system. The fill, the lowest profitable
  bid, and the minimums use the tax of the place itself.
- A station with a tax of its own is filled for itself, with or without orders of its own. It stands
  for no other station, and none stands for it.
- The report and the details say which rate was used, beside the usual one and the end, and that it is
  unverified. Another delivery place with a tax of its own says the same beside its profit.

## Consequences
- Hauls that lose ISK at the usual tax are found where the lower one makes them profitable.
- The rows of one haul can have different profits for the same sale. The best by the sort key is the
  one shown, and the others keep the profit at their own tax.
- A haul that becomes the best of its source can take others in as its other places, or stop doing so,
  and it moves others off the end of the list (ADR 0019).
- Which other places a row has depends on which pairs were filled beyond the last row. Pairs with
  higher bounds move that, so the other places of a row that has nothing to do with the station can
  differ.
- A station that the static data does not place in a system has the usual tax.
- A haul that is searched for before the end and sold after it is taxed more than was said. The list
  on screen keeps the tax it was found with until it is searched or re-checked again.
- Another end, or another station, needs a new version of the program.
- Broker fees, which the same notes reduce, and the Exordium safety tax are not modelled.

## Alternatives
- The usual tax everywhere: profits too low there, and hauls that are missing.
- The stations and rates as a setting: no new version when they change, and one more thing to keep
  right.
- 2027-05-10 as the last day: profits too high on that day if the reduction ends with it. Leaving the
  day out makes them too low on it if it does not.
- The lower tax of the station where the buy order was placed: the other reading of the same text.
