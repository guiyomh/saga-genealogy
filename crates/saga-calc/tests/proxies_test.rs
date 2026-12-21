//! Port of gramps/gen/proxy/test/proxies_test.py: the private and living proxies on the example database.
//!
//! Gramps' `get_raw_person_data` is the object's state (`object_to_dict`), compared without its `_object` keys as `remove_object` does (the states here have none); a hidden person is the `HandleError` of `get_person_from_handle` where Gramps returns `None`. Each Gramps test class is a module; the tests keep their Gramps names.
//!
//! `probably_alive` caps an estimated death at today (`Today()`), so the number of living people depends on the day the test runs: Gramps' `LivingProxyTest.test_person_count` expects 1245 and `LivingPrivateProxyTest.test_person_count` 1244, the counts of the day they were written, and Gramps 6.0.8 gives 1255 and 1254 on its release day, 2026-04-09. The tests fix the clock on that day, as the fixtures do.

#![allow(non_snake_case)]

mod common;

/// The fixtures' clock: 2026-04-09 00:00:00 UTC, the release day of Gramps 6.0.8.
const FIXED_TIME: f64 = 1775692800.0;

/// `PrivateProxyTest`.
mod PrivateProxyTest {
    use super::common::shared_example_db;
    use saga_calc::ReadDb;
    use saga_calc::proxy::{PrivateProxyDb, basedb};
    use saga_model::json_utils::object_to_dict;

    /// `PrivateProxyDb(import_as_dict(EXAMPLE, User()))`.
    fn private_db() -> PrivateProxyDb<'static> {
        PrivateProxyDb::new(shared_example_db())
    }

    /// `test_person_count`.
    #[test]
    fn test_person_count() {
        let db = private_db();
        // One private person:
        assert_eq!(db.get_number_of_people(), 2127);
        // No proxy:
        assert_eq!(basedb(&db).get_number_of_people(), 2128);
    }

    /// `test_private_person_data`.
    #[test]
    fn test_private_person_data() {
        let db = private_db();
        // A private person:
        let handle = "0GDKQC54XKSWZKEBWW";
        assert!(db.get_person_from_handle(handle).is_err());
        // But they are visible without proxy:
        assert!(basedb(&db).get_person_from_handle(handle).is_ok());
    }

    /// `test_not_private_person_data`.
    #[test]
    fn test_not_private_person_data() {
        let db = private_db();
        // A non-private person:
        let handle = "0FWJQCLYEP736P3YZK";
        let data = object_to_dict(&db.get_person_from_handle(handle).unwrap());
        assert_eq!(data["handle"], handle);
        // Should be same:
        let data_orig = object_to_dict(&basedb(&db).get_person_from_handle(handle).unwrap());
        assert_eq!(data, data_orig);
    }

    /// `test_private_person`.
    #[test]
    fn test_private_person() {
        let db = private_db();
        // A private person:
        let handle = "0GDKQC54XKSWZKEBWW";
        assert!(db.get_person_from_handle(handle).is_err());
        // But they are visible without proxy:
        assert!(basedb(&db).get_person_from_handle(handle).is_ok());
    }

    /// `test_not_private_person`.
    #[test]
    fn test_not_private_person() {
        let db = private_db();
        // A non-private person:
        let handle = "0FWJQCLYEP736P3YZK";
        let person = db.get_person_from_handle(handle).unwrap();
        let person_orig = basedb(&db).get_person_from_handle(handle).unwrap();
        // Same person:
        assert_eq!(person.gramps_id, person_orig.gramps_id);
    }

    /// `test_person_with_private_data`.
    #[test]
    fn test_person_with_private_data() {
        let db = private_db();
        // A person with private data:
        let handle = "GNUJQCL9MD64AM56OH";
        let person = db.get_person_from_handle(handle).unwrap();
        assert_eq!(person.attribute_list.len(), 2);
        // Unfiltered person has three attributes
        let person = basedb(&db).get_person_from_handle(handle).unwrap();
        assert_eq!(person.attribute_list.len(), 3);
    }
}

/// `LivingProxyTest`.
mod LivingProxyTest {
    use super::common::shared_example_db;
    use saga_calc::ReadDb;
    use saga_calc::alive::probably_alive;
    use saga_calc::proxy::LivingProxyDb;
    use saga_date::date::Date;

    /// `setUpClass`: living people excluded, in 2006, ten years after death.
    fn living_db() -> LivingProxyDb<'static> {
        saga_db::clock::set_fixed(Some(super::FIXED_TIME));
        LivingProxyDb::new(
            shared_example_db(),
            LivingProxyDb::MODE_EXCLUDE_ALL,
            Some(2006),
            10,
            None,
        )
    }

    /// `test_person_count`.
    #[test]
    fn test_person_count() {
        assert_eq!(living_db().get_number_of_people(), 1255);
    }

    /// `test_live_person_data`.
    #[test]
    fn test_live_person_data() {
        let data = living_db()
            .get_person_from_handle("004KQCGYT27EEPQHK")
            .unwrap();
        assert_eq!(data.primary_name.first_name, "Martha");
    }

    /// `test_dead_person_data`.
    #[test]
    fn test_dead_person_data() {
        assert!(
            living_db()
                .get_person_from_handle("66TJQC6CC7ZWL9YZ64")
                .is_err()
        );
    }

    /// `test_live_person`.
    #[test]
    fn test_live_person() {
        assert!(
            living_db()
                .get_person_from_handle("004KQCGYT27EEPQHK")
                .is_ok()
        );
    }

    /// `test_dead_person`.
    #[test]
    fn test_dead_person() {
        assert!(
            living_db()
                .get_person_from_handle("66TJQC6CC7ZWL9YZ64")
                .is_err()
        );
    }

    /// `probably_alive_range` reads the base database of a proxy (`basedb`): through a proxy that hides the living, a person's estimate is the one of the whole tree.
    #[test]
    fn probably_alive_reads_the_base_database() {
        let db = shared_example_db();
        let proxy = living_db();
        let mut year = Date::new();
        year.set_year(2006);
        let mut checked = 0;
        for handle in db.get_person_handles().iter().step_by(7) {
            let person = db.get_person_from_handle(handle).unwrap();
            let base = probably_alive(&person, db, Some(&year), 10, None, None, None).unwrap();
            let through =
                probably_alive(&person, &proxy, Some(&year), 10, None, None, None).unwrap();
            assert_eq!(base.alive, through.alive, "{handle}");
            assert_eq!(base.range.explain, through.range.explain, "{handle}");
            checked += 1;
        }
        assert!(checked > 300);
    }
}

/// `LivingPrivateProxyTest`: the living proxy over the private proxy.
mod LivingPrivateProxyTest {
    use super::common::shared_example_db;
    use saga_calc::ReadDb;
    use saga_calc::proxy::{LivingProxyDb, PrivateProxyDb, basedb};

    /// `setUpClass`: living people excluded, in 2006, ten years after death, over the private proxy.
    fn check(f: impl FnOnce(&LivingProxyDb<'_>)) {
        saga_db::clock::set_fixed(Some(super::FIXED_TIME));
        let private = PrivateProxyDb::new(shared_example_db());
        let db = LivingProxyDb::new(
            &private,
            LivingProxyDb::MODE_EXCLUDE_ALL,
            Some(2006),
            10,
            None,
        );
        f(&db);
    }

    /// `test_person_count`.
    #[test]
    fn test_person_count() {
        check(|db| assert_eq!(db.get_number_of_people(), 1254));
    }

    /// `test_private_person`.
    #[test]
    fn test_private_person() {
        check(|db| {
            // A private person:
            let handle = "0GDKQC54XKSWZKEBWW";
            assert!(db.get_person_from_handle(handle).is_err());
            // But they are visible without proxy:
            assert!(basedb(db).get_person_from_handle(handle).is_ok());
        });
    }
}
