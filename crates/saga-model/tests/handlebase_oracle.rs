//! Compares the handle mixins (`CitationBase`, `NoteBase`, `TagBase`, `PrivacyBase`) with gramps/gen/lib on the cases that `port/tools/oracle/handlebase_fixture.py` recorded: an object with one child, random handle lists with repeats and empty handles, and one operation each.

use saga_model::citationbase::CitationBase;
use saga_model::notebase::NoteBase;
use saga_model::privacybase::PrivacyBase;
use saga_model::tagbase::TagBase;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/handlebase_oracle.json");

#[derive(Default)]
struct Child {
    citations: Vec<String>,
    notes: Vec<String>,
}

impl CitationBase for Child {
    fn citation_list(&self) -> &Vec<String> {
        &self.citations
    }
    fn citation_list_mut(&mut self) -> &mut Vec<String> {
        &mut self.citations
    }
}

impl NoteBase for Child {
    fn note_list(&self) -> &Vec<String> {
        &self.notes
    }
    fn note_list_mut(&mut self) -> &mut Vec<String> {
        &mut self.notes
    }
}

#[derive(Default)]
struct Obj {
    citations: Vec<String>,
    notes: Vec<String>,
    tags: Vec<String>,
    child: Child,
}

impl CitationBase for Obj {
    fn citation_list(&self) -> &Vec<String> {
        &self.citations
    }
    fn citation_list_mut(&mut self) -> &mut Vec<String> {
        &mut self.citations
    }
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        vec![&self.child]
    }
    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        vec![&mut self.child]
    }
}

impl NoteBase for Obj {
    fn note_list(&self) -> &Vec<String> {
        &self.notes
    }
    fn note_list_mut(&mut self) -> &mut Vec<String> {
        &mut self.notes
    }
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        vec![&self.child]
    }
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        vec![&mut self.child]
    }
}

impl TagBase for Obj {
    fn tag_list(&self) -> &Vec<String> {
        &self.tags
    }
    fn tag_list_mut(&mut self) -> &mut Vec<String> {
        &mut self.tags
    }
}

struct Private(bool);

impl PrivacyBase for Private {
    fn private(&self) -> bool {
        self.0
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.0
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("list")
        .iter()
        .map(|s| s.as_str().expect("string").to_owned())
        .collect()
}

fn snapshot(obj: &Obj) -> Value {
    json!({
        "citations": obj.citations,
        "notes": obj.notes,
        "tags": obj.tags,
        "child_citations": obj.child.citations,
        "child_notes": obj.child.notes,
    })
}

#[test]
fn handle_bases_match_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("fixture");
    let mut mismatches = Vec::new();
    for (n, case) in fixture["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .enumerate()
    {
        let start = &case["start"];
        let mut obj = Obj {
            citations: strings(&start["citations"]),
            notes: strings(&start["notes"]),
            tags: strings(&start["tags"]),
            child: Child {
                citations: strings(&start["child_citations"]),
                notes: strings(&start["child_notes"]),
            },
        };
        let (op, kind) = (
            case["op"].as_str().expect("op"),
            case["kind"].as_str().expect("kind"),
        );
        let (h1, h2) = (
            case["h1"].as_str().expect("h1"),
            case["h2"].as_str().expect("h2"),
        );
        let list = strings(&case["list"]);
        let result: Value = match (op, kind) {
            ("add", "citation") => json!(obj.add_citation(h1.to_owned())),
            ("add", "note") => json!(obj.add_note(h1.to_owned())),
            ("add", _) => {
                obj.add_tag(h1.to_owned());
                Value::Null
            }
            ("remove", "citation") => {
                obj.remove_citation_references(&list);
                Value::Null
            }
            ("remove", "note") => {
                obj.remove_note_references(&list);
                Value::Null
            }
            ("remove", _) => {
                for h in &list {
                    obj.remove_tag(h);
                }
                Value::Null
            }
            ("replace", "citation") => {
                obj.replace_citation_references(h1, h2);
                Value::Null
            }
            ("replace", "note") => {
                obj.replace_note_references(h1, h2);
                Value::Null
            }
            ("replace", _) => {
                obj.replace_tag_references(h1, h2);
                Value::Null
            }
            ("merge", _) => {
                let other = Obj {
                    citations: list.clone(),
                    notes: list.clone(),
                    tags: list.clone(),
                    child: Child::default(),
                };
                match kind {
                    "citation" => obj.merge_citation_list(&other),
                    "note" => obj.merge_note_list(&other),
                    _ => obj.merge_tag_list(&other),
                }
                Value::Null
            }
            ("has", "citation") => json!(obj.has_citation_reference(h1)),
            ("has", "note") => json!(obj.has_note_reference(h1)),
            ("has", _) => json!(obj.tags.iter().any(|t| t == h1)),
            ("all", _) => json!(obj.get_all_citation_lists()),
            ("referenced", k) => {
                let refs = match k {
                    "citation" => obj.get_referenced_citation_handles(),
                    "note" => obj.get_referenced_note_handles(),
                    _ => obj.get_referenced_tag_handles(),
                };
                json!(refs.iter().map(|(c, h)| [c, h]).collect::<Vec<_>>())
            }
            ("remove_note", _) => {
                obj.remove_note(h1);
                Value::Null
            }
            ("remove_tag", _) => json!(obj.remove_tag(h1)),
            other => panic!("unknown operation {other:?}"),
        };
        if result != case["result"] || snapshot(&obj) != case["end"] {
            mismatches.push(format!(
                "case {n}: {op} {kind} {h1:?} {h2:?} {list:?} on {start}\n  Gramps {} {}\n  Saga   {result} {}",
                case["result"],
                case["end"],
                snapshot(&obj)
            ));
        }
    }
    for row in fixture["privacy"].as_array().expect("privacy") {
        let (a, b, expected) = (
            row[0].as_bool().expect("a"),
            row[1].as_bool().expect("b"),
            row[2].as_bool().expect("merged"),
        );
        let mut x = Private(a);
        x.merge_privacy(&Private(b));
        assert_eq!(x.0, expected, "_merge_privacy({a}, {b})");
    }
    assert!(
        mismatches.is_empty(),
        "{} mismatches, first:\n{}",
        mismatches.len(),
        mismatches
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
