//! The reports' tests never read the user's preferences or saved report options (`saga_calc::config::user_dirs`, the `test-home` feature of the dev-dependency): a non-default date format saved by the user once made the ancestor tree's oracle fail.

#[test]
fn report_tests_read_their_own_empty_preferences() {
    if std::env::var_os("SAGAHOME").is_some() || std::env::var_os("GRAMPSHOME").is_some() {
        return;
    }
    let dirs = saga_calc::config::user_dirs();
    let own = std::env::temp_dir().join(format!("saga-test-home-{}", std::process::id()));
    assert_eq!(dirs.user_home, own.to_string_lossy(), "{dirs:?}");
    assert!(saga_reports::report::options::report_options_file().starts_with(&dirs.user_home));
}
