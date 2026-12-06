# 17. User-Agent without a contact until publication

- Status: Accepted
- Date: 2026-11-30
- Chosen by: user

## Context
ESI asks every client for a way to reach whoever runs it. The project has no public repository yet,
and tracked files hold no personal data.

## Decision
The User-Agent is `eve_trader/<version>`. The repository URL from `Cargo.toml` is added when the
project is published.

On 2026-12-06 the user chose to publish the project as `colsen665/eve_trader` on GitHub, and the URL
is now in the User-Agent: `eve_trader/<version> (+https://github.com/colsen665/eve_trader)`. It is
built at compile time from `version` and `repository` in `Cargo.toml` (`USER_AGENT` in
`src/esi/mod.rs`) and is sent by the ESI client and by the static data download. The browser build
sends it as `X-User-Agent` (ADR 0027). It names the program, its version, and the repository, and no
person.

## Consequences
- Until publication CCP could not reach the operator from the header; from 2026-12-06 it can reach
  the repository.

## Alternatives
- A URL that does not exist yet.
- A contact read from a gitignored local file.
