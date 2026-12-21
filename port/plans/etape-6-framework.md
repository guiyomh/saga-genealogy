# Stage 6: user interface framework

Status: prototype built and measured on 2026-12-21, then removed from the repository at the user's request once `saga-app` had taken over (M7); its code stays in the history, at commit `65e07e4` (`git show 65e07e4:prototypes/gpui/src/main.rs`). The paths below are those of that commit. The user chose GPUI on 2026-12-21, before the prototype was finished, and dropped Tauri: "on part sur une stack autour de GPUI". This document therefore measures GPUI only, says what the prototype taught about it, and lists what M7 must take care of. The decision is recorded in `port/notes.md`, M6.

## What was built

`prototypes/gpui/` (crate `saga-proto-gpui`) is a throwaway application on GPUI 0.3 and gpui-component 1.1. It reads a `.saga` tree through `saga-db`, read-only, and shows three screens taken from the M7 mockups (D1 person record, D2 search, D4 tree):

- a person list beside the record, sorted by surname then given name, virtualised (`gpui::uniform_list`), with a search field (gpui-component `Input`) that filters on surname, given name and Gramps ID at each keystroke;
- the person sheet: name, ID, gender, events (type, date through `saga_date::datehandler::display`, place, description), parents, siblings, and each family with spouse and children; every relative is clickable, with back and forward history;
- an ancestor tree of four generations (Sosa slots 1 to 15) drawn with positioned boxes and elbow lines; a click makes an ancestor the active person.

The view data lives in `prototypes/gpui/src/data.rs` (`build_index`, `sheet`, `pedigree`) and uses only public `DbGeneric` methods. The prototypes form their own Cargo workspace (`prototypes/Cargo.toml`, own `Cargo.lock`, build output ignored by git), so no core crate depends on a UI framework and `just check` does not build them.

Run it with `prototypes/target/release/saga-proto-gpui <tree.saga>`; the environment switches (`SAGA_PROTO_BENCH`, `SAGA_PROTO_LAZY`, `SAGA_PROTO_INDEX_ONLY`) are described in the header of `prototypes/gpui/src/main.rs`.

## How it was measured

Machine: Apple M5, 16 GB, macOS 27.3, 60 Hz display, release build. The machine was busy (a virtual machine, a browser, an endpoint security agent; load average 6 to 30, little free memory), so the times are upper bounds. Trees: `example.gramps` from Gramps' tests (2,128 people, 11 MB as `.saga`) and the synthetic tree of `port/tools/synthetic-tree.py` (100,000 people, 1.07 GB as `.saga`, see M5 in `port/notes.md`), both in `private/`.

`SAGA_PROTO_BENCH=1` runs a scripted session and prints its measures: time from `main` to the first frame; time to open the tree and build the list, on a background thread while the window is already shown; 6 s of steady scrolling at 4,000 px/s, then 6 s of fling at 60,000 px/s (about 33 new rows a frame); a search typed letter by letter; 200 moves from a person to a relative, each building the sheet and the four-generation tree. Frame times are the intervals between two renders while the list scrolls. Memory comes from `/usr/bin/time -l` (peak memory footprint and maximum resident set). Three runs on each tree; one run on the large tree had a 266 s frame (the window was hidden or the screen asleep) and is left out.

## Results

| Measure | `example.gramps` (2,128 people) | Synthetic (100,000 people) |
|---|---|---|
| Start to first frame | 98 to 185 ms | 102 to 116 ms |
| Open the tree and build the list | 42 to 98 ms | 6.5 to 6.6 s cold, 1.9 s with the file in the system cache |
| Steady scroll, frame time p50 / p95 / worst | 16.67 / 16.72 / 33 ms | 16.67 / 16.71 / 16.8 ms |
| Fling, frame time p50 / p95 / worst | 16.67 / 16.71 / 41 ms | 16.67 / 16.72 / 22 ms |
| Search, per keystroke | 0.1 to 0.4 ms | 2 to 14 ms |
| Move to a relative (sheet and tree) | 0.3 ms mean, 1.2 ms worst | 0.8 ms mean, 7.7 ms worst |
| Peak memory footprint | 154 to 158 MB | 204 to 208 MB |
| Maximum resident set | 118 to 125 MB | 179 to 187 MB |

Scrolling keeps the display's 60 Hz in every clean run, on both trees, including the fling through 12,800 rows; at most one frame in 360 takes two refreshes. Earlier runs, under heavier load and with the shaders compiled at start (see below), still had a p95 of 21 ms and no frame over 33 ms.

Binary: 27.0 MB in release, 21.7 MB stripped; a minimal `.app` bundle weighs 26 MB before compression. For comparison `saga` (the command line, same core crates) is 9.8 MB, so GPUI and gpui-component add about 12 to 17 MB. The prototype pulls 496 crates on macOS. Start-up does not depend on the tree: the window shows at about 0.1 s and stays responsive while the tree loads.

The 6.5 s opening of the large tree is not GPUI's. Built without any interface (`SAGA_PROTO_INDEX_ONLY=1`), the same list takes the same time or more (7 to 10 s on the busy machine): it reads the JSON of all 100,000 people and 338,155 events through `DbGeneric::iter_people` and `iter_events`, and the work waits on the disk more than on the processor (3.4 s of processor time for 6.5 s). Skipping the events pass and reading the years of the visible rows only (`SAGA_PROTO_LAZY=1`) saves 0.3 to 2 s. M7 should build the list from the `surname`, `given_name` and `gramps_id` columns that the `person` table already has, with their indexes (`crates/saga-db/src/sqlite.rs`), through a new read method of `saga-db`, as Gramps' person view reads only what it shows. The memory of the large tree (about 50 MB above the small one) is mostly that list, which a column query would also shrink.

## Other criteria

**Platforms.** GPUI has platform crates for macOS (Metal), Windows, Linux (Wayland and X11) and the web (`gpui_platform_web`, WebAssembly); Zed ships on the first three. Only macOS was tried here. The web backend matters for M10 if the web version runs the engine in the browser: GPUI and gpui-component both advertise WebAssembly support, which no other option of the cadrage offers with the same code.

**Licences.** GPUI and gpui-component are Apache-2.0. `cargo deny check licenses`, run with a copy of the repository's policy (`prototypes/deny.toml`), first rejected four crates, all pulled by gpui-component: `enum-iterator` and `enum-iterator-derive` (0BSD), `notify` (CC0-1.0) and `xxhash-rust` (BSL-1.0, the Boost licence). All three licences are permissive and compatible with the AGPL v3; the user added them to `deny.toml` on 2026-12-21 (and to its copy), and the check now passes. The Metal Toolchain (below) is a build tool and is not distributed.

**Documentation and maturity.** GPUI is at 0.3 on crates.io, before 1.0, with breaking changes between releases; its documentation is the gpui.rs site, the examples of the crate and Zed's own code. gpui-component (Longbridge, used in their commercial desktop application) is at 1.1 with a documentation site and many components: virtual lists and tables, inputs, menus, dialogs, dock layout, charts, Markdown. Building the prototype hit five traps, none documented in the error messages:

- the Metal shaders are compiled at build time and need Xcode's Metal Toolchain (`xcodebuild -downloadComponent MetalToolchain`, installed with the user's OK); the `runtime_shaders` feature avoids it, at a cost of 0.2 to 0.5 s at each start;
- `gpui_platform` does not enable its `font-kit` feature by default, and without it macOS lays text out but draws no glyph, silently: the window showed every box and no letter until the feature was set in `prototypes/gpui/Cargo.toml`; gpui-component then names its "missing font" probe as the theme's font, which hides the cause further;
- `Window::request_animation_frame` panics when called outside a render;
- GPUI logs through the `log` crate and prints nothing unless the application installs a logger, so M7 must install one from the start;
- automation and screenshot tools see GPUI windows badly: the accessibility tree exposed the window buttons only, and a tool capture kept the first frame. Screen reader support (AccessKit, advertised by gpui-component) and UI tests must be checked early in M7, with GPUI's own headless test context (`gpui::TestAppContext`, `VisualTestContext`) rather than outside tools.

**Fit with the M7 mockups.** The mockups (D1 to D7) are a light workbench: list beside record, cards, tables, a tree canvas, dialogs. GPUI's styling is close to Tailwind (flex, gaps, borders, rounded corners, hover states), so D1, D2 and D4 took a few hundred lines with no fight. The mockups' fonts, Poppins and Inter (both OFL), can be embedded with `TextSystem::add_fonts`. Still to prove in M7: zoom and pan of the tree canvas and the radial menu of D4 bis (a custom element), the document viewer of D5 (images, zoom, regions), and text editing in D7 (gpui-component forms and inputs).

## Alternatives not built

Tauri (a web interface in a native shell) was the cadrage's other candidate; the user dropped it. It would have brought the web's ecosystem and an easy path to M10 as a server, at the cost of a JavaScript front end, a second language and more memory. Other Rust options, unmeasured: Slint (declarative, GPL-3.0 or commercial, compatible with the AGPL), Iced (MIT, Elm architecture, fewer ready widgets) and egui (immediate mode, better for tools than for this kind of application). None changes the choice.

## User feedback

The user tried the prototype on 2026-12-21: it works well. One request for M7: open a tree through a File menu (File > Open…, with the platform's file dialog), not only as a command line argument. `saga-app` should have a menu bar from the start, with File > New, Open…, Open Recent (the list of recent `.saga` files decided at M5), Import… and Export…. GPUI builds the macOS menu bar (`App::set_menus`) and opens the native file dialog (`App::prompt_for_paths`).

## Recommendation

GPUI with gpui-component fits Saga: the interface is fast on a tree of 100,000 people (60 Hz scrolling, sub-millisecond navigation, window in 0.1 s), costs about 150 MB and 15 MB of binary, and its web backend leaves M10 open. The cost is a young framework and its traps. For M7: pin GPUI and gpui-component to exact versions in `saga-app` only; set `gpui_platform`'s `font-kit` feature; document the Metal Toolchain for macOS builds and add it to CI; install a logger; check accessibility and headless UI tests in the first steps; and add to `saga-db` a light read of the person list instead of reading every object.
