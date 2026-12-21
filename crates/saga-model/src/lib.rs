//! Genealogical objects and their rules.
//!
//! Ports `gramps/gen/lib` (people, families, events, places, sources, citations, repositories, media, notes, tags) at milestone M2: the Gramps types (`GrampsType` and its subclasses), and the foundation the objects share (`BaseObject`, `TableObject`, `PrimaryObject`, `SecondaryObject`, the handle mixins, `DateBase`, `json_utils`).

#![forbid(unsafe_code)]

pub mod attrtype;
pub mod baseobj;
pub mod childref;
pub mod childreftype;
pub mod citationbase;
pub mod datebase;
pub mod eventroletype;
pub mod eventtype;
pub mod familyreltype;
pub mod genderstats;
pub mod grampstype;
pub mod handlelist;
pub mod json_utils;
pub mod ldsord;
pub mod ldsordbase;
pub mod markertype;
pub mod mediabase;
pub mod name;
pub mod nameorigintype;
pub mod nametype;
pub mod notebase;
pub mod notetype;
pub mod personref;
pub mod placebase;
pub mod placetype;
pub mod primaryobj;
pub mod privacybase;
pub mod refbase;
pub mod repotype;
pub mod secondaryobj;
pub mod srcattrtype;
pub mod srcmediatype;
pub mod styledtexttagtype;
pub mod surname;
pub mod surnamebase;
pub mod tableobj;
pub mod tagbase;
pub mod urltype;

pub use attrtype::AttributeType;
pub use baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError};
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
