# Project commands. Run `just` to list them.

# List the recipes
default:
    @just --list

# Run every check that CI runs
check: fmt-check lint test licenses ledger-check po-check layers-check errors-check size-check app-check

# Format the Rust code
fmt:
    cargo fmt --all

# Check the Rust formatting
fmt-check:
    cargo fmt --all --check

# Run clippy, warnings as errors
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Run the Rust tests
test:
    cargo test --workspace

# Check the dependencies: licenses against the AGPL v3 policy, known vulnerabilities, sources
licenses:
    cargo deny check

# Fetch the pinned Gramps release into upstream/ (pass --force to replace it)
fetch-upstream *args:
    port/tools/fetch-upstream.sh {{args}}

# Add ledger lines for new Gramps units, keeping existing lines
ledger-gen:
    python3 port/tools/gen-ledger.py

# Check the ledger against upstream/
ledger-check:
    python3 port/tools/ledger-check.py

# Copy the date entries of the Gramps .po files from upstream/ into crates/saga-i18n/po/
po-extract:
    python3 port/tools/po-extract.py

# Check the copied .po entries against upstream/
po-check:
    python3 port/tools/po-check.py

# Check that the dependencies between crates point down, and that the interfaces open no transaction: changing a tree is a use case
layers-check:
    python3 port/tools/layers-check.py

# Check that no function returns its error as a String: an error has a type
errors-check:
    python3 port/tools/errors-check.py

# Check that no source grows past the ceiling: a long file is cut by subject
size-check:
    python3 port/tools/size-check.py

# Check how the sources of saga-app are arranged: by subject, the logic apart from the drawing
app-check:
    python3 port/tools/app-check.py

# Test the extension, for Firefox and Chrome, that records the images of one's Geneanet tree
extension-test:
    node --test extension/geneanet/test/*.test.js

# Make the folder and the zip of the extension for Firefox and for Chrome, in target/extension/
extension-package:
    python3 extension/package.py

# Write again the recording of an invented family that Saga's tests read, with the extension's own code
extension-fixture:
    node extension/geneanet/test/fixture.js

# Show the web site on this computer, with the guide of this checkout (needs Hugo)
site:
    site/build.sh --here --serve

# Build the web site in site/public/ as it will be online, with the guide of the published version, and check it
site-build:
    site/build.sh

# Write every chart specimen in every theme to target/chart-gallery/, as SVG and PDF, and ancestor trees (in the themes, with portraits), descendant trees, an hourglass graph, family lines, relationship graphs, fan charts, statistics charts, timelines and calendars of Gramps' example tree, for review by eye
chart-gallery:
    cargo run -q -p saga-chart --example gallery -- target/chart-gallery
    cargo build -q -p saga-cli
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=ancestor_chart,pid=I0044,maxgen=5,inc_siblings=True,of=target/chart-gallery/ancestor-tree"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=ancestor_chart,pid=I0001,maxgen=6,inc_marr=True,report_title=1,scale_tree=2,theme=moderne,box_shape=rounded,branch_shape=curved,off=svg,of=target/chart-gallery/ancestor-tree-moderne.svg"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=ancestor_chart,pid=I0001,maxgen=6,inc_marr=True,of=target/chart-gallery/ancestor-tree-tiled"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=descend_chart,pid=I0044,maxgen=4,report_title=1,scale_tree=2,of=target/chart-gallery/descendant-tree"
    SAGAHOME=target/chart-gallery/home SAGA_RESOURCES=$PWD/upstream target/debug/saga -i upstream/example/gramps/example.gramps -a report -p "name=ancestor_chart,pid=I1123,maxgen=4,scale_tree=2,theme=medaillons,portraits=True,of=target/chart-gallery/ancestor-tree-medaillons"
    SAGAHOME=target/chart-gallery/home SAGA_RESOURCES=$PWD/upstream target/debug/saga -i upstream/example/gramps/example.gramps -a report -p "name=ancestor_chart,pid=I1123,maxgen=4,scale_tree=2,theme=arbre-vivant,portraits=True,of=target/chart-gallery/ancestor-tree-arbre-vivant"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=descend_chart,pid=I0104,maxgen=3,scale_tree=2,theme=arbre-vivant,of=target/chart-gallery/descendant-tree-arbre-vivant"
    SAGAHOME=target/chart-gallery/home SAGA_RESOURCES=$PWD/upstream target/debug/saga -i upstream/example/gramps/example.gramps -a report -p "name=ancestor_chart,pid=I1123,maxgen=5,scale_tree=2,theme=registre,portraits=True,monochrome=True,of=target/chart-gallery/ancestor-tree-registre-bw"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=family_descend_chart,pid=F0017,maxgen=3,show_parents=True,report_title=2,scale_tree=2,resize_page=True,of=target/chart-gallery/family-descendant-tree"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=hourglass_graph,pid=I0044,maxdescend=2,maxascend=4,of=target/chart-gallery/hourglass"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=fan_chart,pid=I0001,maxgen=7,of=target/chart-gallery/fan-half"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=fan_chart,pid=I0001,maxgen=8,circle=0,of=target/chart-gallery/fan-full"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=fan_chart,pid=I0044,maxgen=6,circle=3,background=0,of=target/chart-gallery/fan-overhang"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=fan_chart,pid=I0001,maxgen=6,circle=2,radial=1,theme=classique,of=target/chart-gallery/fan-quarter"
    SAGAHOME=target/chart-gallery/home SAGA_RESOURCES=upstream target/debug/saga -i upstream/example/gramps/example.gramps -a report -p "name=familylines_graph,gidlist=I0044 I0001,of=target/chart-gallery/familylines"
    SAGAHOME=target/chart-gallery/home SAGA_RESOURCES=upstream target/debug/saga -i upstream/example/gramps/example.gramps -a report -p "name=familylines_graph,gidlist=I0044,surnamecolors=Garner #ffe0a0,usesubgraphs=False,incimages=True,imageonside=1,of=target/chart-gallery/familylines-surnames"
    SAGAHOME=target/chart-gallery/home SAGA_RESOURCES=upstream target/debug/saga -i upstream/example/gramps/example.gramps -a report -p "name=rel_graph,filter=3,pid=I0044,includeImages=True,inc_id=1,of=target/chart-gallery/relgraph-ancestors"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=rel_graph,filter=1,pid=I0044,event_choice=2,rank_dir=LR,of=target/chart-gallery/relgraph-descendants"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=statistics_chart,data_gender=True,data_byear=True,data_bmonth=True,of=target/chart-gallery/statistics"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=timeline,filter=1,pid=I0104,of=target/chart-gallery/timeline"
    SAGAHOME=target/chart-gallery/home target/debug/saga -i upstream/data/tests/example.gramps -a report -p "name=calendar,year=1990,country=2,papero=1,of=target/chart-gallery/calendar"

# Make target/package/Saga.app on macOS (pass --dmg for the disk image too)
bundle *args:
    packaging/macos/bundle.sh {{args}}

# Make the Debian and Ubuntu package in target/package/
deb:
    packaging/linux/deb.sh

# Regenerate the test tables recorded from the Gramps code in upstream/
oracle:
    python3 port/tools/oracle/gcalendar_fixture.py
    python3 port/tools/oracle/date_fixture.py
    python3 port/tools/oracle/handlebase_fixture.py
    python3 port/tools/oracle/foundation_fixture.py
    python3 port/tools/oracle/notes_fixture.py
    python3 port/tools/oracle/places_fixture.py
    python3 port/tools/oracle/refs_fixture.py
    python3 port/tools/oracle/names_fixture.py
    python3 port/tools/oracle/sources_fixture.py
    python3 port/tools/oracle/person_fixture.py
    python3 port/tools/oracle/family_event_fixture.py
    python3 port/tools/oracle/place_repo_fixture.py
    python3 port/tools/oracle/datehandler_fixture.py
    python3 port/tools/oracle/date_test_tables.py en_US
    python3 port/tools/oracle/date_lang_fixture.py ar ar
    python3 port/tools/oracle/date_lang_fixture.py ca ca_ES
    python3 port/tools/oracle/date_lang_fixture.py el el_GR
    python3 port/tools/oracle/date_lang_fixture.py es es_ES
    python3 port/tools/oracle/date_lang_fixture.py fi fi_FI
    python3 port/tools/oracle/date_lang_fixture.py da da_DK
    python3 port/tools/oracle/date_lang_fixture.py de de_DE
    python3 port/tools/oracle/date_lang_fixture.py de_AT de_AT de
    python3 port/tools/oracle/date_lang_fixture.py bg bg_BG
    python3 port/tools/oracle/date_lang_fixture.py cs cs_CZ
    python3 port/tools/oracle/date_lang_fixture.py fr fr_FR
    python3 port/tools/oracle/date_lang_fixture.py he he
    python3 port/tools/oracle/date_lang_fixture.py ja ja
    python3 port/tools/oracle/date_lang_fixture.py zh_CN zh_CN
    python3 port/tools/oracle/date_lang_fixture.py zh_TW zh_TW
    python3 port/tools/oracle/date_lang_fixture.py zh_HK zh_HK zh_TW
    python3 port/tools/oracle/date_lang_fixture.py hu hu_HU
    python3 port/tools/oracle/date_lang_fixture.py it it_IT
    python3 port/tools/oracle/date_lang_fixture.py lt lt_LT
    python3 port/tools/oracle/date_lang_fixture.py pt_BR pt_BR pt
    python3 port/tools/oracle/date_lang_fixture.py pt_PT pt_PT pt
    python3 port/tools/oracle/date_lang_fixture.py is is_IS
    python3 port/tools/oracle/date_lang_fixture.py nb nb_NO
    python3 port/tools/oracle/date_lang_fixture.py nn nn_NO nb
    python3 port/tools/oracle/date_lang_fixture.py nl nl_NL
    python3 port/tools/oracle/date_lang_fixture.py sv sv_SE
    python3 port/tools/oracle/date_lang_fixture.py hr hr_HR
    python3 port/tools/oracle/date_lang_fixture.py pl pl_PL
    python3 port/tools/oracle/date_lang_fixture.py ru ru_RU
    python3 port/tools/oracle/date_lang_fixture.py sk sk_SK
    python3 port/tools/oracle/date_lang_fixture.py sl sl_SI
    python3 port/tools/oracle/date_lang_fixture.py sr sr_RS
    python3 port/tools/oracle/date_lang_fixture.py sr_Latn sr_Latn sr
    python3 port/tools/oracle/date_lang_fixture.py uk uk_UA
    python3 port/tools/oracle/grampstype_fixture.py
    python3 -I port/tools/oracle/dbread_fixture.py
    python3 -I port/tools/oracle/config_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/utils_fixture.py
    python3 -I port/tools/oracle/grampslocale_fixture.py
    python3 -I port/tools/oracle/display_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/sort_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/dbsort_fixture.py
    python3 -I port/tools/oracle/relationship_fixture.py
    python3 -I port/tools/oracle/relationship_lang_fixture.py
    python3 -I port/tools/oracle/filters_fixture.py
    python3 -I port/tools/oracle/filters_famev_fixture.py
    python3 -I port/tools/oracle/filters_placesrc_fixture.py
    python3 -I port/tools/oracle/filters_person_fixture.py
    python3 -I port/tools/oracle/filters_kin_fixture.py
    python3 -I port/tools/oracle/proxy_filter_fixture.py
    python3 -I port/tools/oracle/proxy_refsel_fixture.py
    python3 -I port/tools/oracle/proxy_private_fixture.py
    python3 -I port/tools/oracle/proxy_living_fixture.py
    python3 port/tools/oracle/gettext_fixture.py
    python3 -I port/tools/oracle/db_fixture.py
    python3 -I port/tools/oracle/dbwrite_fixture.py
    python3 -I port/tools/oracle/xml_fixture.py
    python3 -I port/tools/oracle/gedcom_fixture.py
    python3 -I port/tools/oracle/cli_fixture.py
    python3 -I port/tools/oracle/formatting_fixture.py
    python3 -I port/tools/oracle/tree_fixture.py
    python3 -I port/tools/oracle/edit_fixture.py
    python3 -I port/tools/oracle/merge_fixture.py
    python3 -I port/tools/oracle/diff_fixture.py
    python3 -I port/tools/oracle/rebuild_fixture.py
    python3 -I port/tools/oracle/tool_fixture.py
    python3 -I port/tools/oracle/verify_fixture.py
    python3 -I port/tools/oracle/report_fixture.py
    python3 -I port/tools/oracle/substkeyword_fixture.py
    python3 -I port/tools/oracle/ancestortree_fixture.py
    python3 -I port/tools/oracle/descendtree_fixture.py
    python3 -I port/tools/oracle/hourglass_fixture.py
    python3 -I port/tools/oracle/fanchart_fixture.py
    python3 -I port/tools/oracle/familylines_fixture.py
    python3 -I port/tools/oracle/relgraph_fixture.py
    python3 -I port/tools/oracle/statisticschart_fixture.py
    python3 -I port/tools/oracle/calendar_fixture.py
    python3 -I port/tools/oracle/asciidoc_fixture.py
    python3 -I port/tools/oracle/htmldoc_fixture.py
    python3 -I port/tools/oracle/numberofancestors_fixture.py
    python3 -I port/tools/oracle/csvtab_fixture.py
    python3 -I port/tools/oracle/ancestorreport_fixture.py
    python3 -I port/tools/oracle/descendreport_fixture.py
    python3 -I port/tools/oracle/detancestralreport_fixture.py
    python3 -I port/tools/oracle/detdescendantreport_fixture.py
    python3 -I port/tools/oracle/endoflinereport_fixture.py
    python3 -I port/tools/oracle/kinshipreport_fixture.py
    python3 -I port/tools/oracle/summary_fixture.py
    python3 -I port/tools/oracle/notelinkreport_fixture.py
    python3 -I port/tools/oracle/familygroup_fixture.py
    python3 -I port/tools/oracle/indivcomplete_fixture.py
    python3 -I port/tools/oracle/recordsreport_fixture.py
    python3 -I port/tools/oracle/placereport_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/tagreport_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/birthdayreport_fixture.py
    python3 -I port/tools/oracle/book_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/menus_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/simplebooktitle_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/custombooktext_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/tableofcontents_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/alphabeticalindex_fixture.py
    python3 -I port/tools/oracle/libnarrate_fixture.py
    port/tools/oracle/.venv/bin/python -I port/tools/oracle/timeline_fixture.py
    python3 -I port/tools/oracle/check_fixture.py
    python3 -I port/tools/oracle/endnotes_fixture.py
    python3 -I port/tools/oracle/saga_names.py

# Make the oracle's Python environment, with PyICU built on Homebrew's ICU: Gramps sorts with ICU when it is installed, and the sorting fixtures are recorded so.
oracle-venv:
    #!/usr/bin/env bash
    set -euo pipefail
    icu="$(brew --prefix icu4c)"
    python3 -m venv port/tools/oracle/.venv
    PATH="$icu/bin:$PATH" PKG_CONFIG_PATH="$icu/lib/pkgconfig" port/tools/oracle/.venv/bin/pip install -q pyicu

# Compare a GEDCOM file kept out of the repository (a real tree in private/) between Gramps and Saga.
compare-gedcom file:
    #!/usr/bin/env bash
    set -euo pipefail
    dir="$(mktemp -d)"
    trap 'rm -rf "$dir"' EXIT
    python3 -I port/tools/oracle/gedcom_fixture.py "{{file}}" --out "$dir"
    SAGA_GEDCOM_FIXTURES="$dir" cargo test --release -p saga-gedcom --test gedcom_oracle gedcom_imports_match_gramps

# Time the import, opening and listing of a synthetic tree of 100,000 people, written to private/synthetic/ (stage 5 scale check).
scale-check people="100000":
    #!/usr/bin/env bash
    set -euo pipefail
    dir=private/synthetic
    export SAGAHOME="$PWD/$dir/home"
    python3 port/tools/synthetic-tree.py "$dir/tree.ged" {{people}}
    cargo build -q --release -p saga-cli
    rm -f "$dir/tree.saga" "$dir/tree.saga.lock" "$dir/out.gramps" "$dir/out.ged"
    echo "== import"; /usr/bin/time target/release/saga -q -i "$dir/tree.ged" -C "$dir/tree.saga"
    echo "== open, export .gramps"; /usr/bin/time target/release/saga -q -O "$dir/tree.saga" -e "$dir/out.gramps"
    echo "== open, export .ged"; /usr/bin/time target/release/saga -q -O "$dir/tree.saga" -e "$dir/out.ged"
    echo "== -L"; /usr/bin/time target/release/saga -L
    echo "== -t"; /usr/bin/time target/release/saga -t > /dev/null
