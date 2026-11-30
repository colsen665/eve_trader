# 1. Record decisions

- Status: Accepted
- Date: 2026-11-30
- Chosen by: user

## Context
The design was settled in a round of questions before any code was written. The reasons have to
survive into later sessions, for people and for coding agents.

## Decision
- One ADR per decision, in `docs/decisions/NNNN-kebab-title.md`, with Status, Date, Chosen by,
  Context, Decision, Consequences, and Alternatives.
- *Chosen by* says whether the user chose it or the plan proposed it. An inference or an unverified
  assumption is named as one.
- A superseded ADR is kept and marked `Superseded by NNNN`.
- `TODO.md` holds the decision log, one row per ADR, and the tasks. Every task names its ADRs.
- `AGENTS.md` is the entry point for agents. `CLAUDE.md` only imports it.

## Consequences
- A change to behaviour or design comes with a new or updated ADR and its row in `TODO.md`.

## Alternatives
- Keeping decisions in `TODO.md` alone: they would be mixed with task notes and harder to find.
