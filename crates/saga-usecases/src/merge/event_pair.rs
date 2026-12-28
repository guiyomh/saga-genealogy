//! The birth, the death or the marriage that both objects of a merge have, chosen on its own line (a Saga addition: `port/notes.md`, M9, "The birth, the death and the marriage are chosen in the merge").
//!
//! The event chosen stays and takes in the other (`MergeEventQuery`): what `Event.merge` combines, sources, notes, media, attributes and tags, and what is missing in it, its date, its place or its description. Or both stay, as Gramps' merge does.

use saga_calc::ReadDb;
use saga_calc::merge::{MergeError, MergeEventQuery};
use saga_db::DbTxn;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;

use super::{Side, event_text, handle};
use crate::i18n::tr;
use crate::labels::place_of;

/// What stays of a line where both objects say something: one side, or, for an event, both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    One(Side),
    Both,
}

/// The same event of both objects: their births, their deaths or their marriages.
#[derive(Debug, Clone)]
pub(super) struct EventPair {
    /// The place of the event in the list of each object.
    at: [usize; 2],
    events: [Event; 2],
    texts: [String; 2],
    /// The date and the place of each, as they are shown.
    shown: [(String, String); 2],
    /// What the user chose; the most precise date until then.
    chosen: Option<Keep>,
}

/// The event that stays, filled in from the one that goes.
#[derive(Debug, Clone)]
pub(super) struct Union {
    stays: Event,
    goes: Event,
}

/// How precisely the date of an event is known: nothing, something vague (a text, "about", a range, an estimate), a year, a month, a day.
fn precision(event: &Event) -> u8 {
    let date = &event.date;
    if date.is_empty() {
        0
    } else if date.get_modifier() != Default::default() || date.get_quality() != Default::default()
    {
        1
    } else {
        2 + u8::from(date.get_month_valid())
            + u8::from(date.get_month_valid() && date.get_day_valid())
    }
}

/// Whether a date says nothing, not even a text that could not be read.
fn no_date(event: &Event) -> bool {
    event.date.is_empty() && event.date.get_text().is_empty()
}

impl EventPair {
    /// The pair of the events at `at` in the two lists. `None` when one is missing, or when there is nothing to unite: the two objects share one of the events, or do not have the same role in them.
    pub(super) fn new(
        db: &dyn ReadDb,
        lists: [&[EventRef]; 2],
        at: [Option<usize>; 2],
    ) -> Option<Self> {
        let at = [at[0]?, at[1]?];
        let refs = [lists[0].get(at[0])?, lists[1].get(at[1])?];
        let shared = |list: &[EventRef], r: &EventRef| list.iter().any(|x| x.r#ref == r.r#ref);
        if shared(lists[0], refs[1])
            || shared(lists[1], refs[0])
            || !refs[0].role.eq_type(&refs[1].role)
        {
            return None;
        }
        let event = |r: &EventRef| db.get_event_from_handle(r.r#ref.as_ref()?).ok();
        let events = [event(refs[0])?, event(refs[1])?];
        let descriptions = events.each_ref().map(|e| e.description.trim());
        // A description is lost only when the two differ: it is then part of what the user compares.
        let differ =
            descriptions.iter().all(|d| !d.is_empty()) && descriptions[0] != descriptions[1];
        let texts = events.each_ref().map(|e| {
            let text = event_text(db, e);
            match (differ, text.is_empty()) {
                (false, _) => text,
                (true, true) => e.description.trim().to_owned(),
                (true, false) => format!("{text}, {}", e.description.trim()),
            }
        });
        let shown = events
            .each_ref()
            .map(|e| (saga_model::datebase::get_date(e), place_of(db, e)));
        Some(EventPair {
            at,
            shown,
            events,
            texts,
            chosen: None,
        })
    }

    pub(super) fn texts(&self) -> &[String; 2] {
        &self.texts
    }

    /// Where the event is in the list of `side`.
    pub(super) fn index(&self, side: Side) -> usize {
        self.at[side.index()]
    }

    /// Whether the user has something to choose: the two events do not read the same.
    pub(super) fn choosable(&self) -> bool {
        self.texts[0] != self.texts[1]
    }

    pub(super) fn choose(&mut self, keep: Keep) {
        if self.choosable() {
            self.chosen = Some(keep);
        }
    }

    /// What stays: the user's choice, or the event with the most precise date, or that of the base.
    pub(super) fn keep(&self, base: Side) -> Keep {
        self.chosen.unwrap_or_else(|| {
            let of = |side: Side| precision(&self.events[side.index()]);
            Keep::One(if of(base.other()) > of(base) {
                base.other()
            } else {
                base
            })
        })
    }

    /// The two events as one, or `None` when both stay.
    pub(super) fn union(&self, base: Side) -> Option<Union> {
        let Keep::One(side) = self.keep(base) else {
            return None;
        };
        let mut stays = self.events[side.index()].clone();
        let goes = self.events[side.other().index()].clone();
        if no_date(&stays) {
            stays.date = goes.date.clone();
        }
        if stays.place.is_empty() {
            stays.place.clone_from(&goes.place);
        }
        if stays.description.trim().is_empty() {
            stays.description.clone_from(&goes.description);
        }
        Some(Union { stays, goes })
    }

    /// What the choice does, in a sentence or two.
    pub(super) fn hint(&self, base: Side) -> String {
        let Keep::One(side) = self.keep(base) else {
            return tr("Both events will be kept.");
        };
        let (stays, goes) = (
            &self.events[side.index()],
            &self.events[side.other().index()],
        );
        let mut hint = Vec::new();
        if no_date(stays) && !no_date(goes) {
            hint.push(tr(
                "The date, missing here, is taken from the other record.",
            ));
        }
        if stays.place.is_empty() && !goes.place.is_empty() {
            hint.push(tr(
                "The place, missing here, is taken from the other record.",
            ));
        }
        hint.push(tr("The sources, notes and media of both are combined."));
        hint.join(" ")
    }
}

impl Union {
    /// Make `object` refer to the event that stays, where it refers to the one that goes.
    pub(super) fn apply(&self, object: &mut impl BasicPrimaryObject) {
        object.replace_handle_reference("Event", &handle(&self.goes), &handle(&self.stays));
    }

    /// Unite the two events in the tree, for everyone who refers to them.
    pub(super) fn execute(self, db: &mut DbGeneric, trans: &mut DbTxn) -> Result<(), MergeError> {
        MergeEventQuery::new(db, self.stays, self.goes).execute_in(trans)
    }
}

/// The text of a birth, a death or a marriage once merged, for the "After the merge" lines. Without a pair, that of the base, or that of the other when it is `taken`.
pub(super) fn after(pair: Option<&EventPair>, base: Side, texts: [&str; 2], taken: bool) -> String {
    let (kept, other) = (texts[base.index()], texts[base.other().index()]);
    match pair {
        None if kept.is_empty() && taken => other.to_owned(),
        None => kept.to_owned(),
        Some(pair) => match pair.keep(base) {
            Keep::Both => [kept, other]
                .into_iter()
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join(&format!(" {} ", tr("and"))),
            Keep::One(side) => {
                let (stays, goes) = (&pair.shown[side.index()], &pair.shown[side.other().index()]);
                let first =
                    |a: &String, b: &String| if a.is_empty() { b.clone() } else { a.clone() };
                [first(&stays.0, &goes.0), first(&stays.1, &goes.1)]
                    .into_iter()
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        },
    }
}

/// The events that the pairs unite.
pub(super) fn unions<'a>(
    pairs: impl IntoIterator<Item = &'a Option<EventPair>>,
    base: Side,
) -> Vec<Union> {
    pairs
        .into_iter()
        .flatten()
        .filter_map(|pair| pair.union(base))
        .collect()
}

/// The handles of the events of the pairs.
pub(super) fn records<'a>(pairs: impl IntoIterator<Item = &'a Option<EventPair>>) -> Vec<Handle> {
    pairs
        .into_iter()
        .flatten()
        .flat_map(|pair| pair.events.each_ref().map(handle))
        .collect()
}
