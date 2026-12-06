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

## Open questions

When work has an unresolved question, present it as a dialog of options rather than choosing
silently or writing around it in the summary. If several are open, ask them together in one dialog.

When asked to implement something, ask the questions first, then carry the implementation through to
the end. Once the questions are answered, continue and do not stop to ask again. If an answer turns
out not to apply, or a fresh obstacle appears, ask for the desired action in a dialog with suggestions.

When work is pending and nothing is unresolved, offer it as a dialog rather than starting it or
waiting to be told. State the scope options concretely, such as one phase, one item within a phase,
or everything pending, so the choice is about how far to go rather than whether to ask.

When a piece of work is finished, offer to commit it in a dialog before offering the next pending
work. Commit only on an answer that says to, and keep unrelated changes in separate commits when
there are any to keep apart.

## Language

Keep the writing objective and verifiable.

- No editorial framing. Avoid openers like "Good news:", "Worth noting:", "Interesting:", and
  adjectives that praise or disparage work ("excellent", "the subtlest one", "a real find").
- Do not narrate the process. Write the finding, not "Let me look at…" or "I explored this and
  found…".
- State an inference as an inference and an observation as an observation, and name which is which.
  The distinction has repeatedly mattered here, as when an arithmetic model of a layout passed its
  own tests while the rendered screen was broken.
- Give a recommendation as a recommendation, with the reason, rather than asserting a verdict.
- Report a claim that turned out to be wrong as a correction, plainly and early.

## Commands

Never run `sudo`, or any other route to root privileges. Installing or configuring system packages
is a human action. When a tool needed for a task is missing, report what is missing and what it
would be used for, and stop there.

A user namespace that maps root, such as `unshare -r`, counts as a route to root privileges, also as
a test of whether it is available.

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
