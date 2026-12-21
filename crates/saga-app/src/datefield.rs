//! The date field of the editors: the text is parsed as the user types, by `saga_date`'s parser in the interface language, and the line under the field says how it was understood (D7 mockup). The qualifier chips change the modifier and quality as Gramps' date editor does (`MOD_TEXT` and `QUAL_TEXT` of gramps/gui/editors/editdate.py), then write the date back with the displayer.

use saga_date::date::{Date, Modifier, Quality};
use saga_date::datehandler;

use crate::i18n::tr;

/// A qualifier chip: a modifier or a quality of the date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Qualifier {
    Modifier(Modifier),
    Quality(Quality),
}

/// The chips, in the order of `MOD_TEXT` and `QUAL_TEXT` (without "Text only", which the parser decides).
pub const QUALIFIERS: [Qualifier; 10] = [
    Qualifier::Modifier(Modifier::None),
    Qualifier::Modifier(Modifier::Before),
    Qualifier::Modifier(Modifier::After),
    Qualifier::Modifier(Modifier::About),
    Qualifier::Modifier(Modifier::Range),
    Qualifier::Modifier(Modifier::From),
    Qualifier::Modifier(Modifier::To),
    Qualifier::Modifier(Modifier::Span),
    Qualifier::Quality(Quality::Estimated),
    Qualifier::Quality(Quality::Calculated),
];

/// The label of a modifier, from `MOD_TEXT`.
pub fn modifier_label(modifier: Modifier) -> String {
    match modifier {
        Modifier::None => tr("Regular"),
        Modifier::Before => tr("Before"),
        Modifier::After => tr("After"),
        Modifier::About => tr("About"),
        Modifier::Range => tr("Range"),
        Modifier::From => tr("From"),
        Modifier::To => tr("To"),
        Modifier::Span => tr("Span"),
        Modifier::TextOnly => tr("Text only"),
    }
}

/// The label of a quality, from `QUAL_TEXT`.
pub fn quality_label(quality: Quality) -> String {
    match quality {
        Quality::None => tr("Regular"),
        Quality::Estimated => tr("Estimated"),
        Quality::Calculated => tr("Calculated"),
    }
}

/// The chip's label.
pub fn qualifier_label(qualifier: Qualifier) -> String {
    match qualifier {
        Qualifier::Modifier(m) => modifier_label(m),
        Qualifier::Quality(q) => quality_label(q),
    }
}

/// The date the text gives.
pub fn parse(text: &str) -> Date {
    datehandler::parse(text)
}

/// Whether a chip is on for the date the text gives.
pub fn is_on(text: &str, qualifier: Qualifier) -> bool {
    let date = parse(text);
    match qualifier {
        Qualifier::Modifier(m) => !text.trim().is_empty() && date.get_modifier() == m,
        Qualifier::Quality(q) => date.get_quality() == q,
    }
}

/// The text after a chip is pressed: the date with that modifier, or with that quality toggled, as the displayer writes it. A text the parser does not understand is left as is.
pub fn apply(text: &str, qualifier: Qualifier) -> String {
    let mut date = parse(text);
    if text.trim().is_empty() || date.get_modifier() == Modifier::TextOnly {
        return text.to_owned();
    }
    match qualifier {
        Qualifier::Modifier(m) => date.set_modifier(m),
        Qualifier::Quality(q) => date.set_quality(if date.get_quality() == q {
            Quality::None
        } else {
            q
        }),
    }
    datehandler::display(&date)
}

/// The line under the field: "Understood as: 3 March 1850 · Gregorian · Regular", or that the text is kept as text; `None` for an empty field.
pub fn understood(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return None;
    }
    let date = parse(text);
    if date.get_modifier() == Modifier::TextOnly || !date.is_valid() {
        return Some(tr("Not understood: kept as text"));
    }
    let glocale = saga_i18n::glocale();
    Some(format!(
        "{} {} · {} · {}",
        tr("Understood as:"),
        datehandler::display(&date),
        date.get_calendar().ui_name(glocale.as_ref()),
        quality_label(date.get_quality())
    ))
}
