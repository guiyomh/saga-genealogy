//! The splash screen: a small borderless window shown at launch while the preferences load and the first tree opens (user's request, 2026-12-21). Gramps has none: its `splash.jpg` is only the picture of the Tip of the Day dialog (gramps/gui/tipofday.py). See `port/notes.md`, M7.
//!
//! Its design is the D0 mockup, approved by the user on 2026-12-21: a 560 × 340 card with rounded corners, the logo and the name, the version, the start-up step over an indeterminate bar (still when the system asks for reduced motion, which GPUI's animations respect), and the licence line.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, Bounds, Context, FontWeight, Image, ImageFormat, Role,
    SharedString, Task, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, div, img, prelude::*, px, relative, rgb, size,
};

use crate::i18n::tr;
use crate::start::build_label;
use crate::start::checkout::Checkout;
use crate::ui::{fonts, theme};

/// How long GitHub has to give the versions of Saga before the tree opens. Past it, without a connection for example, the tree opens and the answer comes when it can.
pub const LONGEST_WAIT: Duration = Duration::from_millis(3000);

/// How long what GitHub answered stays before the tree opens, to be read (the user's request).
pub const PAUSE: Duration = Duration::from_secs(1);

/// The period of the indeterminate bar.
pub const BAR_PERIOD: Duration = Duration::from_millis(1300);

/// The width and height of the splash window.
pub const SIZE: (f32, f32) = (560., 340.);

/// "Version 0.1.0", with "· development" for a build made on a branch: a release is built from a tag or an archive.
pub fn version_line(checkout: &Checkout) -> String {
    let version = env!("CARGO_PKG_VERSION");
    if checkout.branch.is_some() {
        tr("Version %s · development").replace("%s", version)
    } else {
        format!("{} {version}", tr("Version"))
    }
}

/// Saga's logo, from the D0 mockup: a fir green rounded square with a white three-node pedigree fork.
pub static LOGO_SVG: &[u8] = include_bytes!("../../assets/icons/saga-logo.svg");

/// The logo as an image GPUI draws.
pub fn logo() -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, LOGO_SVG.to_vec()))
}

/// The colours of D0 that the other screens do not use.
mod colors {
    pub(super) const VERSION: u32 = 0x5d6670;
    pub(super) const STATUS: u32 = 0x3d474f;
    pub(super) const TRACK: u32 = 0xdfe6e3;
    pub(super) const FOOTER: u32 = 0x8a939b;
    pub(super) const RULE: u32 = 0xe3e6e2;
}

/// The splash screen's view: the start-up step in progress.
pub struct Splash {
    status: SharedString,
}

impl Splash {
    pub fn new() -> Self {
        Splash {
            status: SharedString::from(tr("Starting…")),
        }
    }

    /// Show the start-up step in progress.
    pub fn set_status(&mut self, status: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.status = status.into();
        cx.notify();
    }

    /// The step shown.
    pub fn status(&self) -> &SharedString {
        &self.status
    }
}

impl Default for Splash {
    fn default() -> Self {
        Self::new()
    }
}

/// Open the splash window, centred, above the other windows.
pub fn open(cx: &mut App) -> Task<gpui::Result<WindowHandle<Splash>>> {
    let bounds = Bounds::centered(None, size(px(SIZE.0), px(SIZE.1)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            app_id: Some(crate::start::APP_ID.to_owned()),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            focus: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        },
        |_, cx| cx.new(|_| Splash::new()),
    )
}

impl Render for Splash {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let bar = div()
            .h(px(3.))
            .w_full()
            .relative()
            .overflow_hidden()
            .rounded_full()
            .bg(rgb(colors::TRACK))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .w(relative(0.35))
                    .rounded_full()
                    .bg(rgb(theme::ACCENT))
                    .with_animation(
                        "splash-bar",
                        Animation::new(BAR_PERIOD).repeat(),
                        |segment, delta| segment.left(relative(delta * 1.35 - 0.35)),
                    ),
            );
        div()
            .id("splash")
            .role(Role::Dialog)
            .aria_label("Saga")
            .size_full()
            .flex()
            .flex_col()
            .rounded(px(16.))
            .overflow_hidden()
            .bg(rgb(theme::BG))
            .border_1()
            .border_color(rgb(theme::LINE))
            .font_family(fonts::TEXT)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .px_10()
                    .pt_10()
                    .pb_6()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_5()
                            .child(img(logo()).size(px(64.)).aria_label("Saga"))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_family(fonts::TITLE)
                                            .text_size(px(44.))
                                            .line_height(px(48.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme::INK))
                                            .child("Saga"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .text_color(rgb(colors::VERSION))
                                            .child(version_line(&build_label::checkout())),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .id("splash-status")
                                    .role(Role::Status)
                                    .text_size(px(14.))
                                    .text_color(rgb(colors::STATUS))
                                    .child(self.status.clone()),
                            )
                            .child(bar),
                    ),
            )
            .child(
                div()
                    .px_10()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(colors::RULE))
                    .text_size(px(11.))
                    .text_color(rgb(colors::FOOTER))
                    .child(tr("Free software under the AGPL v3 · based on Gramps")),
            )
    }
}
