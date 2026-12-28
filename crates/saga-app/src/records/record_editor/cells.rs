//! The cells of the tables of the editor: how each is read from the record and written into it.

use gpui::{Context, Window};
use saga_model::SagaType;
use saga_model::address::Address;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::reporef::RepoRef;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcattrtype::SrcAttributeType;
use saga_model::srcmediatype::SourceMediaType;
use saga_model::url::Url;
use saga_model::urltype::UrlType;

use crate::records::editor::choices::{date_text, parse_date};
use crate::records::record_editor::{Record, RecordEditor};

pub(super) fn gid_of(record: &Record) -> String {
    match record {
        Record::Source(o) => o.get_saga_id(),
        Record::Citation(o) => o.get_saga_id(),
        Record::Place(o) => o.get_saga_id(),
        Record::Repository(o) => o.get_saga_id(),
        Record::Note(o) => o.get_saga_id(),
    }
    .cloned()
    .unwrap_or_default()
}

pub(super) fn label_of(choices: &[(Handle, String)], handle: Option<&Handle>) -> String {
    handle
        .and_then(|h| choices.iter().find(|(c, _)| c == h))
        .map(|(_, l)| l.clone())
        .unwrap_or_default()
}

pub(super) fn placeref_get(r: &PlaceRef) -> Vec<String> {
    vec![date_text(r.get_date_object())]
}

pub(super) fn placeref_set(r: &mut PlaceRef, v: &[String]) {
    r.set_date_object(parse_date(&v[0]));
}

pub(super) fn placename_get(n: &PlaceName) -> Vec<String> {
    vec![
        n.get_value().to_owned(),
        n.get_language().to_owned(),
        date_text(n.get_date_object()),
    ]
}

pub(super) fn placename_set(n: &mut PlaceName, v: &[String]) {
    n.set_value(v[0].trim().to_owned());
    n.set_language(v[1].trim().to_owned());
    n.set_date_object(parse_date(&v[2]));
}

pub(super) fn url_get(u: &Url) -> Vec<String> {
    vec![
        u.get_type().to_string(),
        u.get_path().to_owned(),
        u.get_description().to_owned(),
    ]
}

pub(super) fn url_set(u: &mut Url, v: &[String]) {
    u.set_type(UrlType::from_string(v[0].trim()));
    u.set_path(v[1].trim().to_owned());
    u.set_description(v[2].clone());
}

pub(super) fn reporef_get(r: &RepoRef) -> Vec<String> {
    vec![r.get_call_number().clone(), r.get_media_type().to_string()]
}

pub(super) fn reporef_set(r: &mut RepoRef, v: &[String]) {
    r.set_call_number(v[0].clone());
    r.set_media_type(SourceMediaType::from_string(v[1].trim()));
}

pub(super) fn srcattr_get(a: &SrcAttribute) -> Vec<String> {
    vec![a.r#type.to_string(), a.value.clone()]
}

pub(super) fn srcattr_set(a: &mut SrcAttribute, v: &[String]) {
    a.r#type = SrcAttributeType::from_string(v[0].trim());
    a.value = v[1].clone();
}

pub(super) fn address_get(a: &Address) -> Vec<String> {
    vec![
        a.street.clone(),
        a.locality.clone(),
        a.city.clone(),
        a.county.clone(),
        a.state.clone(),
        a.postal.clone(),
        a.country.clone(),
        a.phone.clone(),
        date_text(&a.date),
    ]
}

pub(super) fn address_set(a: &mut Address, v: &[String]) {
    a.street = v[0].clone();
    a.locality = v[1].clone();
    a.city = v[2].clone();
    a.county = v[3].clone();
    a.state = v[4].clone();
    a.postal = v[5].clone();
    a.country = v[6].clone();
    a.phone = v[7].clone();
    a.date = parse_date(&v[8]);
}

pub(super) fn add_alt_name(
    this: &mut RecordEditor,
    window: &mut Window,
    cx: &mut Context<RecordEditor>,
) {
    this.alt_names.push(PlaceName::new(), None, window, cx);
}

pub(super) fn add_url(
    this: &mut RecordEditor,
    window: &mut Window,
    cx: &mut Context<RecordEditor>,
) {
    this.urls.push(Url::new(), None, window, cx);
}

pub(super) fn add_data(
    this: &mut RecordEditor,
    window: &mut Window,
    cx: &mut Context<RecordEditor>,
) {
    this.data.push(SrcAttribute::new(), None, window, cx);
}

pub(super) fn add_address(
    this: &mut RecordEditor,
    window: &mut Window,
    cx: &mut Context<RecordEditor>,
) {
    this.addresses.push(Address::new(), None, window, cx);
}
