//! `just chart-gallery`: every specimen in every theme, in colour and in black and white, as SVG (text and outlines) and PDF, in the directory given (`target/chart-gallery` by default), for review by eye.

use saga_chart::page::{self, Margins, OrientationChoice, Paper, Placement};
use saga_chart::specimen::specimen;
use saga_chart::style::Theme;
use saga_chart::svg::{self, SvgOptions};

fn main() -> Result<(), String> {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/chart-gallery".to_owned());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut written = 0;
    for base in Theme::all() {
        for (theme, suffix) in [(base.clone(), ""), (base.monochrome(), "-bw")] {
            let scene = specimen(&theme);
            let name = format!("specimen-{}{suffix}", theme.id);
            let poster = page::place(
                &scene,
                Placement::Poster {
                    margins: Margins::uniform(0.0),
                },
            );
            let a4 = page::place(
                &scene,
                Placement::Fit {
                    paper: Paper::A4,
                    orientation: OrientationChoice::Auto,
                    margins: Margins::uniform(10.0),
                },
            );
            let files = [
                (
                    format!("{name}.svg"),
                    svg::write(&poster[0], SvgOptions::default()).into_bytes(),
                ),
                (
                    format!("{name}-outlines.svg"),
                    svg::write(
                        &poster[0],
                        SvgOptions {
                            text_as_outlines: true,
                        },
                    )
                    .into_bytes(),
                ),
                (format!("{name}-a4.pdf"), saga_chart::pdf::write(&a4)?),
            ];
            for (file, bytes) in files {
                std::fs::write(format!("{dir}/{file}"), bytes).map_err(|e| e.to_string())?;
                written += 1;
            }
        }
    }
    println!("{written} files written to {dir}");
    Ok(())
}
