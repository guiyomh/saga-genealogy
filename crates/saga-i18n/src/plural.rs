//! Port of the `Plural-Forms` evaluation of Python's `gettext` module (`gettext.c2py`), which Gramps' `GrampsTranslations` inherits from `gettext.GNUTranslations`.
//!
//! The expression is the C expression of the `.po` header, read with C precedence as GNU gettext does. Its value follows Python, because Gramps runs on Python: `c2py` turns `/` into `//` (floor division), `%` is Python's floor modulo, `&&` and `||` become `and` and `or`, which return one of their operands, and `!` becomes `not`. Python integers are unbounded: Saga computes in `i128` and reports an overflow as no index, which Python would reach too, since its huge index is not in the catalogue.

use std::fmt;

/// A parsed `plural=` expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralExpr(Node);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    N,
    Num(i128),
    Not(Box<Node>),
    Binary(Op, Box<Node>, Box<Node>),
    Cond(Box<Node>, Box<Node>, Box<Node>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl Op {
    /// The priorities of `gettext._binary_ops`.
    fn priority(self) -> u8 {
        match self {
            Op::Or => 1,
            Op::And => 2,
            Op::Eq | Op::Ne => 3,
            Op::Lt | Op::Gt | Op::Le | Op::Ge => 4,
            Op::Add | Op::Sub => 5,
            Op::Mul | Op::Div | Op::Rem => 6,
        }
    }
}

/// An invalid `plural=` expression, where `gettext.c2py` raises `ValueError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralError(pub String);

impl fmt::Display for PluralError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid plural form expression: {}", self.0)
    }
}

impl std::error::Error for PluralError {}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    N,
    Num(i128),
    Open,
    Close,
    Not,
    Question,
    Colon,
    Op(Op),
}

/// `gettext._tokenize`.
fn tokenize(text: &str) -> Result<Vec<Token>, PluralError> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let (token, step) = match c {
            ' ' | '\t' => {
                i += 1;
                continue;
            }
            '0'..='9' => {
                let mut end = i;
                while end < chars.len() && chars[end].is_ascii_digit() {
                    end += 1;
                }
                // `[0-9]+\b`: a number glued to a word is invalid.
                if end < chars.len() && is_word(chars[end]) {
                    return Err(PluralError(format!("invalid token in {text:?}")));
                }
                let digits: String = chars[i..end].iter().collect();
                let value = digits
                    .parse()
                    .map_err(|_| PluralError(format!("number too large in {text:?}")))?;
                (Token::Num(value), end - i)
            }
            'n' if !next.is_some_and(is_word) => (Token::N, 1),
            '(' => (Token::Open, 1),
            ')' => (Token::Close, 1),
            '?' => (Token::Question, 1),
            ':' => (Token::Colon, 1),
            '+' => (Token::Op(Op::Add), 1),
            '-' => (Token::Op(Op::Sub), 1),
            '*' => (Token::Op(Op::Mul), 1),
            '/' => (Token::Op(Op::Div), 1),
            '%' => (Token::Op(Op::Rem), 1),
            '<' if next == Some('=') => (Token::Op(Op::Le), 2),
            '>' if next == Some('=') => (Token::Op(Op::Ge), 2),
            '!' if next == Some('=') => (Token::Op(Op::Ne), 2),
            '=' if next == Some('=') => (Token::Op(Op::Eq), 2),
            '<' => (Token::Op(Op::Lt), 1),
            '>' => (Token::Op(Op::Gt), 1),
            '!' => (Token::Not, 1),
            '&' if next == Some('&') => (Token::Op(Op::And), 2),
            '|' if next == Some('|') => (Token::Op(Op::Or), 2),
            _ => return Err(PluralError(format!("invalid token {c:?} in {text:?}"))),
        };
        tokens.push(token);
        i += step;
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        self.pos += 1;
        token
    }

    /// `gettext._parse`: an operand, then binary operators of at least `priority`, then, when `priority` allows it, a conditional.
    fn parse(&mut self, priority: u8) -> Result<Node, PluralError> {
        self.depth += 1;
        if self.depth > 100 {
            return Err(PluralError("plural form expression is too complex".into()));
        }
        let mut nots = 0;
        while self.peek() == Some(&Token::Not) {
            self.next();
            nots += 1;
        }
        let mut node = match self.next() {
            Some(Token::Open) => {
                let sub = self.parse(0)?;
                if self.next() != Some(Token::Close) {
                    return Err(PluralError("unbalanced parenthesis in plural form".into()));
                }
                sub
            }
            Some(Token::N) => Node::N,
            Some(Token::Num(v)) => Node::Num(v),
            other => return Err(PluralError(format!("unexpected token {other:?}"))),
        };
        for _ in 0..nots {
            node = Node::Not(Box::new(node));
        }
        while let Some(Token::Op(op)) = self.peek().cloned() {
            if op.priority() < priority {
                break;
            }
            self.next();
            let right = self.parse(op.priority() + 1)?;
            node = Node::Binary(op, Box::new(node), Box::new(right));
        }
        if self.peek() == Some(&Token::Question) && priority == 0 {
            self.next();
            let if_true = self.parse(0)?;
            if self.next() != Some(Token::Colon) {
                return Err(PluralError("expected ':' in plural form".into()));
            }
            let if_false = self.parse(0)?;
            node = Node::Cond(Box::new(node), Box::new(if_true), Box::new(if_false));
        }
        self.depth -= 1;
        Ok(node)
    }
}

impl PluralExpr {
    /// `gettext.c2py`: parse a C plural expression, such as `n != 1`.
    pub fn parse(text: &str) -> Result<Self, PluralError> {
        if text.chars().count() > 1000 {
            return Err(PluralError("plural form expression is too long".into()));
        }
        let mut parser = Parser {
            tokens: tokenize(text)?,
            pos: 0,
            depth: 0,
        };
        let node = parser.parse(0)?;
        if let Some(token) = parser.peek() {
            return Err(PluralError(format!("unexpected token {token:?}")));
        }
        Ok(PluralExpr(node))
    }

    /// The plural index of `n`, or `None` where Python would raise (division by zero) or give an index no catalogue holds (overflow, negative value).
    pub fn index(&self, n: i64) -> Option<usize> {
        let value = eval(&self.0, i128::from(n))?;
        usize::try_from(value).ok()
    }
}

fn eval(node: &Node, n: i128) -> Option<i128> {
    Some(match node {
        Node::N => n,
        Node::Num(v) => *v,
        Node::Not(sub) => i128::from(eval(sub, n)? == 0),
        Node::Cond(cond, if_true, if_false) => {
            if eval(cond, n)? != 0 {
                eval(if_true, n)?
            } else {
                eval(if_false, n)?
            }
        }
        Node::Binary(op, left, right) => {
            let a = eval(left, n)?;
            // Python `and` and `or` return an operand and skip the other.
            match op {
                Op::And if a == 0 => return Some(a),
                Op::Or if a != 0 => return Some(a),
                Op::And | Op::Or => return eval(right, n),
                _ => {}
            }
            let b = eval(right, n)?;
            match op {
                Op::Eq => i128::from(a == b),
                Op::Ne => i128::from(a != b),
                Op::Lt => i128::from(a < b),
                Op::Gt => i128::from(a > b),
                Op::Le => i128::from(a <= b),
                Op::Ge => i128::from(a >= b),
                Op::Add => a.checked_add(b)?,
                Op::Sub => a.checked_sub(b)?,
                Op::Mul => a.checked_mul(b)?,
                Op::Div => floor_div(a, b)?,
                Op::Rem => floor_mod(a, b)?,
                Op::And | Op::Or => unreachable!("handled above"),
            }
        }
    })
}

/// Python `a // b`.
fn floor_div(a: i128, b: i128) -> Option<i128> {
    let q = a.checked_div(b)?;
    Some(if (a % b != 0) && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    })
}

/// Python `a % b`.
fn floor_mod(a: i128, b: i128) -> Option<i128> {
    let r = a.checked_rem(b)?;
    Some(if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idx(expr: &str, n: i64) -> Option<usize> {
        PluralExpr::parse(expr).expect("valid").index(n)
    }

    // Cases of Python's Lib/test/test_gettext.py (PluralFormsTests), adapted to the index function.

    #[test]
    fn test_plural_forms_c_style() {
        assert_eq!(idx("n != 1", 1), Some(0));
        assert_eq!(idx("n != 1", 2), Some(1));
        assert_eq!(idx("n != 1", 0), Some(1));
    }

    #[test]
    fn test_ja() {
        for n in 0..200 {
            assert_eq!(idx("0", n), Some(0));
        }
    }

    #[test]
    fn test_chained_comparison() {
        // C: (n == 1) == 1, not Python's chained n == 1 == 1.
        assert_eq!(idx("n == 1 == 1", 1), Some(1));
        assert_eq!(idx("n == 1 == 1", 2), Some(0));
        assert_eq!(idx("1 < n < 3", 2), Some(1));
        assert_eq!(idx("1 < n < 3", 5), Some(1));
        assert_eq!(idx("1 < n < 3", 0), Some(1));
        assert_eq!(idx("3 > n > 1", 1), Some(0));
    }

    #[test]
    fn test_decimal_number() {
        assert_eq!(idx("n == 01", 1), Some(1));
        assert!(PluralExpr::parse("n == 1a").is_err());
    }

    #[test]
    fn test_invalid_syntax() {
        for bad in [
            "nn", "n2", "(n", "n)", "n ? 1", "n ? 1 :", "!", "n++", "n = 1", "n ; 1", "x", "",
        ] {
            assert!(PluralExpr::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn test_nested_condition_operator() {
        let f = "n == 1 ? 0 : n == 2 ? 1 : n < 7 ? 2 : 3";
        let got: Vec<_> = (0..8).map(|n| idx(f, n).unwrap()).collect();
        assert_eq!(got, [2, 0, 1, 2, 2, 2, 2, 3]);
        let f = "n ? n == 1 ? 1 : 2 : 0";
        let got: Vec<_> = (0..3).map(|n| idx(f, n).unwrap()).collect();
        assert_eq!(got, [0, 1, 2]);
    }

    #[test]
    fn test_division() {
        assert_eq!(idx("n / 3 % 2", 6), Some(0));
        assert_eq!(idx("n / 3 % 2", 3), Some(1));
        assert_eq!(idx("n / 0", 1), None);
        assert_eq!(idx("n % 0", 1), None);
    }

    #[test]
    fn test_python_semantics() {
        // Floor modulo and division on negative numbers, as Python.
        assert_eq!(idx("n % 10", -1), Some(9));
        assert_eq!(idx("n / 10 + 1", -1), Some(0));
        // `and`, `or` return an operand; `not` a boolean.
        assert_eq!(idx("n && 5", 2), Some(5));
        assert_eq!(idx("n && 5", 0), Some(0));
        assert_eq!(idx("n || 7", 3), Some(3));
        assert_eq!(idx("n || 7", 0), Some(7));
        assert_eq!(idx("!n", 0), Some(1));
        assert_eq!(idx("!!n", 5), Some(1));
        assert_eq!(idx("!n + 1", 0), Some(2));
        // A negative value is no index.
        assert_eq!(idx("n - 5", 1), None);
    }

    #[test]
    fn test_security() {
        assert!(PluralExpr::parse(&"(".repeat(200)).is_err());
        assert!(PluralExpr::parse(&"n".repeat(1001)).is_err());
    }
}
