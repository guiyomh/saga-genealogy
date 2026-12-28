//! The suggestions of places asked of Wikidata.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{Context, FontWeight, Role, SharedString, Window, div, px, rgb};
use saga_calc::tool::normalizeplaces as places;
use saga_calc::tool::normalizeplaces::Suggestion;
use saga_model::SagaType;
use saga_model::placename::PlaceName;
use saga_model::placetype::PlaceType;
use saga_model::url::Url;
use saga_model::urltype::UrlType;

use crate::i18n::tr;
use crate::records::record_editor::cells::label_of;
use crate::records::record_editor::{RecordEditor, Suggest};
use crate::ui::form::link;
use crate::ui::theme;

impl RecordEditor {
    /// Ask Wikidata for the places that fit the name, on a thread of its own.
    pub fn start_suggest(&mut self, cx: &mut Context<Self>) {
        let text = self.field("name", cx);
        if text.trim().is_empty() || self.suggest == Suggest::Looking {
            return;
        }
        self.suggest = Suggest::Looking;
        let maker = self.lookup_maker.clone();
        let options = crate::tools::model::places::places_options();
        let rx = crate::background::thread(move || {
            let mut lookup = maker(false);
            places::suggest(&text, lookup.as_mut(), &options)
        });
        cx.spawn(async move |this, cx| {
            let result = match crate::background::answer(
                &rx,
                Duration::from_millis(100),
                cx,
                |_| {},
            )
            .await
            {
                Some(answer) => answer,
                None => Err(saga_calc::tool::wikidata::LookupError::Other(tr(
                    "The lookup stopped.",
                ))),
            };
            let _ = this.update(cx, |this, cx| {
                this.suggest = match result {
                    Ok(found) => Suggest::Found(found),
                    Err(error) => {
                        Suggest::Failed(crate::tools::model::places::lookup_error_text(&error))
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Fill the editor with a suggestion: name and language, type, code and coordinates when Wikidata has them, the names in other languages, the Wikidata link, and the nearest enclosing place the tree has (by its Wikidata link) when the place has none.
    pub fn apply_suggestion(
        &mut self,
        suggestion: &Suggestion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let options = crate::tools::model::places::places_options();
        self.set_field("name", &suggestion.name, window, cx);
        self.set_field("lang", &suggestion.lang, window, cx);
        if !suggestion.code.is_empty() {
            self.set_field("code", &suggestion.code, window, cx);
        }
        if !suggestion.lat.is_empty() {
            self.set_field("latitude", &suggestion.lat, window, cx);
            self.set_field("longitude", &suggestion.long, window, cx);
        }
        let kind = places::suggestion_type(suggestion, &options);
        self.kind = kind.value();
        if self.kind == PlaceType::CUSTOM {
            self.custom_kind = kind.string();
        }
        let names = self.alt_names.items(cx);
        for (name, lang) in &suggestion.alt_names {
            if !names.iter().any(|n| n.get_value() == name) {
                let mut alt = PlaceName::new();
                alt.set_value(name.clone());
                alt.set_language(lang.clone());
                self.alt_names.push(alt, None, window, cx);
            }
        }
        let path = format!("{}{}", places::WIKIDATA_URL, suggestion.id);
        if !self.urls.items(cx).iter().any(|u| *u.get_path() == path) {
            let mut url = Url::new();
            url.set_type(UrlType::from_value(UrlType::WEB_HOME));
            url.set_path(path);
            url.set_description("Wikidata".to_owned());
            self.urls.push(url, None, window, cx);
        }
        if self.enclosed_by.items(cx).is_empty()
            && let Some(handle) = suggestion
                .enclosing
                .iter()
                .find_map(|(item, _)| self.by_item.get(item).cloned())
        {
            let title = label_of(&self.places.choices, Some(&handle));
            self.set_link(Some((handle, title)), window, cx);
        }
        self.suggest = Suggest::Idle;
        cx.notify();
    }

    /// The button, then what Wikidata suggests.
    pub(super) fn render_suggest(&self, cx: &mut Context<Self>) -> gpui::Div {
        let looking = self.suggest == Suggest::Looking;
        let mut column = div().flex().flex_col().gap_2().child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    link("place-suggest", tr("Suggest with Wikidata"))
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| this.start_suggest(cx))),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(theme::MUTED))
                        .child(match &self.suggest {
                            Suggest::Looking => tr("Looking on Wikidata…"),
                            Suggest::Found(found) if found.is_empty() => {
                                tr("Wikidata suggests no place for this name.")
                            }
                            Suggest::Failed(error) => error.clone(),
                            _ => tr("Only the name is sent to Wikidata."),
                        }),
                ),
        );
        if looking {
            return column;
        }
        if let Suggest::Found(found) = &self.suggest {
            let options = crate::tools::model::places::places_options();
            for (index, suggestion) in found.iter().enumerate() {
                let chosen = suggestion.clone();
                let kind = places::suggestion_type(suggestion, &options).to_string();
                column = column.child(
                    div()
                        .id(SharedString::from(format!("place-suggestion-{index}")))
                        .role(Role::Button)
                        .aria_label(format!(
                            "{} · {kind} · {}",
                            suggestion.name,
                            suggestion.context()
                        ))
                        .flex()
                        .flex_col()
                        .px_3()
                        .py_2()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.apply_suggestion(&chosen, window, cx)
                        }))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .text_size(px(14.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(suggestion.name.clone()),
                                )
                                .child(div().text_color(rgb(theme::MUTED)).child(kind)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme::MUTED))
                                .truncate()
                                .child(match suggestion.former_until {
                                    Some(year) => format!(
                                        "{} · {}",
                                        suggestion.context(),
                                        tr("former place, until %s")
                                            .replace("%s", &year.to_string())
                                    ),
                                    None => suggestion.context(),
                                }),
                        ),
                );
            }
        }
        column
    }
}
