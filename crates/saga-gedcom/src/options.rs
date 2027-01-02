//! Saga's options for the GEDCOM import and export: what Saga does beyond Gramps. No Gramps counterpart.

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
}

impl Default for GedcomOptions {
    fn default() -> Self {
        GedcomOptions {
            witnesses: true,
            names_saga: true,
            private_marks: true,
            complete: true,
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
        }
    }
}
