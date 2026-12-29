//! The windows of the new versions, drawn.

use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, HighlightStyle, Role, StyledText, div, img, px, rgb};
use saga_calc::releases::{Kind, Line, Package, Release, System, Version};

use crate::i18n::tr;
use crate::start::lock_dialog::{Action, button, frame};
use crate::start::splash;
use crate::start::updates::model::{UpdateDialog, download_label, french, size_text, steps};
use crate::ui::form::link;
use crate::ui::picture::{icon, spinner};
use crate::ui::{fonts, theme};

/// What the buttons do.
pub(crate) struct Actions {
    pub close: Action,
    pub search: Action,
    /// Download the newest version, or open the page of the versions when it has no file for this system.
    pub download: Action,
    pub quit: Action,
    pub copy: Action,
    /// Open the page of the news, and the one of the versions.
    pub changelog: Action,
    pub versions: Action,
}

/// The text of the windows, a little lighter than the titles.
const TEXT: u32 = 0x3d474f;

/// Draw `dialog`; `automatic` is the box of the searches Saga makes by itself, `height` the height of the window.
pub(crate) fn render(
    dialog: &UpdateDialog,
    current: &Version,
    system: Option<System>,
    automatic: AnyElement,
    height: f32,
    actions: Actions,
) -> AnyElement {
    match dialog {
        UpdateDialog::Searching => searching(actions),
        UpdateDialog::UpToDate => up_to_date(current, automatic, actions),
        UpdateDialog::News(releases) => news(releases, current, system, height, actions),
        UpdateDialog::Install(package, system) => install(package, *system, actions),
        UpdateDialog::Failed(error) => failed(error, actions),
    }
}

fn title(text: String, size: f32) -> gpui::Div {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::INK))
        .child(text)
}

fn small(text: String) -> gpui::Div {
    div()
        .text_size(px(14.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// The logo with a title and a line under it.
fn with_logo(text: String, under: String) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_4()
        .child(img(splash::logo()).size(px(48.)).flex_none())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(title(text, 21.))
                .child(small(under)),
        )
}

/// The foot of a window: something on the left, the buttons on the right.
fn foot(left: AnyElement, buttons: Vec<AnyElement>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2p5()
        .child(div().flex_1().min_w_0().flex().child(left))
        .children(buttons)
}

fn body() -> gpui::Div {
    div().flex().flex_col().gap_4()
}

fn searching(actions: Actions) -> AnyElement {
    let text = tr("Looking for a new version…");
    let content = body()
        .child(
            div()
                .flex()
                .items_center()
                .gap_3p5()
                .child(spinner("update-spinner", 26.))
                .child(title(text.clone(), 17.)),
        )
        .child(foot(
            div().into_any_element(),
            vec![
                button("update-close", tr("Cancel"), false, false)
                    .on_click(actions.close)
                    .into_any_element(),
            ],
        ));
    frame("update-searching", text, Role::Dialog, 420., content).into_any_element()
}

fn up_to_date(current: &Version, automatic: AnyElement, actions: Actions) -> AnyElement {
    let text = tr("Saga is up to date");
    let under = tr("Version %s is the latest.").replace("%s", &current.to_string());
    let content = body()
        .child(with_logo(text.clone(), under))
        .child(automatic)
        .child(foot(
            link("update-changelog", tr("What each version changes ↗"))
                .debug_selector(|| "update-changelog".to_owned())
                .on_click(actions.changelog)
                .into_any_element(),
            vec![
                button("update-close", tr("Close"), true, false)
                    .on_click(actions.close)
                    .into_any_element(),
            ],
        ));
    frame("update-none", text, Role::Dialog, 480., content).into_any_element()
}

/// A line of the news, its strong pieces in semibold.
fn line(line: &Line) -> AnyElement {
    let mut text = String::new();
    let mut marks = Vec::new();
    for span in &line.spans {
        let start = text.len();
        text.push_str(&span.text);
        if span.strong {
            let style = HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            };
            marks.push((start..text.len(), style));
        }
    }
    match line.kind {
        Kind::Heading => title(text, 14.).pt_1().into_any_element(),
        Kind::Text => div().child(text).into_any_element(),
        Kind::Item => div()
            .flex()
            .gap_2()
            .child(div().flex_none().text_color(rgb(theme::ACCENT)).child("•"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(StyledText::new(text).with_highlights(marks)),
            )
            .into_any_element(),
    }
}

/// What the window of the news takes besides the news themselves, and the room these get.
const AROUND_NEWS: f32 = 330.;
const NEWS_HEIGHT: std::ops::RangeInclusive<f32> = 140. ..=340.;

fn news(
    releases: &[Release],
    current: &Version,
    system: Option<System>,
    height: f32,
    actions: Actions,
) -> AnyElement {
    let newest = releases.first();
    let version = newest.map_or(current, |release| &release.version);
    let text = tr("Saga %s is available").replace("%s", &version.to_string());
    let under = tr("You have version %s.").replace("%s", &current.to_string());
    let french = french();
    let mut list = div()
        .id("update-news-list")
        .debug_selector(|| "update-news-list".to_owned())
        .max_h(px(
            (height - AROUND_NEWS).clamp(*NEWS_HEIGHT.start(), *NEWS_HEIGHT.end())
        ))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_2()
        .px_5()
        .pb_3();
    for release in releases {
        // Someone who skipped versions reads what each one brought.
        if releases.len() > 1 {
            let version = tr("Version %s").replace("%s", &release.version.to_string());
            list = list.child(title(version, 15.).text_color(rgb(theme::ACCENT)).pt_1());
        }
        list = list.children(release.news(french).iter().map(line));
    }
    let package = system.and_then(|system| Some((system, newest?.package(system)?)));
    let (file, label) = match package {
        Some((system, package)) => (
            small(package.name.clone())
                .min_w_0()
                .text_size(px(12.))
                .child(size_text(package.size))
                .into_any_element(),
            download_label(system),
        ),
        None => (
            small(tr("No file for this computer yet."))
                .text_size(px(12.))
                .into_any_element(),
            tr("See the versions ↗"),
        ),
    };
    let content = body()
        .child(with_logo(text.clone(), under))
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(px(14.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .text_size(px(14.))
                .text_color(rgb(theme::INK))
                .child(
                    title(tr("What changes for you"), 15.)
                        .px_5()
                        .pt_3p5()
                        .pb_2(),
                )
                .child(list)
                .child(
                    div()
                        .flex()
                        .px_5()
                        .py_2p5()
                        .border_t_1()
                        .border_color(rgb(theme::LINE))
                        .child(
                            link("update-changelog", tr("What each version changes ↗"))
                                .debug_selector(|| "update-changelog".to_owned())
                                .on_click(actions.changelog),
                        ),
                ),
        )
        .child(
            div()
                .px_3p5()
                .py_2p5()
                .rounded(px(12.))
                .bg(rgb(0xfbefdf))
                .text_size(px(14.))
                .text_color(rgb(theme::INK))
                .child(tr(
                    "Do you share a tree? Update all the computers: they need the same version.",
                )),
        )
        .child(foot(
            file,
            vec![
                button("update-close", tr("Later"), false, false)
                    .on_click(actions.close)
                    .into_any_element(),
                button("update-download", label, true, false)
                    .on_click(actions.download)
                    .into_any_element(),
            ],
        ));
    frame("update-news", text, Role::Dialog, 580., content).into_any_element()
}

fn install(package: &Package, system: System, actions: Actions) -> AnyElement {
    let text = tr("Install the new version");
    let under = tr("Your browser downloads %s.").replace("%s", &package.name);
    let mut copy = Some(actions.copy);
    let steps = steps(system, &package.name)
        .into_iter()
        .enumerate()
        .map(|(i, step)| {
            let copy = step.command.as_ref().and_then(|_| copy.take());
            div()
                .flex()
                .items_start()
                .gap_3p5()
                .py_3()
                .when(i > 0, |d| d.border_t_1().border_color(rgb(0xeef0ed)))
                .child(
                    div()
                        .size(px(26.))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(theme::ACCENT_TINT))
                        .text_color(rgb(theme::ACCENT))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child((i + 1).to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::INK))
                                .child(step.title),
                        )
                        .child(small(step.text)),
                )
                .children(copy.map(|copy| {
                    link("update-copy", tr("Copy"))
                        .debug_selector(|| "update-copy".to_owned())
                        .on_click(copy)
                }))
        })
        .collect::<Vec<_>>();
    let content = body()
        .child(title(text.clone(), 21.))
        .child(small(under))
        .child(
            div()
                .px_5()
                .py_1()
                .rounded(px(14.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .children(steps),
        )
        .child(
            div()
                .text_size(px(14.))
                .text_color(rgb(TEXT))
                .child(tr("Your trees and settings are kept.")),
        )
        .child(foot(
            link("update-versions", tr("Nothing downloads? ↗"))
                .debug_selector(|| "update-versions".to_owned())
                .on_click(actions.versions)
                .into_any_element(),
            vec![
                button("update-close", tr("Close"), false, false)
                    .on_click(actions.close)
                    .into_any_element(),
                button("update-quit", tr("Quit Saga"), true, false)
                    .on_click(actions.quit)
                    .into_any_element(),
            ],
        ));
    frame("update-install", text, Role::Dialog, 560., content).into_any_element()
}

fn failed(error: &str, actions: Actions) -> AnyElement {
    let text = tr("The search failed");
    let content = body()
        .child(
            div()
                .flex()
                .items_start()
                .gap_3p5()
                .child(
                    div()
                        .size(px(40.))
                        .flex_none()
                        .rounded(px(11.))
                        .bg(rgb(0xfbefdf))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("offline", 20., 0x8a4a12)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(title(text.clone(), 20.))
                        .child(div().text_size(px(14.)).text_color(rgb(TEXT)).child(tr(
                            "Saga could not read its versions on GitHub. Check your connection, then try again.",
                        )))
                        .child(small(error.to_owned()).text_size(px(12.))),
                ),
        )
        .child(foot(
            link("update-versions", tr("See the versions ↗"))
                .debug_selector(|| "update-versions".to_owned())
                .on_click(actions.versions)
                .into_any_element(),
            vec![
                button("update-close", tr("Close"), false, false)
                    .on_click(actions.close)
                    .into_any_element(),
                button("update-retry", tr("Try again"), true, false)
                    .on_click(actions.search)
                    .into_any_element(),
            ],
        ));
    frame("update-failed", text, Role::Dialog, 500., content).into_any_element()
}
