//! Replaying recorded calls into a text document: the calls of [`super::recording`] (and of `port/tools/oracle/recording_doc.py`) played into any [`TextDoc`], so that a sequence recorded from Gramps can be written by each of Saga's documents and compared with what Gramps' own documents wrote.
//!
//! Each call is a JSON list: the method name, then its arguments, as the recording documents write them, with two richer forms: `write_styled_note` may give its note as the object state of a `StyledText` (`StyledText.get_object_state()`) instead of its plain string, and `write_markup` is `["write_markup", text, [tag states], mark]`. `open` and `close` are left to the caller, which knows the file.

use saga_model::baseobj::FromState;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use serde_json::Value;

use super::textdoc::{IndexMark, TextDoc};

/// A recorded call that cannot be played: an argument missing or of another kind, a method that is not known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayError(pub String);

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ReplayError {}

impl From<String> for ReplayError {
    fn from(text: String) -> Self {
        ReplayError(text)
    }
}

impl From<&str> for ReplayError {
    fn from(text: &str) -> Self {
        ReplayError(text.to_owned())
    }
}

fn arg(call: &[Value], i: usize) -> &Value {
    call.get(i).unwrap_or(&Value::Null)
}

fn text(call: &[Value], i: usize) -> Result<&str, ReplayError> {
    arg(call, i)
        .as_str()
        .ok_or_else(|| format!("argument {i} of {call:?}: a string expected").into())
}

fn opt_text(call: &[Value], i: usize) -> Option<&str> {
    arg(call, i).as_str()
}

fn flag(call: &[Value], i: usize) -> bool {
    arg(call, i).as_bool().unwrap_or(false)
}

fn mark(call: &[Value], i: usize) -> Option<IndexMark> {
    let m = arg(call, i).as_array()?;
    Some(IndexMark::new(
        m.first()?.as_str()?,
        m.get(1)?.as_i64()?,
        m.get(2)?.as_i64()?,
    ))
}

fn styled(value: &Value) -> Result<StyledText, ReplayError> {
    match value {
        Value::String(s) => Ok(StyledText::new(s.clone(), Vec::new())),
        state => {
            let mut st = StyledText::new("", Vec::new());
            st.set_object_state(state).map_err(|e| e.0)?;
            Ok(st)
        }
    }
}

/// Play `calls` into `doc`, in order.
pub fn replay(doc: &mut dyn TextDoc, calls: &[Value]) -> Result<(), ReplayError> {
    for call in calls {
        let call = call
            .as_array()
            .ok_or_else(|| format!("{call}: a list expected"))?;
        let name = call
            .first()
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{call:?}: no method name"))?;
        match name {
            "open" | "close" => {}
            "page_break" => doc.page_break(),
            "start_bold" => doc.start_bold(),
            "end_bold" => doc.end_bold(),
            "start_superscript" => doc.start_superscript(),
            "end_superscript" => doc.end_superscript(),
            "start_paragraph" => doc.start_paragraph(text(call, 1)?, opt_text(call, 2)),
            "end_paragraph" => doc.end_paragraph(),
            "start_table" => doc.start_table(text(call, 1)?, text(call, 2)?),
            "end_table" => doc.end_table(),
            "start_row" => doc.start_row(),
            "end_row" => doc.end_row(),
            "start_cell" => {
                doc.start_cell(text(call, 1)?, arg(call, 2).as_u64().unwrap_or(1) as usize)
            }
            "end_cell" => doc.end_cell(),
            "write_text" => doc.write_text(text(call, 1)?, mark(call, 2).as_ref(), flag(call, 3)),
            "write_text_citation" => {
                doc.write_text_citation(text(call, 1)?, mark(call, 2).as_ref(), flag(call, 3))
            }
            "write_markup" => {
                let mut tags = Vec::new();
                for state in arg(call, 2).as_array().into_iter().flatten() {
                    let mut tag = StyledTextTag::default();
                    tag.set_object_state(state).map_err(|e| e.0)?;
                    tags.push(tag);
                }
                doc.write_markup(text(call, 1)?, &tags, mark(call, 3).as_ref());
            }
            "write_styled_note" => doc.write_styled_note(
                &styled(arg(call, 1))?,
                arg(call, 2).as_i64().unwrap_or(0),
                text(call, 3)?,
                flag(call, 4),
                flag(call, 5),
            ),
            "add_media" => {
                let crop = arg(call, 7).as_array().and_then(|c| {
                    let v: Vec<i64> = c.iter().filter_map(Value::as_i64).collect();
                    <[i64; 4]>::try_from(v).ok()
                });
                doc.add_media(
                    text(call, 1)?,
                    text(call, 2)?,
                    arg(call, 3).as_f64().unwrap_or(0.0),
                    arg(call, 4).as_f64().unwrap_or(0.0),
                    opt_text(call, 5).unwrap_or(""),
                    opt_text(call, 6),
                    crop,
                );
            }
            "start_link" => doc.start_link(text(call, 1)?),
            "stop_link" => doc.stop_link(),
            "start_underline" => doc.start_underline(),
            "stop_underline" => doc.stop_underline(),
            "insert_toc" => doc.insert_toc(),
            "insert_index" => doc.insert_index(),
            "toc_title" => doc.set_toc_title(text(call, 1)?),
            "index_title" => doc.set_index_title(text(call, 1)?),
            other => return Err(format!("unknown call {other}").into()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docgen::recording::RecordingTextDoc;
    use crate::docgen::stylesheet::StyleSheet;
    use serde_json::json;

    #[test]
    fn a_recording_replays_into_the_same_calls() {
        let calls = vec![
            json!(["start_paragraph", "Title", null]),
            json!(["write_text", "Garner", ["Garner", 0, 1], false]),
            json!(["end_paragraph"]),
            json!(["start_table", "t", "Table"]),
            json!(["start_row"]),
            json!(["start_cell", "Cell", 2]),
            json!(["start_bold"]),
            json!(["end_bold"]),
            json!(["end_cell"]),
            json!(["end_row"]),
            json!(["end_table"]),
            json!(["write_styled_note", "a note", 1, "Note", false, true]),
            json!([
                "add_media",
                "a.jpg",
                "left",
                4.0,
                3.0,
                "",
                null,
                [10, 20, 30, 40]
            ]),
            json!(["page_break"]),
            json!(["toc_title", "Contents"]),
            json!(["insert_toc"]),
            json!(["index_title", "Index"]),
            json!(["insert_index"]),
        ];
        let mut doc = RecordingTextDoc::new(&StyleSheet::new(), None);
        replay(&mut doc, &calls).unwrap();
        assert_eq!(doc.calls, calls);
    }

    #[test]
    fn a_styled_note_replays_with_its_tags() {
        struct Notes(RecordingTextDoc, Vec<StyledText>);
        let note = json!({
            "_class": "StyledText",
            "string": "bold here",
            "tags": [{"_class": "StyledTextTag", "name": {"_class": "StyledTextTagType", "value": 0, "string": ""}, "value": null, "ranges": [[0, 4]]}]
        });
        let mut doc = Notes(RecordingTextDoc::new(&StyleSheet::new(), None), Vec::new());
        impl crate::docgen::basedoc::Doc for Notes {
            fn base(&self) -> &crate::docgen::basedoc::BaseDoc {
                self.0.base()
            }
            fn base_mut(&mut self) -> &mut crate::docgen::basedoc::BaseDoc {
                self.0.base_mut()
            }
            fn open(&mut self, _: &str) -> std::io::Result<()> {
                Ok(())
            }
            fn close(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        impl TextDoc for Notes {
            fn page_break(&mut self) {}
            fn start_bold(&mut self) {}
            fn end_bold(&mut self) {}
            fn start_superscript(&mut self) {}
            fn end_superscript(&mut self) {}
            fn start_paragraph(&mut self, _: &str, _: Option<&str>) {}
            fn end_paragraph(&mut self) {}
            fn start_table(&mut self, _: &str, _: &str) {}
            fn end_table(&mut self) {}
            fn start_row(&mut self) {}
            fn end_row(&mut self) {}
            fn start_cell(&mut self, _: &str, _: usize) {}
            fn end_cell(&mut self) {}
            fn write_text(&mut self, _: &str, _: Option<&IndexMark>, _: bool) {}
            fn write_styled_note(&mut self, s: &StyledText, _: i64, _: &str, _: bool, _: bool) {
                self.1.push(s.clone());
            }
            fn add_media(
                &mut self,
                _: &str,
                _: &str,
                _: f64,
                _: f64,
                _: &str,
                _: Option<&str>,
                _: Option<crate::docgen::textdoc::Crop>,
            ) {
            }
        }
        replay(
            &mut doc,
            &[json!(["write_styled_note", note, 0, "Note", false, false])],
        )
        .unwrap();
        assert_eq!(doc.1[0].string, "bold here");
        assert_eq!(doc.1[0].tags[0].ranges, vec![(0, 4)]);
    }
}
