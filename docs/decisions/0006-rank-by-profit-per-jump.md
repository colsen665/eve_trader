# 6. Rank by net profit per jump

- Status: Accepted
- Date: 2026-11-30
- Chosen by: user; the zero-jump rule: plan

## Context
Total profit alone favours long hauls.

## Decision
The default order is net profit divided by jumps from source to delivery. A haul within one system
counts as 1 jump. Profit, ROI, and ISK per m³ are the other sort keys.

## Consequences
- Jumps are not time. Warp distances, align times, and docking are left out.
- Jumps to the source are left out, since the ship's position is not known.

## Alternatives
- Profit per trip, return on capital: available as sort keys.
- Profit per hour: needs ship align time and warp speed.
