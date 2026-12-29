//! The preview of "Tidy the transcriptions": the texts kept with the images, and the record each goes to.

use std::collections::HashMap;
use std::path::PathBuf;

use saga_calc::tool::duplicaterecords::subjects;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::mediaref::MediaRef;
use saga_usecases::labels::record_title;
use saga_usecases::media::MediaPaths;
use saga_usecases::tidy_transcriptions::{Case, Found, Move, Plan};

use crate::i18n::tr;
use crate::records::lines::{MediaLine, citations, media_line};

/// A line of the preview: texts, the records they may be of, and the one chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub found: Found,
    /// Each record in words: "Birth of Jean Martin" and its source, page and number.
    pub names: Vec<(String, String)>,
    /// The record the texts go to; they stay on their image when `None`.
    pub choice: Option<usize>,
}

/// The preview.
#[derive(Clone)]
pub struct TranscriptionsModel {
    pub lines: Vec<Line>,
    /// The texts that stay on an image no citation refers to.
    pub staying: usize,
    /// The images, for their thumbnails.
    pub media: Vec<MediaLine>,
    pub paths: MediaPaths,
    pub thumbs: HashMap<Handle, PathBuf>,
}

impl TranscriptionsModel {
    /// Only the texts of an image that shows one record, which has no other text, are ticked at first.
    pub fn new(db: &DbGeneric, plan: Plan) -> Self {
        let lines: Vec<Line> = plan
            .found
            .into_iter()
            .map(|found| Line {
                names: found.records.iter().map(|(r, _)| name(db, r)).collect(),
                choice: (found.case == Case::One).then_some(0),
                found,
            })
            .collect();
        let media = lines
            .iter()
            .flat_map(|line| &line.found.texts)
            .filter_map(|text| {
                let mut media_ref = MediaRef::new();
                media_ref.r#ref = Some(text.media.clone());
                media_line(db, &media_ref)
            })
            .collect();
        TranscriptionsModel {
            lines,
            staying: plan.staying,
            media,
            paths: MediaPaths::of(db),
            thumbs: HashMap::new(),
        }
    }

    /// Choose the record at `choice` for a line, or none when it is the one chosen.
    pub fn choose(&mut self, line: usize, choice: usize) {
        if let Some(line) = self.lines.get_mut(line) {
            line.choice = (line.choice != Some(choice)).then_some(choice);
        }
    }

    /// The moves chosen.
    pub fn moves(&self) -> Vec<Move> {
        let chosen = self.lines.iter().filter_map(|line| {
            let (citation, _) = line.found.records.get(line.choice?)?;
            Some(Move {
                media: line.found.texts.iter().map(|t| t.media.clone()).collect(),
                citation: citation.clone(),
            })
        });
        chosen.collect()
    }
}

fn name(db: &DbGeneric, citation: &Handle) -> (String, String) {
    let title = record_title(&subjects(db, citation)).unwrap_or_else(|| tr("Record"));
    let cited = citations(db, std::slice::from_ref(citation)).pop();
    (title, cited.map(|line| line.text).unwrap_or_default())
}
