//! The panels of the application, of the tree and of the backups.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role, div, px, rgb};
use gpui_component::input::Input;

use crate::i18n::tr;
use crate::preferences::components::form::{check, choices, heading, hint, row};
use crate::preferences::formats::{chosen_language_any, languages, listed_language, numbered};
use crate::preferences::panels::AUTOBACKUPS;
use crate::preferences::view::{Preferences, PreferencesEvent};
use crate::records::editor::choices::matches;
use crate::settings::{
    BACKUP_PATH, UpdateCheck, get_bool, get_int, update_check, update_last_check,
};
use crate::ui::form::value;
use crate::ui::{fonts, theme};

impl Preferences {
    pub(super) fn render_general(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let autoload = get_bool("behavior.autoload");
        let chosen = chosen_language_any();
        let listed = chosen.as_deref().map(listed_language);
        let found = languages(
            &value(&self.language_query, cx),
            &crate::i18n::current_language(),
        );
        // The list is longer than its frame: the language chosen is brought into view.
        if std::mem::take(&mut self.reveal_language)
            && let Some(at) = found
                .iter()
                .position(|(code, _)| Some(code) == listed.as_ref())
        {
            self.language_scroll.scroll_to_item(at);
        }
        let mut list = div()
            .id("pref-lang-list")
            .debug_selector(|| "pref-lang-list".into())
            .max_h(px(300.))
            .overflow_y_scroll()
            .track_scroll(&self.language_scroll)
            .flex()
            .flex_col()
            .p_1();
        if found.is_empty() {
            list = list.child(
                div()
                    .px_2p5()
                    .py_1p5()
                    .text_size(px(14.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("No language found")),
            );
        }
        for (code, name) in found {
            let on = listed.as_deref() == Some(code.as_str());
            let pick = code.clone();
            list = list.child(
                div()
                    .id(gpui::ElementId::Name(format!("pref-lang-{code}").into()))
                    .debug_selector({
                        let code = code.clone();
                        move || format!("pref-lang-{code}")
                    })
                    .role(Role::ListBoxOption)
                    .aria_label(name.clone())
                    .aria_selected(on)
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2p5()
                    .px_2p5()
                    .py_1p5()
                    .rounded(px(7.))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .map(|d| match on {
                        true => d.bg(rgb(theme::ACCENT_TINT)),
                        false => d.hover(|d| d.bg(rgb(theme::HOVER))),
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.set_language(Some(&pick), cx)))
                    .child(div().flex_1().child(name))
                    .when(on, |d| {
                        d.child(div().text_color(rgb(theme::ACCENT)).child("✓"))
                    })
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(theme::MUTED))
                            .child(code.clone()),
                    ),
            );
        }
        let follow = chosen.is_none();
        div()
            .flex()
            .flex_col()
            .child(heading(tr("General")))
            .child(row(
                tr("Interface language"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        check(
                            "pref-lang-system".into(),
                            tr("Follow the system's language"),
                            follow,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if follow {
                                let current = crate::i18n::current_language();
                                let current = saga_calc::sagalocale::check_available_translations(&current)
                                    .unwrap_or(current);
                                this.set_language(Some(&current), cx)
                            } else {
                                this.set_language(None, cx)
                            }
                        })),
                    )
                    .child(
                        div()
                            .w(px(340.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(rgb(theme::LINE))
                            .bg(rgb(theme::PANEL))
                            .overflow_hidden()
                            .child(div().p_1().child(Input::new(&self.language_query)))
                            // The wheel over the list scrolls the list, not the page under it.
                            .child(div().occlude().child(list)),
                    )
                    .child(hint(tr(
                        "The 34 Gramps 6.0.8 catalogues with a date format. Saga's own texts are translated in French only for now; the others show in English. Applies at the next start.",
                    ))),
            ))
            .child(row(
                tr("Environment Settings"),
                check(
                    "pref-autoload".into(),
                    tr("Remember last Family Tree"),
                    autoload,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.set_autoload(!autoload, cx))),
            ))
            .child(row(tr("Updates"), self.render_updates(cx)))
            .into_any_element()
    }

    /// The new versions of Saga (`crate::shell::updates`): a Saga addition.
    fn render_updates(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let automatic = update_check() == UpdateCheck::Automatic;
        let last = match update_last_check() {
            0 => tr("Never checked"),
            time => tr("Last check: %s").replace("%s", &saga_date::datehandler::format_time(time)),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                check(
                    "pref-updates".into(),
                    tr("Check at each start, then once a day"),
                    automatic,
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(PreferencesEvent::CheckUpdates(!automatic));
                    cx.notify();
                })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x_3()
                    .gap_y_1()
                    .child(
                        crate::ui::form::button("pref-updates-now", tr("Check now"), false)
                            .flex_none()
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(PreferencesEvent::SearchUpdates)
                            })),
                    )
                    .child(hint(last)),
            )
            .child(hint(tr(
                "Saga reads the list of its versions on GitHub, which sees the address of your connection as any site does. Nothing of your tree is sent.",
            )))
    }

    pub(super) fn render_tree(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(tree) = self.tree.clone() else {
            return div()
                .flex()
                .flex_col()
                .child(heading(tr("Family Tree")))
                .child(hint(tr(
                    "These settings are those of the open tree: open one to change them.",
                )))
                .child(self.render_backups(cx))
                .into_any_element();
        };
        let mut search = div().flex().flex_col().gap_1();
        if let Some(query) = &self.home_query {
            let text = value(query, cx);
            let mut found = div().flex().flex_col();
            for (i, (handle, name)) in matches(&tree.people, &text, 6).into_iter().enumerate() {
                let handle = handle.clone();
                found = found.child(
                    div()
                        .id(("pref-home-choice", i))
                        .debug_selector(move || format!("pref-home-choice-{i}"))
                        .role(Role::ListBoxOption)
                        .aria_label(name.clone())
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .text_sm()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.choose_home(handle.clone(), cx)),
                        )
                        .child(name.clone()),
                );
            }
            search = search.w(px(420.)).child(Input::new(query)).child(found);
        }
        let size = format!("{:.1} Mo", tree.size as f64 / 1_000_000.0).replace('.', ",");
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Family Tree")))
            .child(hint(
                tr("These settings are saved in the open tree, %s.").replace("%s", &tree.title),
            ))
            .child(row(
                tr("Home person"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .w(px(420.))
                            .px_3p5()
                            .py_2p5()
                            .rounded(px(12.))
                            .border_1()
                            .border_color(rgb(theme::LINE))
                            .bg(rgb(theme::PANEL))
                            .child(
                                div()
                                    .id("pref-home")
                                    .debug_selector(|| "pref-home".to_owned())
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(fonts::TITLE)
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        tree.home
                                            .as_ref()
                                            .map_or_else(|| tr("No home person"), |(_, n)| n.clone()),
                                    ),
                            )
                            .when(!tree.readonly, |d| {
                                d.child(
                                    crate::ui::form::button("pref-home-change", tr("Change…"), false)
                                        .flex_none()
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.toggle_home_search(window, cx)
                                        })),
                                )
                            }),
                    )
                    .child(search)
                    .child(hint(tr(
                        "Where the tree and the Home button start; the relationships of the sheet are counted from this person.",
                    ))),
            ))
            .child(row(
                tr("Folder of the images and documents"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .w(px(420.))
                                    .on_action(cx.listener(|this, _: &gpui_component::input::Enter, _, cx| {
                                        this.apply_mediapath(cx)
                                    }))
                                    .child(Input::new(&self.mediapath)),
                            )
                            .when(!tree.readonly, |d| {
                                d.child(
                                    crate::ui::form::button("pref-media-apply", tr("Apply"), false)
                                        .on_click(cx.listener(|this, _, _, cx| this.apply_mediapath(cx))),
                                )
                                .child(
                                    crate::ui::form::button("pref-media-choose", tr("Choose…"), false)
                                        .on_click(cx.listener(|_, _, _, cx| {
                                            cx.emit(PreferencesEvent::ChooseMediaPath)
                                        })),
                                )
                            }),
                    )
                    .children(tree.media_folder.as_ref().map(|folder| self.media_folder(folder, cx)))
                    .children(tree.media_elsewhere.as_ref().map(|(count, from)| {
                        let text = tr("%(count)d files are still in %(folder)s.")
                            .replace("%(count)d", &count.to_string())
                            .replace("%(folder)s", &from.display().to_string());
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().flex_1().min_w_0().child(hint(text)))
                            .when(!tree.readonly, |d| {
                                d.child(
                                    crate::ui::form::button("pref-media-move", tr("Move them…"), false)
                                        .flex_none()
                                        .on_click(cx.listener(|_, _, _, cx| {
                                            cx.emit(PreferencesEvent::MoveMedia)
                                        })),
                                )
                            })
                    }))
                    .child(hint(tr(
                        "Leave it empty for the folder “Saga Media”, beside the file of the tree.",
                    ))),
            ))
            .child(row(
                tr("Storage"),
                div()
                    .text_size(px(14.))
                    .text_color(rgb(0x3d474f))
                    .child(format!("SQLite · {} · {size}", tree.path)),
            ))
            .into_any_element()
    }

    /// The folder in use, which opens when it is there: the setting may be empty, or a path with variables.
    fn media_folder(&self, folder: &std::path::Path, cx: &mut Context<Self>) -> AnyElement {
        let path = folder.display().to_string();
        div()
            .id("pref-media-folder")
            .debug_selector(|| "pref-media-folder".to_owned())
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .text_color(rgb(0x3d474f))
                    .child(tr("Your files are in %s").replace("%s", &path)),
            )
            .when(folder.is_dir(), |d| {
                d.child(
                    crate::ui::form::button("pref-media-show", tr("Open the folder"), false)
                        .flex_none()
                        .on_click(
                            cx.listener(|_, _, _, cx| cx.emit(PreferencesEvent::ShowMediaFolder)),
                        ),
                )
            })
            .into_any_element()
    }

    /// "Backup Management" of `add_famtree_panel`: for every tree, not only the open one.
    pub(super) fn render_backups(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Backup Management")))
            .child(row(
                tr("Backup path"),
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .max_w(px(420.))
                            .children(self.field(BACKUP_PATH).map(Input::new)),
                    )
                    .child(
                        crate::ui::form::button("pref-backup-choose", tr("Choose…"), false)
                            .flex_none()
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(PreferencesEvent::ChooseBackupPath)
                            })),
                    ),
            ))
            .child(row(
                tr("Backup on exit"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.checkbox("database.backup-on-exit", "Backup on exit", cx))
                    .child(hint(tr(
                        "Only when the tree changed since its last automatic backup.",
                    ))),
            ))
            .child(row(
                tr("Autobackup"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(choices(
                        "pref-autobackup",
                        numbered(&AUTOBACKUPS, get_int("database.autobackup")),
                        cx,
                        |this, i, cx| this.set_number("database.autobackup", i as i64, cx),
                    ))
                    .child(hint(
                        tr("Saga keeps the last %d automatic backups of a tree and removes the older ones.")
                            .replace("%d", &crate::tools::model::backup::AUTOBACKUPS_KEPT.to_string()),
                    )),
            ))
            .into_any_element()
    }
}
