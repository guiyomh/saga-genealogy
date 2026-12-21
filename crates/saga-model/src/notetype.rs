//! Port of gramps/gen/lib/notetype.py

use crate::gramps_type;
use crate::grampstype::{GrampsType, TypeEntry};

gramps_type! {
    /// Gramps `NoteType`: class encapsulating the type of note.
    pub enum NoteType: "NoteType" {
        Unknown = UNKNOWN = -1,
        General = GENERAL = 1,
        Research = RESEARCH = 2,
        Transcript = TRANSCRIPT = 3,
        Person = PERSON = 4,
        Attribute = ATTRIBUTE = 5,
        Address = ADDRESS = 6,
        Association = ASSOCIATION = 7,
        Lds = LDS = 8,
        Family = FAMILY = 9,
        Event = EVENT = 10,
        Eventref = EVENTREF = 11,
        Source = SOURCE = 12,
        Sourceref = SOURCEREF = 13,
        Place = PLACE = 14,
        Repo = REPO = 15,
        Reporef = REPOREF = 16,
        Media = MEDIA = 17,
        Mediaref = MEDIAREF = 18,
        Childref = CHILDREF = 19,
        Personname = PERSONNAME = 20,
        SourceText = SOURCE_TEXT = 21,
        Citation = CITATION = 22,
        ReportText = REPORT_TEXT = 23,
        HtmlCode = HTML_CODE = 24,
        Todo = TODO = 25,
        Link = LINK = 26,
        Analysis = ANALYSIS = 27,
    }
    custom: CUSTOM = 0;
    default: GENERAL;
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
        (GENERAL, "General", "General"),
        (RESEARCH, "Research", "Research"),
        (ANALYSIS, "Analysis", "Analysis"),
        (TRANSCRIPT, "Transcript", "Transcript"),
        (SOURCE_TEXT, "Source text", "Source text"),
        (CITATION, "Citation", "Citation"),
        (REPORT_TEXT, "Report", "Report"),
        (HTML_CODE, "Html code", "Html code"),
        (TODO, "To Do" @ "notetype", "To Do"),
        (LINK, "Link" @ "notetype", "Link"),
        (PERSON, "Person Note", "Person Note"),
        (PERSONNAME, "Name Note", "Name Note"),
        (ATTRIBUTE, "Attribute Note", "Attribute Note"),
        (ADDRESS, "Address Note", "Address Note"),
        (ASSOCIATION, "Association Note", "Association Note"),
        (LDS, "LDS Note", "LDS Note"),
        (FAMILY, "Family Note", "Family Note"),
        (EVENT, "Event Note", "Event Note"),
        (EVENTREF, "Event Reference Note", "Event Reference Note"),
        (SOURCE, "Source Note", "Source Note"),
        (SOURCEREF, "Source Reference Note", "Source Reference Note"),
        (PLACE, "Place Note", "Place Note"),
        (REPO, "Repository Note", "Repository Note"),
        (REPOREF, "Repository Reference Note", "Repository Reference Note"),
        (MEDIA, "Media Note", "Media Note"),
        (MEDIAREF, "Media Reference Note", "Media Reference Note"),
        (CHILDREF, "Child Reference Note", "Child Reference Note"),
    ];
}

impl NoteType {
    /// Gramps `_DATAMAPIGNORE`: the rows at the end of the table, one note type per kind of object, left out of default lists.
    pub const DATAMAP_IGNORE: &'static [TypeEntry] = Self::DATAMAP.split_at(12).1;

    /// Gramps `get_ignore_list`: the codes of `DATAMAP_IGNORE`, less one occurrence of each code in `exception`.
    pub fn get_ignore_list(exception: &[i32]) -> Vec<i32> {
        let mut ignore: Vec<i32> = Self::DATAMAP_IGNORE.iter().map(|row| row.value).collect();
        for code in exception {
            if let Some(index) = ignore.iter().position(|c| c == code) {
                ignore.remove(index);
            }
        }
        ignore
    }
}
