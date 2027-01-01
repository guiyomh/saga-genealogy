//! What the user asks of a family tree, whatever the interface: the layer between `saga-app` and `saga-cli` and the rest (`docs/architecture.md`).
//!
//! A use case checks the rules, does the work and returns a result or an error; it shows nothing. Today: opening and creating a tree ([`tree`]), saving and deleting its objects ([`edit`], [`delete`]), adding or changing a person in one go ([`person`], [`person_form`], [`event_form`], [`family_form`]), an event that several people have ([`event_sheets`]), adding files to it ([`media`], [`media_names`], [`tag_media`], [`record_image`]), bringing in the people and the images recorded from an online tree ([`trace`]), taking what another tree says more ([`comparetrees`]), adding a record with its image, its source and its frame ([`record_form`]), telling the web links of a record ([`citation_links`]), keeping what a record says ([`transcription`], [`tidy_transcriptions`]) and telling whose union it is ([`union_record`]), merging ([`merge`]), merging, deleting and placing several places at once ([`places`]), merging the images the tree has several times ([`duplicate_media`]), importing into a tree and exporting it ([`exchange`]), the changes an AI assistant makes ([`assistant`]), and what the tree keeps beside its objects ([`settings`]).

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod assistant;
pub mod citation_links;
pub mod comparetrees;
pub mod delete;
pub mod duplicate_media;
pub mod edit;
pub mod event_form;
pub mod event_sheets;
pub mod exchange;
pub mod family_form;
mod geneanet;
pub mod i18n;
pub mod labels;
pub mod media;
pub mod media_files;
pub mod media_folder;
pub mod media_names;
pub mod merge;
pub mod pdf_image;
pub mod person;
pub mod person_form;
pub mod places;
pub mod portrait;
pub mod received;
pub mod record_form;
pub mod record_frame;
pub mod record_image;
pub mod records;
pub mod settings;
pub mod shared;
pub mod system_locale;
pub mod tag_media;
pub mod tags;
pub mod tidy_media_files;
pub mod tidy_transcriptions;
pub mod tools;
pub mod trace;
pub mod transcription;
pub mod tree;
pub mod union_record;
pub mod visible;
