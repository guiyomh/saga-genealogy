//! Saga's logo in the macOS Dock, for a program that runs outside an application bundle, as `cargo run` starts it: macOS shows it the icon of a command line tool. A Saga addition (user's request, 2026-12-23; `port/notes.md`, M9). The Dock takes the name under it from the file, `saga-app`: only a bundle can give another, and an `Info.plist` in the program's own section does not change it.

/// The logo with the margin macOS leaves around an icon: 824 points of 1024.
pub fn icon_svg() -> String {
    String::from_utf8_lossy(crate::start::splash::LOGO_SVG).replacen(
        "viewBox=\"0 0 64 64\"",
        "viewBox=\"-7.75 -7.75 79.5 79.5\"",
        1,
    )
}

/// Show the logo in the Dock, unless Saga runs from a bundle, which has its own icon.
#[cfg(target_os = "macos")]
pub fn show_logo() {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage, NSImageScaling, NSImageView};
    use objc2_foundation::NSData;

    let bundled = std::env::current_exe()
        .is_ok_and(|exe| exe.parent().is_some_and(|d| d.ends_with("Contents/MacOS")));
    let Some(mtm) = MainThreadMarker::new().filter(|_| !bundled) else {
        return;
    };
    let data = NSData::with_bytes(icon_svg().as_bytes());
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
        log::warn!("macOS cannot read the logo for the Dock");
        return;
    };
    // `setApplicationIconImage` is an unsafe function, which this crate forbids; the Dock tile's view is not.
    let tile = NSApplication::sharedApplication(mtm).dockTile();
    let view = NSImageView::imageViewWithImage(&image, mtm);
    // The tile is larger than the 64 points of the image, which a view only makes smaller by default.
    view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    tile.setContentView(Some(&view));
    tile.display();
}

#[cfg(not(target_os = "macos"))]
pub fn show_logo() {}
