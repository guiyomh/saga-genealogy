//! Printing a PDF through the system. GPUI cannot print: on macOS, the system's own print dialog is opened on the file by a small script (`print.js`), which `osascript` runs in its own process, so that Saga needs neither `unsafe` code nor another crate. The other systems have no dialog a program can open on a PDF: the file goes to the PDF viewer.

use std::path::Path;

/// Opens the print dialog on a PDF and waits until it closes; `false` when the system has none, or it could not be opened.
pub type Printer = fn(&Path) -> bool;

/// The system's print dialog.
#[cfg(target_os = "macos")]
pub fn system(path: &Path) -> bool {
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", include_str!("print.js")])
        .arg(path)
        .output();
    match output {
        Ok(output) if output.status.success() => true,
        Ok(output) => {
            log::warn!("print: {}", String::from_utf8_lossy(&output.stderr).trim());
            false
        }
        Err(error) => {
            log::warn!("print: {error}");
            false
        }
    }
}

/// The system's print dialog: none to open on a PDF.
#[cfg(not(target_os = "macos"))]
pub fn system(_path: &Path) -> bool {
    false
}
