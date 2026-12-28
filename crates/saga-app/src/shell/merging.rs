//! The window's duplicates and merges of people and unions.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;

impl Workspace {
    /// Show the find duplicates screen (D10), from the Tools section. The screen keeps its pairs while the tree stays open.
    pub fn open_duplicates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let path = tree.path.clone();
        if self.merges.dupes.as_ref().is_none_or(|(p, _)| *p != path) {
            let view = cx.new(|_| DupesView::new());
            cx.subscribe_in(&view, window, |this, _, event: &DupesEvent, window, cx| {
                this.dupes_event(event, window, cx);
            })
            .detach();
            self.merges.dupes = Some((path, view));
        }
        self.put_page_aside(cx);
        self.section = Section::Tools;
        self.merges.dupes_shown = true;
        cx.notify();
    }

    /// The find duplicates screen, once opened.
    pub fn duplicates(&self) -> Option<&Entity<DupesView>> {
        self.merges.dupes.as_ref().map(|(_, view)| view)
    }

    /// Whether the find duplicates screen is the one shown.
    pub fn duplicates_shown(&self) -> bool {
        self.merges.dupes_shown && self.merges.dupes.is_some()
    }

    /// The merge dialog open over the window.
    pub fn merge_dialog(&self) -> Option<&Entity<MergeView>> {
        self.merges.dialog.as_ref()
    }

    /// The "Merge with…" search open over the window.
    pub fn merge_picker(&self) -> Option<&Entity<MergePicker>> {
        self.merges.picker.as_ref()
    }

    fn dupes_event(&mut self, event: &DupesEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            DupesEvent::Run {
                threshold,
                use_soundex,
            } => self.find_duplicates(*threshold, *use_soundex, window, cx),
            DupesEvent::Compare(index) => self.open_pair(*index, window, cx),
            DupesEvent::Back => {
                self.merges.dupes_shown = false;
                cx.notify();
            }
        }
    }

    /// `DuplicatePeopleTool.on_merge_ok_clicked`: the pairs of the tree, into D10.
    pub fn find_duplicates(
        &mut self,
        threshold: f64,
        use_soundex: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(tree), Some(view)) = (&self.tree, self.duplicates().cloned()) else {
            return;
        };
        let started = Instant::now();
        match merge::find_duplicates(&tree.db, threshold, use_soundex, &Default::default()) {
            Ok(pairs) => {
                let status = tr("Search done · {n} people compared in {s} s")
                    .replace("{n}", &tree.people.len().to_string())
                    .replace("{s}", &format!("{:.1}", started.elapsed().as_secs_f64()));
                view.update(cx, |view, cx| view.set_pairs(pairs, status, cx));
            }
            Err(error) => self.db_error(&error, window, cx),
        }
    }

    /// Open the merge of the pair at `index` of D10's list (D11).
    pub fn open_pair(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(tree), Some(view)) = (&self.tree, self.duplicates()) else {
            return;
        };
        let Some(pairs) = view.read(cx).pairs.clone() else {
            return;
        };
        let Some(pair) = pairs.get(index) else {
            return;
        };
        let Ok(model) = PersonMerge::new(&tree.db, &pair.first.handle, &pair.second.handle) else {
            return;
        };
        let pos = PairPos {
            index,
            total: pairs.len(),
            rating: pair.rating(),
        };
        self.show_merge(MergeModel::Person(Box::new(model)), Some(pos), window, cx);
    }

    /// Open the merge dialog on two people (D11).
    pub fn merge_people(
        &mut self,
        first: &str,
        second: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        if let Ok(model) = PersonMerge::new(&tree.db, first, second) {
            self.show_merge(MergeModel::Person(Box::new(model)), None, window, cx);
        }
    }

    /// Open the merge dialog on two families (D11 bis).
    pub fn merge_families(
        &mut self,
        first: &str,
        second: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        if let Ok(model) = FamilyMerge::new(&tree.db, first, second) {
            self.show_merge(MergeModel::Family(Box::new(model)), None, window, cx);
        }
    }

    fn show_merge(
        &mut self,
        model: MergeModel,
        pair: Option<PairPos>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.hold_merged(&model, window, cx) {
            return;
        }
        let view = cx.new(|_| MergeView::new(model, pair));
        cx.subscribe_in(&view, window, |this, _, event: &MergeEvent, window, cx| {
            this.merge_event(*event, window, cx);
        })
        .detach();
        self.merges.dialog = Some(view);
        cx.notify();
    }

    fn merge_event(&mut self, event: MergeEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            MergeEvent::Cancel => {
                self.merges.dialog = None;
                cx.notify();
            }
            MergeEvent::Pair(index) => self.open_pair(index, window, cx),
            MergeEvent::Merge => self.merge_now(window, cx),
        }
    }

    /// Merge as the dialog shows: one undoable transaction, then the person or family kept is shown.
    pub fn merge_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(tree), Some(dialog)) = (&mut self.tree, self.merges.dialog.clone()) else {
            return;
        };
        if tree.readonly {
            return;
        }
        let model = dialog.read(cx).model.clone();
        let result = match &model {
            MergeModel::Person(m) => m.execute(&mut tree.db),
            MergeModel::Family(m) => m.execute(&mut tree.db),
        };
        match result {
            Ok(merged) => {
                self.merges.dialog = None;
                match &model {
                    MergeModel::Person(m) => {
                        let gone = m.person(m.base.other()).handle.clone().unwrap_or_default();
                        if let Some(view) = self.duplicates() {
                            view.update(cx, |view, cx| view.remove_person(&gone, cx));
                        }
                        self.merges.dupes_shown = false;
                        self.section = Section::Person;
                        self.changed(Some(merged.message), cx);
                        self.select(&merged.kept, cx);
                    }
                    MergeModel::Family(_) => {
                        self.changed(Some(merged.message), cx);
                        self.show_family(&merged.kept, cx);
                    }
                }
                if let Some(warning) = merged.warning {
                    drop(window.prompt(
                        PromptLevel::Warning,
                        &warning.title,
                        Some(&warning.text),
                        &[tr("Close").as_str()],
                        cx,
                    ));
                }
            }
            Err(edit::SaveError::Dialog { title, text }) => {
                dialog.update(cx, |view, cx| view.set_error(title, text, cx));
            }
            Err(edit::SaveError::Db(error)) => self.db_error(&error, window, cx),
        }
    }

    /// "Merge with…" from the person sheet or the family view: the search for the other person or family.
    pub fn merge_with(
        &mut self,
        kind: PickerKind,
        from: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        let choices = match kind {
            PickerKind::Person => merge::people_choices(&tree.db, from),
            PickerKind::Family => merge::family_choices(&tree.db, from),
        };
        let from = from.to_owned();
        let picker = cx.new(|cx| MergePicker::new(kind, from, choices, window, cx));
        cx.subscribe_in(
            &picker,
            window,
            |this, picker, event: &PickerEvent, window, cx| {
                let (kind, from) = {
                    let picker = picker.read(cx);
                    (picker.kind, picker.from.clone())
                };
                this.merges.picker = None;
                if let PickerEvent::Chosen(other) = event {
                    match kind {
                        PickerKind::Person => this.merge_people(&from, other, window, cx),
                        PickerKind::Family => this.merge_families(&from, other, window, cx),
                    }
                }
                cx.notify();
            },
        )
        .detach();
        let query = picker.read(cx).query.clone();
        query.update(cx, |state, cx| state.focus(window, cx));
        self.merges.picker = Some(picker);
        cx.notify();
    }
}
