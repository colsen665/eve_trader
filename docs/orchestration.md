# Orchestration profile

Settings for running several tasks with agents (the `orchestrate` skill). The procedure is generic; this file and the
documents it names override it. `AGENTS.md` comes first where the two differ.

| Key | Value |
|---|---|
| Procedure | generic |
| Plans | `TODO.md`, section *Phases*, one `### Phase <n>: <title>` per phase. A task is a checkbox line whose text starts with its ID, `P<phase>-<k>`, such as `P8-2` or `P4.1-3`, followed by its title and its ADR numbers in parentheses. Tasks of phases 0 to 7 have no IDs; they are all done |
| Task table | None; each task's fields are indented lines under its checkbox line (see *Task specification*): `Depends on:`, `Areas:`, `Model:`, `Acceptance:`, `Drive:`, `Marks:`, `Decision:` |
| Exit task | `Marks: exit` on the phase's last task, usually the driven run or the record of a phase. Never started unless named |
| User-run tasks | `Marks: user-run, <what the user does>`, and every item under *To verify in game* and *To verify against ESI*. Every request to the live ESI is user-run (chosen by the user on 2026-12-05): the token budget is per address and shared with any other ESI client at that address. Left out of runs and reported |
| Status files | `TODO.md`, edited by the orchestrator only: the checkbox, the measurements and corrections under a task, and the decision log row. A task is done when its tests pass, its drive scenarios pass (*Driven check*), and its checkbox is `[x]`. Agents report their measurements in their final report, and the orchestrator writes them into `TODO.md` in the task's commit |
| Pre-assigned IDs | ADRs `docs/decisions/NNNN-kebab-title.md`, numbered on from the highest in the directory, assigned by the orchestrator when a task's `Decision:` line says one may be needed. Status `Accepted` once the user has chosen or confirmed it; *Chosen by* names user or plan, with the date, as ADR 0001 sets out |
| Docs agents update | The task's ADR (new or updated), `README.md` (options, keys, limitations, *Unverified*), `--help` and the view's help and footer, in the task's commit. Not `TODO.md` |
| Brief reading list | `AGENTS.md`, `docs/orchestration.md`, the ADRs the task names, the task's lines in `TODO.md` and the *To verify* items it touches, `README.md` sections for the areas touched |
| Quick CI | `cargo test --quiet && cargo clippy --all-targets -- -D warnings && cargo fmt --check && cargo build --lib --target wasm32-unknown-unknown && cargo clippy --lib --target wasm32-unknown-unknown -- -D warnings && cargo test --lib --target wasm32-unknown-unknown --no-run && cargo clippy --lib --profile test --target wasm32-unknown-unknown -- -D warnings && cargo clippy -p eve_trader_web --target wasm32-unknown-unknown -- -D warnings`, the two before the last compiling the browser tests, which need a runner to run. A task that changes the page also builds it with `trunk`, as README *The page* says; measured 2026-12-06 for the whole row, 565 tests: 10 s warm, of which the tests take about 9 s, on the second run after a first one; 89 s from an empty `target/`, one run, in a new worktree, with the page's dependencies (Ratzilla and the rest) among what is built, and not split by command. The figures of 2026-12-05 for the native commands alone were about 40 s cold and 9 s warm, with 509 tests |
| Full CI | The same commands, run by the orchestrator on the integrated branch after each batch and before each commit to `master`. A phase also ends with mutations of its new code, each caught by a failing test, recorded under its *Tests* task as earlier phases do; the tool used is not recorded in the repo |
| CI isolation | Met: the test server binds `127.0.0.1:0`, scratch directories are `$TMPDIR/eve_trader_<name>_<pid>` (`scratch_dir` in `src/esi/cache.rs`), and each worktree has its own `target/` |
| Max agents | 3 (chosen by the user on 2026-12-05) |
| Agent rules | No `sudo`, no user namespace mapping root. End what the task started, by PID (`AGENTS.md` *Commands*). No push, no tags, no commits to `master`, no bare `git stash`. No requests to the live ESI; test against the local test server (`src/esi/test_server.rs`). Any run of the program sets `XDG_CACHE_HOME`, `XDG_DATA_HOME`, `XDG_CONFIG_HOME` to a scratch directory, checked with `--verbose`, so the user's files and `target/release/eve_trader` in the main checkout are untouched. No edits to `TODO.md`. No reformatting of code the task did not touch. No paths of this machine, user names, or links outside the repo in tracked files |
| Commit | One commit per task. Title in the imperative, about 50 characters, no prefix; body wrapped near 78 columns, saying what changed in behaviour and what stays unverified; trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. The orchestrator commits only on the user's answer in a dialog |
| Integration target | `master` directly, chosen by the user on 2026-12-05: each task's commit lands on `master` after the full CI passes and the user answers the commit dialog. No push without the user's agreement |
| Merge rules | `TODO.md` is written only by the orchestrator. The option table in `src/cli.rs` and the README's option table are unions, in the table's order. Keys in the view's help and footer are unions. ADR numbers stay as assigned; the decision log stays in ADR order |
| Review focus | The option table against `--help` and the README (tests read both); keys against the help and footer; rate-limit groups, the token budget and the job stop in `src/esi` and `src/engine.rs`; remembered settings and saved files (`src/saved.rs`, `src/interest.rs`) and their defaults; the search and fill invariants of `src/deals` |
| Per-task review | `/code-review low` on each task's branch before its cherry-pick, and `/simplify` findings on the same branch; the findings worth acting on go back to the task's agent, which fixes its own commit and runs the Quick CI again. Tasks that change only documents (`TODO.md`, the ADRs, `README.md`, `docs/`) skip both. Chosen by the user on 2026-12-06 |
| Driven check | Every task that changes what the program shows or does when run: the terminal view, the command line's output and files, or the page. The orchestrator drives the release build of the task's commit before the landing dialog, and the result counts only from its run. Isolation: `XDG_CACHE_HOME`, `XDG_DATA_HOME` and `XDG_CONFIG_HOME` in a scratch directory, checked with `--verbose`, and `HTTPS_PROXY`, `HTTP_PROXY` and `ALL_PROXY` set to an unreachable local port so no request leaves the machine. The terminal view runs in tmux at 80x24 and 120x40, keys sent with `tmux send-keys`, screens captured with `tmux capture-pane -p -e`; the command line runs the binary with the task's options and captures its output and the files it writes. Order data and static data come from a copy the user provides, at the path kept in the gitignored `local/drive-data.txt`, asked of the user when it is missing; the orchestrator gives the path in the brief, and agents and drives copy it into the scratch directory and never write to it. A scenario is a `Drive:` line under the task: setup (size, data, options), inputs (keys or command), and what the screen or output must show. Agents run their scenarios once the same way before reporting. The page: the orchestrator builds the task's commit with `trunk build --release` and serves it on `127.0.0.1`; the user opens it and reports, since this machine has no browser, and its scans fetch the live ESI under the user's token budget, so each page check is asked in a dialog. A live test against ESI from the program runs only between phases, with the user's approval each time. Sessions, programs and servers are ended by PID. Chosen by the user on 2026-12-09 |
| Security reviews | None planned; a task would carry `Marks: security review`. Threat model: ESI responses and the static data export are untrusted input, and text sent to the terminal (OSC 52) must not carry escape sequences from it. The repository is public: a fork, a pull request from one, or a push to any branch other than `master` must not reach the deploy job's permissions (`pages: write`, `id-token: write`) or the `github-pages` environment, and the deployed page must not run content an attacker controls. Reports go under the task in `TODO.md`. Reviewers and verifier on Fable at `high` |
| Hygiene | Scratch directories `$TMPDIR/eve_trader_*`, some of which tests leave; tmux sessions, programs and `trunk` servers started for drives, ended by PID; agent worktrees and their `target/` removed after integration |
| Not met | P1: no open task has an ID or fields yet; new tasks get them under the rule in `AGENTS.md`, and `orchestrate` fills the gaps for a run. P3: no separate quick check; the whole check takes under a minute, so agents run it in full. P7: no task suggests a model yet; the orchestrator proposes one per task when it plans the waves |

## Task specification

Every new or changed task meets this before `orchestrate` runs it. `orchestrate` checks it for each task in scope and
leaves out a task that still lacks a required field. In `TODO.md` a task looks like this:

```markdown
- [ ] P8-2 Title of the task (0027)
      Depends on: P8-1. Areas: src/tui, README.md. Model: Sonnet/medium.
      Acceptance: the tests it adds and the scenarios that must pass.
      Drive: the size and data; the keys or the command; what the screen or output must show.
      Marks: full CI. Decision: may need one, 0027 pre-assigned.
      What to build and why, as earlier phases describe it.
```

| # | Field | Required | Where and how it is written in this project |
|---|---|---|---|
| T1 | ID and title | yes | The checkbox line: `P<phase>-<k>`, the title, the ADR numbers in parentheses |
| T2 | Depends on: task IDs, or "none" | yes | `Depends on:` line. A phase that starts after another, as phase 4.1 did, names that phase's last task |
| T3 | Specification: what to build and why, the decisions it follows | yes | The text under the task and the ADRs it names |
| T4 | Acceptance: the tests and scenarios that must pass, the tests the task adds, and its drive scenarios for the driven check | yes | `Acceptance:` line, or the phase's *Tests* task named there; one `Drive:` line per scenario (*Driven check*), or `Drive: none` and why |
| T5 | Areas touched: modules, files or shared code it changes | yes | `Areas:` line, as paths under `src/` and the documents |
| T6 | Size: fits one agent, or the parts it is split into | yes | One task fits one agent; a larger one is split into tasks with their own IDs |
| T7 | Model and effort suited to its complexity | recommended | `Model:` line, `<model>/<effort>` |
| T8 | Marks: exit task, user-run (and what the user does), needs from the user, full CI, security review | when they apply | `Marks:` line: `exit`, `user-run, <what>`, `needs <what> from the user`, `full CI`, `security review` |
| T9 | Whether it may need a new decision (an ID is then pre-assigned) | yes | `Decision:` line: `none`, or `may need one, NNNN pre-assigned` |
