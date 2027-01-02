//! GEDCOM 7.0. Saga has one writer and one reader, those of 5.5.1 (`exportgedcom`, `libgedcom`): here, the lines that the writer made become those of 7.0 (`write.rs`), and the lines of a file in 7.0 become those that the reader knows (`read.rs`). What both versions say otherwise is in `words.rs` and `dates.rs`. The specifications are `docs/specs/exporter.md` and `docs/specs/import-gedcom.md`; Saga's own words are listed in `docs/gedcom.md`.

mod dates;
mod files;
mod read;
mod words;
mod write;

pub(crate) use read::{Lines, read};
pub(crate) use write::write;

/// How big an image is, in pixels, from the path of its file.
pub(crate) type SizeOf<'a> = &'a dyn Fn(&str) -> Option<(u32, u32)>;

pub(crate) use files::size_of;

/// A line with those below it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Node {
    /// Where it is in the file, from 1.
    line: usize,
    /// The number of a record, without its "@".
    xref: Option<String>,
    tag: String,
    /// The text, with its line ends, or the number of the record that it points to.
    value: String,
    is_pointer: bool,
    below: Vec<Node>,
}

/// The pointer to nothing.
const VOID: &str = "VOID";

impl Node {
    fn new(tag: &str, value: &str) -> Node {
        Node {
            tag: tag.to_owned(),
            value: value.to_owned(),
            ..Node::default()
        }
    }

    fn pointer(tag: &str, to: &str) -> Node {
        Node {
            is_pointer: true,
            ..Node::new(tag, to)
        }
    }

    fn with(mut self, below: Node) -> Node {
        self.below.push(below);
        self
    }

    fn find(&self, tag: &str) -> Option<&Node> {
        self.below.iter().find(|node| node.tag == tag)
    }

    fn take(&mut self, tag: &str) -> Option<Node> {
        let at = self.below.iter().position(|node| node.tag == tag)?;
        Some(self.below.remove(at))
    }

    /// Say what a word of a list says, or a text where the list has no word for it.
    fn set_word(&mut self, word: Option<&str>) {
        match word {
            Some(word) => word.clone_into(&mut self.value),
            None => {
                let text = std::mem::replace(&mut self.value, "OTHER".to_owned());
                self.below.push(Node::new("PHRASE", &text));
            }
        }
    }
}

/// The level of the deepest line that is read: nothing of the standard goes near it, and a damaged file must not go through the stack.
const DEEPEST: usize = 99;

/// The lines of a text as a tree: those of level 0, with the others below. A line that is not GEDCOM, or whose level does not follow that of the line before, is a node without a word, where it is: its text is the whole line. `value_of` gives the text or the number that a value is, and whether it is a pointer.
fn tree(text: &str, value_of: impl Fn(&str) -> (String, bool)) -> Vec<Node> {
    let mut path: Vec<Node> = Vec::new();
    let mut records = Vec::new();
    let close = |path: &mut Vec<Node>, records: &mut Vec<Node>| {
        if let Some(node) = path.pop() {
            match path.last_mut() {
                Some(above) => above.below.push(node),
                None => records.push(node),
            }
        }
    };
    for (at, line) in text.lines().enumerate() {
        let line = line.trim_start();
        let lose = |path: &mut Vec<Node>, records: &mut Vec<Node>| {
            let node = Node {
                line: at + 1,
                ..Node::new("", line)
            };
            match path.last_mut() {
                Some(above) => above.below.push(node),
                None => records.push(node),
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let Some((level, rest)) = line.split_once(' ') else {
            lose(&mut path, &mut records);
            continue;
        };
        let Some(level) = level.parse().ok().filter(|level: &usize| *level <= DEEPEST) else {
            lose(&mut path, &mut records);
            continue;
        };
        let (xref, rest) = match rest.strip_prefix('@').and_then(|r| r.split_once("@ ")) {
            Some((xref, rest)) => (Some(xref.to_owned()), rest),
            None => (None, rest),
        };
        let (tag, value) = rest.split_once(' ').unwrap_or((rest, ""));
        let text = value;
        let (value, is_pointer) = value_of(text);
        if tag == "CONT" || tag == "CONC" {
            let above = level.checked_sub(1).and_then(|above| path.get_mut(above));
            let Some(above) = above else {
                lose(&mut path, &mut records);
                continue;
            };
            if tag == "CONT" {
                above.value.push('\n');
            }
            // A text goes on: nothing there is a pointer.
            let more = if is_pointer { text } else { &value };
            above.value.push_str(more);
            continue;
        }
        if path.len() < level {
            lose(&mut path, &mut records);
            continue;
        }
        while path.len() > level {
            close(&mut path, &mut records);
        }
        path.push(Node {
            line: at + 1,
            xref,
            tag: tag.trim_end().to_owned(),
            value,
            is_pointer,
            below: Vec::new(),
        });
    }
    while !path.is_empty() {
        close(&mut path, &mut records);
    }
    records
}

/// The number that a pointer gives, "@I1@".
fn pointed(value: &str) -> Option<&str> {
    let inside = value.trim_end().strip_prefix('@')?.strip_suffix('@')?;
    (!inside.is_empty() && !inside.contains('@')).then_some(inside)
}

/// The words of Saga's own, which start with "_": what is below them is Saga's own too, but the sources and notes, which are written as everywhere.
fn is_own(tag: &str) -> bool {
    tag.starts_with('_')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines after the header in 7.0, from those of 5.5.1, and the lines that come back from them.
    fn there_and_back(lines: &str) -> (String, String) {
        let size_of: SizeOf<'_> = &|path| (path == "/a b.jpg").then_some((1000, 333));
        let text = format!("0 HEAD\n1 GEDC\n2 VERS 5.5.1\n2 FORM LINEAGE-LINKED\n{lines}0 TRLR\n");
        let seven = write(&text, size_of);
        let after = |text: &str| {
            let (_, lines) = text.split_once("\n0 ").unwrap();
            format!("0 {}", lines.strip_suffix("0 TRLR\n").unwrap())
        };
        (after(&seven), after(&read(&seven, size_of).unwrap().text))
    }

    #[test]
    fn what_seven_says_otherwise() {
        for (old, seven) in [
            // A number with small letters.
            (
                "0 @é-1@ INDI\n1 RESN confidential\n1 FAMC @F1@\n2 PEDI adopted\n0 @É_1@ FAM\n1 CHIL @é-1@\n",
                "0 @__1_@ INDI\n1 RESN CONFIDENTIAL\n1 FAMC @F1@\n2 PEDI ADOPTED\n1 _XREF é-1\n0 @__1_2@ FAM\n1 CHIL @__1_@\n1 _XREF É_1\n",
            ),
            // The relation of both parents, and the age and the time of an event.
            (
                "0 @I1@ INDI\n1 BAPM\n2 DATE @#DJULIAN@ 5 MAR 1700\n2 AGE 25\n2 _ATTR 14:30\n3 TYPE Time\n1 DEAT\n2 AGE <1y\n1 FAMC @F1@\n2 _FREL Guardian\n2 _MREL Guardian\n",
                "0 @I1@ INDI\n1 BAPM\n2 DATE JULIAN 5 MAR 1700\n3 TIME 14:30\n2 AGE 25y\n3 PHRASE 25\n1 DEAT\n2 AGE < 1y\n3 PHRASE <1y\n1 FAMC @F1@\n2 PEDI OTHER\n3 PHRASE Guardian\n",
            ),
            // The frame on an image, in pixels, but on an image whose size is not known.
            (
                "0 @I1@ INDI\n1 OBJE @O1@\n2 _CROP 5 10 70 90\n1 OBJE @O2@\n2 _CROP 5 10 70 90\n0 @O1@ OBJE\n1 FILE /a b.jpg\n2 FORM jpg\n0 @O2@ OBJE\n1 FILE /c.jpg\n2 FORM jpg\n",
                "0 @I1@ INDI\n1 OBJE @O1@\n2 CROP\n3 TOP 33\n3 LEFT 50\n3 HEIGHT 267\n3 WIDTH 650\n1 OBJE @O2@\n2 _CROP 5 10 70 90\n0 @O1@ OBJE\n1 FILE file:///a%20b.jpg\n2 FORM image/jpeg\n0 @O2@ OBJE\n1 FILE file:///c.jpg\n2 FORM image/jpeg\n",
            ),
            // An event of which nothing is known, a text for a date, and a medium.
            (
                "0 @I1@ INDI\n1 BURI\n2 TYPE Burial\n2 _NONE Y\n1 EVEN @@home\n2 TYPE Ball\n2 DATE (about noon)\n1 AFN 12\n0 @S1@ SOUR\n1 REPO @R1@\n2 CALN Box\n2 _MEDI Website\n",
                "0 @I1@ INDI\n1 BURI Y\n1 EVEN @@home\n2 TYPE Ball\n2 DATE\n3 PHRASE about noon\n1 EXID 12\n2 TYPE https://gedcom.io/terms/v7/AFN\n0 @S1@ SOUR\n1 REPO @R1@\n2 CALN Box\n3 MEDI OTHER\n4 PHRASE Website\n",
            ),
        ] {
            let (written, back) = there_and_back(old);
            assert_eq!(written, seven);
            // These come back in another way, which says the same.
            let order = |text: &str| {
                let text = text.replace("2 TYPE Burial\n2 _NONE Y\n", "");
                let text = text.replace("3 MEDI Website", "2 _MEDI Website");
                let text = text.replace("2 FORM image/jpeg", "2 FORM jpg");
                let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
                lines.sort();
                lines
            };
            assert_eq!(order(&back), order(old));
        }
    }

    /// The lines of a person in a file in 7.0, for the reader, and the numbers of those that are private.
    fn read_lines(lines: &str) -> (String, Vec<usize>) {
        let text = format!("0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @I1@ INDI\n{lines}0 TRLR\n");
        let read = read(&text, &|_| None).unwrap();
        let (_, after) = read.text.split_once(" INDI\n").unwrap();
        let mut private: Vec<usize> = read.private.into_iter().collect();
        private.sort_unstable();
        (after.strip_suffix("0 TRLR\n").unwrap().to_owned(), private)
    }

    #[test]
    fn what_another_program_says_is_kept() {
        for (seven, old) in [
            (
                "1 NAME Jean Paul /Martin/\n2 GIVN Jean\n2 SPFX de\n2 SPFX van\n2 SURN Martin\n2 GIVN Paul\n2 SURN Dupont\n",
                "1 NAME Jean Paul /Martin/\n2 GIVN Jean Paul\n2 SPFX de van\n2 SURN Martin, Dupont\n",
            ),
            (
                "1 DEAT\n2 AGE 52y\n3 PHRASE in his 53rd year\n2 SOUR @S1@\n3 EVEN MARR\n4 PHRASE a wedding\n4 ROLE WITN\n5 PHRASE the one who signs\n",
                "1 DEAT\n2 AGE 52y (in his 53rd year)\n2 SOUR @S1@\n3 EVEN MARR (a wedding)\n4 ROLE WITN (the one who signs)\n",
            ),
            (
                "1 BIRT\n2 DATE 1900\n3 TIME 12:30\n4 _PRIV Y\n",
                "1 BIRT\n2 DATE 1900\n2 _ATTR 12:30\n3 _PRIV Y\n3 TYPE Time\n",
            ),
            (
                "1 ALIA @I2@\n2 PHRASE the same man\n",
                "1 ALIA @I2@\n2 _KEPT PHRASE the same man\n",
            ),
            // A line that is not GEDCOM, or too deep, is left where it is, and the others are read.
            (
                "garbage\n1 NOTE a\n4 X b\n1 SNOTE @N1@\n",
                "garbage\n1 NOTE a\n4 X b\n1 NOTE @N1@\n",
            ),
        ] {
            assert_eq!(read_lines(seven).0, old);
        }
        let secret = "1 BIRT\n2 RESN CONFIDENTIAL\n2 DATE 1850\n3 PHRASE at the convent\n1 SEX F\n";
        assert_eq!(read_lines(secret).1, [5, 6, 7, 8]);
    }

    #[test]
    fn a_translation_does_not_take_the_number_of_a_note() {
        let text = "0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @N1@ SNOTE a\n1 TRAN b\n1 TRAN c\n0 @N1_T1@ SNOTE d\n0 TRLR\n";
        let text = read(text, &|_| None).unwrap().text;
        for note in ["@N1_T2@ NOTE b", "@N1_T3@ NOTE c", "@N1_T1@ NOTE d"] {
            assert!(text.contains(&format!("0 {note}\n")), "{text}");
        }
    }

    #[test]
    fn a_damaged_file_does_not_go_through_the_stack() {
        let deep: String = (1..50_000).map(|level| format!("{level} X\n")).collect();
        assert!(read_lines(&deep).0.ends_with("49999 X\n"));
        // A lonely carriage return ends a line too.
        let text = "0 HEAD\r1 GEDC\r2 VERS 7.0\r0 @N1@ SNOTE a\r1 CONT b\r0 TRLR\r";
        let read = read(text, &|_| None).unwrap();
        assert!(read.text.contains("0 @N1@ NOTE a\n1 CONT b\n"));
    }

    #[test]
    fn a_file_that_is_not_in_seven_is_left() {
        let size_of: SizeOf<'_> = &|_| None;
        for text in [
            "",
            "0 HEAD\n1 GEDC\n2 VERS 5.5.1\n0 TRLR\n",
            "0 HEAD\n1 SOUR Seven\n2 VERS 7.0\n0 TRLR\n",
        ] {
            assert_eq!(read(text, size_of), None, "{text}");
        }
    }
}
