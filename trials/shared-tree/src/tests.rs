use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use crate::host_of;
use crate::share::{Answer, Client, Hub, lock, serve};

fn wait_for(what: &str, condition: impl Fn() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < Duration::from_secs(20), "{what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn join(host: &str, name: &str) -> Arc<Client> {
    let client = Client::join(host, name, |_| {});
    wait_for("connected", || lock(&client.copy).connected);
    client
}

fn note(client: &Client, index: usize) -> String {
    lock(&client.copy).records[index].note.clone()
}

#[test]
fn a_change_reaches_everyone() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let hub = Hub::new("serveur");
    serve(Arc::clone(&hub), listener, |_| {});
    let clients: Vec<_> = ["a", "b", "c"].map(|name| join(&host, name)).into();
    wait_for("everyone is seen", || {
        clients.iter().all(|c| lock(&c.copy).people.len() == 4)
    });

    assert!(matches!(clients[0].change(1, 1, "de a"), Answer::Saved(r) if r.version == 2));
    wait_for("the change of a client", || {
        clients.iter().all(|c| note(c, 1) == "de a")
    });
    assert!(matches!(
        hub.change(2, 1, "du serveur", "serveur"),
        Answer::Saved(_)
    ));
    wait_for("the change of the server", || {
        clients.iter().all(|c| note(c, 2) == "du serveur")
    });

    clients[2].open.store(false, Ordering::Relaxed);
    wait_for("who left is forgotten", || hub.people().len() == 3);
}

#[test]
fn a_late_change_is_a_conflict_and_writes_nothing() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let hub = Hub::new("serveur");
    serve(Arc::clone(&hub), listener, |_| {});
    let clients: Vec<_> = (0..8).map(|n| join(&host, &n.to_string())).collect();
    // All start from the same version: one is saved, the others are told.
    let answers: Vec<_> = thread::scope(|scope| {
        let threads: Vec<_> = clients
            .iter()
            .map(|client| scope.spawn(|| client.change(0, 1, &client.name)))
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let saved: Vec<_> = answers
        .iter()
        .filter_map(|answer| match answer {
            Answer::Saved(record) => Some(record),
            _ => None,
        })
        .collect();
    assert_eq!(saved.len(), 1);
    assert_eq!(hub.records()[0], *saved[0]);
    assert!(
        answers.iter().all(
            |answer| matches!(answer, Answer::Saved(r) | Answer::Conflict(r) if r == saved[0])
        )
    );
}

#[test]
fn a_client_comes_back_after_a_cut() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let hub = Hub::new("serveur");
    serve(Arc::clone(&hub), listener, |_| {});
    let client = join(&host, "a");
    hub.open.store(false, Ordering::Relaxed);
    let _ = std::net::TcpStream::connect(&host);
    wait_for("the cut is seen", || !lock(&client.copy).connected);
    assert!(matches!(client.change(0, 1, "x"), Answer::Failed(_)));
    // What was known can still be read.
    assert_eq!(lock(&client.copy).records.len(), 3);

    let hub = Hub::new("serveur");
    hub.change(0, 1, "pendant la coupure", "serveur");
    let mut listener = TcpListener::bind(&host);
    for _ in 0..200 {
        if listener.is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(50));
        listener = TcpListener::bind(&host);
    }
    serve(hub, listener.unwrap(), |_| {});
    wait_for("connected again", || lock(&client.copy).connected);
    assert_eq!(note(&client, 0), "pendant la coupure");
}

#[test]
fn an_address_is_read_as_people_type_it() {
    assert_eq!(host_of(" 192.168.1.12 "), "192.168.1.12:7979");
    assert_eq!(host_of("http://192.168.1.12:80/"), "192.168.1.12:80");
}
