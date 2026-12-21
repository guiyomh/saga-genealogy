//! `set_date`, `get_date` and `get_date_valid` of gramps/gen/datehandler/_dateutils.py on a `DateBase` object, with the process-wide parser and displayer: this test runs in its own test process. Expected values recorded from Gramps 6.0.8 with the en_US handler and the ISO format.

use saga_model::datebase::{get_date, get_date_valid, set_date};
use saga_model::event::Event;

#[test]
fn dateutils_on_a_date_base() {
    saga_date::datehandler::set_lang("en_US");
    saga_date::datehandler::set_format(0);
    for (text, shown, valid) in [
        ("about 1820", "about 1820", true),
        ("between 1820 and 1825", "between 1820 and 1825", true),
        ("junk text", "junk text", false),
    ] {
        let mut event = Event::new();
        set_date(&mut event, text);
        assert_eq!(get_date(&event), shown, "{text}");
        assert_eq!(get_date_valid(&event), valid, "{text}");
    }
}
