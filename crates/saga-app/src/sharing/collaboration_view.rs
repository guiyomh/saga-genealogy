//! How a shared tree looks (`crate::sharing::collaboration`): the box at the bottom of the rail, the band and the frame of a tree that is on another computer, the dialogs, and the trees joined before on the welcome screen. The mock-ups are the user's choice (`port/notes.md`, M9).

use gpui::{
    AnyElement, ClipboardItem, Context, Div, Entity, FontWeight, Role as AriaRole, SharedString,
    Stateful, Window, div, prelude::*, px, rgb, svg,
};
use gpui_component::input::{Input, InputState};
use gpui_component::tooltip::Tooltip;
use saga_net::share::client::Membership;
use saga_net::share::server::GuestState;
use saga_net::share::{Lock, ShareError};

use crate::i18n::{current_language, tr};
use crate::sharing::collaboration::{CollaborationDialog, Role, Sharing, Visiting};
use crate::shell::Workspace;
use crate::start::lock_dialog::{Action, button, frame};
use crate::ui::assets::icon;
use crate::ui::{fonts, theme};

/// The band and the frame of a tree that is on another computer.
const REMOTE: u32 = 0x274c77;
/// The same while the connection is lost, and the ground and ink of its box.
const CUT: u32 = 0x8a5208;
const CUT_TINT: u32 = 0xfbf1dd;
/// The colours of the people, in their order; the owner has the first.
const PEOPLE: [u32; 6] = [
    theme::ACCENT,
    0x7a4f9e,
    0x2f6690,
    0x8a5a12,
    0xb26b45,
    0x56627a,
];
const OFFLINE: u32 = 0xa3aaa5;

/// `text` with a person's name in place of `%s`, and in French the elision before a vowel: "l'arbre d'Anne".
pub(crate) fn with_name(text: &str, name: &str) -> String {
    let vowel = name
        .chars()
        .next()
        .is_some_and(|c| "aeiouyhàâäéèêëîïôöùûüœæ".contains(c.to_lowercase().next().unwrap_or(c)));
    if vowel && current_language().starts_with("fr") {
        return text.replace("de %s", "d'%s").replace("%s", name);
    }
    text.replace("%s", name)
}

/// The round mark of a person: the first letter of their name.
fn avatar(name: &str, color: u32, size: f32) -> Div {
    let letter = name.chars().next().map(|c| c.to_uppercase().to_string());
    div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .bg(rgb(color))
        .text_color(rgb(theme::PANEL))
        .text_size(px(size * 0.45))
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(letter.unwrap_or_default())
}

fn person_color(index: usize) -> u32 {
    PEOPLE[index % PEOPLE.len()]
}

fn picture(name: &str, color: u32, size: f32) -> impl IntoElement {
    svg()
        .path(icon(name))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// A button of the box: the width of the rail.
fn side_button(id: &'static str, text: String, image: Option<&str>) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(AriaRole::Button)
        .aria_label(text.clone())
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_2()
        .py_1()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(0xc9cfca))
        .bg(rgb(theme::PANEL))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::INK))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .children(image.map(|name| picture(name, theme::INK, 14.)))
        .child(text)
}

/// A field with its label, and a word under it.
fn field(label: String, state: &Entity<InputState>, help: Option<String>) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::INK))
                .child(label.clone()),
        )
        .child(Input::new(state).aria_label(label))
        .children(help.map(|help| {
            div()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(help)
        }))
}

/// A remark in a dialog.
fn note(text: String, warning: bool) -> Div {
    let (ground, ink) = if warning {
        (CUT_TINT, CUT)
    } else {
        (theme::BG, theme::MUTED)
    };
    div()
        .flex()
        .gap_2p5()
        .px(px(14.))
        .py_3()
        .rounded(px(10.))
        .bg(rgb(ground))
        .text_size(px(14.))
        .text_color(rgb(theme::INK))
        .child(div().pt_0p5().child(picture("info", ink, 18.)))
        .child(div().flex_1().min_w_0().child(text))
}

/// The shape of every dialog of the collaboration: a title, a sentence, the content, the buttons.
pub(crate) fn dialog(
    title: String,
    lead: String,
    width: f32,
    content: Vec<AnyElement>,
    error: Option<String>,
    buttons: Vec<AnyElement>,
) -> AnyElement {
    let body = div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_size(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(title.clone()),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(rgb(theme::MUTED))
                        .child(lead),
                ),
        )
        .children(content)
        .children(error.map(|error| {
            div()
                .id("collaboration-error")
                .debug_selector(|| "collaboration-error".to_owned())
                .role(AriaRole::Alert)
                .text_size(px(14.))
                .text_color(rgb(0xa3302a))
                .child(error)
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .pt_1()
                .children(buttons),
        );
    frame("collaboration-dialog", title, AriaRole::Dialog, width, body).into_any_element()
}

fn act(
    cx: &mut Context<Workspace>,
    f: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) -> Action {
    Box::new(cx.listener(move |this, _, window, cx| f(this, window, cx)))
}

pub(crate) fn show(cx: &mut Context<Workspace>, dialog: Option<CollaborationDialog>) -> Action {
    act(cx, move |this, window, cx| {
        this.show_collaboration(dialog.clone(), window, cx)
    })
}

fn confirm(cx: &mut Context<Workspace>) -> Action {
    act(cx, |this, window, cx| {
        this.confirm_collaboration(window, cx)
    })
}

pub(crate) fn spacer() -> AnyElement {
    div().flex_1().into_any_element()
}

fn cancel(cx: &mut Context<Workspace>) -> AnyElement {
    button("collaboration-cancel", tr("Cancel"), false, false)
        .on_click(show(cx, None))
        .into_any_element()
}

pub(crate) fn main_button(text: String, cx: &mut Context<Workspace>) -> AnyElement {
    button("collaboration-ok", text, true, false)
        .on_click(confirm(cx))
        .into_any_element()
}

impl Workspace {
    /// The mark of someone who is editing a record.
    pub(crate) fn lock_mark(&self, lock: &Lock, size: f32) -> Div {
        avatar(&lock.name, self.lock_color(lock), size)
    }

    fn lock_color(&self, lock: &Lock) -> u32 {
        let index = match &self.collaboration.role {
            Role::Host(sharing) => {
                let guests = sharing.host.guests();
                guests.iter().position(|g| g.id == lock.id).map(|i| i + 1)
            }
            Role::Guest(visit) => visit.people.iter().position(|name| *name == lock.name),
            Role::Alone => None,
        };
        person_color(index.unwrap_or(0))
    }

    /// Over a person or a union someone else is editing: who, and what one can do meanwhile.
    pub(crate) fn render_locked(&self, lock: &Lock) -> impl IntoElement {
        let title = tr("%s is editing this record.").replace("%s", &lock.name);
        let text = tr("You can read it; it is unlocked as soon as %s has finished.")
            .replace("%s", &lock.name);
        div()
            .id("record-locked")
            .debug_selector(|| "record-locked".to_owned())
            .role(AriaRole::Status)
            .aria_label(format!("{title} {text}"))
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .mx_7()
            .mb_3()
            .px_4()
            .py_2p5()
            .rounded(px(12.))
            .bg(gpui::rgba((self.lock_color(lock) << 8) | 0x1a))
            .text_size(px(14.))
            .text_color(rgb(theme::INK))
            .child(self.lock_mark(lock, 28.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_1p5()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(text),
            )
    }

    /// The box at the bottom of the rail; an icon that unfolds the rail when it is folded.
    pub(crate) fn render_collaboration_box(
        &self,
        folded: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let role = &self.collaboration.role;
        // While the connection is being made, the window shows the user's own tree.
        let visit = match role {
            Role::Guest(visit) if visit.shown => Some(visit),
            _ => None,
        };
        let cut = visit.is_some_and(|visit| visit.waiting);
        let (ground, ink, image) = match role {
            _ if cut => (CUT_TINT, CUT, "offline"),
            Role::Host(_) => (0xeaf3f1, theme::ACCENT, "share"),
            _ if visit.is_some() => (0xe6ecf4, REMOTE, "share"),
            _ => (theme::BG, theme::INK, "share"),
        };
        if folded {
            return div()
                .id("collaboration-folded")
                .debug_selector(|| "collaboration-folded".to_owned())
                .role(AriaRole::Button)
                .aria_label(tr("Collaboration"))
                .p_1p5()
                .rounded_md()
                .bg(rgb(ground))
                .cursor_pointer()
                .tooltip(|window, cx| Tooltip::new(tr("Collaboration")).build(window, cx))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx)))
                .child(picture(image, ink, 20.))
                .into_any_element();
        }
        let (text, people, buttons) = match (role, visit) {
            (Role::Host(sharing), _) => (
                tr("You are sharing"),
                sharing_people(sharing),
                vec![
                    side_button("collaboration-manage", tr("Manage"), None).on_click(show(
                        cx,
                        Some(CollaborationDialog::Manage { renaming: false }),
                    )),
                ],
            ),
            (_, Some(visit)) => (
                if cut {
                    tr("Offline, read only")
                } else {
                    with_name(&tr("At %s's"), visit.host())
                },
                if cut { Vec::new() } else { visitors(visit) },
                vec![
                    side_button("collaboration-leave", tr("Leave"), None)
                        .on_click(act(cx, |this, window, cx| {
                            this.ask_before_leaving(window, cx)
                        })),
                ],
            ),
            _ => {
                let mut buttons = Vec::new();
                if self.tree().is_some() {
                    buttons.push(
                        side_button("collaboration-share", tr("Share"), Some("share"))
                            .on_click(show(cx, Some(CollaborationDialog::Share))),
                    );
                }
                buttons.push(
                    side_button("collaboration-join", tr("Join"), Some("join"))
                        .on_click(show(cx, Some(CollaborationDialog::Join))),
                );
                (tr("Nothing shared"), Vec::new(), buttons)
            }
        };
        div()
            .id("collaboration")
            .debug_selector(|| "collaboration".to_owned())
            .role(AriaRole::Group)
            .aria_label(tr("Collaboration"))
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_1p5()
            .p_2p5()
            .rounded(px(12.))
            .bg(rgb(ground))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(ink))
                    .child(picture(image, ink, 15.))
                    .child(tr("Collaboration")),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(if cut { CUT } else { theme::MUTED }))
                    .child(text),
            )
            .when(!people.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap_1().children(
                    people.into_iter().enumerate().map(|(i, (name, color))| {
                        let tip = SharedString::from(name.clone());
                        avatar(&name, color, 26.)
                            .id(("collaboration-person", i))
                            .aria_label(name)
                            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    }),
                ))
            })
            .children(buttons)
            .into_any_element()
    }

    /// The band at the top of the window while the tree shown is on another computer.
    pub(crate) fn render_collaboration_band(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Role::Guest(visit) = &self.collaboration.role else {
            return None;
        };
        if !visit.shown {
            return None;
        }
        let cut = visit.waiting;
        let (title, text) = if let Some(ended) = &visit.ended {
            let revoked = *ended == ShareError::Revoked;
            (
                ended_title(revoked, visit.host()),
                if revoked {
                    tr("What you typed is still here, to copy it.")
                } else {
                    tr("What you typed is still here. Saga reconnects if the sharing starts again.")
                },
            )
        } else if cut {
            (
                with_name(
                    &tr("The computer of %s does not answer any more"),
                    visit.host(),
                ),
                tr("Saga reconnects by itself."),
            )
        } else {
            (
                with_name(&tr("You are in the tree of %s"), visit.host()),
                if visit.write {
                    with_name(
                        &tr("Your changes are saved on the computer of %s"),
                        visit.host(),
                    )
                } else {
                    tr("You can read it, not change it")
                },
            )
        };
        Some(
            div()
                .id("collaboration-band")
                .debug_selector(|| "collaboration-band".to_owned())
                .role(AriaRole::Status)
                .aria_label(format!("{title}. {text}"))
                .flex_none()
                .flex()
                .items_center()
                .gap_2p5()
                .px_4()
                .py_1p5()
                .bg(rgb(if cut { CUT } else { REMOTE }))
                .text_size(px(14.))
                .text_color(rgb(theme::PANEL))
                .child(picture(
                    if cut { "offline" } else { "screen" },
                    theme::PANEL,
                    17.,
                ))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(div().flex_1().min_w_0().pl_2().truncate().child(text))
                .when(cut && visit.ended != Some(ShareError::Revoked), |d| {
                    d.child(
                        div()
                            .id("collaboration-retry")
                            .debug_selector(|| "collaboration-retry".to_owned())
                            .role(AriaRole::Button)
                            .aria_label(tr("Try again"))
                            .px_2p5()
                            .py_0p5()
                            .rounded(px(7.))
                            .border_1()
                            .border_color(rgb(theme::PANEL))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, _| this.retry_shared()))
                            .child(tr("Try again")),
                    )
                })
                .into_any_element(),
        )
    }

    /// What is over the window: the frame of a tree that is on another computer, the last message, the dialog.
    pub(crate) fn render_collaboration_overlay(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut over = Vec::new();
        if let Role::Guest(visit) = &self.collaboration.role
            && visit.shown
        {
            let color = rgb(if visit.waiting { CUT } else { REMOTE });
            // Four sides rather than one box over the window, which would take the clicks.
            let side = || div().absolute().bg(color);
            over.extend(
                [
                    side().top_0().left_0().bottom_0().w(px(4.)),
                    side().top_0().right_0().bottom_0().w(px(4.)),
                    side().left_0().right_0().bottom_0().h(px(4.)),
                ]
                .map(IntoElement::into_any_element),
            );
        }
        if let Some(toast) = &self.collaboration.toast {
            over.push(
                div()
                    .id("collaboration-toast")
                    .debug_selector(|| "collaboration-toast".to_owned())
                    .role(AriaRole::Status)
                    .aria_label(toast.clone())
                    .absolute()
                    .right(px(24.))
                    .bottom(px(44.))
                    .max_w(px(420.))
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .px_4()
                    .py_3()
                    .rounded(px(12.))
                    .bg(rgb(theme::INK))
                    .text_size(px(14.))
                    .text_color(rgb(theme::PANEL))
                    .shadow_lg()
                    .child(picture("share", theme::PANEL, 17.))
                    .child(div().flex_1().min_w_0().child(toast.clone()))
                    .into_any_element(),
            );
        }
        over.extend(self.render_collaboration_dialog(cx));
        over
    }

    fn render_collaboration_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = &self.collaboration;
        let title = self.tree().map(|tree| tree.title.clone());
        let title = title.unwrap_or_default();
        let error = state.error.clone();
        let name = || {
            field(
                tr("Your name"),
                &state.name,
                Some(tr("The others see you under this name")),
            )
        };
        Some(match state.dialog()? {
            CollaborationDialog::Share => dialog(
                tr("Share %s").replace("%s", &title),
                tr("The others open this tree from their own computer, on the same network."),
                560.,
                vec![name().into_any_element()],
                error,
                vec![spacer(), cancel(cx), main_button(tr("Share"), cx)],
            ),
            CollaborationDialog::Manage { renaming } => {
                let Role::Host(sharing) = &state.role else {
                    return None;
                };
                self.render_manage(sharing, *renaming, cx)
            }
            CollaborationDialog::Stop => dialog(
                tr("Stop sharing?"),
                tr("Nobody can open %s from another computer any more.").replace("%s", &title),
                560.,
                self.others_locks()
                    .iter()
                    .filter(|lock| !lock.handles.is_empty())
                    .map(|lock| {
                        let text = tr("%s is editing a record: what they have not saved yet will not be in your tree.");
                        note(text.replace("%s", &lock.name), true)
                    })
                    .chain([note(
                        tr("Those who joined can come back without a code the next time you share this tree."),
                        false,
                    )])
                    .map(IntoElement::into_any_element)
                    .collect(),
                error,
                vec![
                    spacer(),
                    button("collaboration-cancel", tr("Cancel"), false, false)
                        .on_click(show(
                            cx,
                            Some(CollaborationDialog::Manage { renaming: false }),
                        ))
                        .into_any_element(),
                    main_button(tr("Stop sharing"), cx),
                ],
            ),
            CollaborationDialog::Join => {
                let mut content = vec![
                    name().into_any_element(),
                    field(
                        tr("Address"),
                        &state.join_address,
                        Some(tr("Shown by Saga on the other computer")),
                    )
                    .into_any_element(),
                    field(
                        tr("Code"),
                        &state.join_code,
                        Some(tr("Asked the first time only")),
                    )
                    .into_any_element(),
                ];
                if self.tree().is_some() {
                    let text = tr("Your tree %s closes here, and loses nothing. You find it again in the recent trees.");
                    content.push(note(text.replace("%s", &title), false).into_any_element());
                }
                dialog(
                    tr("Join a shared tree"),
                    tr("The person who shares their tree gives you the address and the code."),
                    560.,
                    content,
                    error,
                    vec![spacer(), cancel(cx), main_button(tr("Join"), cx)],
                )
            }
            CollaborationDialog::Connecting => {
                let Role::Guest(visit) = &state.role else {
                    return None;
                };
                let mut content = Vec::new();
                if visit.waiting {
                    let text = tr("The other computer does not answer yet. Check that the tree is shared there, that both computers are on the same network, and the address. Saga keeps trying.");
                    content.push(note(text, true).into_any_element());
                }
                if cfg!(target_os = "macos") {
                    let text = tr("macOS may ask whether Saga can access the local network: answer “Allow”. Saga then connects by itself.");
                    content.push(note(text, false).into_any_element());
                }
                dialog(
                    tr("Connecting to %s…").replace("%s", &visit.address),
                    tr("Saga is trying to reach the other computer."),
                    560.,
                    content,
                    error,
                    vec![
                        spacer(),
                        button("collaboration-cancel", tr("Cancel"), false, false)
                            .on_click(act(cx, |this, window, cx| this.leave_shared(window, cx)))
                            .into_any_element(),
                    ],
                )
            }
            CollaborationDialog::Ended {
                host,
                title,
                revoked,
                typing,
            } => {
                let mut content = Vec::new();
                let mut buttons = vec![spacer()];
                if *typing {
                    let text = if *revoked {
                        tr("What you were typing was not saved. It stays on the screen, to copy it.")
                    } else {
                        tr("What you were typing was not saved. It stays on the screen: you can save it if the sharing starts again.")
                    };
                    content.push(note(text, true).into_any_element());
                    buttons.push(
                        button(
                            "collaboration-give-up",
                            tr("Leave without saving"),
                            false,
                            false,
                        )
                        .on_click(act(cx, |this, window, cx| this.leave_shared(window, cx)))
                        .into_any_element(),
                    );
                    buttons.push(main_button(tr("Back to what I typed"), cx));
                } else {
                    buttons.push(main_button(tr("Back to the welcome screen"), cx));
                }
                dialog(
                    ended_title(*revoked, host),
                    if *revoked {
                        tr("Your access was taken away. To come back, ask for a new code.")
                    } else {
                        tr("You cannot open %s for the moment.").replace("%s", title)
                    },
                    560.,
                    content,
                    error,
                    buttons,
                )
            }
            CollaborationDialog::Choose => return self.render_choice(cx),
        })
    }

    /// The address, the code and the people.
    fn render_manage(
        &self,
        sharing: &Sharing,
        renaming: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = &self.collaboration;
        let code = sharing.host.code();
        let copied = state.address.clone().zip(code.clone());
        let big = |label: String, text: String| {
            div()
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(24.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(text),
                )
        };
        let address = state.address.clone();
        let address = address.unwrap_or_else(|| tr("No network: connect this computer"));
        let blocked = code.is_none();
        let about = if blocked {
            tr("Too many wrong codes were typed: make a new one.")
        } else {
            tr("The same code for everyone, until you stop sharing. Each one types their own name.")
        };
        let address = div()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .py_3()
            .rounded(px(12.))
            .bg(rgb(0xeaf3f1))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_8()
                    .child(big(tr("Address"), address))
                    .children(code.map(|code| {
                        big(tr("Code"), code).debug_selector(|| "collaboration-code".to_owned())
                    }))
                    .child(div().flex_1())
                    .children(copied.map(|(address, code)| {
                        button("collaboration-copy", tr("Copy"), false, false).on_click(
                            move |_, _, cx| {
                                let text = tr("Address: %(address)s, code: %(code)s")
                                    .replace("%(address)s", &address)
                                    .replace("%(code)s", &code);
                                cx.write_to_clipboard(ClipboardItem::new_string(text))
                            },
                        )
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_size(px(13.))
                    .text_color(rgb(if blocked { CUT } else { theme::MUTED }))
                    .child(div().flex_1().min_w_0().child(about))
                    .child(
                        crate::records::editor::link(
                            "collaboration-renew".to_owned(),
                            tr("New code"),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.renew_code(cx))),
                    ),
            );
        let me = sharing.host.people().into_iter().next().unwrap_or_default();
        let me = if renaming {
            div()
                .flex()
                .items_end()
                .gap_2p5()
                .child(field(tr("Your name"), &state.name, None))
                .child(main_button(tr("Save"), cx))
        } else {
            let change = CollaborationDialog::Manage { renaming: true };
            person_line(
                &me,
                person_color(0),
                tr("%s (you)").replace("%s", &me),
                tr("The name the others see"),
            )
            .child(
                button("collaboration-rename", tr("Change my name"), false, false)
                    .on_click(show(cx, Some(change))),
            )
        };
        let guests = sharing.host.guests();
        let guests = if guests.is_empty() {
            div()
                .id("collaboration-nobody")
                .text_size(px(14.))
                .text_color(rgb(theme::MUTED))
                .child(tr("Nobody has joined yet."))
        } else {
            div()
                .id("collaboration-guests")
                .max_h(px(260.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_3()
                .children(
                    guests
                        .iter()
                        .enumerate()
                        .map(|(i, guest)| render_guest(i, guest, cx)),
                )
        };
        let privacy = div()
            .text_size(px(13.))
            .text_color(rgb(theme::MUTED))
            .child(tr("Whoever has the code sees the whole tree, with living people, private records and images."));
        dialog(
            tr("Sharing of %s").replace("%s", &sharing.title),
            tr(
                "Open to those who have the address and the code, as long as this tree stays open here.",
            ),
            680.,
            vec![
                address.into_any_element(),
                me.into_any_element(),
                guests.into_any_element(),
                privacy.into_any_element(),
            ],
            state.error.clone(),
            vec![
                button("collaboration-stop", tr("Stop sharing"), false, true)
                    .on_click(show(cx, Some(CollaborationDialog::Stop)))
                    .into_any_element(),
                spacer(),
                button("collaboration-close", tr("Close"), true, false)
                    .on_click(show(cx, None))
                    .into_any_element(),
            ],
        )
    }

    /// The trees joined before, under the recent trees of the welcome screen.
    pub(crate) fn render_joined(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let joined = self.collaboration.joined();
        if joined.is_empty() {
            return None;
        }
        let rows: Vec<AnyElement> = joined
            .iter()
            .enumerate()
            .map(|(i, member)| render_membership(i, member, cx))
            .collect();
        Some(
            div()
                .id("joined")
                .role(AriaRole::List)
                .aria_label(tr("Trees of other computers"))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(tr("Trees of other computers")),
                )
                .children(rows)
                .into_any_element(),
        )
    }
}

fn ended_title(revoked: bool, host: &str) -> String {
    if revoked {
        with_name(&tr("You are not in the tree of %s any more"), host)
    } else {
        tr("%s has stopped sharing").replace("%s", host)
    }
}

/// The people of a shared tree on its owner's computer: the owner, then the guests who are there.
fn sharing_people(sharing: &Sharing) -> Vec<(String, u32)> {
    let me = sharing.host.people().into_iter().next();
    let guests = sharing.host.guests();
    let there = guests.into_iter().enumerate().filter(|(_, g)| g.online);
    me.map(|name| (name, person_color(0)))
        .into_iter()
        .chain(there.map(|(i, g)| (g.name, person_color(i + 1))))
        .collect()
}

fn visitors(visit: &Visiting) -> Vec<(String, u32)> {
    let people = visit.people.iter().cloned().enumerate();
    people.map(|(i, name)| (name, person_color(i))).collect()
}

fn person_line(name: &str, color: u32, title: String, text: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(avatar(name, color, 34.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(text),
                ),
        )
}

/// A guest: what they may do, and the cross that takes their access away.
fn render_guest(i: usize, guest: &GuestState, cx: &mut Context<Workspace>) -> AnyElement {
    let color = if guest.online {
        person_color(i + 1)
    } else {
        OFFLINE
    };
    let text = if guest.online {
        tr("Connected")
    } else {
        tr("Not connected")
    };
    let revoked = guest.id.clone();
    let remove = tr("Take the access of %s away").replace("%s", &guest.name);
    let tip = SharedString::from(remove.clone());
    person_line(&guest.name, color, guest.name.clone(), text)
        .child(render_rights(i, guest, cx))
        .child(
            div()
                .id(("collaboration-revoke", i))
                .debug_selector(move || format!("collaboration-revoke-{i}"))
                .role(AriaRole::Button)
                .aria_label(remove)
                .p_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.revoke_guest(&revoked, cx)))
                .child(picture("close", theme::MUTED, 16.)),
        )
        .into_any_element()
}

/// What a guest may do: change the tree, or only read it.
fn render_rights(i: usize, guest: &GuestState, cx: &mut Context<Workspace>) -> impl IntoElement {
    let side = |write: bool, text: String| {
        let on = guest.write == write;
        let id = guest.id.clone();
        let name = if write { "write" } else { "read" };
        div()
            .id(SharedString::from(format!("collaboration-{name}-{i}")))
            .debug_selector(move || format!("collaboration-{name}-{i}"))
            .role(AriaRole::RadioButton)
            .aria_label(text.clone())
            .px_2p5()
            .py_1()
            .cursor_pointer()
            .when(!write, |d| d.border_l_1().border_color(rgb(theme::LINE)))
            .when(on, |d| {
                d.bg(rgb(theme::ACCENT_TINT))
                    .text_color(rgb(theme::ACCENT))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
            .on_click(cx.listener(move |this, _, _, cx| this.allow_guest(&id, write, cx)))
            .child(text)
    };
    div()
        .id(("collaboration-rights", i))
        .role(AriaRole::RadioGroup)
        .aria_label(tr("What %s can do").replace("%s", &guest.name))
        .flex_none()
        .flex()
        .rounded(px(9.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .overflow_hidden()
        .text_size(px(13.))
        .text_color(rgb(theme::INK))
        .child(side(true, tr("Can edit")))
        .child(side(false, tr("Can view")))
}

fn render_membership(i: usize, member: &Membership, cx: &mut Context<Workspace>) -> AnyElement {
    let (joined, forgotten) = (member.clone(), member.id.clone());
    let remove = tr("Remove %s from this list").replace("%s", &member.title);
    let tip = SharedString::from(remove.clone());
    div()
        .flex()
        .items_center()
        .gap_3()
        .px(px(14.))
        .py_2p5()
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(0xe8ebe8))
        .bg(rgb(theme::PANEL))
        .child(picture("screen", REMOTE, 20.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .font_family(fonts::TITLE)
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(member.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(with_name(&tr("At %s's, on another computer"), &member.host)),
                ),
        )
        .child(
            div()
                .debug_selector(move || format!("joined-open-{i}"))
                .child(button("joined-open", tr("Join"), true, false).on_click(
                    cx.listener(move |this, _, window, cx| this.rejoin(joined.clone(), window, cx)),
                )),
        )
        .child(
            div()
                .id(("joined-forget", i))
                .role(AriaRole::Button)
                .aria_label(remove)
                .p_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.forget_joined(&forgotten, cx)))
                .child(picture("close", theme::MUTED, 16.)),
        )
        .into_any_element()
}
