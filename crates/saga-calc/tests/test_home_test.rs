//! Tests never read the user's preferences: without `SAGAHOME`, a test process gets an empty one of its own (`saga_calc::config::user_dirs`, the `test-home` feature).

#[test]
fn tests_read_their_own_empty_preferences() {
    if std::env::var_os("SAGAHOME").is_some() {
        // A home given to the tests is theirs.
        return;
    }
    let dirs = saga_calc::config::user_dirs();
    let own = std::env::temp_dir().join(format!("saga-test-home-{}", std::process::id()));
    assert_eq!(dirs.user_home, saga_model::path::text(&own), "{dirs:?}");
    assert!(dirs.inifile.starts_with(&dirs.user_home), "{dirs:?}");
    // Gramps' default, whatever the user saved.
    let date_format = saga_calc::config::config().get("preferences.date-format");
    assert_eq!(date_format.ok().and_then(|v| v.as_int()), Some(0));
}
