//! Port of gramps/gen/display/test/name_test.py

use saga_calc::display_name::{NameDisplay, NameFormat};
use saga_model::name::Name;

fn f(index: i64, name: &str, fmt: &str, active: bool) -> NameFormat {
    (index, name.to_owned(), fmt.to_owned(), active)
}

struct NameTest {
    name_display: NameDisplay,
}

impl NameTest {
    fn set_up() -> Self {
        NameTest {
            name_display: NameDisplay::new(None),
        }
    }

    fn add_custom_name_format(&mut self, name_format: &str) -> i64 {
        self.name_display.add_name_format(name_format, name_format)
    }

    fn add_inactive_custom_name_format(&mut self, name_format: &str) {
        let index = self.name_display.add_name_format(name_format, name_format);
        self.name_display.set_format_inactive(index);
    }
}

#[test]
fn test_get_name_format_for_all_without_default_format() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    let actual_name_format = t.name_display.get_name_format(false, false, false);

    let expected_name_format = vec![
        f(1, "Surname, Given Suffix", "%l, %f %s", true),
        f(2, "Given Surname Suffix", "%f %l %s", true),
        f(3, "Patronymic, Given", "%y, %s %f", false),
        f(4, "Given", "%f", true),
        f(
            5,
            "Main Surnames, Given Patronymic Suffix Prefix",
            "%1m %2m %o, %f %1y %s %0m",
            true,
        ),
        f(
            -2,
            "SURNAME, Given Suffix (Call)",
            "SURNAME, Given Suffix (Call)",
            false,
        ),
        f(
            -1,
            "Surname, Name|Common Suffix",
            "Surname, Name|Common Suffix",
            true,
        ),
    ];
    assert_eq!(expected_name_format, actual_name_format);
}

#[test]
fn test_get_name_format_for_all_active_without_default_format() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    let actual_name_format = t.name_display.get_name_format(false, false, true);

    let expected_name_format = vec![
        f(1, "Surname, Given Suffix", "%l, %f %s", true),
        f(2, "Given Surname Suffix", "%f %l %s", true),
        f(4, "Given", "%f", true),
        f(
            5,
            "Main Surnames, Given Patronymic Suffix Prefix",
            "%1m %2m %o, %f %1y %s %0m",
            true,
        ),
        f(
            -1,
            "Surname, Name|Common Suffix",
            "Surname, Name|Common Suffix",
            true,
        ),
    ];
    assert_eq!(expected_name_format, actual_name_format);
}

#[test]
fn test_get_name_format_for_all_custom_formats_without_default_format() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    let actual_name_format = t.name_display.get_name_format(false, true, false);

    let expected_name_format = vec![
        f(
            -2,
            "SURNAME, Given Suffix (Call)",
            "SURNAME, Given Suffix (Call)",
            false,
        ),
        f(
            -1,
            "Surname, Name|Common Suffix",
            "Surname, Name|Common Suffix",
            true,
        ),
    ];
    assert_eq!(expected_name_format, actual_name_format);
}

#[test]
fn test_get_name_format_for_active_custom_formats_without_default_format() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    let actual_name_format = t.name_display.get_name_format(false, true, true);

    let expected_name_format = vec![f(
        -1,
        "Surname, Name|Common Suffix",
        "Surname, Name|Common Suffix",
        true,
    )];
    assert_eq!(expected_name_format, actual_name_format);
}

#[test]
fn test_get_name_format_for_all() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    let actual_name_format = t.name_display.get_name_format(true, false, false);

    let expected_name_format = vec![
        f(
            0,
            "Default format (defined by Gramps preferences)",
            "",
            true,
        ),
        f(1, "Surname, Given Suffix", "%l, %f %s", true),
        f(2, "Given Surname Suffix", "%f %l %s", true),
        f(3, "Patronymic, Given", "%y, %s %f", false),
        f(4, "Given", "%f", true),
        f(
            5,
            "Main Surnames, Given Patronymic Suffix Prefix",
            "%1m %2m %o, %f %1y %s %0m",
            true,
        ),
        f(
            -2,
            "SURNAME, Given Suffix (Call)",
            "SURNAME, Given Suffix (Call)",
            false,
        ),
        f(
            -1,
            "Surname, Name|Common Suffix",
            "Surname, Name|Common Suffix",
            true,
        ),
    ];
    assert_eq!(expected_name_format, actual_name_format);
}

#[test]
fn test_get_name_format_for_all_active() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    let actual_name_format = t.name_display.get_name_format(true, false, true);

    let expected_name_format = vec![
        f(
            0,
            "Default format (defined by Gramps preferences)",
            "",
            true,
        ),
        f(1, "Surname, Given Suffix", "%l, %f %s", true),
        f(2, "Given Surname Suffix", "%f %l %s", true),
        f(4, "Given", "%f", true),
        f(
            5,
            "Main Surnames, Given Patronymic Suffix Prefix",
            "%1m %2m %o, %f %1y %s %0m",
            true,
        ),
        f(
            -1,
            "Surname, Name|Common Suffix",
            "Surname, Name|Common Suffix",
            true,
        ),
    ];
    assert_eq!(expected_name_format, actual_name_format);
}

#[test]
fn test_get_name_format_for_all_custom_formats() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    let actual_name_format = t.name_display.get_name_format(true, true, false);

    let expected_name_format = vec![
        f(
            -2,
            "SURNAME, Given Suffix (Call)",
            "SURNAME, Given Suffix (Call)",
            false,
        ),
        f(
            -1,
            "Surname, Name|Common Suffix",
            "Surname, Name|Common Suffix",
            true,
        ),
    ];
    assert_eq!(expected_name_format, actual_name_format);
}

#[test]
fn test_get_name_format_for_active_custom_formats() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    let actual_name_format = t.name_display.get_name_format(true, true, true);

    let expected_name_format = vec![f(
        -1,
        "Surname, Name|Common Suffix",
        "Surname, Name|Common Suffix",
        true,
    )];
    assert_eq!(expected_name_format, actual_name_format);
}

#[test]
fn test_clear_custom_formats() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    t.name_display.clear_custom_formats();

    let actual_name_format = t.name_display.get_name_format(false, true, false);

    assert_eq!(Vec::<NameFormat>::new(), actual_name_format);
}

#[test]
fn test_do_not_clear_default_formats() {
    let mut t = NameTest::set_up();
    t.add_custom_name_format("Surname, Name|Common Suffix");
    t.add_inactive_custom_name_format("SURNAME, Given Suffix (Call)");

    t.name_display.clear_custom_formats();

    let actual_name_format = t.name_display.get_name_format(true, false, false);

    let expected_name_format = vec![
        f(
            0,
            "Default format (defined by Gramps preferences)",
            "",
            true,
        ),
        f(1, "Surname, Given Suffix", "%l, %f %s", true),
        f(2, "Given Surname Suffix", "%f %l %s", true),
        f(3, "Patronymic, Given", "%y, %s %f", false),
        f(4, "Given", "%f", true),
        f(
            5,
            "Main Surnames, Given Patronymic Suffix Prefix",
            "%1m %2m %o, %f %1y %s %0m",
            true,
        ),
    ];

    assert_eq!(expected_name_format, actual_name_format);
}

#[test]
fn test_set_name_format() {
    let mut t = NameTest::set_up();
    let standard_formats_overrides = vec![
        f(0, "Default", "", true),
        f(1, "Surname", "%l", true),
        f(2, "Suffix", "%s", true),
        f(3, "Given", "%s", false),
        f(4, "Patronymic", "%y", true),
        f(5, "Prefix", "%0m", true),
    ];

    t.name_display.set_name_format(&standard_formats_overrides);

    let actual_name_format = t.name_display.get_name_format(true, false, false);

    assert_eq!(standard_formats_overrides, actual_name_format);
}

#[test]
fn test_add_existing_name_format() {
    let mut t = NameTest::set_up();
    assert_eq!(
        t.add_custom_name_format("Surname, Name|Common Suffix"),
        t.add_custom_name_format("Surname, Name|Common Suffix")
    );
}

#[test]
fn test_delete_name_format() {
    let mut t = NameTest::set_up();
    let index = t.add_custom_name_format("Surname, Name|Common Suffix");
    t.name_display.del_name_format(index);

    let actual_name_format = t.name_display.get_name_format(true, true, true);

    assert_eq!(Vec::<NameFormat>::new(), actual_name_format);
}

#[test]
fn test_set_default_format_to_custom_format() {
    let mut t = NameTest::set_up();
    let index = t.add_custom_name_format("Surname, Name|Common Suffix");
    t.name_display.set_default_format(index);
    assert_eq!(index, t.name_display.get_default_format());
}

#[test]
fn test_set_default_format_to_non_existing_format() {
    let mut t = NameTest::set_up();
    let index = t.name_display.get_default_format();
    t.name_display.set_default_format(-100);
    assert_eq!(index, t.name_display.get_default_format());
}

#[test]
fn test_display_name_with_valid_format() {
    let t = NameTest::set_up();
    let mut name = Name::new();
    name.set_first_name("William");
    name.set_call_name("Will");
    name.set_display_as(4);

    let actual_display_name = t.name_display.display_name(Some(&name)).unwrap();

    assert_eq!("William", actual_display_name);
}

#[test]
fn test_display_name_with_invalid_format() {
    let t = NameTest::set_up();
    let mut name = Name::new();
    name.set_first_name("William");
    name.set_call_name("Will");
    name.set_display_as(-100);

    let display_name = t.name_display.display_name(Some(&name)).unwrap();

    assert_eq!(", William", display_name);
}

#[test]
fn test_display_no_name() {
    let t = NameTest::set_up();
    assert_eq!("", t.name_display.display_name(None).unwrap());
}
