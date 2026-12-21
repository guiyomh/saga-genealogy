# Project commands. Run `just` to list them.

# List the recipes
default:
    @just --list

# Run every check that CI runs
check: fmt-check lint test licenses ledger-check po-check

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

# Check dependency licenses against the AGPL v3 policy
licenses:
    cargo deny check licenses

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

# Regenerate the test tables recorded from the Gramps code in upstream/
oracle:
    python3 port/tools/oracle/gcalendar_fixture.py
    python3 port/tools/oracle/date_fixture.py
    python3 port/tools/oracle/datehandler_fixture.py
    python3 port/tools/oracle/date_test_tables.py en_US
    python3 port/tools/oracle/date_lang_fixture.py bg bg_BG
    python3 port/tools/oracle/date_lang_fixture.py cs cs_CZ
    python3 port/tools/oracle/date_lang_fixture.py fr fr_FR
    python3 port/tools/oracle/date_lang_fixture.py hr hr_HR
    python3 port/tools/oracle/date_lang_fixture.py pl pl_PL
    python3 port/tools/oracle/date_lang_fixture.py ru ru_RU
    python3 port/tools/oracle/date_lang_fixture.py sk sk_SK
    python3 port/tools/oracle/date_lang_fixture.py sl sl_SI
    python3 port/tools/oracle/date_lang_fixture.py sr sr_RS
    python3 port/tools/oracle/date_lang_fixture.py sr_Latn sr_Latn sr
    python3 port/tools/oracle/date_lang_fixture.py uk uk_UA
    python3 port/tools/oracle/grampstype_fixture.py
    python3 port/tools/oracle/gettext_fixture.py
