# Upstream reference

Saga ports Gramps 1:1. The reference is one frozen Gramps release, checked out in `upstream/` and never modified.

| Field | Value |
|---|---|
| Project | Gramps |
| Repository | https://github.com/gramps-project/gramps |
| Version | 6.0.8 |
| Tag | v6.0.8 |
| Commit | 13fdd22bf573fdf58ad519515c6ed90eb54dbc83 |
| Release date | 2026-04-09 |
| Gramps XML format | 1.7.2 |
| License | GPL v2 or later |

Recreate `upstream/` with `port/tools/fetch-upstream.sh`. The script reads the tag and commit from this table and fails if the checkout does not match.

Changing the Gramps version is a written decision in `port/notes.md`, never a side effect.
