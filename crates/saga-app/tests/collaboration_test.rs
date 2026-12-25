//! A tree shared between computers (`saga_app::collaboration`), in the main window, headless: one window shares its tree with a guest of `saga_net::share`, then joins the tree another host shares.

mod common;

use std::path::Path;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::TempDir;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::collaboration::CollaborationDialog;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_model::person::Person;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_net::share::client::{Entry, GuestEvent, Visit};
use saga_net::share::server::Host;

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
    open.close();
    let (ws, mut cx) = window(cx).await;
    let cx = &mut cx;
    ws.update_in(cx, |ws, window, cx| {
        ws.set_tree(session::open_tree(&path, false).unwrap(), window, cx)
    });

    // Share, under a name.
    click(cx, "collaboration-share");
    let set = |cx: &mut VisualTestContext, invite: bool, text: &'static str| {
        ws.update_in(cx, |ws, window, cx| {
            let c = ws.collaboration();
            let field = if invite {
                c.invited_field()
            } else {
                c.name_field()
            };
            let field = field.clone();
            field.update(cx, |state, cx| state.set_value(text, window, cx));
        });
    };
    set(cx, false, " ");
    click(cx, "collaboration-ok");
    assert!(ws.read_with(cx, |ws, _| ws.collaboration().error().is_some()));
    set(cx, false, "Anne");
    click(cx, "collaboration-ok");
    let host = ws.read_with(cx, |ws, _| ws.collaboration().sharing().unwrap().clone());

    // Invite someone, who comes and reads the tree while it is open here.
    set(cx, true, "Marie");
    click(cx, "collaboration-invite");
    let code = host.guests()[0].code.clone().unwrap();
    let (tx, events) = channel();
    let visit = Visit::start(
        Entry::Code {
            address: format!("127.0.0.1:{}", host.port()),
            code,
        },
        "Marie",
        &dir.0,
        Box::new(move |event| {
            let _ = tx.send(event);
        }),
    );
    let next_tree = || {
        loop {
            if let GuestEvent::Tree(path) = events.recv_timeout(Duration::from_secs(20)).unwrap() {
                return session::read_shared_tree(&path).unwrap().people.len();
            }
        }
    };
    assert_eq!(next_tree(), 2);
    wait_for(cx, |_| host.people() == ["Anne", "Marie"]);
    wait_for(cx, |cx| cx.debug_bounds("collaboration-toast").is_some());

    // What changes here reaches her.
    ws.update_in(cx, |ws, window, cx| {
        let louise = ws.tree().unwrap().people[1].row.handle.clone();
        ws.delete_person_now(&louise, window, cx);
    });
    for _ in 0..30 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
    assert_eq!(next_tree(), 1);

    // Closing the tree ends the sharing; the next one knows the guest.
    ws.update(cx, |ws, cx| ws.close_tree(cx));
    assert!(ws.read_with(cx, |ws, _| ws.collaboration().sharing().is_none()));
    loop {
        if let GuestEvent::Ended(error) = events.recv_timeout(Duration::from_secs(20)).unwrap() {
            assert_eq!(error, saga_net::share::ShareError::Stopped);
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
    assert_eq!((guests[0].name.as_str(), &guests[0].code), ("Marie", &None));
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
            Box::new(|_| {}),
        )
        .unwrap()
    };
    let host = start(Vec::new(), 0);
    host.invite("Marie").unwrap();
    let code = host.guests()[0].code.clone().unwrap();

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
    assert_eq!(shown(&ws, cx), Some((vec!["Henri".to_owned()], true)));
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
    assert!(!copy.exists());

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
