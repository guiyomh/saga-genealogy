//! Port of gramps/plugins/export/exportgedcom.py: the records of `GedcomWriter` other than the people and the families, and the lines that cite them.

use super::*;

impl GedcomWriter<'_> {
    /// `_sources`.
    pub(super) fn sources(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing sources"));
        for (source_id, handle) in sort_handles_by_id::<Source>(self.dbase) {
            self.progress.update(None);
            let Some(source) = self.get::<Source>(&handle) else {
                continue;
            };
            self.w(0, &format!("@{source_id}@"), "SOUR");
            self.private(1, source.private);
            if !source.title.is_empty() {
                self.w(1, "TITL", &source.title);
            }
            if !source.author.is_empty() {
                self.w(1, "AUTH", &source.author);
            }
            if !source.pubinfo.is_empty() {
                self.w(1, "PUBL", &source.pubinfo);
            }
            if !source.abbrev.is_empty() {
                self.w(1, "ABBR", &source.abbrev);
            }
            self.photos(&source.media_list, 1);
            for reporef in &source.reporef_list {
                self.reporef(reporef, 1);
            }
            self.note_references(&source.note_list, 1);
            self.change(source.change, 1);
            if self.complete {
                self.source_attributes(&source);
            } else if let Some(attr) = source
                .attribute_list
                .iter()
                .find(|a| a.r#type.string() == "_APID")
            {
                self.w(1, "_APID", &attr.value);
            }
        }
        Ok(())
    }

    /// `_reporef`.
    pub(super) fn reporef(&mut self, reporef: &RepoRef, level: usize) {
        let Some(handle) = &reporef.r#ref else { return };
        let Some(repo_id) = self.gid::<Repository>(handle) else {
            return;
        };
        self.link(level, "REPO", &repo_id);
        self.private(level + 1, reporef.private);
        self.note_references(&reporef.note_list, level + 1);
        if !reporef.call_number.is_empty() {
            self.w(level + 1, "CALN", &reporef.call_number);
            if !self.complete {
                self.w(level + 2, "MEDI", &reporef.media_type.xml_str());
            }
        }
        if self.complete {
            self.medium(level, reporef);
        }
    }

    /// `_source_ref_record`.
    pub(super) fn source_ref_record(&mut self, level: usize, citation_handle: &str) {
        self.cited(level, "SOUR", citation_handle);
    }

    /// `_source_ref_record`, under this word. `false` when nothing was written, for a citation without its source.
    pub(super) fn cited(&mut self, level: usize, token: &str, citation_handle: &str) -> bool {
        let Some(citation) = self.get::<Citation>(citation_handle) else {
            return false;
        };
        let Some(src_handle) = &citation.source_handle else {
            return false;
        };
        let Some(src_gid) = self.gid::<Source>(src_handle) else {
            return false;
        };
        self.link(level, token, &src_gid);
        self.private(level + 1, citation.private);
        if !citation.page.is_empty() {
            let page = if !self.cuts_pages {
                citation.page.clone()
            } else if self.complete {
                own::page(&citation.page)
            } else {
                citation.page.chars().take(248).collect()
            };
            self.writeln(level + 1, "PAGE", &page, 248);
        }
        let conf = citation.confidence.min(Citation::CONF_VERY_HIGH);
        if conf != Citation::CONF_NORMAL && conf != -1 {
            self.w(level + 1, "QUAY", quality(conf));
        }
        if self.complete {
            self.citation_details(level + 1, &citation);
            return true;
        }
        if !citation.date.is_empty() {
            self.w(level + 1, "DATA", "");
            self.date(level + 2, &citation.date);
        }
        if !citation.note_list.is_empty() {
            let notes: Vec<Option<Note>> = citation
                .note_list
                .iter()
                .map(|h| self.get::<Note>(h))
                .collect();
            let ref_text = notes
                .iter()
                .flatten()
                .find(|n| n.r#type.value() == NoteType::SOURCE_TEXT);
            let is_private = ref_text.is_some_and(|n| n.private);
            let ref_text = ref_text.map(|n| n.get()).unwrap_or_default();
            if !ref_text.is_empty() && citation.date.is_empty() {
                self.w(level + 1, "DATA", "");
            }
            if !ref_text.is_empty() {
                self.w(level + 2, "TEXT", &ref_text);
                self.private(level + 3, is_private);
            }
            let others: Vec<String> = notes
                .iter()
                .flatten()
                .filter(|n| n.r#type.value() != NoteType::SOURCE_TEXT)
                .filter_map(|n| n.handle.clone())
                .collect();
            self.note_references(&others, level + 1);
        }
        self.photos(&citation.media_list, level + 1);
        let even = citation
            .attribute_list
            .iter()
            .find(|a| a.r#type.string() == "EVEN")
            .map(|a| a.value.clone());
        if let Some(even) = &even {
            self.w(level + 1, "EVEN", even);
        }
        if even.is_some_and(|e| !e.is_empty())
            && let Some(role) = citation
                .attribute_list
                .iter()
                .find(|a| a.r#type.string() == "EVEN:ROLE")
        {
            self.w(level + 2, "ROLE", &role.value);
        }
        if let Some(apid) = citation
            .attribute_list
            .iter()
            .find(|a| a.r#type.string() == "_APID")
        {
            self.w(level + 1, "_APID", &apid.value);
        }
        true
    }

    /// `_notes`.
    pub(super) fn notes(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing notes"));
        for (note_cnt, (_, handle)) in sort_handles_by_id::<Note>(self.dbase)
            .into_iter()
            .enumerate()
        {
            // The progress bar moves once every `NOTES_PER_PERSON` notes.
            if note_cnt % NOTES_PER_PERSON == 0 {
                self.progress.update(None);
            }
            if let Some(note) = self.get::<Note>(&handle) {
                if self.is_written_where_cited(&handle) {
                    continue;
                }
                let gid = note
                    .get_saga_id()
                    .map(String::as_str)
                    .unwrap_or_default()
                    .to_owned();
                self.w(0, &format!("@{gid}@"), &format!("NOTE {}", note.get()));
                self.private(1, note.private);
                if self.complete {
                    self.note_type(1, &note);
                }
            }
        }
        Ok(())
    }

    /// `_repos`.
    pub(super) fn repos(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing repositories"));
        for (repo_id, handle) in sort_handles_by_id::<Repository>(self.dbase) {
            self.progress.update(None);
            let Some(repo) = self.get::<Repository>(&handle) else {
                continue;
            };
            self.w(0, &format!("@{repo_id}@"), "REPO");
            self.private(1, repo.private);
            if !repo.name.is_empty() {
                self.w(1, "NAME", &repo.name);
            }
            for addr in &repo.address_list {
                // A telephone number belongs to the address above it.
                if addr.get_address_lines().is_empty() && !addr.phone.is_empty() {
                    self.w(1, "ADDR", "");
                }
                self.write_addr(1, addr);
                let written = !addr.get_address_lines().is_empty() || !addr.phone.is_empty();
                self.private(2, addr.private && written);
                if !addr.phone.is_empty() {
                    self.w(1, "PHON", &addr.phone);
                }
            }
            for url in &repo.urls {
                if self.complete && url.path.is_empty() {
                    continue;
                }
                if url.r#type.value() == UrlType::EMAIL {
                    self.w(1, "EMAIL", &url.path);
                } else if url.r#type.value() == UrlType::WEB_HOME {
                    self.w(1, "WWW", &url.path);
                } else if url.r#type.eq_str(&tr("FAX")) {
                    self.w(1, "FAX", &url.path);
                } else {
                    continue;
                }
                self.private(2, url.private);
                if self.complete {
                    self.own_title(2, &url.desc);
                }
            }
            self.note_references(&repo.note_list, 1);
        }
        Ok(())
    }

    /// `_all_media`.
    pub(super) fn all_media(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing media"));
        for (_, handle) in sort_handles_by_id::<Media>(self.dbase) {
            self.progress.update(None);
            if let Some(media) = self.get::<Media>(&handle) {
                self.media(&media);
            }
        }
        Ok(())
    }

    /// `_media`.
    pub(super) fn media(&mut self, media: &Media) {
        let gid = media
            .get_saga_id()
            .map(String::as_str)
            .unwrap_or_default()
            .to_owned();
        self.w(0, &format!("@{gid}@"), "OBJE");
        self.private(1, media.private);
        let form = if self.complete {
            own::form(media)
        } else {
            splitext(&media.path).1.chars().skip(1).collect()
        };
        // An invalid variable in the media path raises in Gramps; Saga writes the path as stored.
        let path = expand_media_path_full(
            self.dbase.get_mediapath().as_deref(),
            &media.path,
            None,
            &FileEnv::from_process(),
        )
        .unwrap_or_else(|_| media.path.clone());
        self.writeln(1, "FILE", &path, 255);
        if !form.is_empty() {
            self.w(2, "FORM", &form);
        }
        if !self.complete || !media.desc.is_empty() {
            self.w(2, "TITL", &media.desc);
        }
        if self.complete {
            self.media_details(media);
            return;
        }
        for attr in &media.attribute_list {
            let key = attr.r#type.string();
            let value = attr.value.replace('\r', " ");
            if ["RIN", "RFN", "REFN"].contains(&key.as_str()) {
                self.w(1, &key, &value);
            }
        }
        self.note_references(&media.note_list, 1);
        self.source_references(&media.citation_list, 1);
        self.change(media.change, 1);
    }

    /// `_photos`.
    pub(super) fn photos(&mut self, media_list: &[MediaRef], level: usize) {
        for photo in media_list {
            let Some(handle) = &photo.r#ref else { continue };
            if let Some(gid) = self.gid::<Media>(handle) {
                self.w(level, &format!("OBJE @{gid}@"), "");
                self.private(level + 1, photo.private);
                if self.complete {
                    self.photo_details(level + 1, photo);
                }
            }
        }
    }
}
