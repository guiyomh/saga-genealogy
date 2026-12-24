# Stage 9: the first public release

Status: draft, written on 2026-12-24 while stage 8 was being finished, at the user's request, to begin what does not touch the book editor. The questions at the end are open. `docs/cadrage.md` gives the stage: packages for the chosen platforms, site, documentation, translations.

## Done ahead of the stage

- **macOS**: `packaging/macos/bundle.sh` makes `Saga.app`, and with `--dmg` the disk image to drag it from. The Dock and the menu bar say "Saga". The program inside stays `saga-app`, since `Saga` and the command `saga` are one name on a disk that ignores case.
- **`.saga` files**: they have an icon of their own, a page with Saga's logo, and open in Saga on a double-click, on macOS and Linux. On macOS the system sends the file to the application, running or not (`saga_app::app::open_asked_tree`).
- **Linux**: `packaging/linux/deb.sh` makes a package for Debian and Ubuntu, with the application, the command line, the menu entry, the file type and the icons.
- **The example tree** is in both packages, so the button of the welcome screen works in an installed Saga.
- **The licences of the libraries** are in both packages, as `THIRD-PARTY.txt`, made from `Cargo.lock` by `packaging/licenses/third-party.py`. A library without any licence text to give stops the packaging.
- **Continuous integration**: `.github/workflows/package.yml` makes both packages and opens files with the installed application, when the packaging changes. It publishes nothing.

The icons of macOS are drawn from the SVG files by `packaging/icons/make-icns.py`, to run again when the logo changes.

## Can be done now, beside stage 8

The user has not asked yet for the documentation and the site.

- **The README** says that there is nothing to use yet: to rewrite with what Saga does and how to install it.
- **User documentation**, for the parts that no longer change: import, sources, media, exports.
- **The site**: one page and the documentation, once the domain is chosen.

## Must wait

| What | For what |
|---|---|
| A trial of `Saga.app` on the user's Mac | The merge of stage 8: the checkout is in use |
| Saga's own strings in other languages than French (`crates/saga-usecases/po/`) | The merge of stage 8, which adds strings; Gramps' own strings are there in 34 languages |
| The documentation of reports and books | The merge of stage 8 |
| "Version 0.0.0 · development" on the splash screen, and the version number | The question on the version |
| A question before a tree opened from the Finder replaces one with an editor open: what is typed and not saved is lost, as it is with File > Open Recent | The merge of stage 8, for its strings |
| The Windows installer, with the icon of `.saga` files in the registry | Windows support: Saga compiles there, but reads paths by the POSIX rules, and 655 tests failed at the last try |
| Any publication | The licence of CHURRO, the model that reads records ("research or evaluation" only): the authors' consent, another model, or the function left out |

## Known limits of the packages

- The images of the example tree are not in the packages: its media path is `{SAGA_RESOURCES}`, which nothing sets.
- `Saga.app` is for the processor of the Mac that makes it: Apple's, on GitHub as on the user's.
- A program keeps the paths of the computer that built it (`CARGO_MANIFEST_DIR`): packages to publish are to be built by GitHub, not on a personal computer.

## Questions for the user

1. **The platforms of the first version.** Proposal: macOS (Apple processors) and Linux; Windows in a later version.
2. **Apple's signature.** Without it, macOS refuses the downloaded application until the user allows it in System Settings > Privacy & Security. With it, Saga opens at once; it takes an Apple Developer Program membership, 99 dollars a year. `bundle.sh` signs with the certificate that `SAGA_SIGN_IDENTITY` names; sending the application to Apple (notarization) is still to write.
3. **The version number.** Proposal: 0.1.0.
4. **The domain and the name.** `sagagenealogy.org` was free on 2026-12-21. SAGA GIS, a mapping program, already has the package name `saga` in Debian, hence `saga-genealogy` here. The identifier `io.github.guiyomh.saga` does not depend on the domain; it is hard to change once Saga is published.
