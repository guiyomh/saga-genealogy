//! Port of gramps/cli/test/argparser_test.py.

use saga_cli::argparser::ArgParser;

/// `create_parser(*self_and_args)`: Gramps passes the test case itself as `args[0]`.
fn create_parser(args: &[&str]) -> ArgParser {
    let mut argv = vec!["self".to_owned()];
    argv.extend(args.iter().map(|a| (*a).to_owned()));
    ArgParser::new(argv, &mut std::io::sink(), &mut std::io::sink())
}

/// `triggers_option_error`: whether an error names the option.
fn triggers_option_error(option: &str) -> (bool, ArgParser) {
    let ap = create_parser(&[option]);
    let text = format!("{:?}", ap.errors);
    (text.contains(&format!("option {option}")), ap)
}

#[test]
fn test_wrong_argument_triggers_option_error() {
    let (bad, ap) = triggers_option_error("--I-am-a-wrong-argument");
    assert!(bad, "{ap:?}");
}

#[test]
fn test_y_shortopt_sets_auto_accept() {
    let (bad, ap) = triggers_option_error("-y");
    assert!(!bad);
    let expected_errors = vec![(
        "Error parsing the arguments".to_owned(),
        "Error parsing the arguments: [ -y ] \nTo use in the command-line mode, supply at least one input file to process.".to_owned(),
    )];
    assert_eq!(expected_errors, ap.errors);
    assert!(ap.auto_accept);
}

#[test]
fn test_yes_longopt_sets_auto_accept() {
    let (bad, ap) = triggers_option_error("--yes");
    assert!(!bad, "{:?}", ap.errors);
    assert!(ap.auto_accept);
}

#[test]
fn test_q_shortopt_sets_quiet() {
    let (bad, ap) = triggers_option_error("-q");
    assert!(!bad, "{:?}", ap.errors);
    assert!(ap.quiet);
}

#[test]
fn test_quiet_longopt_sets_quiet() {
    let (bad, ap) = triggers_option_error("--quiet");
    assert!(!bad, "{:?}", ap.errors);
    assert!(ap.quiet);
}

#[test]
fn test_quiet_exists_by_default() {
    // `hasattr(ap, "quiet")`: the field always exists in Rust; it starts false.
    let ap = create_parser(&[]);
    assert!(!ap.quiet);
}

#[test]
fn test_auto_accept_unset_by_default() {
    let ap = create_parser(&[]);
    assert!(!ap.auto_accept);
}

#[test]
fn test_exception() {
    let argument_parser = create_parser(&["-O"]);
    let expected_errors = vec![(
        "Error parsing the arguments".to_owned(),
        "option -O requires argument\nError parsing the arguments: [ -O ] \nType gramps --help for an overview of commands, or read the manual pages.".to_owned(),
    )];
    assert_eq!(expected_errors, argument_parser.errors);
}

#[test]
fn test_option_with_multiple_arguments() {
    let argument_parser = create_parser(&["-l", "family_tree_name"]);
    assert_eq!(
        argument_parser.database_names,
        Some(vec!["family_tree_name".to_owned()])
    );
}
