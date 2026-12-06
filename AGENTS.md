# Agent instructions

## Overview

eve_trader finds profitable hauls between EVE Online stations from live ESI market data. It fills a
given cargo hold with goods bought at one station and sold at another, and ranks the results by net
profit per jump.

- `TODO.md` holds the decision log, the phases, and what is left to do. Keep it current: check a
  task when its tests pass, and record measurements and corrections under it.
- `docs/decisions/` holds the ADRs. Read the ones a task names before starting it. A decision that
  changes behaviour or design gets a new or updated ADR and its row in `TODO.md`, in the same commit.
- An assumption listed in `TODO.md` under *To verify in game* stays marked as unverified wherever it
  is documented until it is checked.
- Orchestration profile: docs/orchestration.md (multi-task runs with agents).
- A new or changed plan task meets the task specification in docs/orchestration.md (fields T1–T9).

## Language

Records in this repository (`TODO.md`, the ADRs, the README, commit messages), and the agent
reports they are written from, are written to be checked.

- State an inference as an inference and an observation as an observation, and name which is which.
  The distinction has repeatedly mattered here, as when an arithmetic model of a layout passed its
  own tests while the rendered screen was broken.
- Report a claim that turned out to be wrong as a correction, plainly and early, where the claim
  was recorded.

## Commands

End every process that a task started before reporting that it is done, including test runs that
hang, and by PID rather than by a name or path that can match something else.

## Verification

- Check numbers against the code or the running program before writing them down. Counts, sizes, and
  line numbers go stale, and a TODO that states a wrong number is worse than one that states none.
- Prefer an executed check over a reasoned one where either is cheap. If a harness is suspected
  rather than the program, say that the harness is the suspect and do not report the result either
  way.
- When formatting or linting is already inconsistent in the repo, compare against the baseline rather
  than requiring zero warnings, and do not reformat code the change did not touch.
