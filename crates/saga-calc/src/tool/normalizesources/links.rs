//! The links the tool recognises: their site, their register and the view they show.

use std::sync::OnceLock;

use crate::websearch::registers;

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

/// The hosts that serve several archives, whose links do not say which.
const SHARED_HOSTS: &[&str] = &["archinoe.net", "archinoe.fr"];

/// The hosts the archives of a department had before the one of the table, by its key, without `www.`: the links of a tree may still have them.
const FORMER_HOSTS: &[(&str, &str)] = &[
    ("ad09", "archives.minisite.ariege.inovawork.net"),
    ("ad25", "recherche-archives.doubs.fr"),
    ("ad42", "loire.fr"),
    ("ad45", "consultation.archives-loiret.fr"),
    ("ad49", "archives49.fr"),
    ("ad53", "chercher-archives.lamayenne.fr"),
    ("ad54", "archivesenligne.archives.cg54.fr"),
    ("ad54", "archivesenligne.meurthe-et-moselle.fr"),
    ("ad63", "archivesdepartementales.puydedome.fr"),
    ("ad67", "archives.bas-rhin.fr"),
    ("ad82", "archives82.fr"),
];

/// A host without its `www.`: the archives of the departments answer with and without it.
fn bare(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

/// The archives of the departments that [`SITES`] does not have, from the table of the registers ([`registers::table`]). Two departments on one host are left out: a link does not say which it is of.
fn departments() -> &'static [Site] {
    static READ: OnceLock<Vec<Site>> = OnceLock::new();
    READ.get_or_init(|| {
        let hosts: Vec<Option<String>> = registers::table()
            .iter()
            .map(|r| host_of(&r.url).map(|host| bare(&host).to_owned()))
            .collect();
        registers::table()
            .iter()
            .zip(&hosts)
            .filter_map(|(registers, host)| {
                let host = host.as_deref()?;
                let key = format!("ad{}", registers.code.to_lowercase());
                let shared = SHARED_HOSTS.contains(&host)
                    || hosts.iter().flatten().filter(|h| *h == host).count() > 1;
                if shared || SITES.iter().any(|site| site.key == key) {
                    return None;
                }
                let scheme = registers.url.split("://").next()?;
                let home = format!("{scheme}://{}/", host_of(&registers.url)?);
                // Read once and kept for the life of the program, as the built-in table is.
                let former = FORMER_HOSTS
                    .iter()
                    .filter(|(of, _)| *of == key)
                    .map(|(_, host)| *host);
                let hosts: Vec<&'static str> = std::iter::once(&*host.to_owned().leak())
                    .chain(former)
                    .collect();
                Some(Site {
                    key: key.leak(),
                    name: &registers.archives,
                    home: home.leak(),
                    website: false,
                    hosts: hosts.leak(),
                    naan: "",
                })
            })
            .collect()
    })
}

/// Every site recognised: [`SITES`], then the archives of the other departments.
pub fn sites() -> impl Iterator<Item = &'static Site> {
    SITES.iter().chain(departments())
}

/// The site of a host, or `None`.
pub(super) fn site_of_host(host: &str) -> Option<&'static Site> {
    let host = host.to_lowercase();
    SITES
        .iter()
        .find(|site| site.hosts.contains(&host.as_str()))
        .or_else(|| {
            departments()
                .iter()
                .find(|site| site.hosts.contains(&bare(&host)))
        })
}

/// The site of a key.
pub fn site(key: &str) -> Option<&'static Site> {
    sites().find(|site| site.key == key)
}

/// The host of a link, in lower case.
pub fn host_of(url: &str) -> Option<String> {
    split_url(url).map(|parts| parts.host.to_lowercase())
}

/// The site of [`SITES`] a link belongs to: the one [`parse_link`] recognises, else the one of its host, whatever the link shows. The archives of the other departments are not given: what Saga may ask a site for is known only for those of [`SITES`].
pub fn site_of(url: &str) -> Option<&'static Site> {
    parse_link(url)
        .map(|link| link.site)
        .or_else(|| site_of_host(split_url(url)?.host))
        .filter(|site| SITES.iter().any(|known| known.key == site.key))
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
    /// The records of a site whose links do not name their register: attribute `Register`, one Source for the site.
    Unnamed,
}

/// The custom `SrcAttributeType` that holds the register's key on its Source.
pub const ARK_ATTRIBUTE: &str = "ARK";
/// The same, for the registers that are not ARKs.
pub const REGISTER_ATTRIBUTE: &str = "Register";

impl RegisterKind {
    pub fn attribute(self) -> &'static str {
        match self {
            RegisterKind::Ark => ARK_ATTRIBUTE,
            RegisterKind::Register | RegisterKind::Tree | RegisterKind::Unnamed => {
                REGISTER_ATTRIBUTE
            }
        }
    }
}

/// A link recognised: its site, its register and the view it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub url: String,
    pub site: &'static Site,
    pub kind: RegisterKind,
    /// The register's key, unique across sites: `ark:/42067/…`, `geneanet:registres/…`, `geneanet:<user>`, `agatha:…`, `ad44:registre:…`, `ad44:detail:…`; `<site>:records` for the records without a register.
    pub register: String,
    /// The view number, if the URL gives it.
    pub view: Option<u64>,
    /// What the page shows, when it is not a view: the person of a Geneanet tree (`p` and `n`), or the identifier of a record without a register.
    pub label: Option<String>,
}

/// The parts of a URL the tool reads.
struct UrlParts<'a> {
    host: &'a str,
    path: &'a str,
    query: &'a str,
}

/// The address without a scheme written twice (`https://https://…`), as some imports hold.
fn single_scheme(url: &str) -> &str {
    let without = |text: &str| {
        text.strip_prefix("https://")
            .or_else(|| text.strip_prefix("http://"))
            .map(str::len)
    };
    let mut url = url;
    while let Some(rest) = without(url)
        && without(&url[url.len() - rest..]).is_some()
    {
        url = &url[url.len() - rest..];
    }
    url
}

fn split_url(url: &str) -> Option<UrlParts<'_>> {
    let url = single_scheme(url);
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

pub(in crate::tool) fn query_value<'a>(query: &'a str, key: &str) -> Option<&'a str> {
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

pub(in crate::tool) fn number(segment: &str) -> Option<u64> {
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

/// The view, from 1, that the fragment of an Arkothèque page shows: `#visionneuse-manual|<path>|0|<n>`, `n` counted from 0, its `|` encoded or not.
fn viewer_view(url: &str) -> Option<u64> {
    let (_, fragment) = url.split_once('#')?;
    let fragment = fragment.replace("%7C", "|").replace("%7c", "|");
    match fragment.split('|').collect::<Vec<_>>().as_slice() {
        ["visionneuse-manual", _, "0", shown] => number(shown)?.checked_add(1),
        _ => None,
    }
}

/// Recognise a link: its site, register and view, or `None`.
pub fn parse_link(url: &str) -> Option<Link> {
    let url = single_scheme(url);
    let parts = split_url(url)?;
    let segments: Vec<&str> = parts.path.split('/').filter(|s| !s.is_empty()).collect();
    let link = |site: &'static Site, kind, register: String, view, label| Link {
        url: url.to_owned(),
        site,
        kind,
        register,
        view,
        label,
    };
    // ARK permalinks, whatever the host.
    if let Some(at) = segments.iter().position(|s| *s == "ark:") {
        let naan = segments.get(at + 1)?;
        let id = segments.get(at + 2)?;
        // The authority says whose it is, whatever the host; else the host of a department's archives does.
        let site = SITES
            .iter()
            .find(|s| !s.naan.is_empty() && s.naan == *naan)
            .or_else(|| site_of_host(parts.host))?;
        let view = ark_view(&segments[at + 3..]);
        return Some(link(
            site,
            RegisterKind::Ark,
            format!("ark:/{naan}/{id}"),
            view,
            None,
        ));
    }
    let site = site_of_host(parts.host)?;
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
        // The search pages of an Arkothèque site: `detail` is the register, the fragment the view its viewer shows.
        (key, _)
            if let Some(register) = query_value(parts.query, "detail").and_then(number)
                && !site.website =>
        {
            Some(link(
                site,
                RegisterKind::Register,
                format!("{key}:detail:{register}"),
                viewer_view(url),
                None,
            ))
        }
        ("ad22", ["EC", "ecx", "consult.aspx"]) => {
            let image = query_value(parts.query, "image").filter(|id| !id.is_empty())?;
            Some(link(
                site,
                RegisterKind::Unnamed,
                "ad22:records".to_owned(),
                None,
                Some(image.to_owned()),
            ))
        }
        ("agatha", ["data", "acts", record]) => Some(link(
            site,
            RegisterKind::Unnamed,
            "agatha:records".to_owned(),
            None,
            Some((*record).to_owned()),
        )),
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
        // The page of an archive that names no register: its record is filed with the site's own.
        (key, path)
            if !site.website
                && !SHARED_HOSTS.contains(&bare(parts.host))
                && !(path.is_empty() && parts.query.is_empty()) =>
        {
            Some(link(
                site,
                RegisterKind::Unnamed,
                format!("{key}:records"),
                None,
                None,
            ))
        }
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
