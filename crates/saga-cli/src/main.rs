//! `saga`: Saga's command line (gramps/cli). Run `saga --help`.

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = saga_cli::run_program(args, &mut std::io::stdout(), &mut std::io::stderr());
    std::process::exit(code);
}
