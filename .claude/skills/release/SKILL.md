---
name: release
description: Prepare a Saga Genealogy release version bump and validate its bilingual release notes. Use when asked to prepare, bump, or verify a new release (Cargo.toml, CHANGELOG.md, CHANGELOG.fr.md, release notes).
---

# Prepare a release

Follow the release process in `CONTRIBUTING.md` and the bilingual writing rules in `.claude/rules/writing.md`.

## Steps

1. Choose the version number: bump the minor number for new features, the patch number for corrections alone.
2. In `Cargo.toml` under `[workspace.package]`, update `version` to the new number.
3. In `CHANGELOG.md` and `CHANGELOG.fr.md`, replace the top heading (`## Next version` / `## Prochaine version`) with `## <version> (<Month YYYY>)` / `## <version> (<mois YYYY>)`, matching previous entries. Keep user-facing descriptions in plain words without code identifiers.
4. Run `python3 packaging/release-notes.py` (or pass the version explicitly) and verify that both English and French sections render cleanly with no missing headings or install-note mismatches.
5. Run `just check` once, before opening the pull request. Building with the new version also updates `Cargo.lock`: commit it with `Cargo.toml`.
6. After the pull request is merged, remind the maintainer to run the "Release" workflow manually on `main` to create the draft release, then publish it on GitHub.
