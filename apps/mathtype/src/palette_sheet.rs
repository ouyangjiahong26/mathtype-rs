//! The palette sheet: one picture per Greek letter the panels offer and one per template entry.
//!
//! A Greek picture draws the panel's entry and the same letter typed at the keyboard side by
//! side. The two insertion paths reach the canvas through different code, so a row holding both
//! shows whether they draw the same face. A template picture fills every slot the entry inserts
//! with a sample letter, so the shape of the construct is visible. The sheet is a review aid
//! rather than a check: nothing here asserts that the two paths agree.

use crate::i18n::{Text, t};
use mt_core::{Char, Class, Font, Math, Node, Path, Space};
use mt_edit::{Editor, PaletteItem, PaletteKind, category_palettes, palettes};

/// Whether `ch` is a Greek letter the panels offer.
///
/// The hook theta `ϑ` counts as one: it sits in the lowercase grid next to the letters. The
/// hook upsilon `ϒ` the uppercase grid offers has no other spelling, so it counts too.
fn is_greek_letter(ch: char) -> bool {
    matches!(ch as u32, 0x0391..=0x03A9 | 0x03B1..=0x03C9 | 0x03D1 | 0x03D2 | 0x03D5 | 0x03D6)
}

/// The Greek letters the panels offer, in panel order, once each.
///
/// The statistics palette repeats σ, μ and ρ from the Greek grid and the trigonometry palette
/// repeats π, so a letter reached twice keeps its first entry.
fn greek_entries() -> Vec<(char, Class, Font)> {
    let mut entries: Vec<(char, Class, Font)> = Vec::new();
    for palette in palettes().iter().chain(category_palettes().iter()) {
        if !crate::palette_text::GREEK_PALETTES.contains(&palette.id) {
            continue;
        }
        for column in palette.columns {
            for item in *column {
                let PaletteItem::Symbol { ch, class, font } = item else {
                    continue;
                };
                if is_greek_letter(*ch) && !entries.iter().any(|(seen, ..)| seen == ch) {
                    entries.push((*ch, *class, *font));
                }
            }
        }
    }
    entries
}

/// One template palette entry the sheet draws.
struct TemplateEntry {
    /// Index of the panel in [`palettes`].
    panel: usize,
    /// Template name, written to `templates.txt`.
    name: &'static str,
    /// The node the entry inserts, with its empty slots filled.
    node: Node,
}

/// The template entries of the toolbar palettes, in panel and column order.
fn template_entries() -> Vec<TemplateEntry> {
    let mut entries = Vec::new();
    for (panel, palette) in palettes().iter().enumerate() {
        if palette.kind != PaletteKind::Templates {
            continue;
        }
        for column in palette.columns {
            for item in *column {
                let PaletteItem::Template(template) = item else {
                    continue;
                };
                let (mut node, _) = template.build();
                fill_slots(&mut node, 'a');
                entries.push(TemplateEntry {
                    panel,
                    name: template.name(),
                    node,
                });
            }
        }
    }
    entries
}

/// Fill every empty slot with a sample letter, so a template picture shows its whole shape.
fn fill_slots(node: &mut Node, sample: char) {
    if node.is_empty_slot() {
        *node = Node::variable(sample);
        return;
    }
    for index in 0..node.slot_count() {
        if let Some(slot) = node.slot_mut(index) {
            fill_slots(slot, sample);
        }
    }
}

/// `mathtype-rs palette-sheet <outdir>`: one PNG per Greek letter, with the panel entry, a quad
/// space and the same letter typed at the keyboard in one row, one PNG per template entry with
/// its slots filled, plus `README.txt`, `templates.txt` and `font-report.txt`.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let outdir = match args {
        [outdir] if !outdir.starts_with("--") => std::path::PathBuf::from(outdir),
        _ => return Err("usage: mathtype-rs palette-sheet <outdir>".to_owned()),
    };
    std::fs::create_dir_all(&outdir)
        .map_err(|error| format!("cannot create {}: {error}", outdir.display()))?;
    clear_previous_sheet(&outdir)?;
    let style = mt_layout::LayoutStyle::display(18.0);
    let entries = greek_entries();
    for (ch, class, font) in &entries {
        let mut typed = Editor::new();
        typed.insert_char(*ch);
        let typed_node = match typed.math().node_at(&Path::root()) {
            Some(Node::Row(row)) => row.first().cloned(),
            _ => None,
        }
        .ok_or_else(|| format!("typing {ch} inserted no character"))?;
        let math = Math::new(Node::row([
            Node::Char(Char::new(*ch, *class, *font)),
            Node::Space(Space::Quad),
            typed_node,
        ]));
        let png =
            crate::write_math_with_style(&math, crate::Format::Png, &style, 3.0, crate::BLACK_INK)?;
        let path = outdir.join(format!("U+{:04X}.png", *ch as u32));
        std::fs::write(&path, png)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    let templates = template_entries();
    for (index, entry) in templates.iter().enumerate() {
        let math = Math::new(Node::row([entry.node.clone()]));
        let png =
            crate::write_math_with_style(&math, crate::Format::Png, &style, 3.0, crate::BLACK_INK)?;
        let path = outdir.join(format!("T-{:02}-{index:03}.png", entry.panel));
        std::fs::write(&path, png)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    let mut listing = String::from(t!(Text::PaletteSheetColumns));
    for (index, entry) in templates.iter().enumerate() {
        listing.push_str(&format!(
            "{}\tT-{:02}-{index:03}.png\t{}\n",
            crate::palette_text::palette_name(palettes()[entry.panel].id),
            entry.panel,
            entry.name
        ));
    }
    std::fs::write(outdir.join("templates.txt"), listing)
        .map_err(|error| format!("cannot write templates.txt: {error}"))?;
    let readme = outdir.join("README.txt");
    std::fs::write(&readme, readme_text())
        .map_err(|error| format!("cannot write {}: {error}", readme.display()))?;
    let report = outdir.join("font-report.txt");
    std::fs::write(
        &report,
        mt_render::metrics::Faces::load().report().to_string(),
    )
    .map_err(|error| format!("cannot write {}: {error}", report.display()))?;
    println!(
        "{} Greek letters and {} template entries written to {}",
        entries.len(),
        templates.len(),
        outdir.display()
    );
    Ok(())
}

/// Remove the files a previous run wrote, so a picture the panels no longer offer does not linger
/// in the directory.
///
/// Only the names this command writes are removed. Another file in the directory is left alone.
fn clear_previous_sheet(outdir: &std::path::Path) -> Result<(), String> {
    clear_written(outdir, |name| {
        ((name.starts_with("U+") || name.starts_with("T-")) && name.ends_with(".png"))
            || name == "README.txt"
            || name == "templates.txt"
            || name == "font-report.txt"
    })
}

/// Remove every file in `outdir` whose name `written` accepts.
///
/// The sheet commands share it: each passes the names it writes, so a file another command wrote
/// stays where it is.
pub(crate) fn clear_written(
    outdir: &std::path::Path,
    written: impl Fn(&str) -> bool,
) -> Result<(), String> {
    let entries = std::fs::read_dir(outdir)
        .map_err(|error| format!("cannot read {}: {error}", outdir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read {}: {error}", outdir.display()))?;
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if written(name) {
            std::fs::remove_file(&path)
                .map_err(|error| format!("cannot remove {}: {error}", path.display()))?;
        }
    }
    Ok(())
}

/// What the sheet's files hold, in the terms a reviewer reads it in.
fn readme_text() -> &'static str {
    t!(Text::PaletteSheetReadme)
}
