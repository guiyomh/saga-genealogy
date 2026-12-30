//! The order and the pace of a batch of record images (`saga_calc::tool::recordimagebatch`, a Saga addition). The clock is the test's.

use std::time::{Duration, Instant};

use saga_calc::tool::recordimagebatch::{
    Batch, Left, Outcome, Pace, Step, Why, batch_site, is_archive, only_on_request, web_site,
};

const S: Duration = Duration::from_secs(1);

/// Always 5 s between two requests to a site, for the tests that count the seconds.
fn five() -> Pace {
    Pace {
        site: 5 * S..=5 * S,
        ..Pace::default()
    }
}

/// Run the batch: the time in seconds and the item of each fetch, each lasting no time.
fn run(batch: &mut Batch, start: Instant, answer: impl Fn(usize) -> Outcome) -> Vec<(u64, usize)> {
    let mut now = start;
    let mut fetched = Vec::new();
    loop {
        match batch.next(now) {
            Step::Fetch(item) => {
                fetched.push(((now - start).as_secs(), item));
                batch.done(answer(item), now);
            }
            Step::Wait(wait, _) => {
                assert!(!wait.is_zero());
                now += wait;
            }
            Step::Done => return fetched,
        }
        assert!(fetched.len() < 1000);
    }
}

#[test]
fn the_sites_take_turns_and_each_is_left_alone_between_requests() {
    let now = Instant::now();
    let items = [("a", 50), ("a", 50), ("a", 50), ("b", 50), ("c", 50)];
    let mut batch = Batch::new(items, five(), now);
    assert_eq!(
        run(&mut batch, now, |_| Outcome::Downloaded),
        [(0, 0), (0, 3), (0, 4), (5, 1), (10, 2)]
    );
    assert!(batch.left().is_empty());
}

/// The wait is drawn between 1 and 5 seconds, except for a site whose robots.txt asks for 5.
#[test]
fn the_wait_between_two_requests_is_drawn() {
    let now = Instant::now();
    let waits = |key| {
        let mut batch = Batch::new([(key, 500); 200], Pace::default(), now);
        let mut waits = Vec::new();
        while let Step::Fetch(_) = batch.next(now + waits.iter().sum::<Duration>()) {
            let at = now + waits.iter().sum::<Duration>();
            batch.done(Outcome::Downloaded, at);
            match batch.next(at) {
                Step::Wait(wait, Why::Site) => waits.push(wait),
                step => assert_eq!(step, Step::Done),
            }
        }
        waits
    };
    let drawn = waits("ad59");
    assert_eq!(drawn.len(), 199);
    assert!(drawn.iter().all(|w| (S..=5 * S).contains(w)));
    assert!(drawn.iter().any(|w| *w < 2 * S) && drawn.iter().any(|w| *w > 4 * S));
    for key in ["ad02", "ad56", "ad76"] {
        assert!(waits(key).iter().all(|w| *w == 5 * S), "{key}");
    }
}

/// A site not asked, the image being on the disk, is not left alone.
#[test]
fn an_image_on_the_disk_takes_no_time() {
    let now = Instant::now();
    for (asked, last) in [(true, 55), (false, 0)] {
        let mut batch = Batch::new([("a", 50); 12], five(), now);
        assert_eq!(
            run(&mut batch, now, |_| Outcome::Present { asked }).last(),
            Some(&(last, 11))
        );
    }
}

/// Between a manifest and its image, the other sites are asked.
#[test]
fn a_manifest_does_not_hold_the_other_sites() {
    let now = Instant::now();
    let mut batch = Batch::new([("a", 50), ("b", 50), ("c", 50)], five(), now);
    let read = std::cell::RefCell::new(std::collections::HashSet::new());
    let answer = |i| {
        if i < 2 && read.borrow_mut().insert(i) {
            Outcome::Located
        } else {
            Outcome::Downloaded
        }
    };
    assert_eq!(
        run(&mut batch, now, answer),
        [(0, 0), (0, 1), (0, 2), (5, 0), (5, 1)]
    );
}

#[test]
fn a_site_gives_no_more_than_its_limit() {
    let now = Instant::now();
    let mut batch = Batch::new([("a", 2), ("a", 2), ("a", 2), ("b", 50)], five(), now);
    let items: Vec<usize> = run(&mut batch, now, |_| Outcome::Downloaded)
        .into_iter()
        .map(|(_, i)| i)
        .collect();
    assert_eq!(items, [0, 3, 1]);
    assert_eq!(batch.left(), [(2, Left::Limit)]);
}

#[test]
fn a_site_that_refuses_is_not_asked_again() {
    let now = Instant::now();
    let items = [("a", 50), ("a", 50), ("b", 50), ("b", 50)];
    let mut batch = Batch::new(items, five(), now);
    let answer = |i| {
        if i == 0 {
            Outcome::Refused
        } else {
            Outcome::Downloaded
        }
    };
    assert_eq!(run(&mut batch, now, answer), [(0, 0), (0, 2), (5, 3)]);
    assert_eq!(batch.left(), [(1, Left::Stopped)]);
}

#[test]
fn a_site_is_left_after_three_failures_in_a_row() {
    let now = Instant::now();
    let mut batch = Batch::new([("a", 50); 7], five(), now);
    // The third item breaks the row.
    let answer = |i| {
        if i == 2 {
            Outcome::Downloaded
        } else {
            Outcome::Failed
        }
    };
    assert_eq!(run(&mut batch, now, answer).len(), 6);
    assert_eq!(batch.left(), [(6, Left::Stopped)]);
}

#[test]
fn a_site_that_asks_to_slow_down_is_asked_again_later() {
    let start = Instant::now();
    let mut batch = Batch::new([("a", 50), ("a", 50)], five(), start);
    let mut now = start;
    // The time the site gives, then 60 and 120 seconds: the times of the second and third attempts.
    for (asked, wait) in [(Some(20 * S), 20), (None, 60), (None, 120)] {
        assert_eq!(batch.next(now), Step::Fetch(0));
        assert!(!batch.done(Outcome::SlowDown(asked), now));
        let wait = wait * S;
        assert_eq!(batch.next(now), Step::Wait(wait, Why::SlowDown));
        now += wait;
    }
    assert_eq!(batch.next(now), Step::Fetch(0));
    assert!(batch.done(Outcome::SlowDown(None), now));
    assert_eq!(batch.next(now), Step::Done);
    assert_eq!(batch.left(), [(1, Left::Stopped)]);

    // Too long a wait: the site is left at once.
    let mut batch = Batch::new([("a", 50)], five(), start);
    assert_eq!(batch.next(start), Step::Fetch(0));
    assert!(batch.done(Outcome::SlowDown(Some(3600 * S)), start));
    assert_eq!(batch.next(start), Step::Done);
}

#[test]
fn the_sites_of_a_batch() {
    let nord = "https://archivesdepartementales.lenord.fr/ark:/33518/zsynthetic01/01234567-89ab-4cde-8f01-23456789abcd";
    assert_eq!(batch_site(nord), Some(("ad59", 10)));
    let aisne = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/12";
    assert_eq!(batch_site(aisne), Some(("ad02", 50)));
    // The Vendée refuses Saga; Geneanet too.
    let vendee = "https://etatcivil-archives.vendee.fr/ark:/22574/s0001";
    assert_eq!(batch_site(vendee), None);
    assert_eq!(
        batch_site("https://www.geneanet.org/registres/view/1000001/12"),
        None
    );
}

/// The web media of an archive follow its rules; another site is known by its host.
#[test]
fn sites_of_web_media() {
    let site = |url| web_site(url);
    assert_eq!(
        site("https://archivesdepartementales.lenord.fr/a.jpg"),
        ("ad59".to_owned(), 10)
    );
    assert_eq!(
        site("https://archives.aisne.fr/a.jpg"),
        ("ad02".to_owned(), 50)
    );
    assert_eq!(
        site("https://Photos.example/a.jpg?t=1"),
        ("photos.example".to_owned(), 50)
    );
    assert!(is_archive("https://etatcivil-archives.vendee.fr/a.jpg"));
    assert!(!is_archive("https://gw.geneanet.org/a.jpg"));
    assert!(!is_archive("https://photos.example/a.jpg"));
    // Neither the archives nor Geneanet are asked for a preview.
    assert!(only_on_request(
        "https://etatcivil-archives.vendee.fr/a.jpg"
    ));
    assert!(only_on_request("https://gw.geneanet.org/a.jpg?t=1"));
    assert!(only_on_request("https://static.geneanet.org/a.jpg"));
    assert!(!only_on_request("https://notgeneanet.org/a.jpg"));
    assert!(!only_on_request("https://photos.example/a.jpg"));
}
