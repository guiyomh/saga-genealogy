//! The window's other sections: reports, tools, relationship, family and tree views.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;

impl Workspace {
    /// The generations the Tree view shows.
    pub fn generations(&self) -> usize {
        self.generations
    }

    /// The Reports section.
    pub fn reports_view(&self) -> &Entity<ReportsView> {
        &self.reports
    }

    /// The Tools section (D23 to D27).
    pub fn tools_view(&self) -> &Entity<ToolsView> {
        &self.tools
    }

    /// What the Tools section asks: a run, one step at a time on the window's thread (`DbGeneric` is not `Send`) with a pause before each step so that its progress draws; an object to open; a person to show in the tree; the duplicates screen.
    pub(super) fn tools_event(
        &mut self,
        event: &ToolsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saga_id = |this: &Self, key: ObjKey, id: &str| {
            let db = &this.tree.as_ref()?.db;
            match key {
                ObjKey::Family => {
                    db.get_from_saga_id::<saga_model::family::Family>(id)
                        .ok()??
                        .handle
                }
                _ => {
                    db.get_from_saga_id::<saga_model::person::Person>(id)
                        .ok()??
                        .handle
                }
            }
        };
        match event {
            ToolsEvent::Run(steps) => {
                // They work on the whole tree or on its files.
                let at_host = steps.iter().any(|step| {
                    matches!(
                        step,
                        ToolRequest::Backup
                            | ToolRequest::Repair
                            | ToolRequest::Rebuild
                            | ToolRequest::GeneanetAdd(_)
                            | ToolRequest::ReceivedAdd
                            | ToolRequest::CompareAdd
                            | ToolRequest::TranscriptionsApply(_)
                            | ToolRequest::FilesPreview
                            | ToolRequest::FilesApply(_)
                            | ToolRequest::FilesPutAside
                    )
                });
                if at_host && self.only_at_host(cx) {
                    return;
                }
                let steps = steps.clone();
                cx.spawn_in(window, async move |this, cx| {
                    for step in steps {
                        let started = this.update(cx, |this, cx| {
                            this.tools
                                .update(cx, |view, cx| view.step_started(&step, cx))
                        });
                        if started.is_err() {
                            return;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(30))
                            .await;
                        if !matches!(
                            this.update(cx, |this, cx| this.run_tool_step(step, cx)),
                            Ok(true)
                        ) {
                            break;
                        }
                    }
                    let _ = this.update(cx, |this, cx| {
                        this.tools.update(cx, |view, cx| view.finished(cx))
                    });
                })
                .detach();
            }
            ToolsEvent::Open(key, handle) => self.open_object(*key, handle, window, cx),
            ToolsEvent::ViewCitation(handle) => self.view_citation(handle, window, cx),
            ToolsEvent::ViewMedia(handle) => self.view_media(handle, window, cx),
            ToolsEvent::OpenBackup(path) => self.open_path(path.clone(), false, window, cx),
            ToolsEvent::OpenFamily(id) => {
                if let Some(handle) = saga_id(self, ObjKey::Family, id) {
                    self.open_object(ObjKey::Family, &handle, window, cx);
                }
            }
            ToolsEvent::ShowInTree(id) => {
                if let Some(handle) = saga_id(self, ObjKey::Person, id) {
                    self.select(&handle, cx);
                    self.set_section(Section::Tree, cx);
                }
            }
            ToolsEvent::FindDuplicates => self.open_duplicates(window, cx),
            ToolsEvent::ShowReceived => {
                self.set_section(Section::Tools, cx);
                window.activate_window();
            }
            ToolsEvent::ShowPerson(handle) => self.open_object(ObjKey::Person, handle, window, cx),
            ToolsEvent::Undo => self.undo(window, cx),
            ToolsEvent::ShowPlaces => self.set_section(Section::Places, cx),
        }
    }

    /// "Relationship with…" from the person sheet: the Relationship Calculator about this person, in place of the sheet.
    pub fn open_relationship(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .tree
            .as_ref()
            .and_then(|tree| tree.db.get_person_from_handle(person).ok())
            .map(|p| {
                saga_calc::display_name::displayer()
                    .display(&p)
                    .unwrap_or_default()
            })
        else {
            return;
        };
        let tree = Self::open_tree(cx);
        let person = person.to_owned();
        let view = cx.new(|cx| RelationshipView::new(tree, person, name, window, cx));
        cx.subscribe(&view, |this, _, event: &RelationshipEvent, cx| {
            this.relationship = None;
            if let RelationshipEvent::Show(handle) = event {
                this.select(handle, cx);
            }
            cx.notify();
        })
        .detach();
        let filter = view.read(cx).filter.clone();
        filter.update(cx, |state, cx| state.focus(window, cx));
        self.relationship = Some(view);
        cx.notify();
    }

    /// The "Relationship with…" screen, when open.
    pub fn relationship_view(&self) -> Option<&Entity<RelationshipView>> {
        self.relationship.as_ref()
    }

    /// Run one step of a tool on the open tree, at once (the tests run tools so): whether the next step may run.
    pub fn run_tool_step(&mut self, step: ToolRequest, cx: &mut Context<Self>) -> bool {
        let Some(tree) = &mut self.tree else {
            return false;
        };
        let outcome = crate::tools::view::runner::run(&self.tools, tree, step, cx);
        if let Some(message) = outcome.changed {
            self.changed(Some(message), cx);
        }
        outcome.go_on
    }

    /// The family view's family.
    pub fn family(&self) -> Option<&FamilySheet> {
        self.family.as_ref()
    }

    /// The tree view.
    pub fn tree_view(&self) -> &Entity<TreeView> {
        &self.tree_view
    }

    /// Show a family in the family view.
    pub fn show_family(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.put_page_aside(cx);
        self.family_handle = Some(handle.to_owned());
        self.section = Section::Family;
        self.refresh_section(cx);
    }

    /// Build the view of the section shown, for the active person.
    pub(crate) fn refresh_section(&mut self, cx: &mut Context<Self>) {
        if self.section == Section::Exchange {
            self.refresh_exchange(cx);
        }
        let Some(tree) = &self.tree else {
            self.family = None;
            for view in self.lists.values() {
                view.update(cx, |view, cx| view.clear(cx));
            }
            self.tree_view.update(cx, |view, cx| {
                view.set_pedigree(None, cx);
                view.set_preview(None, cx);
            });
            cx.notify();
            return;
        };
        let started = Instant::now();
        match self.section {
            Section::Family => {
                if self.family_handle.is_none() {
                    self.family_handle = self
                        .selected
                        .as_ref()
                        .and_then(|h| tree.db.get_person_from_handle(h).ok())
                        .and_then(|p| family_of(&p));
                }
                self.family = self
                    .family_handle
                    .as_ref()
                    .and_then(|h| FamilySheet::build(&tree.db, h));
                log::debug!("family view built in {} ms", started.elapsed().as_millis());
            }
            Section::Tree => {
                let pedigree = self
                    .selected
                    .as_ref()
                    .and_then(|h| Pedigree::build(&tree.db, h, self.generations));
                log::debug!(
                    "tree of {} generations built in {} ms",
                    self.generations,
                    started.elapsed().as_millis()
                );
                self.tree_view
                    .update(cx, |view, cx| view.set_pedigree(pedigree, cx));
            }
            Section::Todo => {
                let writable = !tree.readonly;
                self.todo
                    .update(cx, |view, cx| view.load(&tree.db, writable, cx));
                log::debug!("records read in {} ms", started.elapsed().as_millis());
            }
            section if section.is_list() => {
                if let Some(view) = self.lists.get(&section) {
                    let writable = !tree.readonly;
                    view.update(cx, |view, cx| view.load(&tree.db, writable, cx));
                }
                self.refresh_alike_places(cx);
            }
            _ => {}
        }
        self.make_thumbnails(cx);
        cx.notify();
    }
}
