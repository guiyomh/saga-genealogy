//! The date format of the preferences, which Saga takes when it starts, as gramps/gen/datehandler/__init__.py does.

use saga_app::i18n;
use saga_date::date::Date;
use saga_date::datehandler::display;

#[test]
fn the_date_format_chosen_is_used_at_the_next_start() {
    i18n::init_language("fr_FR");
    let date = Date::from_ymd(1867, 4, 22);
    assert_eq!(display(&date), "1867-04-22");
    // Until a format is chosen, Saga writes the month in letters, in the lists as on the sheet.
    i18n::use_date_format();
    assert_eq!(display(&date), "22 avril 1867");
    assert_eq!(saga_app::preferences::settings::date_format(), Some(2));
    saga_app::preferences::settings::set("preferences.date-format", 3_i64);
    i18n::use_date_format();
    assert_eq!(display(&date), "22 avril 1867");
    // A format this language does not have is left aside.
    saga_app::preferences::settings::set("preferences.date-format", 99_i64);
    i18n::use_date_format();
    assert_eq!(display(&date), "22 avril 1867");
}
