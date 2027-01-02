# Contributing to Saga

This page is for those who want to build Saga from its source code or take part in it. To use Saga, read the [README](README.md) and the [guide](docs/guide/en/README.md).

Saga is written in Rust. Its core (data model, file formats, calculations and tests) was ported from Gramps 6.0.8. Saga now follows its own way: Gramps is where it comes from, no longer the model it follows.

## Report a problem

Write on the [issues page](https://github.com/guiyomh/saga-genealogy/issues), in English or in French: a form asks for what is needed. Never attach a real family tree: the page is public. A security problem is reported in private: see [SECURITY.md](SECURITY.md).

Everyone who takes part follows the [code of conduct](CODE_OF_CONDUCT.md).

## Propose a change

1. For anything larger than a small correction, open an issue first, so that you do not work for nothing: the maintainer decides how Saga behaves, and some parts are already in work.
2. Fork the repository, make a branch, and keep one subject per pull request.
3. [Set up](#set-up) and [check your changes](#check-your-changes). A correction comes with a test that fails without it.
4. The maintainer's own work goes through a specification approved before the code (`docs/specs/`, in French). You need not write one: the issue takes its place.
5. Open the pull request against `main`. You can write it in English or in French; the code, the comments and the commit messages are in English.

`main` is protected: a change enters it through a pull request, once the check "CI passed" is green. For your first pull request, continuous integration may wait for the maintainer to start it. Only the maintainer merges.

You may work with an AI assistant. You answer for what you send: read it, run it, and be able to explain it.

Not a developer? Reporting a problem, correcting the guide or trying Saga on Windows and Linux helps as much.

## Set up

You need a recent stable Rust toolchain, Python 3, git, [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and, optionally, [just](https://github.com/casey/just) to run the commands of the `justfile`.

The application is built on [GPUI](https://gpui.rs) and gpui-component, which need:

- on macOS, Xcode with its Metal Toolchain, which compiles the shaders (`xcodebuild -downloadComponent MetalToolchain`);
- on Linux, the development packages of X11, Wayland, xkbcommon, fontconfig and FreeType. The list continuous integration installs is in `.github/workflows/tests.yml`.

On Windows, it needs nothing more than the Rust toolchain and the Microsoft C++ build tools that Rust asks for.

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

`saga mcp <tree>` lets an AI assistant read a tree. After `cargo build --release -p saga-cli`, declare it with `claude mcp add saga -- <repository>/target/release/saga mcp <tree>.saga` in Claude Code, or `gemini mcp add -s user saga <repository>/target/release/saga mcp <tree>.saga` in Gemini CLI. The packages hold the same program: the guide (`docs/guide/en/ai-assistant.md`) gives its place on each system. What the assistant reads is sent to the company that runs it: the living people and the private records are left out, unless `--with-living` or `--with-private` is added.

With `--write` the assistant can also change the tree, which must then be closed in Saga. Each change is prepared and shown first; `save_changes` alone writes, and the assistant's program asks you before it. Do not allow that tool once and for all, nor run Gemini CLI with `--trust` or `--yolo` on it: nothing would be asked any more. The tree is copied before the first change of each session, beside its file or in the folder of the backups.

## Check your changes

Run what continuous integration runs, with `just check` or by hand:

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

## Continuous integration

![What starts each workflow, and what it runs](docs/images/ci-triggers.png)

| Workflow | File in `.github/workflows/` | When it runs |
|---|---|---|
| CI | `ci.yml` | Each push to a pull request or to `main`. A new push to a pull request stops the run of the last one |
| Three systems | `platforms.yml` | Each night when `main` has changed since the last night that passed, or by hand |
| Coverage | `coverage.yml` | Each night when `main` has changed since the last night that passed, on a pull request that changes this file (new versions of actions aside), or by hand |
| CodeQL | `codeql.yml` | Each week, on a pull request that changes this file (new versions of actions aside), or by hand |
| Packages | `package.yml` | By hand, for one system or all, and as a part of "Release" |
| Release | `release.yml` | By hand only. Publishing the draft it makes is done on GitHub's page |
| Retry without a machine | `retry.yml` | After "Packages", "Release" or "Three systems", when GitHub had no machine for a job, often a Mac: it runs the stopped jobs again, three times at most. A run with a test that failed is left alone |

A pull request is tested on Linux only, on an ARM machine, the fastest GitHub gives for free; "Three systems" and "Release" test Linux on x64. When a change depends on the system (paths, files, windows), run "Three systems" by hand on its branch, from the Actions page or with `gh workflow run platforms.yml --ref <branch>`. In the same way, no pull request makes the packages: when a change touches `packaging/`, run "Packages" by hand on its branch, for the systems concerned (`gh workflow run package.yml --ref <branch> -f system=linux`).

The tests are skipped when only files that they do not depend on change: texts, `docs/` (except the examples of `docs/specs/examples/`, which the tests read), the browser extension, the packaging of macOS and Linux, the tools of `port/`, the web site, the other workflows. `.github/code-changed.sh` holds the list, to be changed when a crate starts to read one of these files; a file it does not name is tested. A pull request that only gives the actions of the workflows a new version, as Dependabot does, builds and tests nothing: the quick checks run with the new versions, "Three systems" tests with them the next night, and "Packages" uses them at the next release. The job "CI passed" sums up the others, skipped tests included: it is the only check that `main` requires, so a new job of `ci.yml` must be added to what it needs.

"Coverage" measures which lines of the Rust code the tests run, on Linux, with [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov), and sends the result to [Codecov](https://app.codecov.io/gh/guiyomh/saga-genealogy). It builds everything again, so it does not run for each pull request, and `main` does not require it. `codecov.yml` keeps Codecov from commenting on pull requests. To measure one crate on your machine: `cargo llvm-cov -p saga-date --open`.

"CodeQL" looks for security faults in the Rust code, the browser extension, the scripts and the workflows. It shows them to the maintainer in the Security tab of the repository, and `main` does not require it.

Dependabot (`.github/dependabot.yml`) opens pull requests that update the dependencies each month: one for the crates, one for GPUI, and one for the actions of the workflows. `image` and `windows-registry` follow the version GPUI uses, so they are moved by hand with it. The correction of a known vulnerability comes on its own, without waiting for the month. These pull requests are tested and merged like the others.

![The steps of the tests](docs/images/ci-tests.png)

These steps are in `tests.yml`, which "CI", "Three systems" and "Release" call. The tests are those of `cargo test`, but `.github/run-tests.py` runs four test programs at a time.

![How the installers are made and tried on each system](docs/images/ci-installers.png)

## Build the packages

- **macOS**, on a Mac with an Apple processor: `packaging/macos/bundle.sh` makes `target/package/Saga.app`; with `--dmg`, it makes a disk image too.
- **Debian and Ubuntu**: `packaging/linux/deb.sh` makes a `.deb` package in `target/package/`.
- **Windows**, in Git Bash with [NSIS](https://nsis.sourceforge.io) installed: `packaging/windows/installer.sh` makes an installer in `target/package/`.

## The Geneanet extension

`extension/geneanet/` is the source of the extension for Firefox and Chrome; `extension/geneanet/chrome/` holds what differs in Chrome. `python3 extension/package.py` (`just extension-package`) makes, in `target/extension/`, a folder and a zip for each browser: Chrome loads `target/extension/saga-geneanet-chrome`. `just extension-test` runs its tests, with [Node.js](https://nodejs.org). Each site has its reader: `page.js` and `sheet.js` for Geneanet, `familysearch-page.js` and `familysearch.js` for FamilySearch. It talks to Saga through `link.js`, whose other side is `crates/saga-net/src/browser.rs`: the port and the version of the protocol change together.

## The web site

`site/` is the source of the web site, made with [Hugo](https://gohugo.io) (the version is in `.github/workflows/site.yml`) and hosted by GitHub Pages. The texts of the home page are in `site/content/fr/_index.md` and `site/content/en/_index.md`, in the two languages; the guide and what is new are not copied there: Hugo reads `docs/guide/` and the changelogs.

`just site` shows it on this computer with the guide of your checkout. `just site-build` builds it as it is online: the guide, what is new, the number and the files to download are those of the latest version published on GitHub, so that the site never announces what is only in `main`. `site/check.py` then looks for links that lead nowhere, pages missing in one language and anything asked of another site.

It goes online when a version is published, or with "Run workflow" on the "Web site" workflow after a change of its looks, or after a file is added to a version already published, such as the `.dmg`. Its pictures (`site/assets/captures/`) show the published version and an invented family.

## Make a release

1. In `CHANGELOG.md` and `CHANGELOG.fr.md`, replace the heading "Next version" ("Prochaine version") with the number and the date, and give `Cargo.toml` the same number. The middle number goes up for new features, the last one for corrections alone.
2. Check the text with `packaging/release-notes.py`, which joins what is new with how to install (`packaging/release-notes.md` and `.fr.md`).
3. Once merged, run "Release" by hand on `main`. It makes a draft that only the maintainer sees; publishing it is done on GitHub's page.
4. GitHub often has no Mac to give, so "Release" does not wait for one unless its box is ticked. The summary of the run gives the commands that test Saga and make the disk image on your Mac: add `Saga-<version>.dmg` to the draft before you publish it. Saga offers it to those who look for updates on a Mac.

## Find your way around

| Path | Content |
|---|---|
| `crates/` | The Rust crates of Saga |
| `extension/` | The browser extension that takes people and images from Geneanet |
| `site/` | The web site |
| `CHANGELOG.md`, `CHANGELOG.fr.md` | What each version changes for users |
| `packaging/` | What makes the packages: macOS bundle, Debian package, icons |
| `docs/guide/` | The guide for users, in English and in French |
| `docs/architecture.md` | The layers, the crates and where new code goes |
| `docs/cadrage.md` | The project framing (vision, method, architecture and roadmap), in French |
| `docs/specs/` | One specification per screen or feature, kept up to date and approved before its code, in French |
| `port/upstream.md` | The pinned Gramps version |
| `port/ledger.md`, `port/ledger/units/` | The record of the port, closed: one line per Gramps unit |
| `port/notes.md` | Decisions and pitfalls |
| `port/tools/` | Scripts that fetch `upstream/` and check the repository |
| `port/plans/` | Work plans of each stage |
| `upstream/` | Gramps 6.0.8, fetched locally, never modified |

## Rules

Read [AGENTS.md](AGENTS.md) (imported by [CLAUDE.md](CLAUDE.md)) and the rules in [.claude/rules/](.claude/rules/) first: they apply to humans and agents alike. Reusable workflows live in [.claude/skills/](.claude/skills/) and are shared with Antigravity via `.agents/skills.json`. Where they speak of "the user", read the maintainer: ask in the issue or in the pull request.

What users read (`README.md`, `CHANGELOG.md`, `docs/guide/`) exists in English and in French. Change both; if you only write one of the two languages, say so in your pull request. The screenshots show an invented family: never use a real tree for them.

Contributions are made under the license of Saga, the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)).
