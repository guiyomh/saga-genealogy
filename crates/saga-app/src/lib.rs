//! The Saga desktop application, on GPUI and gpui-component (stage 7, `port/plans/etape-7.md`).
//!
//! The interface is new and ports no file of `gramps/gui` (`n/a` in the ledger). Where Gramps keeps a rule in its GTK code, the module that ports it names the Gramps file and function in its header. The view data (`session`) is built without GPUI and tested with plain `cargo test`; the views are tested with GPUI's headless test context.

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod about;
pub mod alike_view;
pub mod app;
pub mod assets;
pub mod association_form;
mod background;
pub mod books;
pub mod browser;
pub(crate) mod browser_view;
pub mod build_label;
pub mod callman;
pub mod checkout;
pub mod choice_view;
pub mod collaboration;
pub mod collaboration_view;
pub mod compare;
pub mod compare_view;
pub mod date_input;
pub mod datefield;
pub mod dock;
pub mod document;
pub mod document_view;
pub mod dupes_view;
pub mod editor;
mod editor_key;
pub mod empty_state;
pub mod event_block;
pub mod event_list;
pub mod exchange_view;
pub mod failure;
pub mod family;
pub mod family_editor;
mod family_editor_view;
pub mod family_view;
pub mod fonts;
pub mod form_page;
pub mod graph_colors;
pub mod history;
pub mod home_link;
pub mod i18n;
pub mod image_batch;
pub mod imageutil;
pub mod joint_editing;
pub mod libformatting;
pub mod life;
pub mod list_view;
pub mod lock_dialog;
pub mod media_editor;
pub mod media_list;
mod menu;
pub mod merge_view;
pub mod migration_view;
pub mod name_form;
pub mod note_editor;
pub mod note_list;
pub mod osm_map;
pub mod pedigree;
pub mod person_editor;
mod person_editor_view;
pub mod place_list;
pub mod place_map;
pub mod places_view;
pub mod preferences;
pub mod printing;
pub mod reading;
pub mod reading_model;
pub mod record_editor;
pub mod record_image;
pub mod record_picture;
pub mod relationship_view;
pub mod relcalc;
pub mod remote_media;
pub mod reorder;
pub mod reorder_editor;
pub mod repair;
pub mod reports;
pub mod reports_view;
pub mod search;
pub mod search_view;
pub mod selection;
pub mod session;
mod shared_media;
pub mod sheet;
pub mod sheet_view;
pub mod shell;
pub mod source_list;
pub mod splash;
pub mod theme;
pub mod thumbnails;
pub mod tools;
pub mod tools_view;
pub mod tree_settings;
pub mod tree_view;
pub mod web_media;
pub mod web_search;
pub mod web_search_sites;
pub mod welcome;

/// Install the logger. GPUI logs through the `log` crate and prints nothing without one (`port/plans/etape-6-framework.md`). `RUST_LOG` chooses the levels; by default, warnings, and information from Saga.
pub fn install_logger() {
    let env = env_logger::Env::default().default_filter_or("warn,saga_app=info");
    let _ = env_logger::Builder::from_env(env)
        .format_timestamp_millis()
        .try_init();
}
