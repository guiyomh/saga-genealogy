# Saga Genealogy

Saga Genealogy is a free and open-source genealogy program. It ports the core of Gramps (data model, file formats, calculations and tests) to Rust, unchanged in behaviour, and gives it an entirely new, modern user interface.

Your data stays on your computer, in open formats (GEDCOM and Gramps XML). A complete Gramps XML export (`.gramps`) goes from Gramps 6.0 to Saga and back without losing data. It holds the paths of your media files, not the files themselves; the `.gpkg` packages of Gramps, which include them, are not supported yet.

## Status

Saga can be used from its source code, on macOS and Linux. No version is published yet: the first release is in preparation ([port/plans/etape-9.md](port/plans/etape-9.md)). Until then, keep a copy of your tree in another format, such as a Gramps XML export.

What works today:

- **Trees**: people, families, events, places, sources, media and notes, with undo and redo; a tree is one `.saga` file.
- **Exchange**: import of Gramps XML, GEDCOM and GeneWeb files; export to Gramps XML and GEDCOM.
- **Reports and charts**: Gramps' text reports, and Saga's own ancestor, descendant, fan and other charts, as PDF among other formats.
- **Books**: several reports in one PDF, in one of three themes (Album, Récit, Lignées).
- **Records**: the image of a record beside its source, and a first reading of its handwriting by a model that runs on your computer. That model is a separate download under its own licence, which allows research or evaluation only.
- **Command line**: `saga`, with the options of the `gramps` command for the parts that are ported.

What does not:

- Windows: the code compiles there, but it is not supported.
- Some of Gramps' import and export formats (CSV, vCard and others), and its third-party plugins.
- Saga's own texts exist in English and French only. The terms that come from Gramps have its translations.

Progress is tracked unit by unit in [port/ledger.md](port/ledger.md). The project framing (vision, method, architecture and roadmap) is in [docs/cadrage.md](docs/cadrage.md), in French.

## Install

Nothing is published yet, so you build the package yourself, after the steps of [Getting started](#getting-started).

**macOS**, on a Mac with an Apple processor: `packaging/macos/bundle.sh` makes `target/package/Saga.app`, to move to the Applications folder; with `--dmg`, it makes a disk image too. Saga is not signed with a paid Apple certificate, so macOS refuses to open a copy that was downloaded. To allow it, once:

1. Open Saga, and close the warning.
2. Open System Settings, then Privacy & Security.
3. Near the bottom, next to the message about Saga, click Open Anyway, and confirm.

**Debian and Ubuntu**: `packaging/linux/deb.sh` makes a `.deb` package in `target/package/`.

Both packages open `.saga` files with a double-click.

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
python3 port/tools/po-check.py
python3 port/tools/layers-check.py
```

## Run from source

The application is the crate `saga-app`, on [GPUI](https://gpui.rs) and gpui-component. Run it, optionally with a tree to open:

```bash
cargo run --release -p saga-app -- path/to/tree.saga
```

Building it needs, on macOS, Xcode with its Metal Toolchain, which compiles GPUI's shaders (`xcodebuild -downloadComponent MetalToolchain`); on Linux, the development packages of X11, Wayland, xkbcommon, fontconfig and FreeType (the list continuous integration installs is in `.github/workflows/ci.yml`). `RUST_LOG` sets what the application logs, for example `RUST_LOG=debug`.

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

## License

Saga is licensed under the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)). It derives from Gramps, which is licensed under the GNU General Public License, version 2 or later; see [NOTICE](NOTICE).
