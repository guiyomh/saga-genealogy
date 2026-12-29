//! The citations of a Source named after a site: each moves to the register of the link in its own notes.

use saga_db::DbError;
use saga_db::generic::DbGeneric;
use saga_model::src::Source;

use super::{
    Existing, NormalizePlan, PlannedLink, RegisterKind, citations_of, existing, kept_because,
    parse_link, site_of_host,
};
use crate::tool::duplicaterecords::addresses;

/// A citation that moves to the register Source of the link its notes hold. The note stays as it is.
#[derive(Debug, Clone, PartialEq)]
pub struct CitedLink {
    pub citation: Existing,
    /// The objects that cite it (class and Gramps ID).
    pub cited_by: Vec<(String, String)>,
    pub from: Existing,
    pub from_title: String,
    /// Its link; the page is the citation's own when it has one.
    pub link: PlannedLink,
}

/// A Source named after a site, whose citations have links the tool recognises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSource {
    pub source: Existing,
    pub title: String,
    /// How many citations it has before the run.
    pub citations: usize,
    /// Why it stays once emptied, or `None`.
    pub kept_because: Option<String>,
}

/// A citation of such a Source that stays there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftCitation {
    pub source: Existing,
    pub citation: Existing,
    pub why: WhyLeft,
}

/// Why a citation stays where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WhyLeft {
    /// Its notes hold no link.
    NoLink,
    /// Its link is not recognised.
    NotRecognised(String),
    /// Its links are those of several registers.
    SeveralRegisters,
}

impl WhyLeft {
    /// The reason in the report of the command line.
    pub(super) fn report(&self) -> String {
        match self {
            WhyLeft::NoLink => "no link in its notes".to_owned(),
            WhyLeft::NotRecognised(url) => format!("link not recognised, {url}"),
            WhyLeft::SeveralRegisters => "links to several registers".to_owned(),
        }
    }
}

/// Whether a title is only the name of a recognised site's host, with or without its scheme.
pub(super) fn is_site_name(title: &str) -> bool {
    let title = title.trim().trim_end_matches('/').to_lowercase();
    let host = title
        .strip_prefix("https://")
        .or_else(|| title.strip_prefix("http://"))
        .unwrap_or(&title);
    site_of_host(host).is_some()
}

/// Plan the citations of a Source named after a site.
pub(super) fn plan_citations(
    db: &DbGeneric,
    source: &Source,
    plan: &mut NormalizePlan,
) -> Result<(), DbError> {
    let handle = source.handle.clone().unwrap_or_default();
    let from = existing(&handle, &source.saga_id);
    let citations = citations_of(db, &handle);
    if citations.is_empty() {
        return Ok(());
    }
    plan.named.push(NamedSource {
        source: from.clone(),
        title: source.title.clone(),
        citations: citations.len(),
        kept_because: kept_because(source),
    });
    for (cited, cited_by) in citations {
        let citation = db.get_citation_from_handle(&cited.handle)?;
        let urls = addresses(db, &citation);
        let mut links: Vec<_> = urls.iter().filter_map(|url| parse_link(url)).collect();
        // A link that names a register says more than one that does not.
        if links.iter().any(|link| link.kind != RegisterKind::Unnamed) {
            links.retain(|link| link.kind != RegisterKind::Unnamed);
        }
        let mut links = links.into_iter();
        let why = match links.next() {
            Some(first) if links.all(|other| other.register == first.register) => {
                let mut link = PlannedLink::new(first, "", &plan.wording);
                if !citation.page.is_empty() {
                    link.page = citation.page.clone();
                }
                plan.cited.push(CitedLink {
                    citation: cited,
                    cited_by,
                    from: from.clone(),
                    from_title: source.title.clone(),
                    link,
                });
                continue;
            }
            Some(_) => WhyLeft::SeveralRegisters,
            None => match urls.into_iter().next() {
                Some(url) => WhyLeft::NotRecognised(url),
                None => WhyLeft::NoLink,
            },
        };
        plan.left.push(LeftCitation {
            source: from.clone(),
            citation: cited,
            why,
        });
    }
    Ok(())
}

impl NormalizePlan {
    /// Why a Source named after a site stays after the run, or `None`: it is removed only when every one of its citations moves.
    pub(super) fn why_kept(&self, named: &NamedSource) -> Option<String> {
        let moved = self
            .cited
            .iter()
            .filter(|c| c.from.handle == named.source.handle)
            .count();
        if moved < named.citations {
            return Some("citations".to_owned());
        }
        named.kept_because.clone()
    }

    /// The original Sources the run removes, with their titles.
    pub fn sources_removed(&self) -> Vec<(&Existing, &str)> {
        let moves = self
            .moves
            .iter()
            .filter(|m| m.kept_because.is_none())
            .map(|m| (&m.source, m.title.as_str()));
        let named = self
            .named
            .iter()
            .filter(|n| self.why_kept(n).is_none())
            .map(|n| (&n.source, n.title.as_str()));
        moves.chain(named).collect()
    }

    /// The original Sources that stay, with their titles and what they hold.
    pub fn sources_kept(&self) -> Vec<(&Existing, &str, String)> {
        let moves = self.moves.iter().filter_map(|m| {
            let why = m.kept_because.clone()?;
            Some((&m.source, m.title.as_str(), why))
        });
        let named = self.named.iter().filter_map(|n| {
            let why = self.why_kept(n)?;
            Some((&n.source, n.title.as_str(), why))
        });
        moves.chain(named).collect()
    }
}
