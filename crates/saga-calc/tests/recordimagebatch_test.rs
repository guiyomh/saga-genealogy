//! The order and the pace of a batch of record images (`saga_calc::tool::recordimagebatch`, a Saga addition). The clock is the test's.

use std::time::{Duration, Instant};

use saga_calc::tool::recordimagebatch::{Batch, Left, Outcome, Pace, Step, Why, batch_site};

const S: Duration = Duration::from_secs(1);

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
    let mut batch = Batch::new(items, Pace::default(), now);
    assert_eq!(
        run(&mut batch, now, |_| Outcome::Downloaded),
        [(0, 0), (0, 3), (0, 4), (5, 1), (10, 2)]
    );
    assert!(batch.left().is_empty());
}

#[test]
fn the_batch_rests_every_ten_images() {
    let now = Instant::now();
    let mut batch = Batch::new([("a", 50); 12], Pace::default(), now);
    let times: Vec<u64> = run(&mut batch, now, |_| Outcome::Downloaded)
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    assert_eq!(times, [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 75, 80]);
    // Images already on the disk do not count.
    let mut batch = Batch::new([("a", 50); 12], Pace::default(), now);
    assert_eq!(
        run(&mut batch, now, |_| Outcome::Present).last(),
        Some(&(55, 11))
    );
}

#[test]
fn a_site_gives_no_more_than_its_limit() {
    let now = Instant::now();
    let mut batch = Batch::new(
        [("a", 2), ("a", 2), ("a", 2), ("b", 50)],
        Pace::default(),
        now,
    );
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
    let mut batch = Batch::new(items, Pace::default(), now);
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
    let mut batch = Batch::new([("a", 50); 7], Pace::default(), now);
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
    let mut batch = Batch::new([("a", 50), ("a", 50)], Pace::default(), start);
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
    let mut batch = Batch::new([("a", 50)], Pace::default(), start);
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
