//! The Define Spacing dialog of the Format menu: the whole equation's spacing table, grouped by
//! function and edited in percent of the full size or in an absolute unit.
//!
//! The dialog edits the 30 entries an equation stream stores, in the current equation's
//! preferences. It is separate from the line spacing dialog, which sets one row's own spacing,
//! and from the size and style pages of the define dialog. The six engine parameters that have no
//! stream slot stay out of the dialog.

use eframe::egui;
use mt_layout::Spacing;

use crate::App;
use crate::i18n::{Text, t};

/// The unit a spacing is shown and typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpacingUnit {
    /// Percent of the full size, or of the item's normal value for the percentage items.
    Percent,
    Point,
    Centimeter,
    Inch,
    Pica,
}

impl SpacingUnit {
    /// Every unit the dialog offers, percent first.
    pub(crate) const ALL: [SpacingUnit; 5] = [
        SpacingUnit::Percent,
        SpacingUnit::Point,
        SpacingUnit::Centimeter,
        SpacingUnit::Inch,
        SpacingUnit::Pica,
    ];

    /// The symbol shown after a value.
    pub(crate) fn symbol(self) -> &'static str {
        match self {
            SpacingUnit::Percent => "%",
            SpacingUnit::Point => "pt",
            SpacingUnit::Centimeter => "cm",
            SpacingUnit::Inch => "in",
            SpacingUnit::Pica => "pi",
        }
    }

    /// The name shown in the unit picker.
    fn label(self) -> &'static str {
        match self {
            SpacingUnit::Percent => t!(Text::SpacingUnitPercent),
            SpacingUnit::Point => t!(Text::SpacingUnitPoint),
            SpacingUnit::Centimeter => t!(Text::SpacingUnitCentimetre),
            SpacingUnit::Inch => t!(Text::SpacingUnitInch),
            SpacingUnit::Pica => t!(Text::SpacingUnitPica),
        }
    }

    /// How many points one of this unit is, for the absolute units.
    fn points(self) -> f64 {
        match self {
            SpacingUnit::Percent | SpacingUnit::Point => 1.0,
            SpacingUnit::Centimeter => 72.0 / 2.54,
            SpacingUnit::Inch => 72.0,
            SpacingUnit::Pica => 12.0,
        }
    }

    /// The decimals a value in this unit is shown with.
    fn decimals(self) -> usize {
        match self {
            SpacingUnit::Percent => 1,
            SpacingUnit::Point | SpacingUnit::Pica => 2,
            SpacingUnit::Centimeter | SpacingUnit::Inch => 3,
        }
    }

    /// A spacing stored as `percent` of the full size, in this unit, given the full size in
    /// points.
    pub(crate) fn display_of(self, percent: f64, full: f64) -> f64 {
        match self {
            SpacingUnit::Percent => percent,
            _ => percent / 100.0 * full / self.points(),
        }
    }

    /// `value` of this unit as the percentage of the full size the table stores.
    pub(crate) fn percent_of(self, value: f64, full: f64) -> f64 {
        match self {
            SpacingUnit::Percent => value,
            _ => value * self.points() / full * 100.0,
        }
    }

    /// The largest value the dialog accepts in this unit. The read paths take spacings whose
    /// folded points stay under 1000 pt (`points_of` and `space_percent` of
    /// `mt-style-preset`), so the dialog stops a point short of that and nothing it edits is lost
    /// to the round trip.
    fn limit(self, full: f64) -> f64 {
        self.display_of(999.0 / full * 100.0, full)
    }
}

/// What the open dialog remembers. Whether edits are also saved as the spacing of new
/// equations is [`App::spacing_use_for_new`], which outlives the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DefineSpacing {
    pub(crate) unit: SpacingUnit,
}

impl Default for DefineSpacing {
    fn default() -> Self {
        Self {
            unit: SpacingUnit::Percent,
        }
    }
}

/// One spacing the dialog edits: the key [`Spacing::get`] knows it by, its name, what it sets,
/// and whether the value is a percentage of a normal value rather than a distance.
pub(crate) struct SpacingItem {
    pub(crate) key: &'static str,
    label: Text,
    hint: Text,
    relative: bool,
}

const fn item(key: &'static str, label: Text, hint: Text) -> SpacingItem {
    SpacingItem {
        key,
        label,
        hint,
        relative: false,
    }
}

const fn relative_item(key: &'static str, label: Text, hint: Text) -> SpacingItem {
    SpacingItem {
        key,
        label,
        hint,
        relative: true,
    }
}

/// The 30 stream spacings grouped by what they set, in dialog order. Every key of
/// [`Spacing::mtef_keys`] is in exactly one group, and no preset-only key appears.
pub(crate) const SPACING_GROUPS: [(Text, &[SpacingItem]); 8] = [
    (
        Text::SpacingGroupRows,
        &[
            item(
                "line-spacing",
                Text::SpacingLineSpacing,
                Text::SpacingLineSpacingHint,
            ),
            item(
                "matrix-row-spacing",
                Text::SpacingMatrixRows,
                Text::SpacingMatrixRowsHint,
            ),
            item(
                "matrix-col-spacing",
                Text::SpacingMatrixColumns,
                Text::SpacingMatrixColumnsHint,
            ),
        ],
    ),
    (
        Text::PaletteScripts,
        &[
            item(
                "superscript-height",
                Text::SpacingSuperscriptHeight,
                Text::SpacingSuperscriptHeightHint,
            ),
            item(
                "subscript-depth",
                Text::SpacingSubscriptDepth,
                Text::SpacingSubscriptDepthHint,
            ),
            item(
                "subsup-gap",
                Text::SpacingScriptGap,
                Text::SpacingScriptGapHint,
            ),
        ],
    ),
    (
        Text::SpacingGroupLimits,
        &[
            item(
                "limit-height",
                Text::SpacingLimitHeight,
                Text::SpacingLimitHeightHint,
            ),
            item(
                "limit-depth",
                Text::SpacingLimitDepth,
                Text::SpacingLimitDepthHint,
            ),
            item(
                "limit-line-spacing",
                Text::SpacingLimitLineSpacing,
                Text::SpacingLimitLineSpacingHint,
            ),
        ],
    ),
    (
        Text::SpacingGroupFractions,
        &[
            item(
                "numerator-height",
                Text::SpacingNumeratorHeight,
                Text::SpacingNumeratorHeightHint,
            ),
            item(
                "denominator-depth",
                Text::SpacingDenominatorDepth,
                Text::SpacingDenominatorDepthHint,
            ),
            item(
                "fraction-bar-overhang",
                Text::SpacingBarOverhang,
                Text::SpacingBarOverhangHint,
            ),
            item(
                "fraction-bar-thickness",
                Text::SpacingBarThickness,
                Text::SpacingBarThicknessHint,
            ),
            item(
                "sub-fraction-bar-thickness",
                Text::SpacingScriptBarThickness,
                Text::SpacingScriptBarThicknessHint,
            ),
            item(
                "fraction-gap",
                Text::SpacingFractionGap,
                Text::SpacingFractionGapHint,
            ),
        ],
    ),
    (
        Text::PaletteFences,
        &[
            item(
                "fence-overhang",
                Text::SpacingFenceOverhang,
                Text::SpacingFenceOverhangHint,
            ),
            item(
                "horizontal-fence-gap",
                Text::SpacingDelimiterSpace,
                Text::SpacingDelimiterSpaceHint,
            ),
        ],
    ),
    (
        Text::SpacingGroupAdjustments,
        &[
            relative_item(
                "operator-spacing",
                Text::SpacingOperator,
                Text::SpacingOperatorHint,
            ),
            relative_item(
                "non-operator-spacing",
                Text::SpacingNonOperator,
                Text::SpacingNonOperatorHint,
            ),
            item(
                "character-width",
                Text::SpacingCharacterWidth,
                Text::SpacingCharacterWidthHint,
            ),
            item(
                "minimum-gap",
                Text::SpacingMinimumGap,
                Text::SpacingMinimumGapHint,
            ),
        ],
    ),
    (
        Text::SpacingGroupRadicals,
        &[
            item(
                "radical-gap-vertical",
                Text::SpacingRadicalGapVertical,
                Text::SpacingRadicalGapVerticalHint,
            ),
            item(
                "radical-gap-horizontal",
                Text::SpacingRadicalGapHorizontal,
                Text::SpacingRadicalGapHorizontalHint,
            ),
            relative_item(
                "radical-width",
                Text::SpacingRadicalWidth,
                Text::SpacingRadicalWidthHint,
            ),
            item(
                "embellishment-gap",
                Text::SpacingAccentGap,
                Text::SpacingAccentGapHint,
            ),
            item(
                "prime-height",
                Text::SpacingPrimeHeight,
                Text::SpacingPrimeHeightHint,
            ),
        ],
    ),
    (
        Text::SpacingGroupBoxes,
        &[
            item(
                "box-stroke-thickness",
                Text::SpacingBoxThickness,
                Text::SpacingBoxThicknessHint,
            ),
            item(
                "strike-through-thickness",
                Text::SpacingStrikeThickness,
                Text::SpacingStrikeThicknessHint,
            ),
            item(
                "matrix-line-thickness",
                Text::SpacingMatrixLineThickness,
                Text::SpacingMatrixLineThicknessHint,
            ),
            item(
                "radical-stroke-thickness",
                Text::SpacingRadicalStrokeThickness,
                Text::SpacingRadicalStrokeThicknessHint,
            ),
        ],
    ),
];

impl App {
    /// Open the Define Spacing dialog on the current equation's spacing table.
    pub(crate) fn open_define_spacing(&mut self) {
        self.define_spacing = Some(DefineSpacing::default());
    }

    /// The spacing stored under `key` in the unit the dialog shows.
    pub(crate) fn spacing_in(&self, key: &str, unit: SpacingUnit) -> f64 {
        let percent = self.current.spaces.get(key).unwrap_or(0.0);
        unit.display_of(percent, self.current.sizes.full)
    }

    /// Store `value`, typed in `unit`, under `key` and lay the equation out with it. A negative
    /// or non-finite value, and a key no spacing carries, change nothing.
    pub(crate) fn set_spacing_in(&mut self, key: &str, value: f64, unit: SpacingUnit) {
        if !value.is_finite() || value < 0.0 {
            return;
        }
        let percent = unit.percent_of(value, self.current.sizes.full);
        if self.current.spaces.set(key, percent) {
            self.recompute_style();
            self.sync_new_equation_spacing();
        }
    }

    /// Put the current equation's spacing table back to the factory table.
    pub(crate) fn factory_spacing(&mut self) {
        self.current.spaces = Spacing::default();
        self.recompute_style();
        self.sync_new_equation_spacing();
    }

    /// Turn "use for new equations" on or off. Turning it on saves the current spacing table
    /// as the one new equations start with.
    pub(crate) fn set_spacing_for_new(&mut self, on: bool) {
        self.spacing_use_for_new = on;
        self.sync_new_equation_spacing();
    }

    /// With "use for new equations" on, make the saved new-equation preferences carry the
    /// current spacing table. A write that fails restores the previous table, turns the option
    /// off and says why.
    fn sync_new_equation_spacing(&mut self) {
        if !self.spacing_use_for_new {
            return;
        }
        if self.new_equation.spaces == self.current.spaces {
            return;
        }
        let previous = self.new_equation.spaces;
        self.new_equation.spaces = self.current.spaces;
        if let Err(message) = self.store_new_equation() {
            self.new_equation.spaces = previous;
            self.spacing_use_for_new = false;
            self.fail(t!(Text::StatusNewPrefsSaveFailed, message = message));
        }
    }

    /// The Define Spacing dialog.
    pub(crate) fn show_define_spacing(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.define_spacing else {
            return;
        };
        let mut open = true;
        egui::Window::new(t!(Text::DefineSpacingTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(t!(Text::DefineSpacingIntro));
                ui.horizontal(|ui| {
                    ui.label(t!(Text::LabelUnit));
                    egui::ComboBox::from_id_salt("define-spacing-unit")
                        .selected_text(dialog.unit.label())
                        .show_ui(ui, |ui| {
                            for unit in SpacingUnit::ALL {
                                ui.selectable_value(&mut dialog.unit, unit, unit.label());
                            }
                        });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(380.0)
                    .show(ui, |ui| {
                        for (group, items) in SPACING_GROUPS.iter() {
                            ui.heading(t!(*group));
                            egui::Grid::new(format!("define-spacing-{}", t!(*group)))
                                .num_columns(3)
                                .show(ui, |ui| {
                                    for item in *items {
                                        self.spacing_row(ui, item, dialog.unit);
                                    }
                                });
                            ui.add_space(6.0);
                        }
                    });
                ui.separator();
                let mut for_new = self.spacing_use_for_new;
                if ui
                    .checkbox(&mut for_new, t!(Text::PrefsUseForNew))
                    .on_hover_text(t!(Text::DefineSpacingForNewHint))
                    .changed()
                {
                    self.set_spacing_for_new(for_new);
                }
                if ui
                    .button(t!(Text::ButtonFactory))
                    .on_hover_text(t!(Text::DefineSpacingFactoryHint))
                    .clicked()
                {
                    self.factory_spacing();
                }
            });
        self.define_spacing = open.then_some(dialog);
    }

    /// One row of the dialog: the name, the value and what it sets.
    ///
    /// The three percentage-of-normal items take no absolute unit, so their row always reads and
    /// writes percent whatever unit the picker shows.
    fn spacing_row(&mut self, ui: &mut egui::Ui, item: &SpacingItem, unit: SpacingUnit) {
        let unit = if item.relative {
            SpacingUnit::Percent
        } else {
            unit
        };
        let hint = if item.relative {
            t!(Text::SpacingRelativeHint, hint = t!(item.hint))
        } else {
            t!(item.hint).to_owned()
        };
        let mut value = self.spacing_in(item.key, unit);
        ui.label(t!(item.label));
        let full = self.current.sizes.full;
        let drag = egui::DragValue::new(&mut value)
            // One percent of the full typesize, or the same distance in an absolute unit.
            .speed(unit.display_of(1.0, full))
            .range(0.0..=unit.limit(full))
            // A value the read paths accept but the range does not cover shows as it is and
            // only lands in the range once the user edits it.
            .clamp_existing_to_range(false)
            .fixed_decimals(unit.decimals())
            .suffix(format!(" {}", unit.symbol()));
        if ui.add(drag).on_hover_text(&hint).changed() {
            self.set_spacing_in(item.key, value, unit);
        }
        ui.weak(&hint);
        ui.end_row();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{headless_app, headless_context};
    use crate::{Format, SaveFormat, load_new_equation};
    use mt_core::Font;

    #[test]
    fn the_relative_items_are_the_three_normal_percentage_ones() {
        let relative: Vec<&str> = SPACING_GROUPS
            .iter()
            .flat_map(|(_, items)| items.iter())
            .filter(|item| item.relative)
            .map(|item| item.key)
            .collect();
        assert_eq!(
            relative,
            ["operator-spacing", "non-operator-spacing", "radical-width"]
        );
    }

    #[test]
    fn the_dialog_lists_the_thirty_stream_entries_once_each() {
        let mut keys: Vec<&str> = SPACING_GROUPS
            .iter()
            .flat_map(|(_, items)| items.iter().map(|item| item.key))
            .collect();
        assert_eq!(keys.len(), Spacing::MTEF_FIELDS);
        keys.sort_unstable();
        let mut expected = Spacing::mtef_keys().to_vec();
        expected.sort_unstable();
        assert_eq!(keys, expected);
        // The six preset-only parameters stay out of the dialog.
        for key in Spacing::KEYS[Spacing::MTEF_FIELDS..].iter() {
            assert!(!keys.contains(key), "{key} must stay out of the dialog");
        }
    }

    #[test]
    fn units_convert_through_the_full_size() {
        let full = 12.0;
        assert_eq!(SpacingUnit::Percent.display_of(150.0, full), 150.0);
        // One percent, the drag step, is one hundredth of the full typesize.
        assert_eq!(SpacingUnit::Percent.display_of(1.0, full), 1.0);
        assert_eq!(SpacingUnit::Point.display_of(1.0, full), 0.12);
        assert_eq!(SpacingUnit::Point.display_of(150.0, full), 18.0);
        assert_eq!(SpacingUnit::Pica.display_of(150.0, full), 1.5);
        assert_eq!(SpacingUnit::Inch.display_of(600.0, full), 1.0);
        assert!(
            (SpacingUnit::Centimeter.display_of(100.0, full) - 12.0 * 2.54 / 72.0).abs() < 1e-12
        );
        assert_eq!(SpacingUnit::Percent.percent_of(150.0, full), 150.0);
        assert_eq!(SpacingUnit::Point.percent_of(6.0, full), 50.0);
        assert_eq!(SpacingUnit::Pica.percent_of(2.0, full), 200.0);
        assert_eq!(SpacingUnit::Inch.percent_of(1.0, full), 600.0);
        assert!((SpacingUnit::Centimeter.percent_of(2.54, full) - 600.0).abs() < 1e-12);
    }

    #[test]
    fn units_round_trip_at_any_full_size() {
        for full in [8.0, 12.0, 17.5] {
            for unit in SpacingUnit::ALL {
                for percent in [0.0, 5.0, 37.0, 150.0, 900.0] {
                    let back = unit.percent_of(unit.display_of(percent, full), full);
                    assert!((back - percent).abs() < 1e-12, "{unit:?} at {full} pt");
                }
            }
        }
    }

    /// An editor on a table of two lines, which the line spacing sets, and one of two matrix
    /// rows, which the matrix row spacing sets.
    fn two_row_app(source: &str) -> App {
        let mut app = headless_app();
        app.editor
            .set_math(mt_tex::parse(source).expect("fixture parses"));
        app
    }

    const PILE: &str = r"\begin{gathered}a\\b\end{gathered}";
    const MATRIX: &str = r"\begin{matrix}a\\b\end{matrix}";

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir()
            .join("mathtype-rs-define-spacing-tests")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        dir
    }

    /// The stream of `source` written under the factory preferences with `edit` applied to its
    /// spacing table.
    fn stream_with_spaces(source: &str, edit: impl Fn(&mut Vec<mt_mtef::Dimension>)) -> Vec<u8> {
        let mut preferences = mt_mtef::default_preferences();
        edit(&mut preferences.spaces);
        let math = mt_tex::parse(source).expect("fixture parses");
        mt_mtef::write_with_preferences(&math, &preferences).value
    }

    fn saved_preferences(app: &App) -> mt_mtef::Preferences {
        let bytes = app.preset_bytes(Format::Mtef).expect("stream");
        mt_mtef::read(&bytes).expect("it reads").header.preferences
    }

    fn dimension(unit: mt_mtef::Unit, value: &str) -> mt_mtef::Dimension {
        mt_mtef::Dimension {
            unit,
            value: value.to_owned(),
        }
    }

    #[test]
    fn the_format_menu_offers_the_dialog_and_it_shows_the_current_table() {
        let mut app = headless_app();
        let ctx = headless_context();
        let menu = ctx.run_ui(egui::RawInput::default(), |ui| app.format_choices(ui));
        let menu = crate::test_support::painted(menu);
        assert!(crate::test_support::label_center(&menu, "定义间距...").is_some());
        assert!(crate::test_support::label_center(&menu, "行距...").is_some());
        assert!(app.define_spacing.is_none());
        app.open_define_spacing();
        assert_eq!(app.define_spacing, Some(DefineSpacing::default()));
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| app.show_define_spacing(ui.ctx()));
        output.drop_without_applying_deltas();
        assert!(
            app.define_spacing.is_some(),
            "a frame keeps the dialog open"
        );
        assert_eq!(app.spacing_in("line-spacing", SpacingUnit::Percent), 150.0);
    }

    #[test]
    fn an_edit_changes_the_layout_the_exports_use() {
        let mut app = two_row_app(PILE);
        let before = app.preset_bytes(Format::Eps).expect("eps");
        let png_before = app.preset_bytes(Format::Png).expect("png");
        app.set_spacing_in("line-spacing", 200.0, SpacingUnit::Percent);
        assert_eq!(app.style.spacing.line_spacing, 200.0);
        assert_eq!(app.current.spaces.line_spacing, 200.0);
        assert!(app.dirty && app.preferences_changed);
        assert_ne!(app.preset_bytes(Format::Eps).expect("eps"), before);
        assert_ne!(app.preset_bytes(Format::Png).expect("png"), png_before);

        let mut app = two_row_app(MATRIX);
        let before = app.preset_bytes(Format::Eps).expect("eps");
        app.set_spacing_in("line-spacing", 200.0, SpacingUnit::Percent);
        assert_eq!(
            app.preset_bytes(Format::Eps).expect("eps"),
            before,
            "the line spacing does not move matrix rows"
        );
        app.set_spacing_in("matrix-row-spacing", 36.0, SpacingUnit::Point);
        assert_eq!(app.current.spaces.matrix_row_spacing, 300.0);
        assert_ne!(app.preset_bytes(Format::Eps).expect("eps"), before);
    }

    #[test]
    fn a_value_in_an_absolute_unit_is_stored_as_a_percentage_of_the_full_size() {
        let mut app = headless_app();
        app.current.sizes.full = 10.0;
        app.set_spacing_in("fraction-gap", 1.0, SpacingUnit::Pica);
        assert_eq!(app.current.spaces.fraction_gap, 120.0);
        app.set_spacing_in("fraction-gap", 0.5, SpacingUnit::Inch);
        assert_eq!(app.current.spaces.fraction_gap, 360.0);
        assert_eq!(app.spacing_in("fraction-gap", SpacingUnit::Point), 36.0);
    }

    #[test]
    fn a_negative_value_and_an_unknown_key_change_nothing() {
        let mut app = headless_app();
        let before = app.current.spaces;
        app.set_spacing_in("line-spacing", -1.0, SpacingUnit::Percent);
        app.set_spacing_in("line-spacing", f64::NAN, SpacingUnit::Percent);
        app.set_spacing_in("no-such-spacing", 5.0, SpacingUnit::Percent);
        assert_eq!(app.current.spaces, before);
        assert!(!app.preferences_changed);
        app.set_spacing_in("line-spacing", 0.0, SpacingUnit::Percent);
        assert_eq!(app.current.spaces.line_spacing, 0.0, "zero is a spacing");
    }

    #[test]
    fn use_for_new_saves_the_table_and_new_equations_start_from_it() {
        let path = scratch("for-new").join("new-equation.ini");
        let mut app = headless_app();
        app.new_equation_path = path.clone();
        app.open_define_spacing();
        app.set_spacing_in("line-spacing", 180.0, SpacingUnit::Percent);
        assert!(
            !path.exists(),
            "unticked, an edit leaves new equations alone"
        );
        assert_eq!(app.new_equation.spaces, Spacing::default());

        app.set_spacing_for_new(true);
        assert_eq!(app.new_equation.spaces.line_spacing, 180.0);
        let (stored, failure) = load_new_equation(&path);
        assert_eq!(failure, None);
        assert_eq!(stored.spaces.line_spacing, 180.0);

        app.set_spacing_in("non-operator-spacing", 20.0, SpacingUnit::Percent);
        let (stored, _) = load_new_equation(&path);
        assert_eq!(stored.spaces, app.current.spaces, "later edits follow");

        app.factory_preferences();
        app.load_new_equation_preferences();
        assert_eq!(app.current.spaces, stored.spaces, "a new equation takes it");
    }

    #[test]
    fn a_failed_write_leaves_the_new_equation_table_and_unticks_the_option() {
        let dir = scratch("for-new-failure");
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, "a file, not a directory").expect("fixture");
        let mut app = headless_app();
        app.new_equation_path = blocker.join("new-equation.ini");
        app.open_define_spacing();
        app.set_spacing_in("line-spacing", 180.0, SpacingUnit::Percent);
        app.set_spacing_for_new(true);
        assert_eq!(app.new_equation.spaces, Spacing::default());
        assert!(
            !app.spacing_use_for_new,
            "a failed write unticks the option"
        );
        assert!(crate::test_support::refused(&app));
        assert_eq!(
            app.current.spaces.line_spacing, 180.0,
            "the equation keeps it"
        );
    }

    #[test]
    fn factory_settings_restore_the_table_and_the_new_equation_one_when_ticked() {
        let path = scratch("factory").join("new-equation.ini");
        let mut app = headless_app();
        app.new_equation_path = path.clone();
        app.open_define_spacing();
        app.set_spacing_for_new(true);
        app.set_spacing_in("line-spacing", 180.0, SpacingUnit::Percent);
        app.set_spacing_in("radical-gap-vertical", 30.0, SpacingUnit::Percent);
        app.factory_spacing();
        assert_eq!(app.current.spaces, Spacing::default());
        assert_eq!(app.style.spacing, Spacing::default());
        assert_eq!(app.new_equation.spaces, Spacing::default());
        assert_eq!(load_new_equation(&path).0.spaces, Spacing::default());
        assert!(app.preferences_changed);

        app.set_spacing_for_new(false);
        app.set_spacing_in("line-spacing", 180.0, SpacingUnit::Percent);
        app.factory_spacing();
        assert_eq!(app.current.spaces, Spacing::default());
        assert_eq!(app.new_equation.spaces, Spacing::default());
    }

    #[test]
    fn reopening_the_dialog_keeps_the_use_for_new_tick() {
        let path = scratch("reopen").join("new-equation.ini");
        let mut app = headless_app();
        app.new_equation_path = path.clone();
        app.open_define_spacing();
        app.set_spacing_for_new(true);
        app.define_spacing = None;
        app.open_define_spacing();
        assert!(app.spacing_use_for_new, "the tick outlives the dialog");
        app.set_spacing_in("line-spacing", 180.0, SpacingUnit::Percent);
        let (stored, _) = load_new_equation(&path);
        assert_eq!(stored.spaces.line_spacing, 180.0, "edits keep following");
    }

    #[test]
    fn the_drag_limit_holds_every_spacing_the_read_paths_accept() {
        // The read paths take spacings whose folded points stay under 1000 pt, so 960 pt is
        // one a stream can carry and the range has to cover it in every unit.
        for full in [8.0, 12.0, 17.5] {
            for unit in SpacingUnit::ALL {
                let limit = unit.limit(full);
                assert!(unit.percent_of(limit, full) / 100.0 * full < 1000.0);
                assert!(unit.display_of(960.0 / full * 100.0, full) <= limit);
            }
        }
    }

    #[test]
    fn factory_settings_leave_the_sizes_and_styles_alone() {
        let mut app = headless_app();
        app.current.sizes.full = 14.0;
        app.set_slot_font(2, Font::Bold);
        app.set_spacing_in("line-spacing", 180.0, SpacingUnit::Percent);
        app.factory_spacing();
        assert_eq!(app.current.sizes.full, 14.0);
        assert_eq!(app.current.styles.variable, Font::Bold);
    }

    #[test]
    fn the_mtef_export_carries_the_edited_line_and_matrix_row_spacing() {
        let mut app = two_row_app(PILE);
        app.set_spacing_in("line-spacing", 200.0, SpacingUnit::Percent);
        app.set_spacing_in("matrix-row-spacing", 30.0, SpacingUnit::Point);
        let preferences = saved_preferences(&app);
        assert_eq!(
            preferences.spaces[0],
            dimension(mt_mtef::Unit::Percent, "200")
        );
        assert_eq!(
            preferences.spaces[1],
            dimension(mt_mtef::Unit::Percent, "250")
        );
        let (copy, _) = app.save_as_bytes(SaveFormat::Stream).expect("stream");
        let read = mt_mtef::read(&copy).expect("it reads");
        assert_eq!(read.header.preferences.spaces[0].value, "200");
    }

    #[test]
    fn opening_a_stream_reads_the_bridged_spacing_back() {
        let dir = scratch("import");
        let path = dir.join("spaced.mtef");
        std::fs::write(
            &path,
            stream_with_spaces(PILE, |spaces| {
                spaces[0] = dimension(mt_mtef::Unit::Percent, "250");
                spaces[1] = dimension(mt_mtef::Unit::Points, "30");
            }),
        )
        .expect("fixture");
        let mut app = headless_app();
        app.open(path);
        assert_eq!(app.current.spaces.line_spacing, 250.0);
        assert_eq!(app.current.spaces.matrix_row_spacing, 250.0);
        assert_eq!(app.style.spacing.line_spacing, 250.0);
        assert_eq!(app.spacing_in("line-spacing", SpacingUnit::Percent), 250.0);
    }

    #[test]
    fn opening_and_saving_without_edits_keeps_every_spacing_entry() {
        let dir = scratch("roundtrip");
        let path = dir.join("custom.mtef");
        let custom: Vec<mt_mtef::Dimension> = (0..30)
            .map(|index| dimension(mt_mtef::Unit::Percent, &format!("{}", 11 + index)))
            .collect();
        let opened = custom.clone();
        std::fs::write(
            &path,
            stream_with_spaces(PILE, move |spaces| *spaces = opened.clone()),
        )
        .expect("fixture");
        let mut app = headless_app();
        app.open(path);
        assert_eq!(saved_preferences(&app).spaces, custom);
        app.save_as_bytes(SaveFormat::Object).expect("object");
        assert_eq!(saved_preferences(&app).spaces, custom);
    }

    #[test]
    fn editing_after_opening_writes_only_the_changed_entries() {
        let dir = scratch("keep");
        let path = dir.join("custom.mtef");
        let custom: Vec<mt_mtef::Dimension> = (0..30)
            .map(|index| dimension(mt_mtef::Unit::Percent, &format!("{}", 11 + index)))
            .collect();
        let opened = custom.clone();
        std::fs::write(
            &path,
            stream_with_spaces(PILE, move |spaces| *spaces = opened.clone()),
        )
        .expect("fixture");
        let mut app = headless_app();
        app.open(path);
        assert_eq!(app.current.spaces.line_spacing, 11.0);
        assert_eq!(app.current.spaces.non_operator_spacing, 28.0);
        assert_eq!(app.current.spaces.fraction_bar_thickness, 23.0);

        app.set_spacing_in("line-spacing", 200.0, SpacingUnit::Percent);
        app.set_spacing_in("non-operator-spacing", 33.0, SpacingUnit::Percent);
        app.set_spacing_in("fraction-bar-thickness", 12.0, SpacingUnit::Percent);
        let saved = saved_preferences(&app).spaces;
        assert_eq!(saved.len(), 30);
        assert_eq!(saved[0].value, "200");
        assert_eq!(saved[17].value, "33");
        assert_eq!(saved[12].value, "12");
        for index in 1..30 {
            if index != 12 && index != 17 {
                assert_eq!(saved[index], custom[index], "entry {index}");
            }
        }

        app.save_as_bytes(SaveFormat::Object).expect("object");
        assert_eq!(saved_preferences(&app).spaces, saved);
    }

    #[test]
    fn choosing_a_preset_after_opening_replaces_the_whole_table() {
        let dir = scratch("preset");
        let path = dir.join("custom.mtef");
        std::fs::write(
            &path,
            stream_with_spaces(PILE, |spaces| {
                spaces[2] = dimension(mt_mtef::Unit::Percent, "77");
            }),
        )
        .expect("fixture");
        let mut app = headless_app();
        app.open(path);
        app.apply_preset(3);
        assert_eq!(
            saved_preferences(&app),
            mt_style_preset::to_preferences(&app.presets[3])
        );
    }
}
