# Stage 9: the first public release

Status: draft, written on 2026-12-24 while stage 8 was being finished, at the user's request, to begin what does not touch the book editor. The questions at the end say which are decided. `docs/cadrage.md` gives the stage: packages for the chosen platforms, site, documentation, translations.

## Done ahead of the stage

- **macOS**: `packaging/macos/bundle.sh` makes `Saga.app`, and with `--dmg` the disk image to drag it from. Its window has a drawn background, which also says how to allow the first opening (`packaging/macos/dmg/`: the page `background.html`, drawn by `make-background.js`, and the window's `settings.py`, for dmgbuild). The Dock and the menu bar say "Saga". The program inside stays `saga-app`, since `Saga` and the command `saga` are one name on a disk that ignores case.
- **`.saga` files**: they have an icon of their own, a page with Saga's logo, and open in Saga on a double-click, on macOS and Linux. On macOS the system sends the file to the application, running or not (`saga_app::start::app::open_asked_tree`).
- **Linux**: `packaging/linux/deb.sh` makes a package for Debian and Ubuntu, with the application, the command line, the menu entry, the file type and the icons.
- **Windows**: `packaging/windows/installer.sh` makes an installer with NSIS, for one person and without an administrator, with the application, the command line, the file types and the icons. It is not signed: a certificate is paid, like Apple's.
- **The example tree** is in the packages, so the button of the welcome screen works in an installed Saga.
- **The licences of the libraries** are in the packages, as `THIRD-PARTY.txt`, made from `Cargo.lock` by `packaging/licenses/third-party.py`. A library without any licence text to give stops the packaging.
- **Continuous integration**: `.github/workflows/package.yml` makes the packages and opens files with the installed application, when the packaging changes. It publishes nothing.
- **The release**: `.github/workflows/release.yml`, run by hand, tests the three systems, makes the packages, tries them, and puts them with their sums in a draft release on GitHub, which only those who can write to the repository see. Publishing the draft, on GitHub's page, creates the tag. Its text is `packaging/release-notes.md`.
- **Version 0.1.0** (`Cargo.toml`), on the splash screen and in About, with the commit in the packages. The settings of the earlier version are copied (`saga_calc::config`, `bring_former_version`).

The icons of macOS and Windows are drawn from the SVG files by `packaging/icons/make-icns.py` and `make-ico.py`, to run again when the logo changes.

## Can be done now, beside stage 8

The user asked on 2026-12-24 for a README and a guide for users, with screenshots, in English and in French. The site is not asked for yet.

- **The README** (done, `README.md` and `README.fr.md`): for users, how to install Saga and begin. Development is in `CONTRIBUTING.md`. Once a version is published, remove the notes that say it is in preparation, here and in the two installation pages of the guide.
- **User documentation** (done, `docs/guide/`): installation, first steps, import and export, duplicates, sources and places, records and media, reports and books, settings and backups.
- **The site**: one page and the documentation, once the domain is chosen.

## Must wait

| What | For what |
|---|---|
| Saga's own strings in other languages than French (`crates/saga-usecases/po/`) | The user's choice of languages; Gramps' own strings are there in 34 languages |
| The documentation of reports and books | The user's request for the documentation |
| Publishing the draft release | The licence of CHURRO, the model that reads records ("research or evaluation" only): the authors' consent, another model, or the function left out. The user keeps the function for the trial of the release, and will decide after it (2026-12-24) |

## Known limits of the packages

- The images of the example tree are not in the packages: its media path is `{SAGA_RESOURCES}`, which nothing sets. Nor are they known to be free to distribute: Gramps' `image_credits.md` gives no licence for the seven the tree uses.
- `Saga.app` is for the processor of the Mac that makes it: Apple's, on GitHub as on the user's.
- A program keeps the paths of the computer that built it (`CARGO_MANIFEST_DIR`): packages to publish are to be built by GitHub, not on a personal computer.

## Questions for the user

1. **The platforms of the first version**: macOS (Apple processors) and Linux, as proposed; Windows in a later version. The user asked for Windows too on 2026-12-24.
2. **Apple's signature**: decided by the user on 2026-12-24, no paid membership. macOS refuses the downloaded application until the user allows it, once, in System Settings > Privacy & Security ("Open Anyway"): the README and the download page have to show how.
3. **The version number**: 0.1.0, decided by the user on 2026-12-24.
4. **The domain and the name.** `sagagenealogy.org` was free on 2026-12-21. SAGA GIS, a mapping program, already has the package name `saga` in Debian, hence `saga-genealogy` here. The identifier `io.github.guiyomh.saga` does not depend on the domain; it is hard to change once Saga is published.
