//! The embedded fonts are known to the platform's text system under the family names the views use. GPUI's test platform has no fonts, so this asks the real one, on macOS, from the main thread.
//!
//! Without libtest's `main`, it answers `--list` itself: cargo-nextest, which continuous integration uses, asks each test program for its tests that way, then runs them one by one.

#[cfg(target_os = "macos")]
fn main() {
    let asked = |flag: &str| std::env::args().any(|arg| arg == flag);
    if asked("--list") {
        // The second list nextest asks for is that of the ignored tests: none.
        if !asked("--ignored") {
            println!("embedded_fonts_load: test");
        }
        return;
    }
    let text_system = gpui_platform::current_platform(true).text_system();
    text_system.add_fonts(saga_app::ui::fonts::files()).unwrap();
    let names = text_system.all_font_names();
    for family in [saga_app::ui::fonts::TEXT, saga_app::ui::fonts::TITLE] {
        assert!(
            names.iter().any(|name| name == family),
            "{family} is not a family name"
        );
    }
    println!("embedded_fonts_load ... ok");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
