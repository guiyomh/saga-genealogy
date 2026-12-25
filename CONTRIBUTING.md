# Contributing to Saga

This page is for those who want to build Saga from its source code or take part in it. To use Saga, read the [README](README.md) and the [guide](docs/guide/en/README.md).

Saga ports the core of Gramps 6.0.8 (data model, file formats, calculations and tests) to Rust, unchanged in behaviour but for recorded decisions, and gives it a new user interface.

## Report a problem

Write on the [issues page](https://github.com/guiyomh/saga-genealogy/issues). Give the version of Saga, your system, what you did and what happened. Never attach a real family tree: the page is public.

## Set up

You need a recent stable Rust toolchain, Python 3, git, [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and, optionally, [just](https://github.com/casey/just) to run the commands of the `justfile`.

The application is built on [GPUI](https://gpui.rs) and gpui-component, which need:

- on macOS, Xcode with its Metal Toolchain, which compiles the shaders (`xcodebuild -downloadComponent MetalToolchain`);
- on Linux, the development packages of X11, Wayland, xkbcommon, fontconfig and FreeType. The list continuous integration installs is in `.github/workflows/tests.yml`.

On Windows, the code compiles, but Saga is not supported.

Fetch the pinned Gramps reference into `upstream/` with `just fetch-upstream`, or by hand. It is never committed:

```bash
port/tools/fetch-upstream.sh
```

## Run Saga

The application is the crate `saga-app`. Run it, optionally with a tree to open:

```bash
cargo run --release -p saga-app -- path/to/tree.saga
```

`RUST_LOG` sets what it logs, for example `RUST_LOG=debug`.

The command line is the crate `saga-cli`, whose program is `saga`. It takes the options of the `gramps` command for the parts that are ported.

`saga mcp <tree>` lets an AI assistant read a tree. After `cargo build --release -p saga-cli`, declare it with `claude mcp add saga -- <repository>/target/release/saga mcp <tree>.saga` in Claude Code, or `gemini mcp add -s user saga <repository>/target/release/saga mcp <tree>.saga` in Gemini CLI. What the assistant reads is sent to the company that runs it: the living people and the private records are left out, unless `--with-living` or `--with-private` is added.

With `--write` the assistant can also change the tree, which must then be closed in Saga. Each change is prepared and shown first; `save_changes` alone writes, and the assistant's program asks you before it. Do not allow that tool once and for all, nor run Gemini CLI with `--trust` or `--yolo` on it: nothing would be asked any more. The tree is copied before the first change of each session, beside its file or in the folder of the backups.

## Check your changes

Run what continuous integration runs, with `just check` or by hand:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check licenses
python3 port/tools/ledger-check.py
python3 port/tools/po-check.py
python3 port/tools/layers-check.py
```

Continuous integration tests a pull request on Linux only. The three systems, Linux, macOS and Windows, are tested each night when `main` has changed, and before a release. When a change depends on the system (paths, files, windows), run the workflow "Three systems" by hand on its branch, from the Actions page or with `gh workflow run platforms.yml --ref <branch>`.

Continuous integration does not build or test Saga when a pull request only changes Markdown files and `docs/` (`.github/code-changed.sh`).

## Build the packages

- **macOS**, on a Mac with an Apple processor: `packaging/macos/bundle.sh` makes `target/package/Saga.app`; with `--dmg`, it makes a disk image too.
- **Debian and Ubuntu**: `packaging/linux/deb.sh` makes a `.deb` package in `target/package/`.

## Find your way around

| Path | Content |
|---|---|
| `crates/` | The Rust crates of Saga |
| `packaging/` | What makes the packages: macOS bundle, Debian package, icons |
| `docs/guide/` | The guide for users, in English and in French |
| `docs/architecture.md` | The layers, the crates and where new code goes |
| `docs/cadrage.md` | The project framing (vision, method, architecture and roadmap), in French |
| `port/upstream.md` | The pinned Gramps version |
| `port/ledger.md`, `port/ledger/units/` | The port ledger: one line per Gramps unit |
| `port/notes.md` | Decisions, pitfalls and every deviation from Gramps |
| `port/tools/` | Scripts that fetch `upstream/` and maintain the ledger |
| `port/plans/` | Work plans of each stage |
| `upstream/` | Gramps 6.0.8, fetched locally, never modified |

## Rules

Read [CLAUDE.md](CLAUDE.md) and the rules in [.claude/rules/](.claude/rules/) first: they apply to humans and agents alike.

What users read (`README.md`, `docs/guide/`) exists in English and in French. Change both; if you only write one of the two languages, say so in your pull request. The screenshots show an invented family: never use a real tree for them.

Contributions are made under the license of Saga, the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)).
