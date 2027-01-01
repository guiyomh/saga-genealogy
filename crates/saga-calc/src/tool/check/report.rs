//! Port of gramps/plugins/tool/check.py
//!
//! `build_report`: what the command line prints, word for word as Gramps.

use std::collections::BTreeSet;

use saga_db::dbconst::ObjKey;
use saga_model::family::Family;
use saga_model::person::Person;

use super::super::{ToolError, tr};
use super::{CheckIntegrity, Link};
use crate::utils_db::family_name;

fn ngettext(singular: &str, plural: &str, n: usize) -> String {
    let text = saga_i18n::glocale().ngettext(singular, plural, n as i64);
    let msgid = if n == 1 { singular } else { plural };
    let text = if msgid.contains("Gramps") {
        saga_i18n::saga_words(msgid, &text)
    } else {
        text
    };
    text.replace("{quantity}", &n.to_string())
}

impl CheckIntegrity<'_> {
    /// That no error was found, or a line for each kind of correction, with the people and the families of the links.
    pub(super) fn report(&self) -> Result<String, ToolError> {
        let restored = "%(person)s was restored to the family of %(family)s\n";
        let mut text = String::new();
        let broken = self.corrected.broken_links.len();
        if broken > 0 {
            text += &ngettext(
                "{quantity} broken child/family link was fixed\n",
                "{quantity} broken child/family links were fixed\n",
                broken,
            );
            let removed = "%(person)s was removed from the family of %(family)s\n";
            text += &self.links(
                &self.corrected.broken_links,
                removed,
                "Non existing child",
                "Unknown",
            )?;
        }
        let parents = &self.corrected.broken_parent_links;
        if !parents.is_empty() {
            text += &ngettext(
                "{quantity} broken spouse/family link was fixed\n",
                "{quantity} broken spouse/family links were fixed\n",
                parents.len(),
            );
            text += &self.links(parents, restored, "Non existing person", "Unknown")?;
        }
        if self.corrected.duplicate_links > 0 {
            text += &ngettext(
                "{quantity} duplicate spouse/family link was found\n",
                "{quantity} duplicate spouse/family links were found\n",
                self.corrected.duplicate_links,
            );
            // Gramps lists the broken links of the parents here, not the duplicate ones.
            text += &self.links(parents, restored, "Non existing person", "None")?;
        }
        if !self.corrected.empty_families.is_empty() {
            text += &ngettext(
                "{quantity} family with no parents or children found, removed.\n",
                "{quantity} families with no parents or children found, removed.\n",
                self.corrected.empty_families.len(),
            );
            if let [id] = &self.corrected.empty_families[..] {
                text += &format!("\t{id}\n");
            }
        }
        let missing = |key| self.corrected.missing.get(&key).map_or(0, BTreeSet::len);
        for (n, singular, plural) in [
            (
                self.corrected.swapped_parents,
                "{quantity} corrupted family relationship fixed\n",
                "{quantity} corrupted family relationships fixed\n",
            ),
            (
                self.corrected.place_names,
                "{quantity} place alternate name fixed\n",
                "{quantity} place alternate names fixed\n",
            ),
            (
                missing(ObjKey::Person),
                "{quantity} person was referenced but not found\n",
                "{quantity} persons were referenced, but not found\n",
            ),
            (
                missing(ObjKey::Family),
                "{quantity} family was referenced but not found\n",
                "{quantity} families were referenced, but not found\n",
            ),
            (
                missing(ObjKey::Repository),
                "{quantity} repository was referenced but not found\n",
                "{quantity} repositories were referenced, but not found\n",
            ),
            (
                self.corrected.missing_files,
                "{quantity} media object was referenced but not found\n",
                "{quantity} media objects were referenced, but not found\n",
            ),
            (
                self.corrected.missing_files,
                "Reference to {quantity} missing media object was kept\n",
                "References to {quantity} missing media objects were kept\n",
            ),
            (
                missing(ObjKey::Event),
                "{quantity} event was referenced but not found\n",
                "{quantity} events were referenced, but not found\n",
            ),
            (
                self.corrected.birth_types,
                "{quantity} invalid birth event name was fixed\n",
                "{quantity} invalid birth event names were fixed\n",
            ),
            (
                self.corrected.death_types,
                "{quantity} invalid death event name was fixed\n",
                "{quantity} invalid death event names were fixed\n",
            ),
            (
                missing(ObjKey::Place),
                "{quantity} place was referenced but not found\n",
                "{quantity} places were referenced, but not found\n",
            ),
            (
                missing(ObjKey::Citation),
                "{quantity} citation was referenced but not found\n",
                "{quantity} citations were referenced, but not found\n",
            ),
            (
                missing(ObjKey::Source),
                "{quantity} source was referenced but not found\n",
                "{quantity} sources were referenced, but not found\n",
            ),
            (
                missing(ObjKey::Media),
                "{quantity} media object was referenced but not found\n",
                "{quantity} media objects were referenced, but not found\n",
            ),
            (
                missing(ObjKey::Note),
                "{quantity} note object was referenced but not found\n",
                "{quantity} note objects were referenced, but not found\n",
            ),
            // Gramps writes the tag line twice.
            (
                missing(ObjKey::Tag),
                "{quantity} tag object was referenced but not found\n",
                "{quantity} tag objects were referenced, but not found\n",
            ),
            (
                missing(ObjKey::Tag),
                "{quantity} tag object was referenced but not found\n",
                "{quantity} tag objects were referenced, but not found\n",
            ),
            (
                self.corrected.name_formats,
                "{quantity} invalid name format reference was removed\n",
                "{quantity} invalid name format references were removed\n",
            ),
            (
                self.corrected.same_ids,
                "{quantity} Duplicated Gramps ID fixed\n",
                "{quantity} Duplicated Gramps IDs fixed\n",
            ),
        ] {
            if n > 0 {
                text += &ngettext(singular, plural, n);
            }
        }
        let empty: usize = self.corrected.empty_records.values().sum();
        if empty > 0 {
            let mut line = tr("%(empty_obj)d empty objects removed:\n   %(person)d person objects\n   %(family)d family objects\n   %(event)d event objects\n   %(source)d source objects\n   %(media)d media objects\n   %(place)d place objects\n   %(repo)d repository objects\n   %(note)d note objects\n")
                .replace("%(empty_obj)d", &empty.to_string());
            for (name, key) in [
                ("%(person)d", ObjKey::Person),
                ("%(family)d", ObjKey::Family),
                ("%(event)d", ObjKey::Event),
                ("%(source)d", ObjKey::Source),
                ("%(media)d", ObjKey::Media),
                ("%(place)d", ObjKey::Place),
                ("%(repo)d", ObjKey::Repository),
                ("%(note)d", ObjKey::Note),
            ] {
                let removed = self
                    .corrected
                    .empty_records
                    .get(&key)
                    .copied()
                    .unwrap_or_default();
                line = line.replace(name, &removed.to_string());
            }
            text += &line;
        }
        if self.corrected.bad_backlinks > 0 {
            let count = self.corrected.bad_backlinks.to_string();
            text += &tr("%d bad backlinks were fixed;\n").replacen("%d", &count, 1);
            text += &tr("All reference maps have been rebuilt.");
            text += "\n";
        }
        if self.corrected.bad_note_links > 0 {
            let count = self.corrected.bad_note_links.to_string();
            text += &tr("%d bad Note Links were fixed;\n").replacen("%d", &count, 1);
        }
        if self.corrected.duplicate_roles > 0 {
            text += &tr(
                "%(names)d duplicate event role names coalesced. %(refs)d references updated\n",
            )
            .replace("%(names)d", &self.corrected.duplicate_roles.to_string())
            .replace(
                "%(refs)d",
                &self.corrected.duplicate_role_references.to_string(),
            );
        }
        if text.is_empty() {
            text = tr("No errors were found: the database has passed internal checks.");
        }
        Ok(text)
    }

    /// A line for each link, with the name of the person and of the family, or what to write when they do not exist.
    fn links(
        &self,
        links: &[Link],
        line: &str,
        no_person: &str,
        no_family: &str,
    ) -> Result<String, ToolError> {
        let mut text = String::new();
        for (person, family) in links {
            let person = match self.get::<Person>(person)? {
                Some(person) => person.get_primary_name().get_name(),
                None => tr(no_person),
            };
            let family = match self.get::<Family>(family)? {
                Some(family) => family_name(&family, self.db, None)?,
                None => tr(no_family),
            };
            text += "\t";
            text += &tr(line)
                .replace("%(person)s", &person)
                .replace("%(family)s", &family);
        }
        Ok(text)
    }
}
