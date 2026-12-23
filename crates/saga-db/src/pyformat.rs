//! Python's `format % number` for one argument: an integer, as Gramps applies its ID templates (`"I%04d" % 12`), or a floating point number, as `GrampsLocale.format_string` writes percentages (`percent_float`).
//!
//! Not a Gramps module: the part of Python's printf-style formatting (`Objects/unicodeobject.c`, `PyUnicode_Format`) that `DbGeneric._validated_id_prefix` and `_find_next_gramps_id` rely on, with the same errors. Conversions `d i u x X o c s r a f F e E g G` and `%%` are supported, with flags, width and precision.

/// The exception Python raises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PyFormatError {
    /// `TypeError`: wrong number of arguments, or a mapping key.
    Type(String),
    /// `ValueError`: incomplete format or unsupported conversion.
    Value(String),
}

struct Spec {
    left: bool,
    plus: bool,
    space: bool,
    alt: bool,
    zero: bool,
    width: usize,
    precision: Option<usize>,
}

/// `fmt % n`.
pub fn percent_int(fmt: &str, n: i64) -> Result<String, PyFormatError> {
    percent(fmt, Some(n), |conv, spec| convert(conv, spec, n))
}

/// `fmt % x` for a floating point number. `localize` is given the number of each conversion Python's `locale.format_string` localizes (`e f g d i u`) and returns what to write. Of the other conversions, `x X o c` raise `TypeError` as in Python; `s r a`, Python's own text of a float, are not ported.
pub fn percent_float(
    fmt: &str,
    x: f64,
    localize: impl Fn(String) -> String,
) -> Result<String, PyFormatError> {
    percent(fmt, None, |conv, spec| {
        convert_float(conv, spec, x).map(&localize)
    })
}

/// The format parser. `star` is the argument a `*` width or precision takes; a float cannot be one.
fn percent(
    fmt: &str,
    star: Option<i64>,
    convert: impl Fn(char, &Spec) -> Result<String, PyFormatError>,
) -> Result<String, PyFormatError> {
    let chars: Vec<char> = fmt.chars().collect();
    let mut out = String::new();
    let mut used = false;
    let mut i = 0;
    let incomplete = || PyFormatError::Value("incomplete format".to_owned());
    let star = || star.ok_or_else(|| PyFormatError::Type("* wants int".to_owned()));
    let not_enough = || PyFormatError::Type("not enough arguments for format string".to_owned());
    while i < chars.len() {
        let c = chars[i];
        if c != '%' {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        if i >= chars.len() {
            return Err(incomplete());
        }
        if chars[i] == '(' {
            return Err(PyFormatError::Type("format requires a mapping".to_owned()));
        }
        let mut spec = Spec {
            left: false,
            plus: false,
            space: false,
            alt: false,
            zero: false,
            width: 0,
            precision: None,
        };
        while i < chars.len() {
            match chars[i] {
                '-' => spec.left = true,
                '+' => spec.plus = true,
                ' ' => spec.space = true,
                '#' => spec.alt = true,
                '0' => spec.zero = true,
                _ => break,
            }
            i += 1;
        }
        if i < chars.len() && chars[i] == '*' {
            if used {
                return Err(not_enough());
            }
            used = true;
            let n = star()?;
            spec.width = n.unsigned_abs() as usize;
            if n < 0 {
                spec.left = true;
            }
            i += 1;
        } else {
            while i < chars.len() && chars[i].is_ascii_digit() {
                spec.width = spec.width * 10 + chars[i].to_digit(10).unwrap_or(0) as usize;
                i += 1;
            }
        }
        if i < chars.len() && chars[i] == '.' {
            i += 1;
            if i < chars.len() && chars[i] == '*' {
                if used {
                    return Err(not_enough());
                }
                used = true;
                spec.precision = Some(star()?.max(0) as usize);
                i += 1;
            } else {
                let mut p = 0;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    p = p * 10 + chars[i].to_digit(10).unwrap_or(0) as usize;
                    i += 1;
                }
                spec.precision = Some(p);
            }
        }
        while i < chars.len() && matches!(chars[i], 'h' | 'l' | 'L') {
            i += 1;
        }
        if i >= chars.len() {
            return Err(incomplete());
        }
        let conv = chars[i];
        i += 1;
        if conv == '%' {
            out.push('%');
            continue;
        }
        if !"diuxXocsrafFeEgG".contains(conv) {
            return Err(PyFormatError::Value(format!(
                "unsupported format character '{conv}' (0x{:x}) at index {}",
                conv as u32,
                i - 1
            )));
        }
        if used {
            return Err(not_enough());
        }
        used = true;
        out.push_str(&convert(conv, &spec)?);
    }
    if !used {
        return Err(PyFormatError::Type(
            "not all arguments converted during string formatting".to_owned(),
        ));
    }
    Ok(out)
}

fn pad(body: String, sign: &str, prefix: &str, spec: &Spec, numeric: bool) -> String {
    let len = sign.chars().count() + prefix.chars().count() + body.chars().count();
    if len >= spec.width {
        return format!("{sign}{prefix}{body}");
    }
    let fill = spec.width - len;
    if spec.left {
        format!("{sign}{prefix}{body}{}", " ".repeat(fill))
    } else if spec.zero && numeric {
        format!("{sign}{prefix}{}{body}", "0".repeat(fill))
    } else {
        format!("{}{sign}{prefix}{body}", " ".repeat(fill))
    }
}

fn sign_of(negative: bool, spec: &Spec) -> &'static str {
    if negative {
        "-"
    } else if spec.plus {
        "+"
    } else if spec.space {
        " "
    } else {
        ""
    }
}

fn convert(conv: char, spec: &Spec, n: i64) -> Result<String, PyFormatError> {
    let abs = n.unsigned_abs();
    let sign = sign_of(n < 0, spec);
    let int_body = |digits: String| match spec.precision {
        Some(p) if digits.len() < p => format!("{}{digits}", "0".repeat(p - digits.len())),
        _ => digits,
    };
    Ok(match conv {
        'd' | 'i' | 'u' => pad(int_body(abs.to_string()), sign, "", spec, true),
        'x' => pad(
            int_body(format!("{abs:x}")),
            sign,
            if spec.alt { "0x" } else { "" },
            spec,
            true,
        ),
        'X' => pad(
            int_body(format!("{abs:X}")),
            sign,
            if spec.alt { "0X" } else { "" },
            spec,
            true,
        ),
        'o' => pad(
            int_body(format!("{abs:o}")),
            sign,
            if spec.alt { "0o" } else { "" },
            spec,
            true,
        ),
        'c' => {
            let ch = u32::try_from(n)
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| PyFormatError::Value("%c arg not in range(0x110000)".to_owned()))?;
            pad(ch.to_string(), "", "", spec, false)
        }
        's' | 'r' | 'a' => {
            let text = n.to_string();
            let text = match spec.precision {
                Some(p) => text.chars().take(p).collect(),
                None => text,
            };
            pad(text, "", "", spec, false)
        }
        _ => float_body(conv, spec, abs as f64, sign),
    })
}

/// A conversion of a float: `d i u` cut it to a whole number, as `int()` does.
fn convert_float(conv: char, spec: &Spec, x: f64) -> Result<String, PyFormatError> {
    let sign = sign_of(x.is_sign_negative() && !x.is_nan(), spec);
    match conv {
        'f' | 'F' | 'e' | 'E' | 'g' | 'G' => {
            if x.is_finite() {
                return Ok(float_body(conv, spec, x.abs(), sign));
            }
            let body = if x.is_nan() { "nan" } else { "inf" };
            let body = if conv.is_ascii_uppercase() {
                body.to_uppercase()
            } else {
                body.to_owned()
            };
            Ok(pad(body, sign, "", spec, true))
        }
        'd' | 'i' | 'u' if x.is_finite() => {
            let whole = x.trunc();
            let digits = format!("{:.0}", whole.abs());
            let zeros = spec.precision.unwrap_or(0).saturating_sub(digits.len());
            let sign = sign_of(whole < 0.0, spec);
            let body = format!("{}{digits}", "0".repeat(zeros));
            Ok(pad(body, sign, "", spec, true))
        }
        'd' | 'i' | 'u' => Err(PyFormatError::Value(
            "cannot convert float NaN or infinity to integer".to_owned(),
        )),
        's' | 'r' | 'a' => Err(PyFormatError::Value(format!(
            "%{conv} of a float is not ported"
        ))),
        _ => Err(PyFormatError::Type(format!(
            "%{conv} format: an integer is required, not float"
        ))),
    }
}

/// The conversions `f F e E g G` of a finite number, given without its sign.
fn float_body(conv: char, spec: &Spec, x: f64, sign: &str) -> String {
    let p = spec.precision.unwrap_or(6);
    let body = match conv {
        'f' | 'F' => {
            let mut body = format!("{x:.p$}");
            if spec.alt && p == 0 {
                body.push('.');
            }
            body
        }
        'e' | 'E' => exp_format(x, p, spec.alt),
        _ => {
            let p = p.max(1);
            // The exponent once rounded to the precision: 9.9999999 is 10 with six digits.
            let rounded = format!("{:.*e}", p - 1, x);
            let exp: i64 = rounded
                .split_once('e')
                .and_then(|(_, e)| e.parse().ok())
                .unwrap_or(0);
            let body = if exp < -4 || exp >= p as i64 {
                exp_format(x, p - 1, spec.alt)
            } else {
                format!("{:.*}", (p as i64 - 1 - exp).max(0) as usize, x)
            };
            if spec.alt {
                body
            } else {
                strip_fraction_zeros(&body)
            }
        }
    };
    let body = if conv.is_ascii_uppercase() {
        body.to_uppercase()
    } else {
        body
    };
    pad(body, sign, "", spec, true)
}

/// `%e`: mantissa with `p` decimals, exponent with a sign and at least two digits.
fn exp_format(x: f64, p: usize, alt: bool) -> String {
    let s = format!("{:.*e}", p, x);
    let (mantissa, exponent) = s.split_once('e').unwrap_or((&s, "0"));
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let mut mantissa = mantissa.to_owned();
    if alt && p == 0 {
        mantissa.push('.');
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{mantissa}e{sign}{:02}", exponent.abs())
}

fn strip_fraction_zeros(body: &str) -> String {
    let (mantissa, exponent) = match body.find('e') {
        Some(i) => (&body[..i], &body[i..]),
        None => (body, ""),
    };
    let mantissa = if mantissa.contains('.') {
        mantissa.trim_end_matches('0').trim_end_matches('.')
    } else {
        mantissa
    };
    format!("{mantissa}{exponent}")
}

/// The first code point of each run of ten Unicode decimal digits (category `Nd`), Unicode 17.0.0 as in Python 3.15: what `int()` reads.
const DECIMAL_ZEROS: [u32; 77] = [
    0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6,
    0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80,
    0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
    0xFF10, 0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450,
    0x114D0, 0x11650, 0x116C0, 0x116D0, 0x116DA, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50,
    0x11D50, 0x11DA0, 0x11DE0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0,
    0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950,
    0x1FBF0,
];

/// The characters for which Python's `str.isdigit` is true but that are not decimal digits (superscripts, circled digits…): `int()` rejects them.
const DIGITS_NOT_DECIMAL: [u32; 128] = [
    0x00B2, 0x00B3, 0x00B9, 0x1369, 0x136A, 0x136B, 0x136C, 0x136D, 0x136E, 0x136F, 0x1370, 0x1371,
    0x19DA, 0x2070, 0x2074, 0x2075, 0x2076, 0x2077, 0x2078, 0x2079, 0x2080, 0x2081, 0x2082, 0x2083,
    0x2084, 0x2085, 0x2086, 0x2087, 0x2088, 0x2089, 0x2460, 0x2461, 0x2462, 0x2463, 0x2464, 0x2465,
    0x2466, 0x2467, 0x2468, 0x2474, 0x2475, 0x2476, 0x2477, 0x2478, 0x2479, 0x247A, 0x247B, 0x247C,
    0x2488, 0x2489, 0x248A, 0x248B, 0x248C, 0x248D, 0x248E, 0x248F, 0x2490, 0x24EA, 0x24F5, 0x24F6,
    0x24F7, 0x24F8, 0x24F9, 0x24FA, 0x24FB, 0x24FC, 0x24FD, 0x24FF, 0x2776, 0x2777, 0x2778, 0x2779,
    0x277A, 0x277B, 0x277C, 0x277D, 0x277E, 0x2780, 0x2781, 0x2782, 0x2783, 0x2784, 0x2785, 0x2786,
    0x2787, 0x2788, 0x278A, 0x278B, 0x278C, 0x278D, 0x278E, 0x278F, 0x2790, 0x2791, 0x2792,
    0x10A40, 0x10A41, 0x10A42, 0x10A43, 0x10E60, 0x10E61, 0x10E62, 0x10E63, 0x10E64, 0x10E65,
    0x10E66, 0x10E67, 0x10E68, 0x11052, 0x11053, 0x11054, 0x11055, 0x11056, 0x11057, 0x11058,
    0x11059, 0x1105A, 0x1F100, 0x1F101, 0x1F102, 0x1F103, 0x1F104, 0x1F105, 0x1F106, 0x1F107,
    0x1F108, 0x1F109, 0x1F10A,
];

/// The decimal value of a Unicode decimal digit, as `int()` reads it.
fn decimal_value(c: char) -> Option<u32> {
    let code = c as u32;
    DECIMAL_ZEROS
        .iter()
        .find(|&&zero| (zero..zero + 10).contains(&code))
        .map(|zero| code - zero)
}

/// Python's `text.isdigit()`.
pub fn isdigit(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| decimal_value(c).is_some() || DIGITS_NOT_DECIMAL.contains(&(c as u32)))
}

/// Python's `int(text, 10)` on a text for which `isdigit` is true: `None` is the `ValueError` of a digit that is not decimal.
pub fn int_of_digits(text: &str) -> Option<i64> {
    text.chars().try_fold(0i64, |acc, c| {
        decimal_value(c).map(|d| acc.saturating_mul(10).saturating_add(i64::from(d)))
    })
}
