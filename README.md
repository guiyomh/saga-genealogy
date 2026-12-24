# Saga Genealogy

Saga Genealogy is a free and open-source genealogy program. It ports the core of Gramps (data model, file formats, calculations and tests) to Rust, unchanged in behaviour, and gives it an entirely new, modern user interface.

Your data stays on your computer, in open formats (GEDCOM and Gramps XML). A file that goes from Gramps to Saga and back loses nothing.

## Status

The port has just started: the repository holds the project foundations (pinned Gramps reference, ledger of every Gramps unit to port, empty core crates, continuous integration). There is nothing to use yet. Progress is tracked unit by unit in [port/ledger.md](port/ledger.md).

The project framing (vision, method, architecture and roadmap) is in [docs/cadrage.md](docs/cadrage.md), in French.

## License

Saga is licensed under the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)). It derives from Gramps, which is licensed under the GNU General Public License, version 2 or later; see [NOTICE](NOTICE).

## Getting started

Requirements: a recent stable Rust toolchain, Python 3, git, [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and, optionally, [just](https://github.com/casey/just) to run the project commands of the `justfile`.

Fetch the pinned Gramps reference into `upstream/` (it is never committed), with `just fetch-upstream` or:

```bash
port/tools/fetch-upstream.sh
```

Run the checks that continuous integration runs, with `just check` or by hand:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check licenses
python3 port/tools/ledger-check.py
```

## The desktop application

The application is the crate `saga-app`, on [GPUI](https://gpui.rs) and gpui-component (stage 7, [port/plans/etape-7.md](port/plans/etape-7.md)). Run it, optionally with a tree to open:

```bash
cargo run --release -p saga-app -- path/to/tree.saga
```

Building it needs, on macOS, Xcode with its Metal Toolchain, which compiles GPUI's shaders (`xcodebuild -downloadComponent MetalToolchain`); on Linux, the development packages of X11, Wayland, xkbcommon, fontconfig and FreeType (the list continuous integration installs is in `.github/workflows/ci.yml`). `RUST_LOG` sets what the application logs, for example `RUST_LOG=debug`.

## Packages

`packaging/macos/bundle.sh` makes `target/package/Saga.app` (with `--dmg`, a disk image too), and `packaging/linux/deb.sh` a package for Debian and Ubuntu. Both need `upstream/`, for the example tree. Nothing is published yet ([port/plans/etape-9.md](port/plans/etape-9.md)).

## Repository layout

| Path | Content |
|---|---|
| `crates/` | The Rust crates of Saga |
| `packaging/` | What makes the packages: macOS bundle, Debian package, icons |
| `port/upstream.md` | The pinned Gramps version |
| `port/ledger.md`, `port/ledger/units/` | The port ledger: one line per Gramps unit |
| `port/notes.md` | Decisions, pitfalls and every deviation from Gramps |
| `port/tools/` | Scripts that fetch `upstream/` and maintain the ledger |
| `port/plans/` | Work plans of each stage |
| `docs/` | Project documents |
| `upstream/` | Gramps 6.0.8, fetched locally, never modified |

Contributions are welcome under the same license. Read [CLAUDE.md](CLAUDE.md) and the rules in [.claude/rules/](.claude/rules/) first: they apply to humans and agents alike.
