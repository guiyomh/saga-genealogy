//! What the tests of the export read in the file written.

use std::collections::BTreeSet;

use saga_usecases::exchange::ExportFormat;

/// The words of `text` that start with `who`.
pub(crate) fn words(text: &str, who: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| word.starts_with(who))
        .map(str::to_owned)
        .collect()
}

/// What each `start` is followed by in `text`, up to `end`.
fn values<'a>(text: &'a str, start: &str, end: char) -> BTreeSet<&'a str> {
    text.split(start)
        .skip(1)
        .filter_map(|rest| rest.split(end).next())
        .collect()
}

/// The references of a file to records it does not have.
pub(crate) fn dangling(text: &str, format: ExportFormat) -> Vec<String> {
    let (defined, used) = match format {
        ExportFormat::GrampsXml => {
            let mut used = values(text, " hlink=\"_", '"');
            used.extend(values(text, " home=\"_", '"'));
            used.extend(values(text, "gramps://Person/handle/", '"'));
            (values(text, " handle=\"_", '"'), used)
        }
        ExportFormat::Gedcom => {
            let pointer = |line: &'_ str| {
                let (_, rest) = line.split_once(" @")?;
                let (id, _) = rest.split_once('@')?;
                // A text writes its own @ twice; a link to nothing is "1 FAMS @@".
                let words: Vec<&str> = line.split(' ').collect();
                let link =
                    matches!(words[..], [_, tag, "@@"] if !["NOTE", "CONT", "CONC"].contains(&tag));
                (link || !id.is_empty()).then(|| id.to_owned())
            };
            let (records, lines): (Vec<_>, Vec<_>) =
                text.lines().partition(|line| line.starts_with("0 @"));
            let defined: BTreeSet<_> = records.into_iter().filter_map(pointer).collect();
            return lines
                .into_iter()
                .filter(|line| pointer(line).is_some_and(|id| !defined.contains(&id)))
                .map(str::to_owned)
                .collect();
        }
    };
    used.difference(&defined).map(|h| (*h).to_owned()).collect()
}
