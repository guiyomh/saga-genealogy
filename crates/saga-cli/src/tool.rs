//! Port of the command-line part of gramps/gui/plug/tool.py: `cli_tool` and `CommandLineTool`, with `_convert_str_to_match_type` of gramps/cli/plug/__init__.py for the integer options.
//!
//! The rest of gramps/gui/plug/ is replaced by the new interface (`port/ledger/units/gui.md`). The tools Saga runs from the command line are those of `saga_calc::tool` that Gramps registers with `TOOL_MODE_CLI`: `check`, `rebuild`, `rebuild_genstats`, `rebuild_refmap` and `verify`, and Saga's own `normalizesources` and `normalizeplaces` (`port/notes.md`). Gramps also lists `chtype`, `evname` and `reorder_ids`, not ported yet (`port/notes.md`, M6). Options saved by an earlier run (Gramps' `tool_options.xml`) are not read: Saga does not save tool options.

use std::io::Write;

use indexmap::IndexMap;
use saga_calc::display_name::displayer;
use saga_calc::tool::check::check;
use saga_calc::tool::normalizesources::{TRANSACTION, Wording, apply, build_plan};
use saga_calc::tool::rebuild::rebuild;
use saga_calc::tool::rebuildgenderstat::rebuild_gender_stat;
use saga_calc::tool::rebuildrefmap::rebuild_ref_map;
use saga_calc::tool::verify::{HelpValues, OPTIONS_HELP, Verify, VerifyOptions};
use saga_db::DbGeneric;
use saga_db::file::FileEnv;
use saga_model::person::Person;

use crate::tr;
use crate::user::User;

/// The tools registered for the command line that Saga runs: `(id, name)`, sorted by id (`pdata.id.lower()`).
pub const CLI_TOOLS: [(&str, &str); 7] = [
    ("check", "Check and Repair Database"),
    ("normalizeplaces", "Normalise places"),
    ("normalizesources", "Normalise sources from web links"),
    ("rebuild", "Rebuild Secondary Indexes"),
    ("rebuild_genstats", "Rebuild Gender Statistics"),
    ("rebuild_refmap", "Rebuild Reference Maps"),
    ("verify", "Verify the Data"),
];

/// The list `cl_action` prints after "Available names are:".
pub fn tool_names() -> String {
    let mut text = String::new();
    for (id, name) in CLI_TOOLS {
        let name = tr(name);
        if id.len() <= 25 {
            text.push_str(&format!("   {id}{}- {name}\n", " ".repeat(26 - id.len())));
        } else {
            text.push_str(&format!("   {id}\t- {name}\n"));
        }
    }
    text
}

/// `_convert_str_to_match_type` for an integer option: the value, or 0 with a message.
fn to_int(value: &str, out: &mut dyn Write) -> i64 {
    let value = value.trim();
    match value.parse::<i64>() {
        Ok(n) => n,
        Err(_) => {
            let _ = writeln!(out, "'{value}' is not an integer number");
            0
        }
    }
}

/// `_convert_str_to_match_type` for a text option: enclosing quotes removed.
fn to_str(value: &str) -> String {
    let value = value.trim();
    let quoted = value.len() >= 2
        && ((value.starts_with('\'') && value.ends_with('\''))
            || (value.starts_with('"') && value.ends_with('"')));
    if quoted {
        value[1..value.len() - 1].to_owned()
    } else {
        value.to_owned()
    }
}

/// What came of a tool asked on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The name is not one of Saga's tools.
    Unknown,
    /// The tool ran, or showed its options.
    Done,
    /// The tool said why it could not run or finish: the command ends with a code that is not 0, where Gramps ends with 0 (`port/notes.md`, M9).
    Failed,
}

impl Outcome {
    fn of(done: bool) -> Self {
        if done { Outcome::Done } else { Outcome::Failed }
    }
}

/// `cli_tool`: read the options (`CommandLineTool`), show them if asked (`show=all` or `show=<option>`), else run the tool. Whether `id` was one of Saga's tools.
pub fn cli_tool(
    db: &mut DbGeneric,
    user: &mut User,
    id: &str,
    mut options_str_dict: IndexMap<String, String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Outcome {
    if !CLI_TOOLS.iter().any(|(tool, _)| *tool == id) {
        return Outcome::Unknown;
    }
    let show = options_str_dict.shift_remove("show");
    if id == "normalizesources" {
        return Outcome::of(normalize_sources(
            db,
            options_str_dict,
            show.as_deref(),
            out,
            err,
        ));
    }
    if id == "normalizeplaces" {
        return Outcome::of(normalize_places(
            db,
            options_str_dict,
            show.as_deref(),
            out,
            err,
        ));
    }
    // `init_options`: the central person, then the tool's options.
    let mut options = VerifyOptions::default();
    let tool_options: Vec<&str> = if id == "verify" {
        OPTIONS_HELP.iter().map(|(key, ..)| *key).collect()
    } else {
        Vec::new()
    };
    let mut person_id = String::new();
    // `parse_option_str`.
    for (opt, value) in &options_str_dict {
        if opt == "id" {
            person_id = to_str(value);
        } else if tool_options.contains(&opt.as_str()) {
            let n = to_int(value, out);
            options.set(opt, n);
        } else {
            let _ = writeln!(out, "Ignoring unknown option: {opt}");
        }
    }
    let _ = person_id;
    // `show_options`.
    match show.as_deref() {
        Some("all") => {
            let _ = writeln!(out, "   Available options:");
            let _ = writeln!(out, "      id");
            for key in &tool_options {
                let _ = writeln!(out, "      {key}");
            }
            let _ = writeln!(
                out,
                "   Use 'show=option' to see description and acceptable values"
            );
            return Outcome::Done;
        }
        Some("id") => {
            let _ = writeln!(out, "   id=ID\tID of a central person.");
            let _ = writeln!(out, "   Available values are:");
            let nd = displayer();
            for person in db.iter_objects::<Person>().flatten() {
                let name = nd.display(&person).unwrap_or_default();
                let _ = writeln!(
                    out,
                    "      {}\t{name}",
                    person.saga_id.clone().unwrap_or_default()
                );
            }
            return Outcome::Done;
        }
        Some(key) if tool_options.contains(&key) => {
            let (_, form, description, values) = OPTIONS_HELP
                .iter()
                .find(|(k, ..)| *k == key)
                .copied()
                .expect("option");
            let _ = writeln!(out, "   {key}{form}\t{description}");
            let _ = writeln!(out, "   Available values are:");
            match values {
                HelpValues::Text(text) => {
                    let _ = writeln!(out, "      {text}");
                }
                HelpValues::List(list, numbered) => {
                    for (num, value) in list.iter().enumerate() {
                        if numbered {
                            let _ = writeln!(out, "      {num}\t{value}");
                        } else {
                            let _ = writeln!(out, "      {value}");
                        }
                    }
                }
                HelpValues::Missing => {}
            }
            return Outcome::Done;
        }
        _ => {}
    }
    // `BatchTool.__init__`: the tools that run in a batch transaction ask first.
    if id == "check"
        && !user.prompt(
            &tr("Undo history warning"),
            &tr("Proceeding with this tool will erase the undo history for this session. In particular, you will not be able to revert the changes made by this tool or any changes made prior to it.\n\nIf you think you may want to revert running this tool, please stop here and backup your database."),
            &tr("_Proceed with the tool"),
            &tr("_Stop"),
            None,
        )
    {
        return Outcome::Done;
    }
    // `tool_class(...)`; Gramps logs an exception as "Failed to start tool.".
    let printed: Result<Vec<String>, String> = match id {
        "check" => check(db, FileEnv::from_process())
            .map(|text| text.into_iter().collect())
            .map_err(|e| e.to_string()),
        "rebuild" => rebuild(db).map_err(|e| e.to_string()),
        "rebuild_genstats" => rebuild_gender_stat(db).map_err(|e| e.to_string()),
        "rebuild_refmap" => rebuild_ref_map(db).map_err(|e| e.to_string()),
        _ => Verify::run_the_tool(db, options)
            .map(|results| results.iter().map(|r| r.cli_line()).collect())
            .map_err(|e| e.to_string()),
    };
    match printed {
        Ok(lines) => {
            for line in lines {
                let _ = writeln!(out, "{line}");
            }
            Outcome::Done
        }
        Err(error) => {
            let _ = writeln!(err, "Failed to start tool.\n{error}");
            Outcome::Failed
        }
    }
}

/// "Normalise sources from web links", a Saga addition (`saga_calc::tool::normalizesources`): the preview of the run, and with `apply=1` the run. `exclude=<key>[;<key>…]` leaves out sites (`ad44`, `geneanet`…) or registers (`ark:/…`).
fn normalize_sources(
    db: &mut DbGeneric,
    options: IndexMap<String, String>,
    show: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    const HELP: [(&str, &str); 2] = [
        (
            "apply",
            "=0/1\tWrite the changes (0: only show what would change).",
        ),
        (
            "exclude",
            "=KEY;KEY…\tLeave out these sites (ad44, geneanet…) or registers (ark:/…).",
        ),
    ];
    match show {
        Some("all") => {
            let _ = writeln!(out, "   Available options:");
            for (key, _) in HELP {
                let _ = writeln!(out, "      {key}");
            }
            let _ = writeln!(
                out,
                "   Use 'show=option' to see description and acceptable values"
            );
            return true;
        }
        Some(key) => {
            if let Some((key, help)) = HELP.iter().find(|(k, _)| *k == key) {
                let _ = writeln!(out, "   {key}{help}");
            }
            return true;
        }
        None => {}
    }
    let mut write = false;
    let mut excluded: Vec<String> = Vec::new();
    for (opt, value) in &options {
        match opt.as_str() {
            "apply" => write = to_int(value, out) != 0,
            "exclude" => excluded.extend(
                to_str(value)
                    .split(';')
                    .map(str::trim)
                    .filter(|key| !key.is_empty())
                    .map(str::to_owned),
            ),
            _ => {
                let _ = writeln!(out, "Ignoring unknown option: {opt}");
            }
        }
    }
    let plan = match build_plan(db, Wording::default()) {
        Ok(plan) => plan.without(&excluded),
        Err(error) => {
            let _ = writeln!(err, "Failed to start tool.\n{error}");
            return false;
        }
    };
    for line in plan.report() {
        let _ = writeln!(out, "{line}");
    }
    if !write {
        let _ = writeln!(
            out,
            "\nNothing was written: run again with apply=1 to apply."
        );
        return true;
    }
    match apply(db, &plan, TRANSACTION) {
        Ok(done) => {
            let _ = writeln!(
                out,
                "\nApplied: {} repositories and {} sources created, {} citations moved, {} created, {} sources removed.",
                done.repositories,
                done.sources,
                done.citations_moved,
                done.citations_new,
                done.sources_removed
            );
            true
        }
        Err(error) => {
            let _ = writeln!(err, "{error}");
            false
        }
    }
}

/// "Normalise places", a Saga addition (`saga_calc::tool::normalizeplaces`): the preview of the run, and with `apply=1` the run. The communes are looked up on Wikidata, through the cache of earlier runs; `offline=1` uses the cache only. `doubtful=1` includes the doubtful merges; `exclude=<key or ID>[;…]` leaves out Wikidata items (`Q…`) or places (their IDs).
fn normalize_places(
    db: &mut DbGeneric,
    options: IndexMap<String, String>,
    show: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    use saga_calc::tool::normalizeplaces as places;
    use saga_net::wikidata::WikidataLookup;
    const HELP: [(&str, &str); 4] = [
        (
            "apply",
            "=0/1\tWrite the changes (0: only show what would change).",
        ),
        (
            "offline",
            "=0/1\tUse only the answers Wikidata gave earlier runs.",
        ),
        (
            "doubtful",
            "=0/1\tAlso merge the places the tool is not sure of.",
        ),
        (
            "exclude",
            "=KEY;KEY…\tLeave out these Wikidata items (Q…) or places (their IDs).",
        ),
    ];
    match show {
        Some("all") => {
            let _ = writeln!(out, "   Available options:");
            for (key, _) in HELP {
                let _ = writeln!(out, "      {key}");
            }
            let _ = writeln!(
                out,
                "   Use 'show=option' to see description and acceptable values"
            );
            return true;
        }
        Some(key) => {
            if let Some((key, help)) = HELP.iter().find(|(k, _)| *k == key) {
                let _ = writeln!(out, "   {key}{help}");
            }
            return true;
        }
        None => {}
    }
    let mut write = false;
    let mut offline = false;
    let mut doubtful = false;
    let mut excluded: Vec<String> = Vec::new();
    for (opt, value) in &options {
        match opt.as_str() {
            "apply" => write = to_int(value, out) != 0,
            "offline" => offline = to_int(value, out) != 0,
            "doubtful" => doubtful = to_int(value, out) != 0,
            "exclude" => excluded.extend(
                to_str(value)
                    .split(';')
                    .map(str::trim)
                    .filter(|key| !key.is_empty())
                    .map(str::to_owned),
            ),
            _ => {
                let _ = writeln!(out, "Ignoring unknown option: {opt}");
            }
        }
    }
    let collected = match places::collect(db) {
        Ok(collected) => collected,
        Err(error) => {
            let _ = writeln!(err, "Failed to start tool.\n{error}");
            return false;
        }
    };
    let mut lookup = WikidataLookup::new(Some(WikidataLookup::default_cache()), offline);
    let resolution = match places::resolve(&collected.candidates, &mut lookup, &Default::default())
    {
        Ok(resolution) => resolution,
        Err(error) => {
            let _ = writeln!(
                err,
                "{error}\nRun again with offline=1 to use only the answers kept from earlier runs."
            );
            return false;
        }
    };
    let plan = places::build_plan(&collected, &resolution, &places::Options::default());
    if !doubtful {
        excluded.extend(plan.doubtful());
    }
    let plan = plan.without(&excluded);
    for line in plan.report() {
        let _ = writeln!(out, "{line}");
    }
    if !write {
        let _ = writeln!(
            out,
            "\nNothing was written: run again with apply=1 to apply."
        );
        return true;
    }
    match places::apply(db, &plan, places::TRANSACTION) {
        Ok(done) => {
            let _ = writeln!(
                out,
                "\nApplied: {} places created, {} changed, {} merged.",
                done.created, done.changed, done.merged
            );
            true
        }
        Err(error) => {
            let _ = writeln!(err, "{error}");
            false
        }
    }
}
