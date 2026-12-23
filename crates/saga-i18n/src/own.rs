//! Saga's words for the messages of Gramps that name Gramps. No Gramps counterpart.
//!
//! The msgids stay Gramps', so that its catalogues translate them, and the name changes in the translation (`port/notes.md`, M9, "Saga names itself"). What is really about Gramps (its file format, its credits) does not go through here.

use crate::glocale;

/// The translation of a message of Gramps, in Saga's words ([`saga_words`]).
pub fn own(msgid: &str) -> String {
    saga_words(msgid, &glocale().gettext(msgid, ""))
}

/// `text`, the translation of `msgid`, with "ID" for "Gramps ID", "Saga" for "Gramps" and `saga` for the command `gramps`. Where a language declines the name ("Grampsin"), the message is the English one: Saga's name is not declined by rule.
pub fn saga_words(msgid: &str, text: &str) -> String {
    let declined = text
        .match_indices("Gramps")
        .any(|(at, name)| text[at + name.len()..].starts_with(|c: char| c.is_ascii_alphabetic()));
    let text = if declined { msgid } else { text };
    if msgid.contains("Gramps ID") {
        return without_name(text);
    }
    command(&text.replace("Gramps", "Saga"))
}

/// "Gramps ID" is "ID", with the word that ties the name to it ("ID de Gramps", "Gramps-ID", "Identifiant Gramps").
fn without_name(text: &str) -> String {
    let mut out = text.replace(" a Gramps ID", " an ID");
    for name in [
        " de Gramps",
        " di Gramps",
        " do Gramps",
        " del Gramps",
        "Gramps-",
        "Gramps ",
        " Gramps",
        "Gramps",
    ] {
        out = out.replace(name, "");
    }
    // "Gramps-id" starts the message: so does "Id".
    let mut chars = out.chars();
    match chars.next() {
        Some(first) if text.starts_with("Gramps") => first.to_uppercase().chain(chars).collect(),
        _ => out,
    }
}

/// `gramps` as the command of a command line (`gramps -i FILE`), not as a format (`-f gramps`, `.gramps`, `gramps-pkg`).
fn command(text: &str) -> String {
    const NAME: &str = "gramps";
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (at, _) in text.match_indices(NAME) {
        let (before, after) = (&text[..at], &text[at + NAME.len()..]);
        let alone = before.is_empty() || before.ends_with(char::is_whitespace);
        let run = after.is_empty()
            || [" -", " [", "\n"]
                .iter()
                .any(|next| after.starts_with(next));
        if alone && run && !before.ends_with("-f ") {
            out.push_str(&text[done..at]);
            out.push_str("saga");
            done = at + NAME.len();
        }
    }
    out.push_str(&text[done..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Catalogue, Translation};

    #[test]
    fn a_message_names_saga() {
        assert_eq!(
            saga_words("Gramps Family Trees:", "Arbres généalogiques Gramps :"),
            "Arbres généalogiques Saga :"
        );
        // A name declined by the language: the English message.
        assert_eq!(
            saga_words("Gramps Family Trees:", "Grampsin sukupuut:"),
            "Saga Family Trees:"
        );
    }

    #[test]
    fn an_id_has_no_name() {
        for (msgid, text, expected) in [
            ("Gramps ID", "Gramps ID", "ID"),
            ("Gramps ID", "Identifiant Gramps", "Identifiant"),
            ("Gramps ID", "Gramps-ID", "ID"),
            ("Gramps ID", "ID de Gramps", "ID"),
            ("Gramps ID", "Gramps-azonosító", "Azonosító"),
            (
                "Matches citations whose source has a Gramps ID",
                "Matches citations whose source has a Gramps ID",
                "Matches citations whose source has an ID",
            ),
        ] {
            assert_eq!(saga_words(msgid, text), expected);
        }
    }

    #[test]
    fn the_command_is_saga_and_the_format_stays_gramps() {
        let text =
            "gramps -i a.gramps -f gramps -e b.gpkg -f gramps-pkg\ngramps\ngramps [OPTION...]";
        assert_eq!(
            command(text),
            "saga -i a.gramps -f gramps -e b.gpkg -f gramps-pkg\nsaga\nsaga [OPTION...]"
        );
    }

    /// No language leaves the name in the messages of an ID.
    #[test]
    fn every_catalogue_drops_the_name_of_the_id() {
        for language in crate::LANGUAGES {
            let Some(catalogue) = Catalogue::for_language(language) else {
                continue;
            };
            for msgid in ["Gramps ID", "Matches a note with a specified Gramps ID"] {
                let text = saga_words(msgid, &catalogue.gettext(msgid, ""));
                assert!(
                    !text.contains("Gramps") && !text.trim().is_empty(),
                    "{language}: {text}"
                );
            }
        }
    }
}
