//! Normalise sources from web links: a Saga addition, Gramps has no such tool (`port/plans/normalize-sources.md`, `port/notes.md`).
//!
//! Sources whose title holds links to an archive website are rewritten in the shape Gramps recommends: the website is a Repository, each register a Source, and each record a Citation whose page is the view and whose note of type Citation is the link, a `LINK` styled-text tag over the URL, as Gramps' GEDCOM importer stores an FTM `_LINK` (`GedcomParser.__citation_link`, gramps/plugins/lib/libgedcom.py).
//!
//! [`build_plan`] computes what would change without writing anything; [`NormalizePlan::without`] leaves out repositories or registers; [`apply`] writes exactly the plan, in one undoable transaction.

use std::collections::{BTreeMap, HashMap};

use saga_db::DbError;
use saga_db::dbconst::ObjKey;
use saga_db::generic::{DbGeneric, DbObject};
use saga_db::txn::DbTxn;
use saga_model::baseobj::{FromState, Handle};
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::repotype::RepositoryType;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcattrtype::SrcAttributeType;
use saga_model::srcmediatype::SourceMediaType;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::url::Url;
use saga_model::urltype::UrlType;
use serde_json::Value;

// ---- The sites ----------------------------------------------------------

/// A website the tool recognises: the Repository it becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    /// The key that leaves the site out of a run (`exclude=`).
    pub key: &'static str,
    /// The Repository's name.
    pub name: &'static str,
    /// The Repository's home page (`Url` of type `WEB_HOME`).
    pub home: &'static str,
    /// Type `Website` rather than `Archive`.
    pub website: bool,
    /// The hosts of its viewers.
    pub hosts: &'static [&'static str],
    /// Its ARK authority (NAAN), recognised whatever the host; empty if none.
    pub naan: &'static str,
}

/// The sites recognised. An archive is recognised by its NAAN, whatever the host, since one archive may serve the same NAAN from several hosts.
pub const SITES: &[Site] = &[
    Site {
        key: "ad02",
        name: "Archives départementales de l'Aisne",
        home: "https://archives.aisne.fr/",
        website: false,
        hosts: &["archives.aisne.fr"],
        naan: "63271",
    },
    Site {
        key: "ad44",
        name: "Archives départementales de Loire-Atlantique",
        home: "https://archives-numerisees.loire-atlantique.fr/",
        website: false,
        hosts: &["archives-numerisees.loire-atlantique.fr", "www.archinoe.fr"],
        naan: "42067",
    },
    Site {
        key: "ad56",
        name: "Archives départementales du Morbihan",
        home: "https://rechercher.patrimoines-archives.morbihan.fr/",
        website: false,
        hosts: &[
            "rechercher.patrimoines-archives.morbihan.fr",
            "recherche.archives.morbihan.fr",
        ],
        naan: "15049",
    },
    Site {
        key: "ad59",
        name: "Archives départementales du Nord",
        home: "https://archivesdepartementales.lenord.fr/",
        website: false,
        hosts: &["archivesdepartementales.lenord.fr"],
        naan: "33518",
    },
    Site {
        key: "ad60",
        name: "Archives départementales de l'Oise",
        home: "https://ressources.archives.oise.fr/",
        website: false,
        hosts: &["ressources.archives.oise.fr"],
        naan: "44803",
    },
    Site {
        key: "ad76",
        name: "Archives départementales de la Seine-Maritime",
        home: "https://www.archivesdepartementales76.net/",
        website: false,
        hosts: &["www.archivesdepartementales76.net"],
        naan: "50278",
    },
    Site {
        key: "ad85",
        name: "Archives départementales de la Vendée",
        home: "https://etatcivil-archives.vendee.fr/",
        website: false,
        hosts: &["etatcivil-archives.vendee.fr"],
        naan: "22574",
    },
    Site {
        key: "agatha",
        name: "Archives de l'État en Belgique",
        home: "https://agatha.arch.be/",
        website: false,
        hosts: &["agatha.arch.be"],
        naan: "",
    },
    Site {
        key: "geneanet",
        name: "Geneanet",
        home: "https://www.geneanet.org/",
        website: true,
        hosts: &["www.geneanet.org", "gw.geneanet.org"],
        naan: "",
    },
];

/// The site of a key.
pub fn site(key: &str) -> Option<&'static Site> {
    SITES.iter().find(|site| site.key == key)
}

/// The host of a link, in lower case.
pub fn host_of(url: &str) -> Option<String> {
    split_url(url).map(|parts| parts.host.to_lowercase())
}

/// The site a link belongs to: the one [`parse_link`] recognises, else the one of its host, whatever the link shows.
pub fn site_of(url: &str) -> Option<&'static Site> {
    parse_link(url).map(|link| link.site).or_else(|| {
        let host = split_url(url)?.host;
        SITES.iter().find(|site| site.hosts.contains(&host))
    })
}

/// What a register is, for its provisional title and its attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterKind {
    /// An ARK register: attribute `ARK`.
    Ark,
    /// A register of a site without ARK: attribute `Register`.
    Register,
    /// A Geneanet user's tree: attribute `Register`.
    Tree,
}

/// The custom `SrcAttributeType` that holds the register's key on its Source.
pub const ARK_ATTRIBUTE: &str = "ARK";
/// The same, for the registers that are not ARKs.
pub const REGISTER_ATTRIBUTE: &str = "Register";

impl RegisterKind {
    pub fn attribute(self) -> &'static str {
        match self {
            RegisterKind::Ark => ARK_ATTRIBUTE,
            RegisterKind::Register | RegisterKind::Tree => REGISTER_ATTRIBUTE,
        }
    }
}

/// A link recognised: its site, its register and the view it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub url: String,
    pub site: &'static Site,
    pub kind: RegisterKind,
    /// The register's key, unique across sites: `ark:/42067/…`, `geneanet:registres/…`, `geneanet:<user>`, `agatha:…`, `ad44:registre:…`.
    pub register: String,
    /// The view number, if the URL gives it.
    pub view: Option<u64>,
    /// For a Geneanet tree, the person the page shows (`p` and `n`).
    pub person: Option<String>,
}

/// The parts of a URL the tool reads.
struct UrlParts<'a> {
    host: &'a str,
    path: &'a str,
    query: &'a str,
}

fn split_url(url: &str) -> Option<UrlParts<'_>> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let rest = rest.split('#').next().unwrap_or_default();
    let host_end = rest.find(['/', '?']).unwrap_or(rest.len());
    let host = &rest[..host_end];
    let rest = &rest[host_end..];
    let (path, query) = match rest.split_once('?') {
        Some((path, query)) => (path, query),
        None => (rest, ""),
    };
    if host.is_empty() || host.contains(':') {
        return None;
    }
    Some(UrlParts { host, path, query })
}

pub(super) fn query_value<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}

/// `+` and `%xx` decoded.
fn decode_query(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = |b: u8| (b as char).to_digit(16);
                match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                    (Some(high), Some(low)) => {
                        out.push((high * 16 + low) as u8);
                        i += 2;
                    }
                    _ => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Standard base64, padding optional: the image names some ARK viewers put at the end of their links.
fn decode_base64(text: &str) -> Option<String> {
    let mut bits: u32 = 0;
    let mut count = 0;
    let mut out = Vec::new();
    for c in text.trim_end_matches('=').bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The last group of digits separated by `_` in a file or view name: `ad44_2837_0453.jpg` gives 453.
fn last_number(name: &str) -> Option<u64> {
    let stem = name.split('.').next().unwrap_or(name);
    stem.split('_')
        .rev()
        .find(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|part| part.parse().ok())
}

pub(super) fn number(segment: &str) -> Option<u64> {
    (!segment.is_empty() && segment.bytes().all(|b| b.is_ascii_digit()))
        .then(|| segment.parse().ok())
        .flatten()
}

/// The view of an ARK's qualifier: `daogrp/0/<n>`, `dao/0/<n>`, `daoloc/0/<n>`; `<group>/<n>/<base64 image name>`, whose image name gives the view; `<n>`.
fn ark_view(rest: &[&str]) -> Option<u64> {
    match rest {
        [kind, _, n, ..] if matches!(*kind, "daogrp" | "dao" | "daoloc") => number(n),
        [_, n, image, ..] => decode_base64(image)
            .and_then(|name| last_number(&name))
            .or_else(|| number(n)),
        [n] => number(n),
        _ => None,
    }
}

/// Recognise a link: its site, register and view, or `None`.
pub fn parse_link(url: &str) -> Option<Link> {
    let parts = split_url(url)?;
    let segments: Vec<&str> = parts.path.split('/').filter(|s| !s.is_empty()).collect();
    let link = |site: &'static Site, kind, register: String, view, person| Link {
        url: url.to_owned(),
        site,
        kind,
        register,
        view,
        person,
    };
    // ARK permalinks, whatever the host.
    if let Some(at) = segments.iter().position(|s| *s == "ark:") {
        let naan = segments.get(at + 1)?;
        let id = segments.get(at + 2)?;
        let site = SITES
            .iter()
            .find(|s| !s.naan.is_empty() && s.naan == *naan)?;
        let view = ark_view(&segments[at + 3..]);
        return Some(link(
            site,
            RegisterKind::Ark,
            format!("ark:/{naan}/{id}"),
            view,
            None,
        ));
    }
    let site = SITES.iter().find(|s| s.hosts.contains(&parts.host))?;
    match (site.key, segments.as_slice()) {
        // The viewer links of the former Archinoe sites: `/v2/ad44/visualiseur/<kind>.html?id=<n>`.
        (key, ["v2", ad, "visualiseur", page]) if *ad == key => {
            let id = query_value(parts.query, "id").filter(|id| !id.is_empty())?;
            let kind = page.split('.').next().unwrap_or(page);
            Some(link(
                site,
                RegisterKind::Register,
                format!("{key}:{kind}:{id}"),
                None,
                None,
            ))
        }
        ("geneanet", ["registres", "view", id, rest @ ..]) if parts.host == "www.geneanet.org" => {
            Some(link(
                site,
                RegisterKind::Register,
                format!("geneanet:registres/{id}"),
                rest.first().and_then(|n| number(n)),
                None,
            ))
        }
        ("geneanet", [user]) if parts.host == "gw.geneanet.org" => {
            let first = query_value(parts.query, "p").map(decode_query);
            let last = query_value(parts.query, "n").map(decode_query);
            let person = [first, last]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            Some(link(
                site,
                RegisterKind::Tree,
                format!("geneanet:{user}"),
                None,
                (!person.is_empty()).then_some(person),
            ))
        }
        ("agatha", ["data", "images", _, register, image]) => Some(link(
            site,
            RegisterKind::Register,
            format!("agatha:{register}"),
            last_number(image),
            None,
        )),
        _ => None,
    }
}

/// The links of a text, in order: from `http://` or `https://` to the first space, less the punctuation that closes the sentence around it.
pub fn find_urls(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("http").map(|at| from + at) {
        let rest = &text[at..];
        if !(rest.starts_with("http://") || rest.starts_with("https://")) {
            from = at + 4;
            continue;
        }
        let mut end = at
            + rest
                .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"'))
                .unwrap_or(rest.len());
        loop {
            let url = &text[at..end];
            let last = url.chars().last();
            let strip = match last {
                Some(')') => url.matches('(').count() < url.matches(')').count(),
                Some('.' | ',' | ';' | ']') => true,
                _ => false,
            };
            if !strip {
                break;
            }
            end -= 1;
        }
        found.push((at, end));
        from = end.max(at + 1);
    }
    found
}

// ---- The plan -------------------------------------------------------------

/// The words the tool writes in the tree, in the user's language: the view label of a citation's page and the provisional titles of new Sources. `{n}`, `{repository}`, `{key}`, `{user}` are replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wording {
    pub view: String,
    pub register_title: String,
    pub tree_title: String,
}

impl Default for Wording {
    fn default() -> Self {
        Wording {
            view: "view {n}".to_owned(),
            register_title: "{repository}, register {key}".to_owned(),
            tree_title: "Geneanet, tree of {user}".to_owned(),
        }
    }
}

/// An existing object of the tree: its handle and Gramps ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Existing {
    pub handle: Handle,
    pub saga_id: String,
}

/// One link of an original Source, and the Citation it becomes.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedLink {
    pub link: Link,
    /// The page the Citation gets.
    pub page: String,
    /// The text of the Citation's link note: what the title says about this link, then the URL.
    pub note_text: String,
}

/// An original Source the tool rewrites: its citations move to the register Sources of its links.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceMove {
    pub source: Existing,
    pub title: String,
    /// Its citations, each with the objects that cite it (class and Gramps ID).
    pub citations: Vec<(Existing, Vec<(String, String)>)>,
    /// Its links recognised, in the order of the title: the first moves each citation, the others get a copy of it.
    pub links: Vec<PlannedLink>,
    /// The links not recognised, kept as text in the first link note.
    pub unrecognised: Vec<String>,
    /// Why the Source stays once emptied (it holds notes, media, attributes or repositories), or `None`: it is removed.
    pub kept_because: Option<String>,
}

/// A link of a Source the tool does not recognise, while no other link of that Source is: the Source is left alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unrecognised {
    pub source: Existing,
    pub url: String,
}

/// What a run would do. Built by [`build_plan`], written by [`apply`].
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizePlan {
    pub wording: Wording,
    pub moves: Vec<SourceMove>,
    /// The links of the Sources left alone.
    pub unrecognised: Vec<Unrecognised>,
    /// The Repositories of the tree, by site key.
    pub repositories: BTreeMap<String, Existing>,
    /// The Sources of the tree, by register key.
    pub registers: BTreeMap<String, Existing>,
    /// What each register's records are about: the places and years of the events its citations source, for the provisional title.
    pub contexts: BTreeMap<String, String>,
}

/// A register in the tree view of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct RegisterView {
    pub register: String,
    pub kind: RegisterKind,
    pub title: String,
    pub existing: Option<Existing>,
    /// The citations it gets: `(citation, new copy, page, note text, from source, cited by)`.
    pub citations: Vec<CitationView>,
}

/// A citation in the tree view of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct CitationView {
    /// The citation moved, or the one a new copy is made from.
    pub citation: Existing,
    pub copy: bool,
    pub page: String,
    pub note_text: String,
    pub from: Existing,
    pub from_title: String,
    pub cited_by: Vec<(String, String)>,
}

/// A repository in the tree view of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct RepositoryView {
    pub site: &'static Site,
    pub existing: Option<Existing>,
    pub registers: Vec<RegisterView>,
}

/// The numbers at the top of the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    pub repositories_new: usize,
    pub repositories_reused: usize,
    pub sources_new: usize,
    pub sources_reused: usize,
    pub citations_moved: usize,
    pub citations_new: usize,
    pub sources_removed: usize,
    pub sources_kept: usize,
    pub unrecognised: usize,
}

fn existing(handle: &str, saga_id: &Option<String>) -> Existing {
    Existing {
        handle: handle.to_owned(),
        saga_id: saga_id.clone().unwrap_or_default(),
    }
}

fn fill(template: &str, pairs: &[(&str, &str)]) -> String {
    let mut text = template.to_owned();
    for (key, value) in pairs {
        text = text.replace(&format!("{{{key}}}"), value);
    }
    text
}

/// What is left of a piece of text once its links are taken out: empty brackets and separators removed, spaces collapsed.
fn residue(text: &str) -> String {
    let mut text = text.to_owned();
    for (at, end) in find_urls(&text).into_iter().rev() {
        text.replace_range(at..end, "");
    }
    let mut text = text.replace("()", "").replace("[]", "");
    loop {
        let trimmed = text
            .trim_matches(|c: char| c.is_whitespace() || matches!(c, ';' | ',' | ':' | '-' | '—'))
            .to_owned();
        if trimmed == text {
            break;
        }
        text = trimmed;
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl PlannedLink {
    fn new(link: Link, said: &str, wording: &Wording) -> Self {
        let page = match (&link.person, link.view) {
            (Some(person), _) => person.clone(),
            (None, Some(n)) => fill(&wording.view, &[("n", &n.to_string())]),
            (None, None) => String::new(),
        };
        let note_text = if said.is_empty() {
            link.url.clone()
        } else {
            format!("{said}\n{}", link.url)
        };
        PlannedLink {
            link,
            page,
            note_text,
        }
    }
}

/// The class and Gramps ID of the objects that cite a citation.
fn cited_by(db: &DbGeneric, citation: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (class, handle) in db.find_backlink_handles(citation, None) {
        let saga_id = ObjKey::from_class_name(&class)
            .and_then(|key| db.get_raw_data(key, &handle))
            .and_then(|data| {
                data.get("saga_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        found.push((class, saga_id));
    }
    found
}

/// Why an emptied Source must stay, or `None`.
fn kept_because(source: &Source) -> Option<String> {
    let mut held = Vec::new();
    if !source.note_list.is_empty() {
        held.push("notes");
    }
    if !source.media_list.is_empty() {
        held.push("media");
    }
    if !source.attribute_list.is_empty() {
        held.push("attributes");
    }
    if !source.reporef_list.is_empty() {
        held.push("repositories");
    }
    if !source.author.is_empty() || !source.pubinfo.is_empty() || !source.abbrev.is_empty() {
        held.push("author or publication");
    }
    (!held.is_empty()).then(|| held.join(", "))
}

/// Whether a Repository is that of a site: by its name, or by its home page.
fn is_site(repo: &Repository, site: &Site) -> bool {
    let home = site.home.trim_end_matches('/');
    repo.name == site.name
        || repo
            .urls
            .iter()
            .any(|url| url.path.trim_end_matches('/') == home)
}

/// The register key a Source holds in its `ARK` or `Register` attribute.
pub fn register_of(source: &Source) -> Option<String> {
    source
        .attribute_list
        .iter()
        .find(|attr| {
            let name = attr.r#type.xml_str();
            name == ARK_ATTRIBUTE || name == REGISTER_ATTRIBUTE
        })
        .map(|attr| attr.value.clone())
}

/// Compute what a run would do, without writing anything. Each Source whose title has at least one link recognised is rewritten; the others are left alone and their links reported.
pub fn build_plan(db: &DbGeneric, wording: Wording) -> Result<NormalizePlan, DbError> {
    let mut plan = NormalizePlan {
        wording,
        moves: Vec::new(),
        unrecognised: Vec::new(),
        repositories: BTreeMap::new(),
        registers: BTreeMap::new(),
        contexts: BTreeMap::new(),
    };
    for repo in db.iter_objects::<Repository>() {
        let repo = repo?;
        let handle = repo.handle.clone().unwrap_or_default();
        for site in SITES {
            if is_site(&repo, site) {
                plan.repositories
                    .entry(site.key.to_owned())
                    .or_insert_with(|| existing(&handle, &repo.saga_id));
            }
        }
    }
    let mut sources: Vec<Source> = db.iter_objects::<Source>().collect::<Result<_, _>>()?;
    sources.sort_by(|a, b| a.saga_id.cmp(&b.saga_id));
    for source in &sources {
        if let Some(register) = register_of(source) {
            plan.registers.entry(register).or_insert_with(|| {
                existing(
                    source.handle.as_deref().unwrap_or_default(),
                    &source.saga_id,
                )
            });
        }
    }
    for source in &sources {
        let handle = source.handle.clone().unwrap_or_default();
        let me = existing(&handle, &source.saga_id);
        if register_of(source).is_some() {
            continue;
        }
        let spans = find_urls(&source.title);
        if spans.is_empty() {
            continue;
        }
        // The title split on `;`: each piece says something about the links in it.
        let mut links = Vec::new();
        let mut unrecognised = Vec::new();
        let mut loose = Vec::new();
        let mut start = 0;
        let mut pieces = Vec::new();
        for (at, _) in source.title.match_indices(';') {
            if !spans.iter().any(|(s, e)| *s < at && at < *e) {
                pieces.push(&source.title[start..at]);
                start = at + 1;
            }
        }
        pieces.push(&source.title[start..]);
        for piece in pieces {
            let said = residue(piece);
            let urls: Vec<&str> = find_urls(piece)
                .into_iter()
                .map(|(a, e)| &piece[a..e])
                .collect();
            if urls.is_empty() {
                if !said.is_empty() {
                    loose.push(said);
                }
                continue;
            }
            for url in urls {
                match parse_link(url) {
                    Some(link) => links.push(PlannedLink::new(link, &said, &plan.wording)),
                    None => unrecognised.push(url.to_owned()),
                }
            }
        }
        if links.is_empty() {
            for url in unrecognised {
                plan.unrecognised.push(Unrecognised {
                    source: me.clone(),
                    url,
                });
            }
            continue;
        }
        let citations: Vec<(Existing, Vec<(String, String)>)> = db
            .find_backlink_handles(&handle, Some(&["Citation"]))
            .into_iter()
            .map(|(_, citation)| {
                let saga_id = db
                    .get_raw_data(ObjKey::Citation, &citation)
                    .and_then(|data| {
                        data.get("saga_id")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    })
                    .unwrap_or_default();
                let by = cited_by(db, &citation);
                (
                    Existing {
                        handle: citation,
                        saga_id,
                    },
                    by,
                )
            })
            .collect();
        let mut citations = citations;
        citations.sort_by(|a, b| a.0.saga_id.cmp(&b.0.saga_id));
        if citations.is_empty() {
            continue;
        }
        // The text the links do not explain, and the links not recognised, go into the first link note.
        let mut extra: Vec<String> = loose;
        extra.extend(unrecognised.iter().cloned());
        if !extra.is_empty() {
            let first = &mut links[0];
            first.note_text = format!("{}\n{}", extra.join("\n"), first.note_text);
        }
        plan.moves.push(SourceMove {
            source: me,
            title: source.title.clone(),
            citations,
            links,
            unrecognised,
            kept_because: kept_because(source),
        });
    }
    plan.contexts = contexts(db, &plan.moves);
    Ok(plan)
}

/// The places (their first part, most cited first, at most two) and the years of the events a register's citations source: `Soissons, 1789–1792`.
fn contexts(db: &DbGeneric, moves: &[SourceMove]) -> BTreeMap<String, String> {
    let displayer = crate::display_place::displayer();
    /// The places with their counts, and the first and last years.
    type Seen = (Vec<(String, usize)>, Option<(i64, i64)>);
    let mut seen: HashMap<String, Seen> = HashMap::new();
    for m in moves {
        let mut events = Vec::new();
        for (citation, _) in &m.citations {
            for (class, handle) in db.find_backlink_handles(&citation.handle, Some(&["Event"])) {
                if class == "Event"
                    && let Ok(event) = db.get_event_from_handle(&handle)
                {
                    events.push(event);
                }
            }
        }
        for planned in &m.links {
            let (places, years) = seen.entry(planned.link.register.clone()).or_default();
            for event in &events {
                let place = displayer
                    .display_event(db, Some(event), -1)
                    .unwrap_or_default();
                let place = place
                    .split(',')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if !place.is_empty() {
                    match places.iter_mut().find(|(p, _)| *p == place) {
                        Some((_, count)) => *count += 1,
                        None => places.push((place, 1)),
                    }
                }
                let year = event.date.get_year();
                if year != 0 {
                    *years = Some(match *years {
                        Some((low, high)) => (low.min(year), high.max(year)),
                        None => (year, year),
                    });
                }
            }
        }
    }
    seen.into_iter()
        .filter_map(|(register, (mut places, years))| {
            places.sort_by_key(|a| std::cmp::Reverse(a.1));
            let mut parts = Vec::new();
            if !places.is_empty() {
                let mut names: Vec<String> =
                    places.iter().take(2).map(|(p, _)| p.clone()).collect();
                if places.len() > 2 {
                    names.push("…".to_owned());
                }
                parts.push(names.join(" / "));
            }
            match years {
                Some((low, high)) if low == high => parts.push(low.to_string()),
                Some((low, high)) => parts.push(format!("{low}–{high}")),
                None => {}
            }
            (!parts.is_empty()).then(|| (register, parts.join(", ")))
        })
        .collect()
}

impl NormalizePlan {
    /// The plan less the Sources with a link to an excluded site or register (`key` of [`Site`], or a register key): such a Source is left entirely as it is.
    pub fn without(&self, excluded: &[String]) -> NormalizePlan {
        let mut plan = self.clone();
        plan.moves.retain(|m| {
            !m.links.iter().any(|l| {
                excluded
                    .iter()
                    .any(|key| *key == l.link.site.key || *key == l.link.register)
            })
        });
        plan
    }

    /// The provisional title of a new register Source: the repository and what its records are about (places and years of the events they source), or else its key.
    pub fn register_title(&self, link: &Link) -> String {
        match link.kind {
            RegisterKind::Tree => fill(
                &self.wording.tree_title,
                &[("user", link.register.trim_start_matches("geneanet:"))],
            ),
            _ => match self.contexts.get(&link.register) {
                Some(context) => format!("{} — {context}", link.site.name),
                None => fill(
                    &self.wording.register_title,
                    &[("repository", link.site.name), ("key", &link.register)],
                ),
            },
        }
    }

    /// The plan as the preview shows it: Repository → register → Citation, in the order of the sites and of the registers' first appearance.
    pub fn tree(&self) -> Vec<RepositoryView> {
        let mut views: Vec<RepositoryView> = Vec::new();
        for m in &self.moves {
            for (index, planned) in m.links.iter().enumerate() {
                let site = planned.link.site;
                let repo = match views.iter().position(|v| v.site.key == site.key) {
                    Some(at) => at,
                    None => {
                        views.push(RepositoryView {
                            site,
                            existing: self.repositories.get(site.key).cloned(),
                            registers: Vec::new(),
                        });
                        views.len() - 1
                    }
                };
                let registers = &mut views[repo].registers;
                let reg = match registers
                    .iter()
                    .position(|r| r.register == planned.link.register)
                {
                    Some(at) => at,
                    None => {
                        registers.push(RegisterView {
                            register: planned.link.register.clone(),
                            kind: planned.link.kind,
                            title: self.register_title(&planned.link),
                            existing: self.registers.get(&planned.link.register).cloned(),
                            citations: Vec::new(),
                        });
                        registers.len() - 1
                    }
                };
                for (citation, by) in &m.citations {
                    registers[reg].citations.push(CitationView {
                        citation: citation.clone(),
                        copy: index > 0,
                        page: planned.page.clone(),
                        note_text: planned.note_text.clone(),
                        from: m.source.clone(),
                        from_title: m.title.clone(),
                        cited_by: by.clone(),
                    });
                }
            }
        }
        views.sort_by_key(|v| SITES.iter().position(|s| s.key == v.site.key));
        views
    }

    /// The numbers of the preview.
    pub fn summary(&self) -> Summary {
        let tree = self.tree();
        let mut summary = Summary::default();
        for repo in &tree {
            if repo.existing.is_some() {
                summary.repositories_reused += 1;
            } else {
                summary.repositories_new += 1;
            }
            for reg in &repo.registers {
                if reg.existing.is_some() {
                    summary.sources_reused += 1;
                } else {
                    summary.sources_new += 1;
                }
                for c in &reg.citations {
                    if c.copy {
                        summary.citations_new += 1;
                    } else {
                        summary.citations_moved += 1;
                    }
                }
            }
        }
        for m in &self.moves {
            if m.kept_because.is_some() {
                summary.sources_kept += 1;
            } else {
                summary.sources_removed += 1;
            }
        }
        summary.unrecognised = self.unrecognised.len()
            + self
                .moves
                .iter()
                .map(|m| m.unrecognised.len())
                .sum::<usize>();
        summary
    }

    /// The preview as text, as the command line prints it.
    pub fn report(&self) -> Vec<String> {
        let s = self.summary();
        let mut lines = vec![
            format!(
                "Repositories: {} new, {} reused",
                s.repositories_new, s.repositories_reused
            ),
            format!(
                "Sources: {} new, {} reused, {} removed, {} kept",
                s.sources_new, s.sources_reused, s.sources_removed, s.sources_kept
            ),
            format!(
                "Citations: {} moved, {} new",
                s.citations_moved, s.citations_new
            ),
            format!("Links not recognised: {}", s.unrecognised),
        ];
        let id = |e: &Option<Existing>| match e {
            Some(e) => format!("reused {}", e.saga_id),
            None => "new".to_owned(),
        };
        for repo in self.tree() {
            lines.push(String::new());
            lines.push(format!(
                "[{}] Repository \"{}\" ({}), {}",
                repo.site.key,
                repo.site.name,
                repo.site.home,
                id(&repo.existing)
            ));
            for reg in &repo.registers {
                lines.push(format!(
                    "  Source \"{}\" ({} {}), {}",
                    reg.title,
                    reg.kind.attribute(),
                    reg.register,
                    id(&reg.existing)
                ));
                for c in &reg.citations {
                    let what = if c.copy {
                        format!("new copy of {}", c.citation.saga_id)
                    } else {
                        format!("{} changed", c.citation.saga_id)
                    };
                    let by = c
                        .cited_by
                        .iter()
                        .map(|(class, id)| format!("{class} {id}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    lines.push(format!(
                        "    Citation {what}: page \"{}\", from {}, cited by {}",
                        c.page,
                        c.from.saga_id,
                        if by.is_empty() {
                            "nothing".to_owned()
                        } else {
                            by
                        }
                    ));
                    lines.push(format!("      note: {}", c.note_text.replace('\n', " | ")));
                }
            }
        }
        let removed: Vec<&SourceMove> = self
            .moves
            .iter()
            .filter(|m| m.kept_because.is_none())
            .collect();
        if !removed.is_empty() {
            lines.push(String::new());
            lines.push("Sources removed:".to_owned());
            for m in removed {
                lines.push(format!("  {} \"{}\"", m.source.saga_id, m.title));
            }
        }
        let kept: Vec<&SourceMove> = self
            .moves
            .iter()
            .filter(|m| m.kept_because.is_some())
            .collect();
        if !kept.is_empty() {
            lines.push(String::new());
            lines.push("Sources kept, they hold:".to_owned());
            for m in kept {
                lines.push(format!(
                    "  {} \"{}\": {}",
                    m.source.saga_id,
                    m.title,
                    m.kept_because.as_deref().unwrap_or_default()
                ));
            }
        }
        let mut unknown: Vec<(&str, &str)> = self
            .unrecognised
            .iter()
            .map(|u| (u.source.saga_id.as_str(), u.url.as_str()))
            .collect();
        for m in &self.moves {
            unknown.extend(
                m.unrecognised
                    .iter()
                    .map(|u| (m.source.saga_id.as_str(), u.as_str())),
            );
        }
        if !unknown.is_empty() {
            lines.push(String::new());
            lines.push("Links not recognised:".to_owned());
            for (source, url) in unknown {
                lines.push(format!("  {source} {url}"));
            }
        }
        lines
    }
}

// ---- Applying -----------------------------------------------------------

/// The transaction's name, for Edit > Undo.
pub const TRANSACTION: &str = "Normalise sources";

/// The link note of a citation: the text, with a `LINK` tag over the URL, its last line.
pub fn link_note(text: &str, url: &str) -> Note {
    let mut note = Note::new("");
    let start = text.chars().count() - url.chars().count();
    let tag = StyledTextTag::new(
        StyledTextTagType::from_value(StyledTextTagType::LINK),
        Some(StyleValue::Str(url.to_owned())),
        vec![(start as i64, text.chars().count() as i64)],
    );
    note.set_styledtext(StyledText::new(text, vec![tag]));
    note.set_type(NoteType::from_value(NoteType::CITATION));
    note
}

/// Insert `new` after `old` in every `citation_list` of a stored state.
fn insert_beside(value: &mut Value, old: &str, new: &str) -> bool {
    let mut changed = false;
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                if key == "citation_list"
                    && let Value::Array(list) = child
                    && let Some(at) = list.iter().position(|h| h.as_str() == Some(old))
                {
                    if !list.iter().any(|h| h.as_str() == Some(new)) {
                        list.insert(at + 1, Value::String(new.to_owned()));
                        changed = true;
                    }
                    continue;
                }
                changed |= insert_beside(child, old, new);
            }
        }
        Value::Array(items) => {
            for child in items {
                changed |= insert_beside(child, old, new);
            }
        }
        _ => {}
    }
    changed
}

/// Cite `new` wherever an object cites `old`.
fn cite_beside(
    db: &mut DbGeneric,
    class: &str,
    handle: &str,
    old: &str,
    new: &str,
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    fn go<T: DbObject + FromState>(
        db: &mut DbGeneric,
        handle: &str,
        old: &str,
        new: &str,
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        let Some(mut state) = db.get_raw_data(T::KEY, handle) else {
            return Ok(());
        };
        if insert_beside(&mut state, old, new) {
            let mut obj = T::default();
            obj.set_object_state(&state)?;
            db.commit(&mut obj, trans, None);
        }
        Ok(())
    }
    match class {
        "Person" => go::<Person>(db, handle, old, new, trans),
        "Family" => go::<Family>(db, handle, old, new, trans),
        "Event" => go::<Event>(db, handle, old, new, trans),
        "Place" => go::<Place>(db, handle, old, new, trans),
        "Media" => go::<Media>(db, handle, old, new, trans),
        "Repository" => go::<Repository>(db, handle, old, new, trans),
        "Source" => go::<Source>(db, handle, old, new, trans),
        "Citation" => go::<Citation>(db, handle, old, new, trans),
        _ => Ok(()),
    }
}

/// What a run did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Applied {
    pub repositories: usize,
    pub sources: usize,
    pub citations_moved: usize,
    pub citations_new: usize,
    pub sources_removed: usize,
}

/// Write the plan in one transaction named `name` ([`TRANSACTION`], translated by the interface), which Edit > Undo takes back. An error rolls the transaction back.
pub fn apply(db: &mut DbGeneric, plan: &NormalizePlan, name: &str) -> Result<Applied, DbError> {
    let mut trans = db.transaction_begin(name, false);
    match write(db, plan, &mut trans) {
        Ok(applied) => {
            db.transaction_commit(&mut trans)?;
            Ok(applied)
        }
        Err(err) => {
            db.transaction_abort(&mut trans);
            Err(err)
        }
    }
}

fn write(db: &mut DbGeneric, plan: &NormalizePlan, trans: &mut DbTxn) -> Result<Applied, DbError> {
    let mut applied = Applied::default();
    let mut repositories: HashMap<&str, Handle> = plan
        .repositories
        .iter()
        .map(|(key, e)| (key.as_str(), e.handle.clone()))
        .collect();
    let mut registers: HashMap<String, Handle> = plan
        .registers
        .iter()
        .map(|(key, e)| (key.clone(), e.handle.clone()))
        .collect();
    for m in &plan.moves {
        // The register Sources and their Repositories.
        let mut targets = Vec::new();
        for planned in &m.links {
            let site = planned.link.site;
            let repo = match repositories.get(site.key) {
                Some(handle) => handle.clone(),
                None => {
                    let handle = add_site(db, site, trans)?;
                    repositories.insert(site.key, handle.clone());
                    applied.repositories += 1;
                    handle
                }
            };
            let source = match registers.get(&planned.link.register) {
                Some(handle) => {
                    keep_in(db, handle, &repo, trans)?;
                    handle.clone()
                }
                None => {
                    let title = plan.register_title(&planned.link);
                    let handle = add_register(db, &planned.link, title, &repo, trans)?;
                    registers.insert(planned.link.register.clone(), handle.clone());
                    applied.sources += 1;
                    handle
                }
            };
            targets.push(source);
        }
        // The citations: the first link moves each, the others get a copy.
        for (cited, _) in &m.citations {
            let original = db.get_citation_from_handle(&cited.handle)?;
            for (index, (planned, target)) in m.links.iter().zip(&targets).enumerate() {
                let mut note = link_note(&planned.note_text, &planned.link.url);
                let note_handle = db.add_note(&mut note, trans, true)?;
                if index == 0 {
                    let mut citation = original.clone();
                    citation.source_handle = Some(target.clone());
                    if citation.page.is_empty() {
                        citation.page = planned.page.clone();
                    }
                    citation.note_list.push(note_handle);
                    db.commit_citation(&mut citation, trans, None);
                    applied.citations_moved += 1;
                } else {
                    let mut copy = original.clone();
                    copy.handle = None;
                    copy.saga_id = None;
                    copy.source_handle = Some(target.clone());
                    copy.page = planned.page.clone();
                    copy.note_list.push(note_handle);
                    let new = db.add_citation(&mut copy, trans, true)?;
                    for (class, handle) in db.find_backlink_handles(&cited.handle, None) {
                        cite_beside(db, &class, &handle, &cited.handle, &new, trans)?;
                    }
                    applied.citations_new += 1;
                }
            }
        }
        if m.kept_because.is_none() {
            db.remove_source(&m.source.handle, trans);
            applied.sources_removed += 1;
        }
    }
    db.request_rebuild();
    Ok(applied)
}

/// Add the Repository of a site.
fn add_site(db: &mut DbGeneric, site: &Site, trans: &mut DbTxn) -> Result<Handle, DbError> {
    let mut repo = Repository::new();
    repo.set_name(site.name.to_owned());
    repo.set_type(RepositoryType::from_value(if site.website {
        RepositoryType::WEBSITE
    } else {
        RepositoryType::ARCHIVE
    }));
    let mut url = Url::new();
    url.set_path(site.home.to_owned());
    url.set_type(UrlType::from_value(UrlType::WEB_HOME));
    repo.urls.push(url);
    db.add_repository(&mut repo, trans, true)
}

/// Say that a Source is in a Repository, unless it does already.
fn keep_in(db: &mut DbGeneric, source: &str, repo: &str, trans: &mut DbTxn) -> Result<(), DbError> {
    let mut source = db.get_source_from_handle(source)?;
    if !source
        .reporef_list
        .iter()
        .any(|r| r.r#ref.as_deref() == Some(repo))
    {
        source.add_repo_reference(repo_ref(repo));
        db.commit_source(&mut source, trans, None);
    }
    Ok(())
}

/// Add the Source of a link's register.
fn add_register(
    db: &mut DbGeneric,
    link: &Link,
    title: String,
    repo: &str,
    trans: &mut DbTxn,
) -> Result<Handle, DbError> {
    let mut source = Source::new();
    source.title = title;
    let mut attr = SrcAttribute::new();
    attr.r#type = SrcAttributeType::from_string(link.kind.attribute());
    attr.value = link.register.clone();
    source.attribute_list.push(attr);
    source.add_repo_reference(repo_ref(repo));
    db.add_source(&mut source, trans, true)
}

/// What a link pasted by the user cites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSource {
    /// The site's name, or the host of a link not recognised.
    pub site: String,
    /// The register's key; `None` for a link not recognised.
    pub register: Option<String>,
    /// The page of the Citation: the view, or the person of a Geneanet tree.
    pub page: String,
}

/// What a link cites, or `None` when the text is not a web address.
pub fn link_source(url: &str, wording: &Wording) -> Option<LinkSource> {
    match parse_link(url) {
        Some(link) => {
            let planned = PlannedLink::new(link, "", wording);
            Some(LinkSource {
                site: planned.link.site.name.to_owned(),
                register: Some(planned.link.register),
                page: planned.page,
            })
        }
        None => Some(LinkSource {
            site: host_of(url)?,
            register: None,
            page: String::new(),
        }),
    }
}

/// Add the Citation of a link pasted by the user, in the shape a run gives: the site is a Repository, the register a Source, the view the page, and the link a note. Those the tree has are used again. `context` is what the record is about ("Laon, 1893"), for the title of a new register. The Source of a link not recognised has the name of its host.
pub fn cite_link(
    db: &mut DbGeneric,
    url: &str,
    wording: Wording,
    context: Option<&str>,
    trans: &mut DbTxn,
) -> Result<Option<Citation>, DbError> {
    let Some(shown) = link_source(url, &wording) else {
        return Ok(None);
    };
    let sources: Vec<Source> = db.iter_objects::<Source>().collect::<Result<_, _>>()?;
    let source = match parse_link(url) {
        Some(link) => {
            let known = db
                .iter_objects::<Repository>()
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .find(|repo| is_site(repo, link.site))
                .and_then(|repo| repo.handle);
            let repo = match known {
                Some(handle) => handle,
                None => add_site(db, link.site, trans)?,
            };
            let known = sources
                .into_iter()
                .find(|source| register_of(source).as_ref() == Some(&link.register))
                .and_then(|source| source.handle);
            match known {
                Some(handle) => {
                    keep_in(db, &handle, &repo, trans)?;
                    handle
                }
                None => {
                    let title = NormalizePlan {
                        wording,
                        moves: Vec::new(),
                        unrecognised: Vec::new(),
                        repositories: BTreeMap::new(),
                        registers: BTreeMap::new(),
                        contexts: context
                            .map(|text| (link.register.clone(), text.to_owned()))
                            .into_iter()
                            .collect(),
                    }
                    .register_title(&link);
                    add_register(db, &link, title, &repo, trans)?
                }
            }
        }
        None => match sources
            .into_iter()
            .find(|source| source.title == shown.site)
            .and_then(|source| source.handle)
        {
            Some(handle) => handle,
            None => {
                let mut source = Source::new();
                source.title = shown.site;
                db.add_source(&mut source, trans, true)?
            }
        },
    };
    let mut note = link_note(url, url);
    let note = db.add_note(&mut note, trans, true)?;
    let mut citation = Citation::new();
    citation.source_handle = Some(source);
    citation.page = shown.page;
    citation.note_list.push(note);
    db.add_citation(&mut citation, trans, true)?;
    Ok(Some(citation))
}

fn repo_ref(repo: &str) -> RepoRef {
    let mut reporef = RepoRef::new();
    reporef.r#ref = Some(repo.to_owned());
    reporef.media_type = SourceMediaType::from_value(SourceMediaType::ELECTRONIC);
    reporef
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_image_names_of_ark_viewers() {
        assert_eq!(
            decode_base64("YWQ0NF8yODM3XzA0NTMuanBn").as_deref(),
            Some("ad44_2837_0453.jpg")
        );
        assert_eq!(last_number("ad60_3e578_4_0091_e.jpg"), Some(91));
    }

    #[test]
    fn decodes_query_values() {
        assert_eq!(decode_query("jean+louis"), "jean louis");
        assert_eq!(decode_query("l%C3%A9a"), "léa");
        assert_eq!(decode_query("100%"), "100%");
    }
}
