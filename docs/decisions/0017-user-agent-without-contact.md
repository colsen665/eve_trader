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

## Consequences
- Until then CCP cannot reach the operator from the header.

## Alternatives
- A URL that does not exist yet.
- A contact read from a gitignored local file.
