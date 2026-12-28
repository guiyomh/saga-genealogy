//! A tree shared between computers (`saga_app::sharing::collaboration`), in the main window, headless: one window shares its tree with a guest of `saga_net::share`, then joins the tree another host shares.

mod common;

use std::path::Path;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::TempDir;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::records::editor::frame::EditorEvent;
use saga_app::session;
use saga_app::sharing::collaboration::CollaborationDialog;
use saga_app::sharing::conflicts;
use saga_app::shell::Workspace;
use saga_app::shell::open_editor::OpenEditor;
use saga_db::DbGeneric;
use saga_db::changes::{Change, ObjectChange};
use saga_db::dbconst::ObjKey;
use saga_model::media::Media;
use saga_model::person::{Gender, Person};
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_net::share::client::{Entry, GuestEvent, MediaCopy, Visit};
use saga_net::share::server::{Guest, Host, HostEvent};
use saga_net::share::{Refusal, ShareError};
use saga_usecases::media::MediaPaths;

async fn window(cx: &mut TestAppContext) -> (Entity<Workspace>, VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut cx).unwrap();
    (workspace, cx)
}

#[track_caller]
fn wait_for(cx: &mut VisualTestContext, done: impl Fn(&mut VisualTestContext) -> bool) {
    for _ in 0..1500 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out");
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    cx.run_until_parked();
    let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("no {id}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

fn add_person(tree: &mut session::Tree, given: &str) {
    let mut person = Person::default();
    person.primary_name.set_first_name(given);
    let mut surname = Surname::default();
    surname.set_surname("Moreau");
    person.primary_name.add_surname(surname);
    let mut trans = tree.db.transaction_begin("add", false);
    tree.db.add(&mut person, &mut trans, true).unwrap();
    tree.db.transaction_commit(&mut trans).unwrap();
}

fn add_media(db: &mut DbGeneric, path: &str) {
    let mut media = Media::new();
    media.path = path.to_owned();
    media.mime = "image/png".to_owned();
    let mut trans = db.transaction_begin("add", false);
    db.add_media(&mut media, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
}

/// What changing the gender of someone changes, on a copy of the tree.
fn change_gender(db: &mut DbGeneric, handle: &str, gender: Gender) -> Change {
    let mut person = db.get_person_from_handle(handle).unwrap();
    person.gender = gender;
    let mut trans = db.transaction_begin("Edit", false);
    db.commit_person(&mut person, &mut trans, None);
    let change = Change::of(&trans, false);
    db.transaction_commit(&mut trans).unwrap();
    change
}

/// Give another gender to the person being edited, and save.
fn save(ws: &Entity<Workspace>, cx: &mut VisualTestContext, gender: Gender) {
    ws.update(cx, |ws, cx| {
        let Some(OpenEditor::Person(editor)) = ws.editor().cloned() else {
            panic!("no person edited");
        };
        editor.update(cx, |e, cx| {
            e.set_gender(gender, cx);
            cx.emit(EditorEvent::Save { another: false });
        });
    });
    cx.run_until_parked();
}

/// A closed tree with one person.
fn tree(path: &Path, given: &str) {
    let mut tree = session::create_tree(path).unwrap();
    add_person(&mut tree, given);
    tree.close();
}

/// The first names of the tree shown, its title, and whether it is read-only.
fn shown(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<(Vec<String>, bool)> {
    ws.read_with(cx, |ws, _| {
        let tree = ws.tree()?;
        let names = tree.people.iter().map(|p| p.row.given_name.clone());
        Some((names.collect(), tree.readonly))
    })
}

#[gpui::test]
async fn share_the_open_tree(cx: &mut TestAppContext) {
    let dir = TempDir::new("share-host");
    let path = dir.file("Moreau.saga");
    tree(&path, "Henri");
    let mut open = session::open_tree(&path, false).unwrap();
    add_person(&mut open, "Louise");
    let photo = dir.file("henri.png");
    image::RgbImage::new(20, 10).save(&photo).unwrap();
    add_media(&mut open.db, &photo.to_string_lossy());
    open.close();
    let (ws, mut cx) = window(cx).await;
    let cx = &mut cx;
    ws.update_in(cx, |ws, window, cx| {
        ws.set_tree(session::open_tree(&path, false).unwrap(), window, cx)
    });

    // Share, under a name.
    click(cx, "collaboration-share");
    let set = |cx: &mut VisualTestContext, text: &'static str| {
        ws.update_in(cx, |ws, window, cx| {
            let field = ws.collaboration().name_field().clone();
            field.update(cx, |state, cx| state.set_value(text, window, cx));
        });
    };
    set(cx, " ");
    click(cx, "collaboration-ok");
    assert!(ws.read_with(cx, |ws, _| ws.collaboration().error().is_some()));
    set(cx, "Anne");
    click(cx, "collaboration-ok");
    let host = ws.read_with(cx, |ws, _| ws.collaboration().sharing().unwrap().clone());

    // Someone comes with the code shown, and reads the tree while it is open here.
    cx.run_until_parked();
    assert!(cx.debug_bounds("collaboration-code").is_some());
    let code = host.code().unwrap();
    let (tx, events) = channel();
    let visit = Visit::start(
        Entry::Code {
            address: format!("127.0.0.1:{}", host.port()),
            code: code.clone(),
            known: None,
        },
        "Marie",
        &dir.0,
        Box::new(move |event| {
            let _ = tx.send(event);
        }),
    );
    let next_tree = || {
        loop {
            if let GuestEvent::Tree { path, .. } =
                events.recv_timeout(Duration::from_secs(20)).unwrap()
            {
                return path;
            }
        }
    };
    let copy = next_tree();
    assert_eq!(session::read_shared_tree(&copy).unwrap().people.len(), 2);
    wait_for(cx, |_| host.people() == ["Anne", "Marie"]);
    wait_for(cx, |cx| cx.debug_bounds("collaboration-toast").is_some());

    // The images of the tree reach her, and no other file.
    let media = visit.media();
    let picture = dir.file("copy.png");
    let ask = |path: &Path| {
        media
            .copy(&path.to_string_lossy(), u64::MAX, &picture)
            .unwrap()
    };
    assert!(matches!(ask(&photo), MediaCopy::Copied(_)));
    assert_eq!(
        std::fs::read(&picture).unwrap(),
        std::fs::read(&photo).unwrap()
    );
    assert_eq!(ask(&path), MediaCopy::Absent);

    // What changes here reaches her.
    ws.update_in(cx, |ws, window, cx| {
        let louise = ws.tree().unwrap().people[1].row.handle.clone();
        ws.delete_person_now(&louise, window, cx);
    });
    let next_change = || {
        loop {
            if let GuestEvent::Change { change, .. } =
                events.recv_timeout(Duration::from_secs(20)).unwrap()
            {
                return Change::from_json(&change).unwrap();
            }
        }
    };
    let mut theirs = DbGeneric::load(&copy, false).unwrap();
    assert!(theirs.apply(&next_change(), false).unwrap());
    assert_eq!(theirs.get_number_of_people(), 1);

    // What she changes is written here at once, and undone by her alone.
    let ask_change = |cx: &mut VisualTestContext, change: &Change| {
        let change = change.to_json();
        std::thread::scope(|scope| {
            let answer = scope.spawn(|| visit.change(&change));
            wait_for(cx, |_| answer.is_finished());
            answer.join().unwrap()
        })
    };
    let undo = |cx: &mut VisualTestContext| ws.read_with(cx, |ws, _| ws.undo_labels().0);
    let own = undo(cx);
    let henri = theirs.get_person_handles().remove(0);
    let change = change_gender(&mut theirs, &henri, Gender::Male);
    assert!(ask_change(cx, &change).is_ok());
    let gender = |cx: &mut VisualTestContext| {
        ws.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            db.get_person_from_handle(&henri).unwrap().gender
        })
    };
    assert_eq!(gender(cx), Gender::Male);
    assert_eq!(undo(cx), own);
    next_change();
    // The same again is made on what is not there any more.
    assert_eq!(ask_change(cx, &change), Err(Refusal::Changed));

    // Nor can she have one by giving its path to a media object.
    let before = theirs.get_media_handles();
    add_media(&mut theirs, &path.to_string_lossy());
    let handles = theirs.get_media_handles();
    let added = handles.into_iter().find(|h| !before.contains(h)).unwrap();
    let secret = Change {
        objects: vec![ObjectChange {
            key: ObjKey::Media,
            new: theirs.get_raw_data(ObjKey::Media, &added),
            handle: added,
            old: None,
        }],
        ..Change::default()
    };
    assert_eq!(ask_change(cx, &secret), Err(Refusal::Media));

    // What is edited here is not hers, and what she edits is not ours.
    ws.update_in(cx, |ws, window, cx| {
        ws.edit_person(Some(henri.clone()), window, cx)
    });
    let change = change_gender(&mut theirs, &henri, Gender::Female);
    let locked = Refusal::Locked("Anne".to_owned());
    assert_eq!(ask_change(cx, &change), Err(locked.clone()));
    assert_eq!(visit.hold(std::slice::from_ref(&henri)), Err(locked));
    ws.update(cx, |ws, cx| ws.close_editor(false, cx));
    wait_for(cx, |_| host.locks().is_empty());
    visit.hold(std::slice::from_ref(&henri)).unwrap();
    ws.update_in(cx, |ws, window, cx| {
        ws.select(&henri, cx);
        ws.edit_person(Some(henri.clone()), window, cx);
        assert_eq!(ws.editor_depth(), 0);
    });
    wait_for(cx, |cx| cx.debug_bounds("record-locked").is_some());
    assert!(cx.debug_bounds("sheet-edit-locked").is_some());
    assert!(cx.debug_bounds("sheet-edit-person").is_none());
    ws.update_in(cx, |ws, window, cx| {
        ws.delete_person_now(&henri, window, cx)
    });
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Close");
    visit.hold(&[]).unwrap();
    wait_for(cx, |cx| cx.debug_bounds("sheet-edit-person").is_some());

    // Nobody types for a while: free again, and what she changes then is not undone by the save.
    ws.update_in(cx, |ws, window, cx| {
        ws.edit_person(Some(henri.clone()), window, cx);
        ws.watch_typing_for(Duration::from_secs(60), cx);
        ws.watch_typing_for(Duration::ZERO, cx);
    });
    wait_for(cx, |_| host.locks().is_empty());
    assert!(ask_change(cx, &change).is_ok());
    save(&ws, cx, Gender::Other);
    assert_eq!(gender(cx), Gender::Female);
    assert_eq!(ws.read_with(cx, |ws, _| ws.editor_depth()), 1);
    ws.read_with(cx, |ws, _| {
        let choice = ws.choice().unwrap();
        assert_eq!(choice.by.as_deref(), Some("Marie"));
        let (conflict, theirs) = &choice.conflicts[0];
        assert!(!theirs);
        let db = &ws.tree().unwrap().db;
        assert_eq!(conflicts::label(db, conflict), "Gender");
        let words = |value| conflicts::text(db, conflict, value).unwrap();
        assert_eq!(words(&conflict.theirs), "female");
        assert_eq!(words(&conflict.mine), "other");
    });
    // Back to the typing, then what was typed here is kept.
    click(cx, "collaboration-cancel");
    save(&ws, cx, Gender::Other);
    click(cx, "collaboration-ok");
    assert_eq!(gender(cx), Gender::Other);
    assert_eq!(ws.read_with(cx, |ws, _| ws.editor_depth()), 0);
    next_change();
    theirs.apply(&next_change(), false).unwrap();

    // Our own undo of what she changed since is refused, and forgotten.
    ws.update_in(cx, |ws, window, cx| {
        ws.edit_person(Some(henri.clone()), window, cx)
    });
    save(&ws, cx, Gender::Male);
    theirs.apply(&next_change(), false).unwrap();
    wait_for(cx, |_| host.locks().is_empty());
    assert!(ask_change(cx, &change_gender(&mut theirs, &henri, Gender::Unknown)).is_ok());
    ws.update_in(cx, |ws, window, cx| ws.undo(window, cx));
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Close");
    assert_eq!(gender(cx), Gender::Unknown);
    // The one before is next: it cannot be undone either.
    ws.update_in(cx, |ws, window, cx| ws.undo(window, cx));
    cx.simulate_prompt_answer("Close");
    assert_eq!(undo(cx), own);
    theirs.close().unwrap();

    // Closing the tree ends the sharing; the next one knows the guest.
    ws.update(cx, |ws, cx| ws.close_tree(cx));
    assert!(ws.read_with(cx, |ws, _| ws.collaboration().sharing().is_none()));
    loop {
        if let GuestEvent::Ended(error) = events.recv_timeout(Duration::from_secs(20)).unwrap() {
            assert_eq!(error, ShareError::Stopped);
            break;
        }
    }
    drop(visit);
    let (again, mut cx2) = window_again(cx).await;
    again.update_in(&mut cx2, |ws, window, cx| {
        ws.set_tree(session::open_tree(&path, false).unwrap(), window, cx)
    });
    click(&mut cx2, "collaboration-share");
    // The name given the last time is there.
    click(&mut cx2, "collaboration-ok");
    let host = again.read_with(&cx2, |ws, _| ws.collaboration().sharing().unwrap().clone());
    assert_eq!(host.people(), ["Anne"]);
    let guests = host.guests();
    assert_eq!(guests[0].name, "Marie");
    assert_ne!(host.code().unwrap(), code);
}

/// Another window of the same process, as a new start: it reads what was kept.
async fn window_again(cx: &mut VisualTestContext) -> (Entity<Workspace>, VisualTestContext) {
    let cx: &mut TestAppContext = cx;
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut cx).unwrap();
    (workspace, cx)
}

#[gpui::test]
async fn join_the_tree_of_another_computer(cx: &mut TestAppContext) {
    let dir = TempDir::new("share-guest");
    let (own, theirs) = (dir.file("Lambert.saga"), dir.file("Moreau.saga"));
    tree(&own, "Adèle");
    tree(&theirs, "Henri");
    let (ws, mut cx) = window(cx).await;
    let cx = &mut cx;
    ws.update_in(cx, |ws, window, cx| {
        ws.set_tree(session::open_tree(&own, false).unwrap(), window, cx)
    });
    let recent = session::recent_trees().len();
    let served = Arc::new(Mutex::new(theirs.clone()));
    let file = Arc::clone(&served);
    let start = |guests, port| {
        let file = Arc::clone(&file);
        Host::start(
            "Guillaume",
            "Famille Moreau",
            guests,
            port,
            Box::new(move || saga_usecases::tree::shared_bytes(&file.lock().unwrap())),
            Box::new(|_| None),
            Box::new(|_| {}),
        )
        .unwrap()
    };
    let host = start(Vec::new(), 0);
    let code = host.code().unwrap();

    let fill = |cx: &mut VisualTestContext, address: String, code: String| {
        ws.update_in(cx, |ws, window, cx| {
            let (a, c) = ws.collaboration().join_fields();
            let (a, c) = (a.clone(), c.clone());
            let name = ws.collaboration().name_field().clone();
            name.update(cx, |state, cx| state.set_value("Marie", window, cx));
            a.update(cx, |state, cx| state.set_value(address, window, cx));
            c.update(cx, |state, cx| state.set_value(code, window, cx));
        });
    };
    let address = format!("127.0.0.1:{}", host.port());
    // A wrong code: the form again, with a word on it, and the user's own tree still there.
    click(cx, "collaboration-join");
    fill(cx, address.clone(), "222-222".to_owned());
    click(cx, "collaboration-ok");
    wait_for(cx, |cx| {
        ws.read_with(cx, |ws, _| ws.collaboration().error().is_some())
    });
    let error = ws.read_with(cx, |ws, _| ws.collaboration().error().map(str::to_owned));
    assert!(
        error
            .unwrap()
            .starts_with("This code does not open the tree.")
    );
    assert_eq!(shown(&ws, cx), Some((vec!["Adèle".to_owned()], false)));

    fill(cx, address, code);
    click(cx, "collaboration-ok");
    wait_for(cx, |cx| {
        ws.read_with(cx, |ws, _| ws.collaboration().visiting().is_some())
    });
    wait_for(cx, |cx| {
        shown(&ws, cx) == Some((vec!["Henri".to_owned()], false))
    });
    // The user's own tree is closed, and the copy is in no list.
    assert!(!session::is_locked(&own));
    assert_eq!(session::recent_trees().len(), recent);
    let copy = ws.read_with(cx, |ws, _| ws.tree().unwrap().path.clone());
    cx.run_until_parked();
    assert!(cx.debug_bounds("collaboration-band").is_some());
    assert!(cx.debug_bounds("collaboration-dialog").is_none());

    // A change there shows here, on the same person.
    let selected = ws.read_with(cx, |ws, _| ws.selected().map(str::to_owned));
    let mut tree = session::open_tree(&theirs, false).unwrap();
    add_person(&mut tree, "Alice");
    host.changed();
    wait_for(cx, |cx| {
        shown(&ws, cx).is_some_and(|(names, _)| names == ["Alice", "Henri"])
    });
    tree.close();
    assert_eq!(
        ws.read_with(cx, |ws, _| ws.selected().map(str::to_owned)),
        selected
    );
    // Still the same file, brought up to date.
    assert_eq!(
        ws.read_with(cx, |ws, _| ws.tree().unwrap().path.clone()),
        copy
    );

    // The other stops: told, back to the welcome screen, nothing left on the disk.
    let copy = ws.read_with(cx, |ws, _| ws.tree().unwrap().path.clone());
    let (guests, port) = (host.saved_guests(), host.port());
    host.stop();
    wait_for(cx, |cx| ws.read_with(cx, |ws, _| ws.tree().is_none()));
    let ended = ws.read_with(cx, |ws, _| ws.collaboration().dialog().cloned());
    assert_eq!(
        ended,
        Some(CollaborationDialog::Ended {
            host: "Guillaume".to_owned(),
            title: "Famille Moreau".to_owned(),
            revoked: false,
            typing: false,
        })
    );
    assert!(!copy.parent().unwrap().exists());
    click(cx, "collaboration-ok");

    // It shares again: back without a code, from the welcome screen; then leave.
    let host = start(guests, port);
    let member = ws.read_with(cx, |ws, _| ws.collaboration().joined()[0].clone());
    assert_eq!(member.title, "Famille Moreau");
    if host.port() == port {
        click(cx, "joined-open-0");
        wait_for(cx, |cx| {
            ws.read_with(cx, |ws, _| ws.collaboration().visiting().is_some())
        });
        click(cx, "collaboration-leave");
        assert_eq!(shown(&ws, cx), None);
        assert!(ws.read_with(cx, |ws, _| ws.collaboration().visiting().is_none()));
        wait_for(cx, |_| host.people() == ["Guillaume"]);
    }
}

/// The computer that shares the tree, with nobody before it: it writes what the guests change, one after the other.
fn serve(path: &Path) -> Arc<Host> {
    serve_again(path, Vec::new(), 0)
}

fn serve_again(path: &Path, guests: Vec<Guest>, port: u16) -> Arc<Host> {
    let (tx, events) = channel();
    let tx = Mutex::new(tx);
    let file = path.to_owned();
    let photos = path.parent().unwrap().to_owned();
    let host = Host::start(
        "Guillaume",
        "Famille Moreau",
        guests,
        port,
        Box::new(move || saga_usecases::tree::shared_bytes(&file)),
        Box::new(move |path| {
            let name = path.strip_prefix(r"C:\Photos\")?;
            Some(photos.join(name))
        }),
        Box::new(move |event| {
            let _ = tx.lock().unwrap().send(event);
        }),
    )
    .unwrap();
    let (path, server) = (path.to_owned(), Arc::downgrade(&host));
    std::thread::spawn(move || {
        let mut db = DbGeneric::load(&path, false).unwrap();
        while let Ok(event) = events.recv() {
            let HostEvent::Change(proposal) = event else {
                continue;
            };
            let Some(host) = server.upgrade() else { break };
            assert!(proposal.take());
            let change = Change::from_json(&proposal.change).unwrap();
            let handles = change.objects.iter().map(|o| o.handle.clone()).collect();
            let by = Some(&*proposal.guest);
            let answer =
                host.start_change(by, handles)
                    .and_then(|()| match db.apply(&change, true) {
                        Ok(_) => Ok(host.end_change(by, Some(&proposal.change))),
                        Err(_) => {
                            host.end_change(by, None);
                            Err(Refusal::Changed)
                        }
                    });
            proposal.answer(answer);
        }
    });
    host
}

/// Another guest, with their own copy.
struct Other {
    visit: Visit,
    events: std::sync::mpsc::Receiver<GuestEvent>,
    db: DbGeneric,
}

fn visit(host: &Host, dir: &TempDir, name: &str) -> Other {
    let code = host.code().unwrap();
    let dir = dir.file(name);
    std::fs::create_dir_all(&dir).unwrap();
    let (tx, events) = channel();
    let address = format!("127.0.0.1:{}", host.port());
    let visit = Visit::start(
        Entry::Code {
            address,
            code,
            known: None,
        },
        name,
        &dir,
        Box::new(move |event| {
            let _ = tx.send(event);
        }),
    );
    let db = loop {
        if let GuestEvent::Tree { path, .. } = events.recv_timeout(Duration::from_secs(20)).unwrap()
        {
            break DbGeneric::load(&path, false).unwrap();
        }
    };
    Other { visit, events, db }
}

impl Other {
    fn write_next(&mut self) {
        loop {
            if let GuestEvent::Change { change, .. } =
                self.events.recv_timeout(Duration::from_secs(20)).unwrap()
            {
                let change = Change::from_json(&change).unwrap();
                self.db.apply(&change, false).unwrap();
                return;
            }
        }
    }
}

/// Join the tree of `host` in the window, as Marie.
fn join(ws: &Entity<Workspace>, cx: &mut VisualTestContext, host: &Host) {
    let code = host.code().unwrap();
    click(cx, "collaboration-join");
    ws.update_in(cx, |ws, window, cx| {
        let (a, c) = ws.collaboration().join_fields();
        let (a, c) = (a.clone(), c.clone());
        let name = ws.collaboration().name_field().clone();
        let address = format!("127.0.0.1:{}", host.port());
        name.update(cx, |state, cx| state.set_value("Marie", window, cx));
        a.update(cx, |state, cx| state.set_value(address, window, cx));
        c.update(cx, |state, cx| state.set_value(code, window, cx));
    });
    click(cx, "collaboration-ok");
}

/// Three computers: the one that shares, a window and another guest.
#[gpui::test]
async fn edit_the_tree_of_another_computer(cx: &mut TestAppContext) {
    let dir = TempDir::new("share-edit");
    let theirs = dir.file("Moreau.saga");
    let mut tree = session::create_tree(&theirs).unwrap();
    add_person(&mut tree, "Henri");
    add_person(&mut tree, "Louise");
    let handles: Vec<String> = tree.db.get_person_handles();
    let (henri, louise) = (handles[0].clone(), handles[1].clone());
    // The paths of a computer with Windows.
    let photo = dir.file("henri.png");
    image::RgbImage::new(20, 10).save(&photo).unwrap();
    add_media(&mut tree.db, r"C:\Photos\henri.png");
    add_media(&mut tree.db, r"C:\Photos\lost.png");
    tree.close();
    let host = serve(&theirs);
    let mut paul = visit(&host, &dir, "Paul");

    let (ws, mut cx) = window(cx).await;
    let cx = &mut cx;
    join(&ws, cx, &host);
    wait_for(cx, |cx| {
        shown(&ws, cx).is_some_and(|(names, _)| names.len() == 2)
    });
    let gender = |cx: &mut VisualTestContext, handle: &str| {
        ws.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            db.get_person_from_handle(handle).unwrap().gender
        })
    };

    // The images come, but the one the other computer does not have.
    let paths = ws.read_with(cx, |ws, _| MediaPaths::of(&ws.tree().unwrap().db));
    let (there, lost) = (r"C:\Photos\henri.png", r"C:\Photos\lost.png");
    wait_for(cx, |_| !paths.coming(there) && !paths.coming(lost));
    assert!(paths.found(there) && !paths.found(lost));
    let copy = std::path::PathBuf::from(paths.full_path(there).unwrap());
    assert_eq!(
        std::fs::read(&copy).unwrap(),
        std::fs::read(&photo).unwrap()
    );
    let thumbs = ws.read_with(cx, |ws, _| ws.thumbnails().clone());
    let thumb = thumbs.build_thumb_path(&copy.to_string_lossy(), None, 0);
    assert!(thumb.starts_with(copy.parent().unwrap()));

    // A change made here is on the other computers.
    ws.update_in(cx, |ws, window, cx| {
        ws.edit_person(Some(henri.clone()), window, cx)
    });
    assert_eq!(
        paul.visit.hold(std::slice::from_ref(&henri)),
        Err(Refusal::Locked("Marie".to_owned()))
    );
    save(&ws, cx, Gender::Male);
    assert_eq!(ws.read_with(cx, |ws, _| ws.editor_depth()), 0);
    paul.write_next();
    assert_eq!(
        paul.db.get_person_from_handle(&henri).unwrap().gender,
        Gender::Male
    );
    wait_for(cx, |_| host.locks().is_empty());

    // Another guest's comes here, and undoing takes back our own only.
    let change = change_gender(&mut paul.db, &louise, Gender::Female);
    paul.visit.change(&change.to_json()).unwrap();
    wait_for(cx, |cx| gender(cx, &louise) == Gender::Female);
    paul.write_next();
    ws.update_in(cx, |ws, window, cx| ws.undo(window, cx));
    assert!(!cx.has_pending_prompt());
    paul.write_next();
    let get = |db: &DbGeneric, h: &str| db.get_person_from_handle(h).unwrap().gender;
    assert_ne!(get(&paul.db, &henri), Gender::Male);
    assert_eq!(get(&paul.db, &louise), Gender::Female);
    assert_eq!(gender(cx, &louise), Gender::Female);

    // What another edits is locked here.
    paul.visit.hold(std::slice::from_ref(&louise)).unwrap();
    ws.update(cx, |ws, cx| ws.select(&louise, cx));
    wait_for(cx, |cx| cx.debug_bounds("record-locked").is_some());
    ws.update_in(cx, |ws, window, cx| {
        ws.edit_person(Some(louise.clone()), window, cx);
        assert_eq!(ws.editor_depth(), 0);
    });

    // Only reading, then editing again.
    let id = host.guests()[1].id.clone();
    host.allow(&id, false).unwrap();
    wait_for(cx, |cx| {
        shown(&ws, cx).is_some_and(|(_, readonly)| readonly)
    });
    host.allow(&id, true).unwrap();
    wait_for(cx, |cx| {
        shown(&ws, cx).is_some_and(|(_, readonly)| !readonly)
    });

    // All three have the same tree.
    let stored = |db: &DbGeneric| -> Vec<_> {
        db.iter_raw_data(ObjKey::Person)
            .map(Result::unwrap)
            .collect()
    };
    let ours = ws.read_with(cx, |ws, _| stored(&ws.tree().unwrap().db));
    assert_eq!(ours, stored(&paul.db));
    let kept = DbGeneric::load_snapshot(&theirs).unwrap();
    assert_eq!(ours, stored(&kept));
    paul.db.close().unwrap();
    // Nothing stays of the images.
    ws.update_in(cx, |ws, window, cx| ws.leave_shared(window, cx));
    wait_for(cx, |_| !copy.exists());
    host.stop();
}

/// The owner stops sharing while a guest types, changes the same person, and shares again.
#[gpui::test]
async fn what_is_typed_outlives_a_cut(cx: &mut TestAppContext) {
    let dir = TempDir::new("share-cut");
    let theirs = dir.file("Moreau.saga");
    tree(&theirs, "Henri");
    let host = serve(&theirs);
    let (ws, mut cx) = window(cx).await;
    let cx = &mut cx;
    join(&ws, cx, &host);
    wait_for(cx, |cx| shown(&ws, cx).is_some());
    let henri = ws.read_with(cx, |ws, _| ws.selected().unwrap().to_owned());
    ws.update_in(cx, |ws, window, cx| {
        ws.edit_person(Some(henri.clone()), window, cx);
        let Some(OpenEditor::Person(editor)) = ws.editor().cloned() else {
            panic!("no person edited");
        };
        editor.update(cx, |e, cx| e.set_gender(Gender::Male, cx));
    });

    let (guests, port) = (host.saved_guests(), host.port());
    host.stop();
    drop(host);
    let dialog =
        |cx: &mut VisualTestContext| ws.read_with(cx, |ws, _| ws.collaboration().dialog().cloned());
    wait_for(cx, |cx| dialog(cx).is_some());
    assert!(matches!(
        dialog(cx),
        Some(CollaborationDialog::Ended { typing: true, .. })
    ));
    click(cx, "collaboration-ok");
    assert!(shown(&ws, cx).is_some());
    save(&ws, cx, Gender::Male);
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Close");
    assert_eq!(ws.read_with(cx, |ws, _| ws.editor_depth()), 1);

    let mut own = DbGeneric::load(&theirs, false).unwrap();
    let mut person = own.get_person_from_handle(&henri).unwrap();
    person.gender = Gender::Female;
    person.primary_name.call = "Riton".to_owned();
    let mut trans = own.transaction_begin("Edit", false);
    own.commit_person(&mut person, &mut trans, None);
    own.transaction_commit(&mut trans).unwrap();
    own.close().unwrap();

    let host = serve_again(&theirs, guests, port);
    if host.port() != port {
        return;
    }
    wait_for(cx, |cx| ws.read_with(cx, |ws, _| !ws.collaboration().cut()));
    save(&ws, cx, Gender::Male);
    assert_eq!(dialog(cx), Some(CollaborationDialog::Choose));
    ws.read_with(cx, |ws, _| {
        let choice = ws.choice().unwrap();
        assert_eq!(choice.by.as_deref(), Some("Guillaume"));
        assert_eq!(choice.conflicts.len(), 1);
    });
    click(cx, "collaboration-keep-theirs-0");
    click(cx, "collaboration-keep-mine-0");
    click(cx, "collaboration-ok");
    assert_eq!(ws.read_with(cx, |ws, _| ws.editor_depth()), 0);
    let kept = DbGeneric::load_snapshot(&theirs).unwrap();
    let person = kept.get_person_from_handle(&henri).unwrap();
    assert_eq!(person.gender, Gender::Male);
    assert_eq!(person.primary_name.call, "Riton");
    host.stop();
}
