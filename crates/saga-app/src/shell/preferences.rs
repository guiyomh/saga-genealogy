//! The window's preferences and the home person.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::media_folder::Reason;
use super::*;

impl Workspace {
    /// Saga > Preferences… (D9): the window, over the workspace.
    pub fn open_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preferences.is_some() {
            return;
        }
        let info = self.preferences_tree();
        let sites = self.web_search_dir.clone();
        let view =
            cx.new(|cx| crate::preferences::view::Preferences::new(info, &sites, window, cx));
        cx.subscribe_in(&view, window, |this, _, event, window, cx| {
            this.preferences_event(event.clone(), window, cx)
        })
        .detach();
        self.preferences = Some(view);
        cx.notify();
    }

    /// The Preferences window, when open.
    pub fn preferences(&self) -> Option<&Entity<crate::preferences::view::Preferences>> {
        self.preferences.as_ref()
    }

    /// What the Family Tree panel shows of the open tree.
    fn preferences_tree(&self) -> Option<crate::preferences::view::TreeInfo> {
        let tree = self.tree.as_ref()?;
        let label = |handle: &str| {
            use saga_model::primaryobj::BasicPrimaryObject;
            let person = tree.db.get_person_from_handle(handle).ok()?;
            let card = crate::person::card::card(&tree.db, &person);
            Some(match person.get_saga_id() {
                Some(id) => format!("{} ({id})", card.name),
                None => card.name,
            })
        };
        Some(crate::preferences::view::TreeInfo {
            title: tree.title.clone(),
            path: tree.path.display().to_string(),
            size: std::fs::metadata(&tree.path).map(|m| m.len()).unwrap_or(0),
            home: tree
                .db
                .get_default_handle()
                .filter(|h| !h.is_empty())
                .and_then(|h| Some((h.clone(), label(&h)?))),
            mediapath: tree.db.own_mediapath().filter(|p| !p.is_empty()),
            media_folder: MediaPaths::of(&tree.db).base(),
            media_elsewhere: {
                let own = tree.db.own_mediapath();
                let plan = saga_usecases::media_folder::plan(&tree.db, own.as_deref()).ok();
                plan.filter(|plan| !plan.is_empty())
                    .map(|plan| (plan.count(), plan.from))
            },
            people: tree
                .people
                .iter()
                .filter_map(|row| Some((row.row.handle.clone(), label(&row.row.handle)?)))
                .collect(),
            readonly: tree.readonly,
            visited: matches!(
                self.collaboration.role,
                crate::sharing::collaboration::Role::Guest(_)
            ),
            records: crate::preferences::view::records::Levels::of(&tree.db),
            example: tree
                .db
                .get_default_handle()
                .and_then(|h| tree.db.get_person_from_handle(&h).ok())
                .map(|p| p.get_primary_name().clone()),
        })
    }

    /// The system's folder panel, then `then` with the folder chosen.
    fn choose_folder(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(SharedString::from(tr("Choose…"))),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let path = path.display().to_string();
                let _ = this.update_in(cx, |this, window, cx| then(this, path, window, cx));
            }
        })
        .detach();
    }

    fn preferences_event(
        &mut self,
        event: crate::preferences::view::PreferencesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::preferences::view::PreferencesEvent;
        match event {
            PreferencesEvent::Close => {
                self.preferences = None;
                cx.notify();
                return;
            }
            PreferencesEvent::CheckUpdates(automatic) => {
                self.check_updates_automatically(automatic, cx);
                return;
            }
            PreferencesEvent::SearchUpdates => {
                self.preferences = None;
                self.look_for_updates(cx);
                return;
            }
            PreferencesEvent::Changed => self.changed(None, cx),
            PreferencesEvent::Prefixes => {
                if let Some(tree) = &mut self.tree {
                    saga_usecases::tree::apply_prefixes(&mut tree.db);
                }
            }
            PreferencesEvent::SetHome(handle) => self.set_home_person(&handle, cx),
            PreferencesEvent::RecordLevel(level) => self.set_record_level(level, cx),
            PreferencesEvent::NameFormats(formats) => {
                if self.only_at_host(cx) {
                    return;
                }
                if let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) {
                    settings::set_name_formats(&mut tree.db, &formats);
                }
                return;
            }
            PreferencesEvent::MediaPath(path) => {
                self.change_media_folder(path, Reason::Change, cx);
                // The field keeps what was typed until the question is answered.
                if self.media_move.is_some() {
                    return;
                }
            }
            PreferencesEvent::MoveMedia => {
                let path = self.tree.as_ref().and_then(|t| t.db.own_mediapath());
                self.change_media_folder(path, Reason::Rest, cx);
            }
            PreferencesEvent::ShowMediaFolder => {
                let folder = self.tree.as_ref().map(|t| MediaPaths::of(&t.db).base());
                if let Some(folder) = folder.flatten().filter(|folder| folder.is_dir()) {
                    cx.open_with_system(&folder);
                }
                return;
            }
            PreferencesEvent::ChooseMediaPath => {
                return self.choose_folder(window, cx, |this, path, window, cx| {
                    this.preferences_event(PreferencesEvent::MediaPath(Some(path)), window, cx)
                });
            }
            PreferencesEvent::ChooseBackupPath => {
                return self.choose_folder(window, cx, |this, path, window, cx| {
                    if let Some(view) = &this.preferences {
                        view.update(cx, |view, cx| view.set_backup_path(&path, window, cx));
                    }
                });
            }
        }
        self.refresh_preferences(window, cx);
    }

    /// Show the open tree as it is now in the Preferences, when they are open.
    pub(super) fn refresh_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let info = self.preferences_tree();
        if let Some(view) = &self.preferences {
            view.update(cx, |view, cx| view.set_tree(info, window, cx));
        }
    }

    /// "Set Home Person" (`settings::set_home_person`), then go to them. Only on a writable tree.
    pub fn set_home_person(&mut self, handle: &str, cx: &mut Context<Self>) {
        if self.only_at_host(cx) {
            return;
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.readonly || !settings::set_home_person(&mut tree.db, handle) {
            return;
        }
        self.extras.clear();
        self.select(handle, cx);
        self.refresh_section(cx);
        cx.notify();
    }

    /// Go > Home: the home person's sheet.
    pub fn go_home(&mut self, cx: &mut Context<Self>) {
        let home = self
            .tree
            .as_ref()
            .and_then(|tree| tree.db.get_default_handle());
        if let Some(home) = home {
            self.select(&home, cx);
        }
    }
}
