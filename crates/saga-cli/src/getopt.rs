//! Port of Python's `getopt.getopt` (Python 3.15, `Lib/getopt.py`), which gramps/cli/argparser.py calls. Not a Gramps unit, but its behaviour is the command line's: options are read up to the first argument that is not one, a long option may be abbreviated to a unique prefix, and the error messages are Python's.

use std::fmt;

/// `getopt.GetoptError`: its message, and the option it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetoptError {
    pub msg: String,
    pub opt: String,
}

impl fmt::Display for GetoptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl GetoptError {
    fn new(msg: String, opt: &str) -> Self {
        GetoptError {
            msg,
            opt: opt.to_owned(),
        }
    }
}

/// What an option takes: Python's `False`, `True` and `'?'` (an optional argument).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HasArg {
    No,
    Yes,
    Optional,
}

/// The parsed options, as (option, value) pairs, and the arguments left.
pub type GetoptResult = Result<(Vec<(String, String)>, Vec<String>), GetoptError>;

/// `getopt.getopt(args, shortopts, longopts)`.
pub fn getopt(args: &[String], shortopts: &str, longopts: &[&str]) -> GetoptResult {
    let mut opts = Vec::new();
    let mut args: Vec<String> = args.to_vec();
    while let Some(first) = args.first() {
        if !first.starts_with('-') || first == "-" {
            break;
        }
        if first == "--" {
            args.remove(0);
            break;
        }
        let first = args.remove(0);
        if let Some(long) = first.strip_prefix("--") {
            args = do_longs(&mut opts, long, longopts, args)?;
        } else {
            args = do_shorts(&mut opts, &first[1..], shortopts, args)?;
        }
    }
    Ok((opts, args))
}

fn do_longs(
    opts: &mut Vec<(String, String)>,
    opt: &str,
    longopts: &[&str],
    mut args: Vec<String>,
) -> Result<Vec<String>, GetoptError> {
    let (opt, mut optarg) = match opt.find('=') {
        Some(i) => (&opt[..i], Some(opt[i + 1..].to_owned())),
        None => (opt, None),
    };
    let (has_arg, opt) = long_has_args(opt, longopts)?;
    if has_arg != HasArg::No {
        if optarg.is_none() && has_arg != HasArg::Optional {
            if args.is_empty() {
                return Err(GetoptError::new(
                    format!("option --{opt} requires argument"),
                    &opt,
                ));
            }
            optarg = Some(args.remove(0));
        }
    } else if optarg.is_some() {
        return Err(GetoptError::new(
            format!("option --{opt} must not have an argument"),
            &opt,
        ));
    }
    opts.push((format!("--{opt}"), optarg.unwrap_or_default()));
    Ok(args)
}

fn long_has_args(opt: &str, longopts: &[&str]) -> Result<(HasArg, String), GetoptError> {
    let possibilities: Vec<&str> = longopts
        .iter()
        .copied()
        .filter(|o| o.starts_with(opt))
        .collect();
    if possibilities.is_empty() {
        return Err(GetoptError::new(
            format!("option --{opt} not recognized"),
            opt,
        ));
    }
    if possibilities.contains(&opt) {
        return Ok((HasArg::No, opt.to_owned()));
    } else if possibilities.contains(&format!("{opt}=").as_str()) {
        return Ok((HasArg::Yes, opt.to_owned()));
    } else if possibilities.contains(&format!("{opt}=?").as_str()) {
        return Ok((HasArg::Optional, opt.to_owned()));
    }
    if possibilities.len() > 1 {
        return Err(GetoptError::new(
            format!(
                "option --{opt} not a unique prefix; possible options: {}",
                possibilities.join(", ")
            ),
            opt,
        ));
    }
    let unique = possibilities[0];
    if let Some(stem) = unique.strip_suffix("=?") {
        return Ok((HasArg::Optional, stem.to_owned()));
    }
    match unique.strip_suffix('=') {
        Some(stem) => Ok((HasArg::Yes, stem.to_owned())),
        None => Ok((HasArg::No, unique.to_owned())),
    }
}

fn do_shorts(
    opts: &mut Vec<(String, String)>,
    optstring: &str,
    shortopts: &str,
    mut args: Vec<String>,
) -> Result<Vec<String>, GetoptError> {
    let mut optstring: String = optstring.to_owned();
    while let Some(opt) = optstring.chars().next() {
        optstring = optstring[opt.len_utf8()..].to_owned();
        let has_arg = short_has_arg(opt, shortopts)?;
        let optarg = if has_arg != HasArg::No {
            if optstring.is_empty() && has_arg != HasArg::Optional {
                if args.is_empty() {
                    return Err(GetoptError::new(
                        format!("option -{opt} requires argument"),
                        &opt.to_string(),
                    ));
                }
                optstring = args.remove(0);
            }
            std::mem::take(&mut optstring)
        } else {
            String::new()
        };
        opts.push((format!("-{opt}"), optarg));
    }
    Ok(args)
}

fn short_has_arg(opt: char, shortopts: &str) -> Result<HasArg, GetoptError> {
    let chars: Vec<char> = shortopts.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if opt == c && c != ':' {
            if chars.get(i + 1) != Some(&':') {
                return Ok(HasArg::No);
            }
            if chars.get(i + 2) == Some(&':') {
                return Ok(HasArg::Optional);
            }
            return Ok(HasArg::Yes);
        }
    }
    Err(GetoptError::new(
        format!("option -{opt} not recognized"),
        &opt.to_string(),
    ))
}
