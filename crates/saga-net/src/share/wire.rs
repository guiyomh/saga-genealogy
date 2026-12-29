//! What two computers say to each other about a shared tree, as JSON: each message has a type here, and serde writes and reads it.
//!
//! A Saga addition, not a port. The JSON on the wire is described in `port/notes.md` (M9); a field that a message lacks takes its default, and a message of a later version is [`Event::Later`], so two versions of one protocol number still hear each other.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Lock, Refusal};

/// What the owner's side says on the stream of events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(super) enum Event {
    /// The name of the tree.
    Tree {
        #[serde(default)]
        title: String,
    },
    /// Whether this guest may change the tree.
    Rights {
        #[serde(default)]
        write: bool,
    },
    /// The records being edited, by whom.
    Locks {
        #[serde(default)]
        locks: Vec<Lock>,
    },
    /// Who is there, the owner first.
    People {
        #[serde(default)]
        people: Vec<String>,
    },
    /// A change written to the tree, with its number.
    Change {
        #[serde(default)]
        number: u64,
        /// The guest who made it, or empty for the owner.
        #[serde(default)]
        by: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        change: Value,
    },
    /// The tree changed as a whole: it is read again.
    Changed,
    /// This guest is not invited any more.
    Revoked,
    /// The owner stopped sharing.
    Stopped,
    /// Nothing happened: the connection is alive.
    Ping,
    /// What a later version says.
    #[serde(other)]
    Later,
}

impl Event {
    /// The event of a line of the stream; one that cannot be understood is [`Event::Later`].
    pub(super) fn of(value: Value) -> Event {
        serde_json::from_value(value).unwrap_or(Event::Later)
    }
}

/// The body of `/guests` and `/events`: the name the guest gives.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct Named {
    #[serde(default)]
    pub name: Option<String>,
}

/// The body of `/media`: the path of a file of the tree.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct MediaAsked {
    #[serde(default)]
    pub path: String,
}

/// What a guest says of the file sent to `/files`, in the header [`super::http::FILE_HEADER`]: the body is the file itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSent {
    /// Its name on the guest's computer.
    #[serde(default)]
    pub name: String,
    /// The image of a record: the address of the record, or nothing when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<String>,
}

/// The answer to a file sent: the path its media object is to have.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct FileKept {
    pub path: String,
}

/// The body of `/locks`: the records the guest is editing.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Held {
    pub handles: Vec<String>,
}

/// The answer to a change or a hold: the number of the last change.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Numbered {
    pub number: u64,
}

/// The answer to a guest who came with the right code: who they are from now on.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Admitted {
    pub id: String,
    #[serde(with = "hex_key")]
    pub key: super::secure::Key,
}

/// An answer with nothing to say: `{}`.
#[derive(Debug, Serialize)]
pub(super) struct Nothing {}

/// A refusal as it is sent. A refusal a later version adds is read as "busy".
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "refused", rename_all = "kebab-case")]
enum Refused {
    Locked {
        #[serde(default)]
        by: String,
    },
    Changed,
    ReadOnly,
    Media,
    Kind,
    TooLong,
    NotKept,
    #[serde(other)]
    Busy,
}

impl Serialize for Refusal {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let refused = match self {
            Refusal::Locked(name) => Refused::Locked { by: name.clone() },
            Refusal::Changed => Refused::Changed,
            Refusal::ReadOnly => Refused::ReadOnly,
            Refusal::Media => Refused::Media,
            Refusal::Kind => Refused::Kind,
            Refusal::TooLong => Refused::TooLong,
            Refusal::NotKept => Refused::NotKept,
            // What the guest's side says by itself is never sent.
            Refusal::Busy | Refusal::Cut | Refusal::Earlier | Refusal::Revoked => Refused::Busy,
        };
        refused.serialize(serializer)
    }
}

impl Refusal {
    /// The refusal of an answer; one that cannot be understood is "busy".
    pub(super) fn of(value: Value) -> Refusal {
        match serde_json::from_value(value).unwrap_or(Refused::Busy) {
            Refused::Locked { by } => Refusal::Locked(by),
            Refused::Changed => Refusal::Changed,
            Refused::ReadOnly => Refusal::ReadOnly,
            Refused::Media => Refusal::Media,
            Refused::Kind => Refusal::Kind,
            Refused::TooLong => Refusal::TooLong,
            Refused::NotKept => Refusal::NotKept,
            Refused::Busy => Refusal::Busy,
        }
    }
}

/// A key as 64 hexadecimal digits.
pub(crate) mod hex_key {
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::share::secure::{self, Key};

    pub(crate) fn serialize<S: Serializer>(key: &Key, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&secure::to_hex(key))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Key, D::Error> {
        let text = String::deserialize(deserializer)?;
        secure::key_from_hex(&text).ok_or_else(|| serde::de::Error::custom("not a key"))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The JSON of each message is the one of protocol 3, written by hand before serde.
    #[test]
    fn the_messages_keep_their_json() {
        let said = |event: &Event| serde_json::to_value(event).unwrap();
        let lock = Lock {
            id: "g1".to_owned(),
            name: "Marie".to_owned(),
            handles: vec!["h1".to_owned()],
        };
        let events = [
            (
                Event::Tree {
                    title: "Moreau".to_owned(),
                },
                json!({"type": "tree", "title": "Moreau"}),
            ),
            (
                Event::Rights { write: true },
                json!({"type": "rights", "write": true}),
            ),
            (
                Event::Locks { locks: vec![lock] },
                json!({"type": "locks", "locks": [{"id": "g1", "name": "Marie", "handles": ["h1"]}]}),
            ),
            (
                Event::People {
                    people: vec!["Paul".to_owned()],
                },
                json!({"type": "people", "people": ["Paul"]}),
            ),
            (
                Event::Change {
                    number: 4,
                    by: "g1".to_owned(),
                    name: "Marie".to_owned(),
                    change: json!({"handle": "h1"}),
                },
                json!({"type": "change", "number": 4, "by": "g1", "name": "Marie", "change": {"handle": "h1"}}),
            ),
            (Event::Changed, json!({"type": "changed"})),
            (Event::Revoked, json!({"type": "revoked"})),
            (Event::Stopped, json!({"type": "stopped"})),
            (Event::Ping, json!({"type": "ping"})),
        ];
        for (event, json) in events {
            assert_eq!(said(&event), json);
            assert_eq!(Event::of(json), event);
        }
        assert_eq!(serde_json::to_string(&Nothing {}).unwrap(), "{}");
        assert_eq!(
            serde_json::to_value(Numbered { number: 7 }).unwrap(),
            json!({"number": 7})
        );
        assert_eq!(
            serde_json::to_value(Held {
                handles: vec!["h1".to_owned()]
            })
            .unwrap(),
            json!({"handles": ["h1"]})
        );
    }

    #[test]
    fn what_is_not_understood_is_left_aside() {
        assert_eq!(Event::of(json!({"type": "tomorrow", "x": 1})), Event::Later);
        assert_eq!(Event::of(json!({"no": "type"})), Event::Later);
        assert_eq!(
            Event::of(json!({"type": "rights"})),
            Event::Rights { write: false }
        );
        // A change whose number is not one is not applied as the change 0.
        assert_eq!(
            Event::of(json!({"type": "change", "number": "x"})),
            Event::Later
        );
        let named: Named = serde_json::from_value(json!({})).unwrap();
        assert_eq!(named.name, None);
        assert!(serde_json::from_value::<Held>(json!({"handles": [1]})).is_err());
    }

    #[test]
    fn a_refusal_keeps_its_json() {
        let cases = [
            (
                Refusal::Locked("Marie".to_owned()),
                json!({"refused": "locked", "by": "Marie"}),
            ),
            (Refusal::Changed, json!({"refused": "changed"})),
            (Refusal::ReadOnly, json!({"refused": "read-only"})),
            (Refusal::Media, json!({"refused": "media"})),
            (Refusal::Kind, json!({"refused": "kind"})),
            (Refusal::TooLong, json!({"refused": "too-long"})),
            (Refusal::NotKept, json!({"refused": "not-kept"})),
            (Refusal::Busy, json!({"refused": "busy"})),
        ];
        for (refusal, json) in cases {
            assert_eq!(serde_json::to_value(&refusal).unwrap(), json);
            assert_eq!(Refusal::of(json), refusal);
        }
        for unsent in [Refusal::Cut, Refusal::Earlier, Refusal::Revoked] {
            assert_eq!(
                serde_json::to_value(&unsent).unwrap(),
                json!({"refused": "busy"})
            );
        }
        assert_eq!(Refusal::of(json!({})), Refusal::Busy);
        assert_eq!(Refusal::of(json!({"refused": "tomorrow"})), Refusal::Busy);
    }
}
