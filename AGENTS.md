# Saga Genealogy

Saga is a genealogy program written in Rust. Its core was ported from Gramps 6.0.8; since 2026-12-31 it no longer follows Gramps, by decision of the user. When in doubt about a behaviour, the user decides, not Gramps: `.claude/rules/porting.md` says where to look first.

The rules live in `.claude/rules/`, one file per topic: `architecture.md`, `porting.md`, `ledger.md`, `rust.md`, `data.md`, `writing.md` and `subagents.md`. They apply to humans and agents alike. Claude Code loads `.claude/rules/` directly; the includes below load them for agents that read `AGENTS.md`.

@[architecture](.claude/rules/architecture.md)
@[porting](.claude/rules/porting.md)
@[ledger](.claude/rules/ledger.md)
@[rust](.claude/rules/rust.md)
@[data](.claude/rules/data.md)
@[writing](.claude/rules/writing.md)
@[subagents](.claude/rules/subagents.md)

## How a request becomes a pull request

Every feature, change of behaviour or bug fix follows the `production-flow` skill: `.claude/skills/production-flow/SKILL.md`. Read it before writing code. In short: a specification and a mock-up that the user approves together, then the tests, the code, a comparison of the screens with the mock-up, a review on this computer, and only then the pull request, which the user alone decides to merge. A bug or a small change goes straight to the tests. For a contributor other than the maintainer, the issue takes the place of the specification.

## Where things are

| Path | What it is |
|---|---|
| `docs/cadrage.md` | Project framing: vision, method, architecture, roadmap (in French) |
| `README.md`, `docs/guide/` | What the users of Saga read, in English and in French |
| `CONTRIBUTING.md` | How to build Saga and take part |
| `docs/architecture.md` | The layers, the crates and where new code goes |
| `upstream/` | Gramps 6.0.8, where the core comes from; the tests read its example files. Read only; recreate with `just fetch-upstream` |
| `docs/specs/` | One specification per screen or feature, kept up to date with what Saga does and approved by the user before its code (in French) |
| `port/upstream.md` | The pinned Gramps version and commit |
| `port/ledger.md`, `port/ledger/units/` | The record of the port, closed: one line per Gramps unit, with what became of it and the test that proves it |
| `port/notes.md` | Decisions and pitfalls, by milestone |
| `port/plans/` | The work plan of each stage |
| `crates/` | The Rust crates |
| `private/` | Real family trees, for local testing only. Ignored by git |

## Commands

While working, run only the tests of what changed. Run `just check` once, on the final code, before opening the pull request. It runs, in order:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
python3 port/tools/ledger-check.py
python3 port/tools/po-check.py
python3 port/tools/layers-check.py
python3 port/tools/errors-check.py
python3 port/tools/size-check.py
python3 port/tools/app-check.py
```

`just` lists every recipe.
