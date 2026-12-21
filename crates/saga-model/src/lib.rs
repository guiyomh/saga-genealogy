//! Genealogical objects and their rules.
//!
//! Ports `gramps/gen/lib` (people, families, events, places, sources, citations, repositories, media, notes, tags) at milestone M2. So far: the Gramps types, `GrampsType` and its subclasses.

#![forbid(unsafe_code)]

pub mod attrtype;
pub mod childreftype;
pub mod eventroletype;
pub mod eventtype;
pub mod familyreltype;
pub mod grampstype;
pub mod markertype;
pub mod nameorigintype;
pub mod nametype;
pub mod notetype;
pub mod placetype;
pub mod repotype;
pub mod srcattrtype;
pub mod srcmediatype;
pub mod styledtexttagtype;
pub mod urltype;

pub use attrtype::AttributeType;
pub use childreftype::ChildRefType;
pub use eventroletype::EventRoleType;
pub use eventtype::EventType;
pub use familyreltype::FamilyRelType;
pub use grampstype::{GrampsType, TypeEntry};
pub use markertype::MarkerType;
pub use nameorigintype::NameOriginType;
pub use nametype::NameType;
pub use notetype::NoteType;
pub use placetype::PlaceType;
pub use repotype::RepositoryType;
pub use srcattrtype::SrcAttributeType;
pub use srcmediatype::SourceMediaType;
pub use styledtexttagtype::StyledTextTagType;
pub use urltype::UrlType;
