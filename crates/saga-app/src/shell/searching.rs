//! The window's search: the index of the tree, the rules, the saved filters and the preview of a result.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;

impl Workspace {
    /// The search screen.
    pub fn search_panel(&self) -> &Entity<SearchPanel> {
        &self.search
    }

    /// ⌘K: show the search screen, with the cursor in its field.
    pub fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tree.is_none() {
            return;
        }
        self.put_page_aside(cx);
        self.section = Section::Search;
        self.search
            .update(cx, |panel, cx| panel.focus_query(window, cx));
        cx.notify();
    }

    /// Build the search index of the open tree on a background thread, through a read-only connection, then hand it to the search screen. The index in use stays until the new one is ready.
    pub(super) fn index_tree(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        self.index_generation += 1;
        let generation = self.index_generation;
        let path = tree.path.clone();
        self.search
            .update(cx, |panel, cx| panel.set_indexing(true, cx));
        let rx = crate::background::thread(move || {
            saga_db::DbGeneric::load(&path, true)
                .ok()
                .map(|db| SearchIndex::build(&db))
        });
        cx.spawn(async move |this, cx| {
            let index =
                match crate::background::answer(&rx, Duration::from_millis(20), cx, |_| {}).await {
                    Some(answer) => answer,
                    None => return,
                };
            let _ = this.update(cx, |this, cx| {
                if this.index_generation == generation && this.tree.is_some() {
                    this.set_index(index, cx);
                }
            });
        })
        .detach();
    }

    fn set_index(&mut self, index: Option<SearchIndex>, cx: &mut Context<Self>) {
        if let Some(index) = &index {
            log::info!(
                "search index of {} objects built in {} ms",
                index.entries.len(),
                index.built_in.as_millis()
            );
        }
        let index = index.map(std::sync::Arc::new);
        let people = index.clone();
        self.tree_view
            .update(cx, |view, cx| view.set_search_index(people, cx));
        self.search.update(cx, |panel, cx| {
            panel.set_index(index, cx);
            panel.set_indexing(false, cx);
        });
    }

    /// Build the search index now, on this thread, from the open tree; for the tests, where no background thread is awaited.
    pub fn index_now(&mut self, cx: &mut Context<Self>) {
        self.index_generation += 1;
        let index = self.tree.as_ref().map(|tree| SearchIndex::build(&tree.db));
        self.set_index(index, cx);
    }

    pub(super) fn search_event(
        &mut self,
        event: &SearchEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SearchEvent::Preview(kind, handle) => {
                let preview = self.preview(*kind, handle, cx);
                self.search
                    .update(cx, |panel, cx| panel.set_preview(preview, cx));
            }
            SearchEvent::Open(kind, handle) => self.open_result(*kind, handle, window, cx),
            SearchEvent::InTree(handle) => {
                self.select(handle, cx);
                self.set_section(Section::Tree, cx);
            }
            SearchEvent::ApplyRules(rules) => self.apply_rules(rules.clone(), cx),
            SearchEvent::SaveFilter(name, rules) => self.save_filter(name, rules, cx),
        }
    }

    /// Find the people the rule bar keeps, on a background thread through a read-only connection: the person filter rules read every person and their events.
    fn apply_rules(&mut self, rules: Vec<SearchRule>, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let path = tree.path.clone();
        let thread_rules = rules.clone();
        let rx = crate::background::thread(move || {
            let started = Instant::now();
            let matches = saga_db::DbGeneric::load(&path, true)
                .ok()
                .and_then(|db| search::apply_rules(&db, &thread_rules).ok());
            (matches, started.elapsed())
        });
        cx.spawn(async move |this, cx| {
            let (matches, took) =
                match crate::background::answer(&rx, Duration::from_millis(20), cx, |_| {}).await {
                    Some(answer) => answer,
                    None => return,
                };
            log::info!("search rules applied in {} ms", took.as_millis());
            let _ = this.update(cx, |this, cx| {
                this.search.update(cx, |panel, cx| {
                    panel.set_rule_matches(&rules, matches.unwrap_or_default(), cx)
                });
            });
        })
        .detach();
    }

    /// Apply the rule bar now, on this thread; for the tests.
    pub fn apply_rules_now(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let rules = self.search.read(cx).rules.clone();
        let matches = search::apply_rules(&tree.db, &rules).unwrap_or_default();
        self.search
            .update(cx, |panel, cx| panel.set_rule_matches(&rules, matches, cx));
    }

    /// "Save as filter": add the rules to the user's custom filters (`custom_filters.xml`), loaded first if they are not yet.
    fn save_filter(&mut self, name: &str, rules: &[SearchRule], cx: &mut Context<Self>) {
        if saga_calc::filters::custom_filters().is_none() {
            let _ = saga_calc::filters::reload_custom_filters();
        }
        let result = match saga_calc::filters::custom_filters() {
            Some(list) => search::save_filter(&list, name, rules),
            None => Err(search::SaveError::Io(std::io::Error::other(
                "no filter list",
            ))),
        };
        let (saved, message) = match result {
            Ok(()) => (true, tr("Filter “%s” saved.").replace("%s", name)),
            Err(search::SaveError::NoName) => (false, tr("Give the filter a name.")),
            Err(search::SaveError::Exists) => (
                false,
                tr("A filter of that name exists; choose another name."),
            ),
            Err(search::SaveError::Io(err)) => (false, err.to_string()),
        };
        self.search
            .update(cx, |panel, cx| panel.set_save_message(saved, message, cx));
    }

    /// The preview of a search result.
    fn preview(&self, kind: Kind, handle: &str, cx: &gpui::App) -> Option<Preview> {
        let tree = self.tree.as_ref()?;
        let db = &tree.db;
        let mut preview = Preview {
            kind: Some(kind),
            handle: handle.to_owned(),
            ..Preview::default()
        };
        match kind {
            Kind::Person => {
                let sheet = PersonSheet::build(db, handle)?;
                preview.caption = sheet.given.clone();
                preview.title = if sheet.surname.is_empty() {
                    sheet.card.name.clone()
                } else {
                    sheet.surname.clone()
                };
                preview.subtitle = sheet.card.years.clone();
                for vital in &sheet.vitals {
                    let line = &vital.event;
                    let value = [line.date.as_str(), line.place.as_str()]
                        .into_iter()
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                    preview.rows.push((vital.kind.clone(), value));
                }
                if let Some(parents) = sheet.parents.first() {
                    for (label, parent) in
                        [("Father", &parents.father), ("Mother", &parents.mother)]
                    {
                        if let Some(parent) = parent {
                            preview.rows.push((gramps(label), parent.name.clone()));
                        }
                    }
                }
                preview.rows.push((gramps("ID"), sheet.saga_id.clone()));
            }
            Kind::Family => {
                let family = FamilySheet::build(db, handle)?;
                preview.caption = Kind::Family.label();
                let name = |s: &Option<family::Spouse>| {
                    s.as_ref().map(|s| s.card.name.clone()).unwrap_or_default()
                };
                preview.title = format!("{} ⚭ {}", name(&family.father), name(&family.mother));
                preview.subtitle = family.relationship.clone();
                if !family.marriage.is_empty() {
                    preview
                        .rows
                        .push((gramps("Marriage"), family.marriage.clone()));
                }
                for child in &family.children {
                    preview.rows.push((tr("Child"), child.card.name.clone()));
                }
            }
            _ => {
                let panel = self.search.read(cx);
                let entry = panel.find(kind, handle)?;
                preview.caption = kind.label();
                preview.title = entry.label.clone();
                preview.subtitle = entry.detail.clone();
                preview.rows.push((gramps("ID"), entry.saga_id.clone()));
            }
        }
        Some(preview)
    }

    /// Open a search result: a person's sheet, the family view, or the editor of an event, place, source or note.
    pub(super) fn open_result(
        &mut self,
        kind: Kind,
        handle: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let writable = !tree.readonly;
        match kind {
            Kind::Person => {
                self.select(handle, cx);
                self.set_section(Section::Person, cx);
            }
            Kind::Family => self.show_family(handle, cx),
            Kind::Event => {
                let owner = tree
                    .db
                    .find_backlink_handles(handle, Some(&["Person", "Family"]))
                    .into_iter()
                    .next();
                match owner {
                    Some((class, owner)) if writable => {
                        let target = if class == "Family" {
                            EventTarget::Family(owner)
                        } else {
                            EventTarget::Person(owner)
                        };
                        self.edit_event(target, Some(handle.to_owned()), window, cx);
                    }
                    Some((class, owner)) if class == "Person" => {
                        self.select(&owner, cx);
                        self.set_section(Section::Person, cx);
                    }
                    Some((_, owner)) => self.show_family(&owner, cx),
                    None => {}
                }
            }
            Kind::Place | Kind::Source | Kind::Note => {
                if !writable {
                    return;
                }
                let db = &tree.db;
                let record = match kind {
                    Kind::Place => db.get_place_from_handle(handle).ok().map(Record::Place),
                    Kind::Source => db.get_source_from_handle(handle).ok().map(Record::Source),
                    _ => db.get_note_from_handle(handle).ok().map(Record::Note),
                };
                if let Some(record) = record {
                    self.open_record(record, Return::None, window, cx);
                }
            }
        }
    }
}
