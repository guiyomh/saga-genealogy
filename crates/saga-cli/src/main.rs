//! `saga`: Saga's command line (gramps/cli). Run `saga --help`.

#![forbid(unsafe_code)]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = saga_cli::run_program(args, &mut std::io::stdout(), &mut std::io::stderr());
    std::process::exit(code);
}
