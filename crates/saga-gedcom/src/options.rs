//! Saga's options for the GEDCOM import and export: what Saga does beyond Gramps. No Gramps counterpart.

/// The version of GEDCOM that an export writes. An import reads both, as the header of the file says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GedcomVersion {
    /// 5.5.1, which every program reads.
    #[default]
    V551,
    /// 7.0, from 2021.
    V70,
}

impl GedcomVersion {
    pub const ALL: [GedcomVersion; 2] = [GedcomVersion::V551, GedcomVersion::V70];

    /// "5.5.1" or "7.0".
    pub fn name(self) -> &'static str {
        match self {
            GedcomVersion::V551 => "5.5.1",
            GedcomVersion::V70 => "7.0",
        }
    }

    pub fn from_name(name: &str) -> Option<GedcomVersion> {
        GedcomVersion::ALL.into_iter().find(|v| v.name() == name)
    }
}

/// What Saga reads and writes beyond Gramps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GedcomOptions {
    /// The witnesses written as associations: read (`ASSO` under an event, `ASSO` with `TYPE FAM`), which Gramps drops, see `libgedcom/witnesses.rs`; and written as `ASSO` under the event, where Gramps writes nothing, see `exportgedcom::GedcomWriter::witnesses`.
    pub witnesses: bool,
    /// The header of an export names Saga and its version (`HEAD.SOUR`, `VERS`, `NAME`), where Gramps names itself.
    pub names_saga: bool,
    /// An export says what is private (`RESN confidential`, `_PRIV Y`), where Gramps loses it.
    pub private_marks: bool,
    /// An export follows the standard more closely than Gramps and writes what the standard has no place for in words of its own (`exportgedcom/own.rs`); an import reads them back (`libgedcom/own.rs`).
    pub complete: bool,
    /// The version written; 7.0 is made from the complete export.
    pub version: GedcomVersion,
}

impl Default for GedcomOptions {
    fn default() -> Self {
        GedcomOptions {
            witnesses: true,
            names_saga: true,
            private_marks: true,
            complete: true,
            version: GedcomVersion::V551,
        }
    }
}

impl GedcomOptions {
    /// Exactly what Gramps does, for the oracle tests.
    pub fn gramps() -> Self {
        GedcomOptions {
            witnesses: false,
            names_saga: false,
            private_marks: false,
            complete: false,
            version: GedcomVersion::V551,
        }
    }
}
