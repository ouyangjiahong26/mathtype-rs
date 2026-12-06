//! The spacing sheet: one picture of a fixed formula per built-in style preset, plus a table of
//! the spacing values each preset lays it out with.
//!
//! The four presets differ in their spacing tables and sizes, so the pictures show what a change
//! to the Define Spacing dialog or a preset does to scripts, fractions, radicals, fences, limits,
//! matrices and accents. The sheet is a review aid rather than a check: nothing here asserts that
//! a preset matches MathType's rendering.

use crate::i18n::{Text, t};
use mt_layout::Spacing;
use mt_style_preset::builtin_id;

/// The formula every preset lays out. It exercises the items the spacing table controls:
/// scripts, fractions, radicals, fences, limits, matrices, accents and a prime.
const FORMULA: &str = r"\frac{a^{2}+b_{1}}{c_{2}}+\sqrt[3]{x^{2}+1}+\left(\sum_{i=1}^{n} i\right)+\int_{0}^{1} f(x) dx+\hat{y}+\bar{z}+\tilde{w}+\begin{matrix}a&b\\c&d\end{matrix}+\text{中}a+\prime";

/// `mathtype-rs spacing-sheet <outdir>`: one PNG per built-in preset and a `spacing-sheet.txt`
/// listing the spacing table each one used.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let outdir = match args {
        [outdir] if !outdir.starts_with("--") => std::path::PathBuf::from(outdir),
        _ => return Err("usage: mathtype-rs spacing-sheet <outdir>".to_owned()),
    };
    std::fs::create_dir_all(&outdir)
        .map_err(|error| format!("cannot create {}: {error}", outdir.display()))?;
    clear_previous_sheet(&outdir)?;
    let math = mt_tex::parse(FORMULA)
        .map_err(|error| format!("the sample formula does not parse: {}", error.message))?;
    let mut table = String::from(t!(Text::SpacingSheetTitle));
    table.push_str(&t!(Text::SpacingSheetFormula, FORMULA = FORMULA));
    table.push_str(t!(Text::SpacingSheetTableIntro));
    for (index, key) in Spacing::KEYS.iter().enumerate() {
        if index > 0 {
            table.push('\t');
        }
        table.push_str(key);
    }
    table.push('\n');
    for preset in mt_style_preset::builtins() {
        let id = builtin_id(preset).unwrap_or("preset");
        let style = preset.layout_style();
        let png =
            crate::write_math_with_style(&math, crate::Format::Png, &style, 3.0, crate::BLACK_INK)?;
        let path = outdir.join(format!("spacing-{id}.png"));
        std::fs::write(&path, png)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        table.push_str(id);
        for key in Spacing::KEYS {
            table.push('\t');
            table.push_str(&format!("{}", preset.spaces.get(key).unwrap_or_default()));
        }
        table.push('\n');
    }
    let table_path = outdir.join("spacing-sheet.txt");
    std::fs::write(&table_path, table)
        .map_err(|error| format!("cannot write {}: {error}", table_path.display()))?;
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
        "{} preset sheets and the spacing table written to {}",
        mt_style_preset::builtins().len(),
        outdir.display()
    );
    Ok(())
}

/// Remove the files a previous run wrote, so a removed preset does not linger in the directory.
fn clear_previous_sheet(outdir: &std::path::Path) -> Result<(), String> {
    crate::palette_sheet::clear_written(outdir, |name| {
        (name.starts_with("spacing-") && name.ends_with(".png"))
            || name == "spacing-sheet.txt"
            || name == "README.txt"
            || name == "font-report.txt"
    })
}

/// What the sheet's files hold, in the terms a reviewer reads it in.
fn readme_text() -> &'static str {
    t!(Text::SpacingSheetReadme)
}
