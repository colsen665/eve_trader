# 7. Wildcards at either end

- Status: Accepted
- Date: 2026-11-30
- Chosen by: user

## Context
A full scan fits the quota (ADR 0003), so neither end has to be fixed.

## Decision
Source and destination are each `any`, a region, or a solar system. `any` is limited by security and
by maximum jumps. `region:` and `system:` prefixes settle a name that is both. Since 2026-12-06 each
end takes a list of these, separated by commas (ADR 0028).

## Consequences
- Any to any scans every region with an eligible system.
- When one end is fixed, regions beyond the maximum jumps from it are not fetched.

## Alternatives
- Wildcard source only.
- Also entering the ship's current system, so the trip to the source counts.
