//! One step of a tool, run on the open tree: what it finds goes to the view.

use std::sync::Arc;

use gpui::{App, Entity};
use saga_calc::tool::check::verify;
use saga_calc::tool::duplicaterecords::GroupKind;
use saga_calc::tool::findloop::FindLoop;
use saga_calc::tool::geneanet::Recording;
use saga_calc::tool::normalizesources::{TRANSACTION, build_plan};
use saga_calc::tool::removeunused::collect_unused;
use saga_calc::tool::verify::Verify;
use saga_calc::tool::{
    duplicaterecords, geneanet, normalizenames as names, normalizeplaces as places,
};
use saga_usecases::duplicate_media;
use saga_usecases::edit::SaveError;
use saga_usecases::tidy_media_files;
use saga_usecases::tidy_transcriptions;

use crate::failure::Failure;
use crate::i18n::{gramps, tr};
use crate::session::Tree;
use crate::tools::model as tools;
use crate::tools::model::duplicate_media::{Done, DuplicateMediaModel};
use crate::tools::model::geneanet::GeneanetModel;
use crate::tools::model::names::NamesModel;
use crate::tools::model::records::RecordsModel;
use crate::tools::model::sources::{NormalizeModel, NormalizeTab, normalize_wording};
use crate::tools::model::transcriptions::TranscriptionsModel;
use crate::tools::model::unused::UnusedModel;
use crate::tools::model::verify::VerifyModel;
use crate::tools::model::{backup, records};
use crate::tools::steps::{StepOutcome, ToolRequest};
use crate::tools::view::{CheckDone, ToolsView};

/// Run one step on the open tree and show its result in the view.
pub(crate) fn run(
    view: &Entity<ToolsView>,
    tree: &mut Tree,
    request: ToolRequest,
    cx: &mut App,
) -> StepOutcome {
    let tool = request.tool();
    let mut outcome = StepOutcome {
        go_on: true,
        changed: None,
    };
    let fail = |view: &Entity<ToolsView>, error: String, cx: &mut App| {
        log::error!("{}: {error}", tool.name());
        view.update(cx, |v, cx| {
            v.errors.insert(tool, error);
            cx.notify();
        });
    };
    match request {
        ToolRequest::Backup => {
            let result = backup::backup(&mut tree.db, &tree.path, &tree.title)
                .map(|path| (path, saga_db::clock::strftime("%H:%M")))
                .map_err(|e| Failure(e.to_string()));
            outcome.go_on = result.is_ok();
            view.update(cx, |v, cx| {
                v.backup_result = Some(result);
                cx.notify();
            });
        }
        ToolRequest::Check | ToolRequest::Repair => {
            let repaired = request == ToolRequest::Repair;
            let result = if repaired {
                tools::repair(&mut tree.db, tools::file_env())
            } else {
                verify(&mut tree.db, tools::file_env()).map(Some)
            };
            outcome.go_on = matches!(result, Ok(Some(_)));
            match result {
                Ok(Some(checked)) => {
                    if repaired {
                        outcome.changed = Some(tool.name());
                    }
                    view.update(cx, |v, cx| {
                        v.check = Some(CheckDone {
                            checked,
                            repaired,
                            stale: false,
                            rebuilt: false,
                            took: v.took(),
                        });
                        v.check_others = false;
                        cx.notify();
                    });
                }
                // A read-only tree: the button is not enabled.
                Ok(None) => {}
                Err(error) => fail(view, tools::error_text(&error), cx),
            }
        }
        ToolRequest::Verify(options) => match Verify::run_the_tool(&tree.db, options.clone()) {
            Ok(results) => {
                let path = crate::tools::model::verify::ignores_path(&tree.path);
                let model =
                    VerifyModel::new(results, &crate::tools::model::verify::load_ignored(&path));
                view.update(cx, |v, cx| {
                    v.verify_options = options;
                    v.verify = Some(model);
                    v.verify_marks = Some(path);
                    v.expanded.clear();
                    v.save_marks();
                    cx.notify();
                });
            }
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::FindLoop => match FindLoop::run(&tree.db) {
            Ok(rows) => view.update(cx, |v, cx| {
                v.loop_selected = (!rows.is_empty()).then_some(0);
                v.loops = Some(rows);
                cx.notify();
            }),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::FindUnused(options) => match collect_unused(&tree.db, options) {
            Ok(rows) => view.update(cx, |v, cx| {
                v.unused_options = options;
                v.unused = Some(UnusedModel::new(rows));
                cx.notify();
            }),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::RemoveUnused(rows) => {
            if tree.readonly || rows.is_empty() {
                return outcome;
            }
            match saga_usecases::tools::remove_unused(&mut tree.db, &rows) {
                Ok(()) => {
                    outcome.changed = Some(gramps("Remove unused objects"));
                    view.update(cx, |v, cx| {
                        if let Some(model) = &mut v.unused {
                            model.drop_marked();
                        }
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::Rebuild => {
            if tree.readonly {
                return outcome;
            }
            match saga_usecases::tools::rebuild_all(&mut tree.db) {
                Ok(()) => {
                    outcome.changed = Some(tool.name());
                    view.update(cx, |v, cx| {
                        if let Some(done) = &mut v.check {
                            done.rebuilt = true;
                        }
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::RecordsSearch => {
            let model = RecordsModel::new(duplicaterecords::find(&tree.db));
            view.update(cx, |v, cx| {
                // The first kind that has something to show.
                v.records_kind = [
                    GroupKind::Same,
                    GroupKind::SameLink,
                    GroupKind::Pages,
                    GroupKind::Doubtful,
                    GroupKind::NoNumber,
                ]
                .into_iter()
                .find(|kind| model.count(*kind) > 0)
                .unwrap_or(GroupKind::Same);
                v.records = Some(model);
                v.messages.remove(&tool);
                cx.notify();
            });
        }
        ToolRequest::RecordsMerge(lists) => {
            if tree.readonly || lists.is_empty() {
                return outcome;
            }
            let name = tr(records::RECORDS_TRANSACTION);
            match saga_usecases::tools::merge_duplicates(&mut tree.db, &lists, &name) {
                Ok(count) => {
                    outcome.changed = Some(name);
                    view.update(cx, |v, cx| {
                        v.messages.insert(
                            tool,
                            (
                                tr("Duplicate records merged"),
                                tr("%d citations merged into another. Undo takes it all back.")
                                    .replace("%d", &count.to_string()),
                            ),
                        );
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::MediaSearch => {
            let model = DuplicateMediaModel::new(&tree.db);
            view.update(cx, |v, cx| {
                v.media_done = None;
                v.show_duplicate_media(model, cx);
            });
        }
        ToolRequest::MediaMerge(lists) => {
            if tree.readonly || lists.is_empty() {
                return outcome;
            }
            // Without its copy, the tree is left as it is.
            let copy = match backup::backup(&mut tree.db, &tree.path, &tree.title) {
                Ok(copy) => copy,
                Err(error) => {
                    let text =
                        tr("The copy of the tree could not be made, so nothing was changed: %s");
                    fail(view, text.replace("%s", &error.to_string()), cx);
                    outcome.go_on = false;
                    return outcome;
                }
            };
            match duplicate_media::merge(&mut tree.db, &lists) {
                Ok(done) => {
                    let (changed, count) = done.unzip();
                    outcome.changed = changed;
                    view.update(cx, |v, cx| {
                        let groups = v.duplicate_media.as_ref().map(|model| model.merged());
                        v.media_done = Some(Done {
                            groups: groups.unwrap_or_default(),
                            count: count.unwrap_or_default(),
                            copy,
                        });
                        cx.notify();
                    });
                }
                Err(SaveError::Dialog { title, text }) => {
                    fail(view, format!("{title}: {text}"), cx)
                }
                Err(error) => fail(view, format!("{error:?}"), cx),
            }
        }
        ToolRequest::MediaDifferent(media) => {
            if !tree.readonly {
                duplicate_media::set_different(&mut tree.db, &media);
            }
        }
        ToolRequest::NamesPreview(options) => match names::find(&tree.db, options) {
            Ok(changes) => view.update(cx, |v, cx| {
                let model = NamesModel::new(options, changes);
                // The part shown has something to show, when the other has.
                if model.rows(v.names_part).is_empty()
                    && let Some(change) = model.changes.first()
                {
                    v.names_part = change.part;
                }
                v.names = Some(model);
                v.messages.remove(&tool);
                cx.notify();
            }),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::NamesApply(options, excluded) => {
            if tree.readonly {
                return outcome;
            }
            let title = tr(crate::tools::model::names::NAMES_TRANSACTION);
            match saga_usecases::tools::correct_names(&mut tree.db, options, &excluded, &title) {
                Ok(count) => {
                    outcome.changed = Some(title);
                    view.update(cx, |v, cx| {
                        v.names = None;
                        v.messages.insert(
                            tool,
                            (
                                tr("Names written"),
                                tr("%d people changed. Undo takes it all back.")
                                    .replace("%d", &count.to_string()),
                            ),
                        );
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::GeneanetRead(file) => {
            let read = std::fs::read(&file).map_err(|error| error.to_string());
            match read.and_then(|bytes| {
                Recording::read(bytes).map_err(saga_usecases::geneanet::unreadable)
            }) {
                Ok(recording) => {
                    let people = geneanet::plan(&tree.db, &recording);
                    view.update(cx, |v, cx| {
                        v.geneanet = Some(GeneanetModel::new(Arc::new(recording), people));
                        v.messages.remove(&tool);
                        v.errors.remove(&tool);
                        cx.notify();
                    });
                }
                Err(error) => fail(view, format!("{}: {error}", file.display()), cx),
            }
        }
        ToolRequest::GeneanetAdd(choices) => {
            let model = view.read(cx).geneanet.clone();
            let Some(model) = model.filter(|_| !tree.readonly && !choices.is_empty()) else {
                return outcome;
            };
            match saga_usecases::geneanet::add(&mut tree.db, &model.recording, &choices) {
                Ok(None) => {}
                Ok(Some((count, name))) => {
                    outcome.changed = Some(name);
                    let people = geneanet::plan(&tree.db, &model.recording);
                    view.update(cx, |v, cx| {
                        v.geneanet = Some(model.refreshed(people));
                        v.messages.insert(
                            tool,
                            (
                                tr("Images added"),
                                tr("%d images added to the tree. Undo takes it all back.")
                                    .replace("%d", &count.to_string()),
                            ),
                        );
                        cx.notify();
                    });
                }
                Err(SaveError::Dialog { title, text }) => {
                    fail(view, format!("{title}: {text}"), cx)
                }
                Err(error) => fail(view, format!("{error:?}"), cx),
            }
        }
        ToolRequest::ReceivedRead
        | ToolRequest::ReceivedPlan(_)
        | ToolRequest::ReceivedRelative(..)
        | ToolRequest::ReceivedAdd => {
            match view.update(cx, |v, cx| v.run_received(tree, &request, cx)) {
                Ok(changed) => outcome.changed = changed,
                Err(Failure(error)) => fail(view, error, cx),
            }
        }
        ToolRequest::CompareRead(source) => {
            match saga_usecases::comparetrees::read(
                &source.file,
                source.folder.as_deref(),
                Box::new(saga_db::user::NoUser),
            ) {
                Ok(theirs) => {
                    let found = theirs.compare(&tree.db, &Default::default());
                    view.update(cx, |v, cx| {
                        v.compare.read(theirs, source.owner, found);
                        v.errors.remove(&tool);
                        cx.notify();
                    });
                }
                Err(failure) => {
                    let text = crate::tools::compare::failure(&failure);
                    fail(view, format!("{}: {text}", source.file.display()), cx)
                }
            }
        }
        ToolRequest::CompareAgain => view.update(cx, |v, cx| {
            if let Some(model) = &mut v.compare.model {
                let found = model.theirs.compare(&tree.db, &model.answers);
                model.compared(found);
                cx.notify();
            }
        }),
        ToolRequest::CompareAdd => {
            let done = view.update(cx, |v, _| {
                let model = v.compare.model.as_mut()?;
                if tree.readonly || model.stale {
                    return None;
                }
                let (choice, _) = model.choice();
                let (theirs, owner) = (model.theirs.clone(), model.owner.clone());
                let found = &model.found;
                let done =
                    saga_usecases::comparetrees::add(&mut tree.db, &theirs, found, &choice, &owner);
                if let Ok(Some((added, _))) = &done {
                    model.taken(&choice);
                    v.compare.done = Some(*added);
                    v.compare.just_added = true;
                }
                Some(done)
            });
            match done {
                None | Some(Ok(None)) => {}
                Some(Ok(Some((_, name)))) => outcome.changed = Some(name),
                Some(Err(SaveError::Dialog { title, text })) => {
                    fail(view, format!("{title}: {text}"), cx)
                }
                Some(Err(error)) => fail(view, format!("{error:?}"), cx),
            }
        }
        ToolRequest::NormalizePreview => match build_plan(&tree.db, normalize_wording()) {
            Ok(plan) => view.update(cx, |v, cx| {
                v.normalize = Some(NormalizeModel::new(plan));
                v.normalize_tab = NormalizeTab::Preview;
                v.messages.remove(&tool);
                cx.notify();
            }),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::NormalizeApply(plan) => {
            if tree.readonly || plan.moves.is_empty() {
                return outcome;
            }
            match saga_usecases::tools::normalize_sources(&mut tree.db, &plan, &tr(TRANSACTION)) {
                Ok(done) => {
                    outcome.changed = Some(tr(TRANSACTION));
                    let text = tr("%(repositories)d repositories and %(sources)d sources created, %(moved)d citations moved, %(copies)d citations created, %(removed)d sources removed. Undo takes it all back.")
                        .replace("%(repositories)d", &done.repositories.to_string())
                        .replace("%(sources)d", &done.sources.to_string())
                        .replace("%(moved)d", &done.citations_moved.to_string())
                        .replace("%(copies)d", &done.citations_new.to_string())
                        .replace("%(removed)d", &done.sources_removed.to_string());
                    view.update(cx, |v, cx| {
                        v.normalize = None;
                        v.messages.insert(tool, (tr("Sources normalised"), text));
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
        ToolRequest::TranscriptionsPreview => {
            let model = TranscriptionsModel::new(&tree.db, tidy_transcriptions::plan(&tree.db));
            view.update(cx, |v, cx| {
                v.messages.remove(&tool);
                v.show_transcriptions(model, cx);
            });
        }
        ToolRequest::TranscriptionsApply(moves) => {
            if tree.readonly || moves.is_empty() {
                return outcome;
            }
            // Without its copy, the tree is left as it is.
            let copy = match backup::backup(&mut tree.db, &tree.path, &tree.title) {
                Ok(copy) => copy,
                Err(error) => {
                    let text =
                        tr("The copy of the tree could not be made, so nothing was moved: %s");
                    fail(view, text.replace("%s", &error.to_string()), cx);
                    outcome.go_on = false;
                    return outcome;
                }
            };
            match tidy_transcriptions::apply(&mut tree.db, &moves) {
                Ok(changed) => {
                    outcome.changed = changed;
                    let model =
                        TranscriptionsModel::new(&tree.db, tidy_transcriptions::plan(&tree.db));
                    let text = tr("Undo takes it all back. A copy of the tree as it was is in %s.")
                        .replace("%s", &copy.display().to_string());
                    view.update(cx, |v, cx| {
                        v.messages.insert(tool, (tr("Transcriptions tidied"), text));
                        v.show_transcriptions(model, cx);
                    });
                }
                Err(SaveError::Dialog { title, text }) => {
                    fail(view, format!("{title}: {text}"), cx)
                }
                Err(error) => fail(view, format!("{error:?}"), cx),
            }
        }
        ToolRequest::FilesPreview => {
            let plan = tidy_media_files::plan(&tree.db);
            view.update(cx, |v, cx| {
                v.messages.remove(&tool);
                v.files = Some(plan);
                cx.notify();
            });
        }
        ToolRequest::FilesApply(media) => {
            if tree.readonly || media.is_empty() {
                return outcome;
            }
            let copy = match backup::backup(&mut tree.db, &tree.path, &tree.title) {
                Ok(copy) => copy,
                Err(error) => {
                    let text =
                        tr("The copy of the tree could not be made, so nothing was changed: %s");
                    fail(view, text.replace("%s", &error.to_string()), cx);
                    outcome.go_on = false;
                    return outcome;
                }
            };
            match tidy_media_files::apply(&mut tree.db, &media) {
                Ok(done) => {
                    let (changed, count) = done.unzip();
                    outcome.changed = changed;
                    let plan = tidy_media_files::plan(&tree.db);
                    let title = tr("Files copied under their new name: %d")
                        .replace("%d", &count.unwrap_or_default().to_string());
                    let text = tr("Undo takes it all back. A copy of the tree as it was is in %s.")
                        .replace("%s", &copy.display().to_string());
                    view.update(cx, |v, cx| {
                        v.messages.insert(tool, (title, text));
                        v.files = Some(plan);
                        cx.notify();
                    });
                }
                Err(SaveError::Dialog { title, text }) => {
                    fail(view, format!("{title}: {text}"), cx)
                }
                Err(error) => fail(view, format!("{error:?}"), cx),
            }
        }
        ToolRequest::FilesPutAside => {
            if tree.readonly {
                return outcome;
            }
            match tidy_media_files::put_aside(&mut tree.db) {
                Ok(count) => {
                    let plan = tidy_media_files::plan(&tree.db);
                    let folder = tidy_media_files::former_folder(&tree.db).unwrap_or_default();
                    let title = tr("Former files put aside: %d").replace("%d", &count.to_string());
                    let text = tr("They are in %s. Nothing was deleted.")
                        .replace("%s", &folder.display().to_string());
                    view.update(cx, |v, cx| {
                        v.messages.insert(tool, (title, text));
                        v.files = Some(plan);
                        cx.notify();
                    });
                }
                Err(SaveError::Dialog { title, text }) => {
                    fail(view, format!("{title}: {text}"), cx)
                }
                Err(error) => fail(view, format!("{error:?}"), cx),
            }
        }
        ToolRequest::PlacesPreview => match places::collect(&tree.db) {
            Ok(collected) => view.update(cx, |v, cx| v.start_places_lookup(collected, cx)),
            Err(error) => fail(view, error.to_string(), cx),
        },
        ToolRequest::PlacesApply(plan) => {
            if tree.readonly || plan.nodes.is_empty() {
                return outcome;
            }
            match saga_usecases::tools::normalize_places(
                &mut tree.db,
                &plan,
                &tr(places::TRANSACTION),
            ) {
                Ok(done) => {
                    outcome.changed = Some(tr(places::TRANSACTION));
                    let text = tr("%(created)d places created, %(changed)d changed, %(merged)d merged. Undo takes it all back.")
                        .replace("%(created)d", &done.created.to_string())
                        .replace("%(changed)d", &done.changed.to_string())
                        .replace("%(merged)d", &done.merged.to_string());
                    view.update(cx, |v, cx| {
                        v.places = None;
                        v.messages.insert(tool, (tr("Places normalised"), text));
                        cx.notify();
                    });
                }
                Err(error) => fail(view, error.to_string(), cx),
            }
        }
    }
    if !view.read(cx).errors.is_empty() {
        outcome.go_on = false;
    }
    outcome
}
