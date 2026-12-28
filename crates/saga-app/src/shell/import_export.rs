//! The window's imports and exports, and the renaming of the open tree.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::session::dirs_home;
use crate::shell::menus;

impl Workspace {
    /// The import and export screen.
    pub fn exchange_panel(&self) -> &Entity<ExchangePanel> {
        &self.exchange
    }

    /// An import or export is running.
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub(super) fn exchange_event(
        &mut self,
        event: &ExchangeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ExchangeEvent::ChooseImport => self.import_dialog(window, cx),
            ExchangeEvent::Import(file) => self.import_path(file.clone(), window, cx),
            ExchangeEvent::Cancel => {
                if let Some(progress) = &self.job {
                    progress.cancel();
                }
            }
            ExchangeEvent::Export(choice) => self.export_dialog(choice.clone(), window, cx),
            ExchangeEvent::OpenTree(path) => self.open_path(path.clone(), false, window, cx),
            ExchangeEvent::Rename(title) => self.rename_tree(title, window, cx),
        }
    }

    /// Tell the D3 screen about the open tree: its people and the active person.
    pub(super) fn refresh_exchange(&mut self, cx: &mut Context<Self>) {
        let people = self.tree.as_ref().map(|tree| tree.people.len());
        let active = self.tree.as_ref().and_then(|tree| {
            let handle = self.selected.clone()?;
            let person = tree.db.get_person_from_handle(&handle).ok()?;
            let name = saga_calc::display_name::displayer()
                .display(&person)
                .unwrap_or_default();
            Some((handle, name))
        });
        self.exchange
            .update(cx, |panel, cx| panel.set_tree(people, active, cx));
    }

    /// File > Import…: show D3, then the platform's file dialog, then [`Self::import_path`].
    pub fn import_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.set_section(Section::Exchange, cx);
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Import"))),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.import_path(path, window, cx));
            }
        })
        .detach();
    }

    /// Import `file` where D3 says: into the open tree, or into a new tree, for which the platform's save dialog asks where (named after the file, as `import_new_db` names it).
    pub fn import_path(&mut self, file: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.put_page_aside(cx);
        self.section = Section::Exchange;
        if exchange::Format::of(&file).is_none() {
            let failure = exchange::ImportFailure::UnknownFormat(file);
            self.exchange
                .update(cx, |panel, cx| panel.imported(Err(failure.messages()), cx));
            cx.notify();
            return;
        }
        let into_new = self.tree.is_none() || self.exchange.read(cx).into_new_tree;
        if !into_new {
            self.confirm_import_into_tree(file, window, cx);
            return;
        }
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let directory = dirs_home();
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{stem}.saga")));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.exchange.update(cx, |panel, _| panel.backup = None);
                    this.run_import(file, Some(path), window, cx)
                });
            }
        })
        .detach();
    }

    /// The question before an import into the open tree, which Undo does not take back: on "Import", a copy of the tree is made first, as before a repair, and the import runs only when the copy is there (a Saga addition, `port/notes.md`, M9: Gramps imports at once).
    fn confirm_import_into_tree(
        &mut self,
        file: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(title) = self.tree.as_ref().map(|tree| tree.title.clone()) else {
            return;
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &tr("Import into “%s”?").replace("%s", &title),
            Some(&tr(
                "Everything in the file is added to this tree, and Undo does not take an import back. Saga first makes a copy of the tree as it is now.",
            )),
            &[tr("Import").as_str(), tr("Cancel").as_str()],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(0) = answer.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.import_into_tree_after_backup(file, window, cx)
                });
            }
        })
        .detach();
    }

    /// The copy of the open tree, then the import into it. Without the copy, nothing is imported.
    fn import_into_tree_after_backup(
        &mut self,
        file: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.backup_before_import(window, cx) {
            self.run_import(file, None, window, cx);
        }
    }

    /// Copy the open tree before an import into it, as before a repair (`crate::tools::model::backup::backup`: a dated `.saga` file that Saga never removes), and tell the import screen where the copy is. `false`, with a message, when the copy could not be made.
    pub fn backup_before_import(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(tree) = self.tree.as_mut() else {
            return false;
        };
        match crate::tools::model::backup::backup(&mut tree.db, &tree.path, &tree.title) {
            Ok(copy) => {
                self.exchange
                    .update(cx, |panel, _| panel.backup = Some(copy));
                true
            }
            Err(error) => {
                log::error!("backup before an import: {error}");
                drop(window.prompt(
                    PromptLevel::Critical,
                    &tr("The backup could not be made"),
                    Some(&tr("Nothing was imported.")),
                    &[tr("Close").as_str()],
                    cx,
                ));
                false
            }
        }
    }

    /// Start a job's progress on D3.
    fn start_job(
        &mut self,
        title: String,
        file: &std::path::Path,
        cancellable: bool,
        cx: &mut Context<Self>,
    ) -> Arc<Progress> {
        let progress = Arc::new(Progress::default());
        self.job = Some(progress.clone());
        let job = Job {
            title,
            file: file.display().to_string(),
            progress: progress.clone(),
            cancellable,
        };
        self.exchange.update(cx, |panel, cx| panel.start(job, cx));
        self.put_page_aside(cx);
        self.section = Section::Exchange;
        cx.defer(menus::set_menus);
        cx.notify();
        progress
    }

    /// The target of an import: a new tree, or the open one, which is closed for the time of the import (its own connection writes it; the window's would keep stale caches, and its reads would meet the import's locks).
    fn import_target(
        &mut self,
        new_path: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Option<Target> {
        match new_path {
            Some(path) => Some(Target::New(saga_usecases::tree::saga_path(&path))),
            None => {
                if self.only_at_host(cx) {
                    return None;
                }
                let tree = self.tree.as_ref()?;
                if tree.readonly {
                    return None;
                }
                let path = tree.path.clone();
                // First, for the sharing of the tree to go on (`close_current`).
                self.importing = Some(path.clone());
                self.close_current();
                self.status = SharedString::default();
                self.refresh_exchange(cx);
                Some(Target::Open(path))
            }
        }
    }

    /// Run an import on a background thread, with D3's progress bar and Cancel; the window stays usable.
    fn run_import(
        &mut self,
        file: PathBuf,
        new_path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy() {
            return;
        }
        let cancellable = exchange::Format::of(&file) != Some(exchange::Format::GeneWeb);
        let Some(target) = self.import_target(new_path, cx) else {
            return;
        };
        let progress = self.start_job(
            tr("Importing %s…").replace("%s", &file_name(&file)),
            &file,
            cancellable,
            cx,
        );
        let thread_target = target.clone();
        let thread_file = file.clone();
        let rx = crate::background::thread(move || {
            let user = Box::new(ProgressUser::new(progress));

            match thread_target {
                Target::New(path) => exchange::import_new_db(&thread_file, &path, user)
                    .map(|(path, _, report)| (report, Some(path))),
                Target::Open(path) => {
                    exchange::import_into_tree(&path, &thread_file, user).map(|r| (r, None))
                }
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = match crate::background::answer(&rx, Duration::from_millis(50), cx, |cx| {
                let _ = this.update(cx, |this, cx| {
                    this.exchange.update(cx, |panel, cx| panel.tick(cx));
                });
            })
            .await
            {
                Some(answer) => answer,
                None => Err(exchange::ImportFailure::Failed(Vec::new())),
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.import_done(target, result, window, cx)
            });
        })
        .detach();
    }

    /// An import ended: the report on D3, and the open tree opened again, with what was imported.
    fn import_done(
        &mut self,
        target: Target,
        result: Result<(exchange::ImportReport, Option<PathBuf>), exchange::ImportFailure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.job = None;
        if let Ok((report, _)) = &result {
            log::info!(
                "imported {} in {} ms",
                report.file.display(),
                report.took.as_millis()
            );
        }
        // D29: a failed import shows its error over the window; a new tree was removed (`import_new_db`).
        if let (Err(failure @ exchange::ImportFailure::Failed(_)), Some(job)) =
            (&result, &self.exchange.read(cx).job)
        {
            let into_new = match &target {
                Target::New(path) => {
                    !path.as_os_str().is_empty()
                        || self.tree.is_none()
                        || self.exchange.read(cx).into_new_tree
                }
                Target::Open(_) => false,
            };
            let failed = exchange::FailedImport::new(&PathBuf::from(&job.file), into_new, failure);
            self.show_dialog(Some(welcome::Dialog::ImportFailed(failed)), cx);
        }
        let status = match &result {
            Ok((report, _)) => {
                tr("Imported %d people").replace("%d", &report.count(ObjKey::Person).to_string())
            }
            Err(exchange::ImportFailure::Cancelled) => tr("Import cancelled"),
            Err(_) => tr("Import failed"),
        };
        self.exchange.update(cx, |panel, cx| {
            panel.imported(result.map_err(|failure| failure.messages()), cx)
        });
        if let Target::Open(path) = target {
            self.importing = None;
            self.open_path(path, false, window, cx);
        }
        self.status = SharedString::from(status);
        cx.defer(menus::set_menus);
        cx.notify();
    }

    /// Import now, on this thread; for the tests, where no background thread is awaited. Into the open tree when `new_path` is `None`.
    pub fn import_now(
        &mut self,
        file: PathBuf,
        new_path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.import_target(new_path, cx) else {
            return;
        };
        let progress = self.start_job(
            tr("Importing %s…").replace("%s", &file_name(&file)),
            &file,
            true,
            cx,
        );
        let user = Box::new(ProgressUser::new(progress));
        let result = match &target {
            Target::New(path) => exchange::import_new_db(&file, path, user)
                .map(|(path, _, report)| (report, Some(path))),
            Target::Open(path) => exchange::import_into_tree(path, &file, user).map(|r| (r, None)),
        };
        if let Target::Open(path) = &target {
            self.importing = None;
            match session::open_tree(path, false) {
                Ok(tree) => self.set_tree(tree, window, cx),
                Err(error) => log::error!("reopening {}: {error:?}", path.display()),
            }
        }
        self.import_done(Target::New(PathBuf::new()), result, window, cx);
    }

    /// Export… of D3: the platform's save dialog, named after the tree, then [`Self::run_export`].
    pub fn export_dialog(
        &mut self,
        choice: ExportChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if self.busy() {
            return;
        }
        let ext = match choice.format {
            ExportFormat::GrampsXml => "gramps",
            ExportFormat::Gedcom => "ged",
        };
        let directory = dirs_home();
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{}.{ext}", tree.title)));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.run_export(path, choice, window, cx)
                });
            }
        })
        .detach();
    }

    /// Export on a background thread, through a read-only connection, with D3's progress bar; the window stays usable.
    pub fn run_export(
        &mut self,
        path: PathBuf,
        choice: ExportChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if self.busy() {
            return;
        }
        let tree_path = tree.path.clone();
        let out = exchange::export_path(&path, choice.format);
        let progress = self.start_job(
            tr("Exporting to %s…").replace("%s", &file_name(&out)),
            &out,
            false,
            cx,
        );
        let rx = crate::background::thread(move || {
            let mut user = ProgressUser::new(progress);

            match saga_db::DbGeneric::load(&tree_path, true) {
                Ok(db) => exchange::export_tree(&db, &out, &choice, &mut user),
                Err(error) => Err(vec![error.to_string()]),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = match crate::background::answer(&rx, Duration::from_millis(50), cx, |cx| {
                let _ = this.update(cx, |this, cx| {
                    this.exchange.update(cx, |panel, cx| panel.tick(cx));
                });
            })
            .await
            {
                Some(answer) => answer,
                None => Err(Vec::new()),
            };
            let _ = this.update(cx, |this, cx| this.export_done(result, cx));
        })
        .detach();
    }

    fn export_done(
        &mut self,
        result: Result<exchange::ExportReport, Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        self.job = None;
        if let Ok(report) = &result {
            log::info!(
                "exported {} people to {} in {} ms",
                report.people,
                report.path.display(),
                report.took.as_millis()
            );
            self.status = SharedString::from(
                tr("Exported %d people").replace("%d", &report.people.to_string()),
            );
        }
        self.exchange
            .update(cx, |panel, cx| panel.exported(result, cx));
        cx.defer(menus::set_menus);
        cx.notify();
    }

    /// Export now, on this thread, from the open tree; for the tests.
    pub fn export_now(&mut self, path: PathBuf, choice: ExportChoice, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let mut user = ProgressUser::new(Arc::new(Progress::default()));
        let result = exchange::export_tree(&tree.db, &path, &choice, &mut user);
        self.export_done(result, cx);
    }

    /// File > Rename Family Tree…: show D3 with the cursor in the title field.
    pub fn rename_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tree.is_none() {
            return;
        }
        self.set_section(Section::Exchange, cx);
        self.exchange
            .update(cx, |panel, cx| panel.focus_title(window, cx));
    }

    /// Give the open tree a new title (`rename_database`): its metadata, the recent list, the window's title.
    pub fn rename_tree(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.only_at_host(cx) {
            return;
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        if let Some((_, new)) = exchange::rename_database(&mut tree.db, &tree.path, title) {
            tree.title = new.clone();
            window.set_window_title(&format!("{new} — Saga"));
            self.status = SharedString::from(tr("Family tree renamed to “%s”").replace("%s", &new));
            self.exchange
                .update(cx, |panel, cx| panel.set_title(&new, window, cx));
            cx.defer(menus::set_menus);
            cx.notify();
        }
    }
}
