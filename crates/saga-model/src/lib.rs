//! Genealogical objects and their rules.
//!
//! Ports `gramps/gen/lib` (people, families, events, places, sources, citations, repositories, media, notes, tags) at milestone M2: the Gramps types (`GrampsType` and its subclasses), and the foundation the objects share (`BaseObject`, `TableObject`, `PrimaryObject`, `SecondaryObject`, the handle mixins, `DateBase`, `json_utils`).

#![forbid(unsafe_code)]

pub mod address;
pub mod addressbase;
pub mod attrtype;
pub mod baseobj;
pub mod childreftype;
pub mod citationbase;
pub mod datebase;
pub mod eventroletype;
pub mod eventtype;
pub mod familyreltype;
pub mod grampstype;
pub mod handlelist;
pub mod json_utils;
pub mod location;
pub mod locationbase;
pub mod markertype;
pub mod mediabase;
pub mod nameorigintype;
pub mod nametype;
pub mod note;
pub mod notebase;
pub mod notetype;
pub mod placebase;
pub mod placename;
pub mod placeref;
pub mod placetype;
pub mod primaryobj;
pub mod privacybase;
pub mod refbase;
pub mod repotype;
pub mod researcher;
pub mod secondaryobj;
pub mod srcattrtype;
pub mod srcmediatype;
pub mod styledtext;
pub mod styledtexttag;
pub mod styledtexttagtype;
pub mod tableobj;
pub mod tag;
pub mod tagbase;
pub mod url;
pub mod urlbase;
pub mod urltype;

pub use address::Address;
pub use addressbase::AddressBase;
pub use attrtype::AttributeType;
pub use baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError};
pub use childreftype::ChildRefType;
pub use eventroletype::EventRoleType;
pub use eventtype::EventType;
pub use familyreltype::FamilyRelType;
pub use grampstype::{GrampsType, TypeEntry};
pub use location::Location;
pub use locationbase::LocationBase;
pub use markertype::MarkerType;
pub use nameorigintype::NameOriginType;
pub use nametype::NameType;
pub use notetype::NoteType;
pub use placename::PlaceName;
pub use placeref::PlaceRef;
pub use placetype::PlaceType;
pub use repotype::RepositoryType;
pub use researcher::Researcher;
pub use srcattrtype::SrcAttributeType;
pub use srcmediatype::SourceMediaType;
pub use styledtexttagtype::StyledTextTagType;
pub use url::Url;
pub use urlbase::UrlBase;
pub use urltype::UrlType;
