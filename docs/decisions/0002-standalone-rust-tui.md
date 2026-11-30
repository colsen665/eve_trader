# 2. Standalone Rust TUI

- Status: Accepted
- Date: 2026-11-30
- Chosen by: user

## Context
eve_lpstore, by the same owner, has an ESI client with rate-limit handling, a static data loader, a
security filter, and a ratatui view. It fetches orders per item and walks pages one at a time.

## Decision
A standalone Rust crate with a ratatui view and a text report. Modules are copied from eve_lpstore
and adapted. eve_lpstore is not changed.

## Consequences
- A fix to a copied module has to be carried over by hand, in either direction.
- The client can change freely where a whole-region download needs it (ADR 0003).

## Alternatives
- A crate shared by both programs: no duplication, but eve_lpstore has to be refactored first.
- Command line only: no interactive sorting or re-checking.
- A local web server: none of the ratatui code carries over.
