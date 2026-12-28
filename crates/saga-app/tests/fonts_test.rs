//! The embedded fonts are known to the platform's text system under the family names the views use. GPUI's test platform has no fonts, so this asks the real one, on macOS, from the main thread.

#[cfg(target_os = "macos")]
fn main() {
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
