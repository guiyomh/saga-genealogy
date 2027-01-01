//! The person shown in the window: the selection, the sheet, the history of places and the navigation back and forward.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;

impl Workspace {
    /// What the tree view asks.
    pub(super) fn tree_event(
        &mut self,
        event: &TreeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TreeEvent::Preview(handle) => {
                let preview = handle.as_ref().and_then(|h| {
                    self.tree
                        .as_ref()
                        .and_then(|tree| PersonSheet::build(&tree.db, h))
                });
                self.tree_view
                    .update(cx, |view, cx| view.set_preview(preview, cx));
            }
            TreeEvent::Activate(handle) => self.select(handle, cx),
            TreeEvent::Print(generations) => {
                // The ancestor chart or the fan chart of the tree's centre person, the active one, over the tree's generations, with the shape and the colours of the wheel.
                self.set_section(Section::Reports, cx);
                let generations = *generations as i64;
                let settings = self.tree_view.read(cx).settings();
                let reports = self.reports.clone();
                // After this update: the report reads the workspace's tree and active person.
                window.defer(cx, move |window, cx| {
                    reports.update(cx, |view, cx| {
                        if settings.wheel {
                            view.open("fan_chart", window, cx);
                            view.set_option(
                                "circle",
                                saga_calc::pyvalue::PyValue::Int(if settings.full_circle {
                                    saga_reports::drawreport::fanchart::FULL_CIRCLE
                                } else {
                                    saga_reports::drawreport::fanchart::HALF_CIRCLE
                                }),
                                cx,
                            );
                            // The report has no tints of men and women: its style with names in their colours is the nearest.
                            let theme = match settings.colors {
                                WheelColors::Lines => "lignees",
                                WheelColors::Generations => "degrade",
                                WheelColors::Genders => "epure",
                            };
                            view.set_option(
                                "theme",
                                saga_calc::pyvalue::PyValue::Str(theme.to_owned()),
                                cx,
                            );
                        } else {
                            view.open("ancestor_chart", window, cx);
                        }
                        view.set_option(
                            "maxgen",
                            saga_calc::pyvalue::PyValue::Int(generations),
                            cx,
                        );
                    })
                });
            }
            TreeEvent::SetHome(handle) => self.set_home_person(handle, cx),
            TreeEvent::OpenSheet(handle) => {
                self.section = Section::Person;
                self.select(handle, cx);
            }
            TreeEvent::Generations(generations) => {
                self.generations = *generations;
                // Gramps' "Tree size", kept in the view's file.
                let settings = crate::tree::tree_settings::TreeSettings {
                    size: *generations,
                    ..self.tree_view.read(cx).settings()
                };
                settings.save();
                self.tree_view
                    .update(cx, |view, cx| view.use_settings(settings, cx));
                self.refresh_section(cx);
            }
            TreeEvent::Settings(settings) => {
                settings.save();
                self.make_thumbnails(cx);
            }
            TreeEvent::Edit(handle, edit) => match edit {
                TreeEdit::Person => self.edit_person(Some(handle.clone()), window, cx),
                TreeEdit::Father => self.add_parent(handle, Slot::Father, window, cx),
                TreeEdit::Mother => self.add_parent(handle, Slot::Mother, window, cx),
                TreeEdit::Sibling => self.add_sibling(handle, window, cx),
                TreeEdit::Spouse => {
                    self.add_spouse(handle, window, cx);
                }
                TreeEdit::Child => self.add_child(handle, window, cx),
            },
        }
    }

    /// The open tree.
    pub fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The rows the list shows, in order.
    pub fn visible_rows(&self) -> Vec<&session::ListRow> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        self.filtered.iter().map(|&i| &tree.people[i]).collect()
    }

    /// The selected person's handle.
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// The selected person's sheet.
    pub fn sheet(&self) -> Option<&PersonSheet> {
        self.sheet.as_ref()
    }

    /// The list's rows, group headers included.
    pub fn items(&self) -> &[ListItem] {
        &self.items
    }

    /// Show a person's sheet, from the list or a link: it joins the history, after the current position.
    pub fn select(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.put_page_aside(cx);
        if self.show(handle, cx) {
            self.history.truncate(self.history_pos + 1);
            if self.history.last().map(String::as_str) != Some(handle) {
                self.history.push(handle.to_owned());
            }
            self.history_pos = self.history.len() - 1;
        }
    }

    /// Show a person's sheet without touching the history; false when the tree has no such person.
    pub(super) fn show(&mut self, handle: &str, cx: &mut Context<Self>) -> bool {
        let Some(tree) = &self.tree else {
            return false;
        };
        let started = Instant::now();
        let Some(sheet) = PersonSheet::build(&tree.db, handle) else {
            return false;
        };
        log::debug!(
            "sheet of {handle} built in {} ms",
            started.elapsed().as_millis()
        );
        let family = tree
            .db
            .get_person_from_handle(handle)
            .ok()
            .and_then(|p| family_of(&p));
        if self.selected.as_deref() != Some(handle) {
            self.name_form = None;
            self.sheet_names_open = false;
            self.association_form = None;
            self.relationship = None;
            self.web_search = None;
            self.todo_dialog = None;
            self.sheet_scroll.set_offset(gpui::Point::default());
            self.sheet_pinned.passed.set(false);
        }
        if self.selected.as_deref() != Some(handle) {
            self.history_open = None;
            self.history_error = None;
        }
        self.selected = Some(handle.to_owned());
        self.sheet = Some(sheet);
        self.family_handle = family;
        if let Some(ix) = self.items.iter().position(
            |item| matches!(item, ListItem::Person(i) if tree.people[*i].row.handle == handle),
        ) {
            self.list_scroll.scroll_to_item(ix, ScrollStrategy::Center);
        }
        self.refresh_history();
        self.refresh_section(cx);
        true
    }

    /// Read from the tables the history of the person shown, when the sheet shows history. No request is made.
    fn refresh_history(&mut self) {
        self.sheet_history = None;
        if !self.sheet_with_history {
            return;
        }
        let (Some(tree), Some(handle)) = (&self.tree, &self.selected) else {
            return;
        };
        let Ok(person) = tree.db.get_person_from_handle(handle) else {
            return;
        };
        match saga_calc::history::store::Store::open(&self.history_path) {
            Ok(store) => {
                self.sheet_history = Some(crate::person::history::build(&tree.db, &person, &store));
            }
            Err(error) => log::warn!("history tables: {error}"),
        }
    }

    /// The box "With history" of the sheet: show or hide the history, and remember it.
    pub fn set_sheet_with_history(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.sheet_with_history = shown;
        crate::settings::set_sheet_with_history(shown);
        self.refresh_history();
        cx.notify();
    }

    /// The history of the sheet shown, when it shows history.
    pub fn sheet_history(&self) -> Option<&crate::person::history::SheetHistory> {
        self.sheet_history.as_ref()
    }

    /// Hide an event of history on every sheet.
    pub(super) fn hide_history(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Ok(mut store) = saga_calc::history::store::Store::open(&self.history_path) {
            let _ = store.set_hidden(id, true);
        }
        self.history_open = None;
        self.refresh_history();
        cx.notify();
    }

    /// Ask Wikidata for the history of the places of the person shown, on a thread of its own: what is missing, or everything `again`.
    pub(super) fn search_history(
        &mut self,
        again: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(history) = &self.sheet_history else {
            return;
        };
        if self.history_job.is_some() {
            return;
        }
        let areas = if again {
            history.areas.clone()
        } else {
            history.missing.clone()
        };
        if areas.is_empty() {
            return;
        }
        let job = crate::person::history::Job::default();
        self.history_job = Some(job.clone());
        self.history_error = None;
        let path = self.history_path.clone();
        let maker = self.history_source.clone();
        let rx = crate::background::thread(move || {
            crate::person::history::search(&path, &maker, &areas, again, &job)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = match crate::background::answer(&rx, Duration::from_millis(50), cx, |cx| {
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .await
            {
                Some(answer) => answer,
                None => Err(crate::failure::Failure(String::new())),
            };
            let _ = this.update(cx, |this, cx| {
                this.history_job = None;
                this.history_error = match result {
                    Ok(outcome) => outcome
                        .stopped
                        .as_ref()
                        .map(crate::tools::model::places::lookup_error_text)
                        .or_else(|| {
                            outcome
                                .failed
                                .first()
                                .map(|(name, error)| format!("{name}: {error}"))
                        }),
                    Err(crate::failure::Failure(error)) => Some(error),
                };
                this.refresh_history();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Whether a search of history runs from the sheet.
    pub fn history_running(&self) -> bool {
        self.history_job.is_some()
    }

    /// Stop the search of history after the place it is at: what was found is kept.
    pub(super) fn stop_history(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = &self.history_job {
            job.stop();
        }
        cx.notify();
    }

    /// Whether Go > Back and Go > Forward have somewhere to go.
    pub fn can_go(&self) -> (bool, bool) {
        (
            self.history_pos > 0,
            self.history_pos + 1 < self.history.len(),
        )
    }

    /// Go > Back.
    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        self.put_page_aside(cx);
        if self.history_pos > 0 {
            self.history_pos -= 1;
            let handle = self.history[self.history_pos].clone();
            self.show(&handle, cx);
        }
    }

    /// Go > Forward.
    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        self.put_page_aside(cx);
        if self.history_pos + 1 < self.history.len() {
            self.history_pos += 1;
            let handle = self.history[self.history_pos].clone();
            self.show(&handle, cx);
        }
    }
}
