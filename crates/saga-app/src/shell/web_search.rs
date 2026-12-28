//! "Search on other sites…": the main window opens the panel (`crate::search::web_search`).

use gpui::prelude::*;
use gpui::{Context, Entity, Window};
use saga_calc::websearch::{Scope, subjects};
use saga_model::surnamebase::SurnameBase;

use crate::search::web_search::{WebSearch, WebSearchEvent};
use crate::shell::Workspace;

impl Workspace {
    /// "Search on other sites…" from the sheet of a person, or "Search for this record" from an event of their life. Nothing opens for someone who may be alive.
    pub fn open_web_search(
        &mut self,
        person: &str,
        event: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else { return };
        let Ok(found) = tree.db.get_person_from_handle(person) else {
            return;
        };
        if !saga_calc::websearch::searchable(&tree.db, &found) {
            return;
        }
        let code = crate::i18n::current_language();
        let language = code.split(['_', '.', '-']).next().unwrap_or_default();
        let subjects = match subjects(&tree.db, &found, event, language) {
            Ok(subjects) => subjects,
            Err(error) => {
                log::error!("What to search about a person cannot be read: {error}");
                return;
            }
        };
        let name = found.get_primary_name();
        let mut who = format!("{} {}", name.get_first_name(), name.get_surname());
        if let Some(life) = subjects.first().filter(|s| s.query.scope == Scope::Life) {
            let years = format!("{}–{}", life.query.from, life.query.to);
            if years != "–" {
                who = format!("{}, {years}", who.trim());
            }
        }
        let dir = self.web_search_dir.clone();
        let person = person.to_owned();
        let view = cx.new(|cx| WebSearch::new(person, who, subjects, event, dir, window, cx));
        cx.subscribe_in(&view, window, |this, _, event, window, cx| {
            this.web_search = None;
            if *event == WebSearchEvent::ChooseSites {
                this.open_preferences(window, cx);
                if let Some(preferences) = &this.preferences {
                    preferences.update(cx, |p, cx| {
                        p.set_panel(crate::preferences::panels::Panel::Sites, cx);
                    });
                }
            }
            cx.notify();
        })
        .detach();
        self.web_search = Some(view);
        cx.notify();
    }

    /// The panel of the searches on other sites, when open.
    pub fn web_search(&self) -> Option<&Entity<WebSearch>> {
        self.web_search.as_ref()
    }
}
