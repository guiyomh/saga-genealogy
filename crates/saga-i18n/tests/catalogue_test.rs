//! Catalogues of several date languages, with translations read from the copied `.po` files in `crates/saga-i18n/po/`. The plural indices were checked against Python's `gettext.c2py` on the `Plural-Forms` of the same files (`port/tools/oracle/gettext_fixture.py` records them all in `tests/data/gettext.tsv`).

use saga_i18n::{Catalogue, Translation};

fn cat(lang: &str) -> std::sync::Arc<Catalogue> {
    Catalogue::for_language(lang).expect("embedded language")
}

fn years(lang: &str, n: i64) -> String {
    cat(lang).ngettext("{number_of} year", "{number_of} years", n)
}

#[test]
fn french_contexts_and_fallbacks() {
    let fr = cat("fr");
    assert_eq!(fr.sgettext("about", ""), "vers");
    assert_eq!(fr.sgettext("about", "age"), "environ");
    assert_eq!(fr.sgettext("age\x04about", ""), "environ");
    assert_eq!(fr.sgettext("Julian", "calendar"), "Julien");
    assert_eq!(fr.sgettext("before", ""), "avant");
    assert_eq!(fr.sgettext("estimated", ""), "estimé(e)");
    // A fuzzy entry (msgctxt "to-date", msgid "") is ignored, as by msgfmt.
    assert_eq!(fr.sgettext("", "to-date"), "");
    // Unknown msgid or context: the msgid.
    assert_eq!(
        fr.sgettext("Saga: no such msgid", ""),
        "Saga: no such msgid"
    );
    assert_eq!(fr.sgettext("about", "no such context"), "about");
}

#[test]
fn russian_plural_forms() {
    // nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2)
    let ru = cat("ru");
    let cases = [
        (0, 2),
        (1, 0),
        (2, 1),
        (4, 1),
        (5, 2),
        (11, 2),
        (12, 2),
        (21, 0),
        (22, 1),
        (101, 0),
        (111, 2),
        (1002, 1),
    ];
    for (n, index) in cases {
        assert_eq!(ru.plural_index(n), Some(index), "n = {n}");
    }
    assert_eq!(years("ru", 1), "{number_of} год");
    assert_eq!(years("ru", 3), "{number_of} года");
    assert_eq!(years("ru", 5), "{number_of} лет");
    assert_eq!(years("ru", 21), "{number_of} год");
    assert_eq!(years("ru", 111), "{number_of} лет");
}

#[test]
fn polish_plural_forms() {
    // nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2)
    let pl = cat("pl");
    let cases = [
        (0, 2),
        (1, 0),
        (2, 1),
        (5, 2),
        (12, 2),
        (21, 2),
        (22, 1),
        (102, 1),
        (112, 2),
    ];
    for (n, index) in cases {
        assert_eq!(pl.plural_index(n), Some(index), "n = {n}");
    }
    assert_eq!(years("pl", 1), "{number_of} rok");
    assert_eq!(years("pl", 2), "{number_of} lata");
    assert_eq!(years("pl", 21), "{number_of} lat");
}

#[test]
fn slovenian_plural_forms() {
    // nplurals=4; plural=(n%100==1 ? 1 : n%100==2 ? 2 : n%100==3 || n%100==4 ? 3 : 0)
    let sl = cat("sl");
    let cases = [
        (0, 0),
        (1, 1),
        (2, 2),
        (3, 3),
        (4, 3),
        (5, 0),
        (101, 1),
        (102, 2),
        (103, 3),
        (111, 0),
    ];
    for (n, index) in cases {
        assert_eq!(sl.plural_index(n), Some(index), "n = {n}");
    }
    assert_eq!(years("sl", 1), "{number_of} leto");
    assert_eq!(years("sl", 2), "{number_of} leti");
    assert_eq!(years("sl", 3), "{number_of} leta");
    assert_eq!(years("sl", 5), "{number_of} let");
    assert_eq!(years("sl", 101), "{number_of} leto");
}

#[test]
fn arabic_single_form() {
    // Gramps' ar.po says nplurals=1; plural=0.
    let ar = cat("ar");
    for n in [0, 1, 2, 3, 11, 100] {
        assert_eq!(ar.plural_index(n), Some(0));
        assert_eq!(years("ar", n), "{number_of} من السنوات");
    }
    assert_eq!(
        ar.sgettext("January", "localized lexeme inflections"),
        "كانون الثاني"
    );
    // Untranslated: the English rule applies.
    let more = |n| {
        ar.ngettext(
            "greater than {number_of} year",
            "greater than {number_of} years",
            n,
        )
    };
    assert_eq!(more(1), "greater than {number_of} year");
    assert_eq!(more(2), "greater than {number_of} years");
}

#[test]
fn japanese_single_form() {
    // Gramps' ja.po says nplurals=2; plural=0.
    let ja = cat("ja");
    for n in [0, 1, 2, 1000] {
        assert_eq!(ja.plural_index(n), Some(0));
        assert_eq!(years("ja", n), "{number_of} 年");
    }
}

#[test]
fn glocale_takes_a_catalogue() {
    // Changing the process-wide locale is safe here: this test binary has no other glocale user.
    saga_i18n::set_glocale(cat("de"));
    assert_eq!(
        saga_i18n::glocale().sgettext("Julian", "calendar"),
        cat("de").sgettext("Julian", "calendar")
    );
    saga_i18n::set_glocale(std::sync::Arc::new(saga_i18n::English));
    assert_eq!(
        saga_i18n::glocale().sgettext("Julian", "calendar"),
        "Julian"
    );
}
