//! What "Repair the tree" tells, without GPUI: its verifications in groups, and each problem in the words of the user, with what is done about it. A Saga addition, on the user's request (`port/notes.md`, M9): Gramps corrects at once and only counts. The verifications and the corrections are `saga_calc::tool::check`'s.

use saga_calc::tool::check::{Checked, Finding, Problem, Verification};
use saga_db::dbconst::ObjKey;

use crate::i18n::tr;

/// The groups: their name, then the verifications of each, with their name and what is done when a problem is found.
type Group = (
    &'static str,
    &'static [(Verification, &'static str, &'static str)],
);

const GROUPS: [Group; 4] = [
    (
        "Families",
        &[
            (
                Verification::FamilyLinks,
                "Links between parents, spouses and children",
                "Both sides are made to agree",
            ),
            (
                Verification::SpousesTwice,
                "Couples attached twice",
                "The extra link is removed",
            ),
            (
                Verification::ParentsSwapped,
                "Fathers and mothers swapped",
                "The two roles are exchanged",
            ),
            (
                Verification::EmptyFamilies,
                "Families without a parent or a child",
                "The empty family is deleted",
            ),
        ],
    ),
    (
        "Each record",
        &[
            (
                Verification::EmptyRecords,
                "Records that are entirely empty",
                "The empty record is deleted",
            ),
            (
                Verification::SameIds,
                "IDs used twice",
                "The second record gets a new ID",
            ),
            (
                Verification::BirthsAndDeaths,
                "Births and deaths stored as another type",
                "The right type is put back",
            ),
            (
                Verification::EventRoles,
                "Event roles in double",
                "The two roles become one",
            ),
            (
                Verification::NameFormats,
                "Name formats that no longer exist",
                "The name goes back to the default format",
            ),
        ],
    ),
    (
        "References",
        &[
            (
                Verification::MissingRecords,
                "References to a missing record",
                "An “Unknown” record takes its place",
            ),
            (
                Verification::NoteLinks,
                "Broken links in the notes",
                "The link is removed, the text stays",
            ),
        ],
    ),
    (
        "Places, notes and media",
        &[
            (
                Verification::PlaceNames,
                "Other names of places, empty or repeated",
                "The extra name is removed",
            ),
            (
                Verification::ControlCharacters,
                "Invisible characters in the notes",
                "They become spaces",
            ),
            (
                Verification::MissingFiles,
                "Media files not found",
                "Nothing is changed, the file is shown to you",
            ),
            (
                Verification::ChangedFiles,
                "Media files changed since they were added",
                "The record takes note of the file as it is now",
            ),
        ],
    ),
];

/// A verification as shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub verification: Verification,
    pub name: String,
    /// What is done when a problem is found.
    pub remedy: String,
}

/// Whether a verification looks for it. Only a repair reads the media files, which can take long.
fn is_made(verification: Verification, repaired: bool) -> bool {
    repaired || verification != Verification::ChangedFiles
}

/// The groups of verifications, in the user's language: those made by a repair, or those made without changing anything.
pub fn groups(repaired: bool) -> Vec<(String, Vec<Line>)> {
    GROUPS
        .iter()
        .map(|(group, lines)| {
            let lines = lines
                .iter()
                .filter(|(verification, ..)| is_made(*verification, repaired))
                .map(|&(verification, name, remedy)| Line {
                    verification,
                    name: tr(name),
                    remedy: tr(remedy),
                })
                .collect();
            (tr(group), lines)
        })
        .collect()
}

/// How many verifications are made without changing anything.
pub fn count() -> usize {
    groups(false).iter().map(|(_, lines)| lines.len()).sum()
}

/// Whether the problem is corrected; a missing file is only shown.
pub fn is_corrected(finding: &Finding) -> bool {
    finding.problem != Problem::FileMissing
}

/// How many corrections there are to make, or made.
pub fn corrections(checked: &Checked) -> usize {
    checked.findings.iter().filter(|f| is_corrected(f)).count()
}

/// The problems by verification, in the order of [`groups`], those without a problem left out.
pub fn found(checked: &Checked) -> Vec<(Line, Vec<&Finding>)> {
    groups(true)
        .into_iter()
        .flat_map(|(_, lines)| lines)
        .map(|line| {
            let findings = checked
                .findings
                .iter()
                .filter(|f| f.problem.verification() == line.verification)
                .collect::<Vec<_>>();
            (line, findings)
        })
        .filter(|(_, findings)| !findings.is_empty())
        .collect()
}

/// The record of a problem: its name and its ID; its type and its ID when it has no name.
pub fn title(finding: &Finding) -> String {
    let id = &finding.saga_id;
    let (name, id) = match (finding.name.as_str(), &finding.record) {
        ("", Some((key, _))) => return format!("{} {id}", type_of(*key)).trim_end().to_owned(),
        (name, _) => (name, id),
    };
    if id.is_empty() || name == id {
        name.to_owned()
    } else {
        format!("{name} ({id})")
    }
}

fn type_of(key: ObjKey) -> String {
    tr(match key {
        ObjKey::Person => "Person",
        ObjKey::Family => "Family",
        ObjKey::Event => "Event",
        ObjKey::Place => "Place",
        ObjKey::Source => "Source",
        ObjKey::Citation => "Citation",
        ObjKey::Repository => "Repository",
        ObjKey::Media => "Media",
        ObjKey::Note => "Note",
        ObjKey::Tag => "Tag",
    })
}

/// What is wrong.
pub fn wrong(finding: &Finding) -> String {
    let with = |msgid: &str, value: &str| tr(msgid).replace("%s", value);
    match &finding.problem {
        Problem::ParentMissing => tr("The family names a parent who is no longer in the tree."),
        Problem::ParentUnaware(family) => with(
            "This person is a parent in the family %s, but their record does not say so.",
            family,
        ),
        Problem::ChildMissing => tr("The family names a child who is no longer in the tree."),
        Problem::ChildIsParent(family) => with(
            "This person is both a parent and a child in the family %s.",
            family,
        ),
        Problem::ChildUnaware(family) => with(
            "The family %s counts this person among its children, but their record does not say so.",
            family,
        ),
        Problem::ChildTwice => tr("The family counts the same child several times."),
        Problem::ParentsTwice => {
            tr("The record of this person names the family of their parents several times.")
        }
        Problem::FamilyMissing => {
            tr("The record of this person names a family that is no longer in the tree.")
        }
        Problem::FamilyUnaware(family) => with(
            "The record of this person names the family %s, which does not count them.",
            family,
        ),
        Problem::CoupleTwice(family) => with(
            "The record of this person names the couple %s several times.",
            family,
        ),
        Problem::ParentsSwapped => {
            tr("A parent has the wrong role: a woman is stored as father, or a man as mother.")
        }
        Problem::EmptyFamily => tr("It has no parent and no child."),
        Problem::EmptyRecord => tr("There is nothing in this record."),
        Problem::SameId(_) => with("Another record already has the ID %s.", &finding.saga_id),
        Problem::BirthType(was) => {
            with("The birth of this person is stored as an event “%s”.", was)
        }
        Problem::DeathType(was) => {
            with("The death of this person is stored as an event “%s”.", was)
        }
        Problem::RoleTwice => {
            tr("This role was added by hand, and Saga already has one of that name.")
        }
        Problem::NameFormat => tr("The name of this person uses a format that no longer exists."),
        Problem::RecordMissing(key) => tr(match key {
            ObjKey::Person => "This record refers to a person who is no longer in the tree.",
            ObjKey::Family => "This record refers to a family that is no longer in the tree.",
            ObjKey::Event => "This record refers to an event that is no longer in the tree.",
            ObjKey::Place => "This record refers to a place that is no longer in the tree.",
            ObjKey::Source => "This record refers to a source that is no longer in the tree.",
            ObjKey::Citation => "This record refers to a citation that is no longer in the tree.",
            ObjKey::Repository => {
                "This record refers to a repository that is no longer in the tree."
            }
            ObjKey::Media => "This record refers to a media that is no longer in the tree.",
            ObjKey::Note => "This record refers to a note that is no longer in the tree.",
            ObjKey::Tag => "This record refers to a tag that is no longer in the tree.",
        }),
        Problem::NoteLink => tr("The text has a link to a record that is no longer in the tree."),
        Problem::PlaceNames => tr("This place has other names that are empty or repeated."),
        Problem::ControlCharacters => tr("The text holds characters that cannot be seen."),
        Problem::FileMissing => tr("The file is not in its folder."),
        Problem::FileChanged => tr("The file is no longer the one this record knew."),
    }
}

/// What is wrong, or what was wrong once it is corrected.
pub fn state(finding: &Finding, done: bool) -> String {
    if done && is_corrected(finding) {
        tr("Before: %s").replace("%s", &wrong(finding))
    } else {
        wrong(finding)
    }
}

/// What will be done about it, or what was done.
pub fn remedy(finding: &Finding, done: bool) -> String {
    let (will, was) = match &finding.problem {
        Problem::ParentMissing | Problem::ChildMissing | Problem::FamilyMissing => {
            ("The link will be removed", "The link was removed")
        }
        Problem::ParentUnaware(_) | Problem::ChildUnaware(_) => (
            "The family will be added to the record of this person",
            "The family was added to the record of this person",
        ),
        Problem::ChildIsParent(_) => (
            "This person will no longer be a child of this family",
            "This person is no longer a child of this family",
        ),
        Problem::ChildTwice | Problem::ParentsTwice | Problem::CoupleTwice(_) => (
            "The extra link will be removed",
            "The extra link was removed",
        ),
        Problem::FamilyUnaware(_) => (
            "The family will be removed from the record of this person",
            "The family was removed from the record of this person",
        ),
        Problem::ParentsSwapped => (
            "The two roles will be exchanged",
            "The two roles were exchanged",
        ),
        Problem::EmptyFamily => ("The family will be deleted", "The family was deleted"),
        Problem::EmptyRecord => ("The record will be deleted", "The record was deleted"),
        Problem::SameId(_) => (
            "This record will get the ID %s",
            "This record now has the ID %s",
        ),
        Problem::BirthType(_) => (
            "The event will be stored as a birth",
            "The event is now stored as a birth",
        ),
        Problem::DeathType(_) => (
            "The event will be stored as a death",
            "The event is now stored as a death",
        ),
        Problem::RoleTwice => ("The two roles will become one", "The two roles are now one"),
        Problem::NameFormat => (
            "The name will go back to the default format",
            "The name went back to the default format",
        ),
        Problem::RecordMissing(_) => (
            "An “Unknown” record will be made in its place",
            "An “Unknown” record was made in its place",
        ),
        Problem::NoteLink => (
            "The link will be removed, the text will stay",
            "The link was removed, the text stayed",
        ),
        Problem::PlaceNames => (
            "The extra names will be removed",
            "The extra names were removed",
        ),
        Problem::ControlCharacters => ("They will become spaces", "They became spaces"),
        Problem::FileMissing => {
            let text = "Saga changes nothing: put the file back, or choose another one.";
            (text, text)
        }
        Problem::FileChanged => (
            "The record will take note of the file as it is now",
            "The record took note of the file as it is now",
        ),
    };
    let text = tr(if done { was } else { will });
    match &finding.problem {
        Problem::SameId(new) => text.replace("%s", new),
        _ => text,
    }
}

/// Whether the record can be opened: not once it is deleted.
pub fn can_open(finding: &Finding, done: bool) -> bool {
    finding.record.is_some()
        && !(done && matches!(finding.problem, Problem::EmptyFamily | Problem::EmptyRecord))
}

/// `one` for one, `many` with its number otherwise.
fn number(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        tr(one)
    } else {
        tr(many).replace("%d", &n.to_string())
    }
}

/// The title of the result.
pub fn headline(checked: &Checked, done: bool) -> String {
    match (corrections(checked), done) {
        (n, true) => number(n, "1 correction made", "%d corrections made"),
        (0, false) if checked.findings.is_empty() => tr("Your tree is in good order"),
        (0, false) => tr("No correction to make"),
        (n, false) => number(n, "1 correction proposed", "%d corrections proposed"),
    }
}

/// The title of the files not found.
pub fn to_see(n: usize) -> String {
    tr("For you to see: %d").replace("%d", &n.to_string())
}

/// The line that folds the verifications without a problem.
pub fn others(n: usize) -> String {
    number(
        n,
        "The other verification found nothing",
        "The %d other verifications found nothing",
    )
}

/// The account of the corrections, as text to paste.
pub fn account(checked: &Checked) -> String {
    let mut text = headline(checked, true);
    for (line, findings) in found(checked) {
        text.push_str(&format!("\n\n{}", line.name));
        for finding in findings {
            text.push_str(&format!(
                "\n- {}\n  {}\n  {}",
                title(finding),
                state(finding, true),
                remedy(finding, true)
            ));
        }
    }
    text.push('\n');
    text
}
