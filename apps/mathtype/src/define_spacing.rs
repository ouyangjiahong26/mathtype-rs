//! The Define Spacing dialog of the Format menu: the whole equation's spacing table, grouped by
//! function and edited in percent of the full size or in an absolute unit.
//!
//! The dialog edits the 27 entries of [`mt_layout::Spacing`] in the current equation's
//! preferences. It is separate from the line spacing dialog, which sets one row's own spacing,
//! and from the size and style pages of the define dialog.

use eframe::egui;
use mt_layout::Spacing;

use crate::App;

/// The unit a spacing is shown and typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpacingUnit {
    /// Percent of the full size, the engine's em times 100.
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
            SpacingUnit::Percent => "百分比 (%)",
            SpacingUnit::Point => "磅 (pt)",
            SpacingUnit::Centimeter => "厘米 (cm)",
            SpacingUnit::Inch => "英寸 (in)",
            SpacingUnit::Pica => "派卡 (pi)",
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

    /// A spacing of `em` ems in this unit, given the full size in points.
    pub(crate) fn display_of(self, em: f64, full: f64) -> f64 {
        match self {
            SpacingUnit::Percent => em * 100.0,
            _ => em * full / self.points(),
        }
    }

    /// `value` of this unit as ems, given the full size in points.
    pub(crate) fn em_of(self, value: f64, full: f64) -> f64 {
        match self {
            SpacingUnit::Percent => value / 100.0,
            _ => value * self.points() / full,
        }
    }

    /// The largest value the dialog accepts in this unit. The read paths take spacings whose
    /// folded points stay under 1000 pt (`points_of` and `space_em` of `mt-style-preset`), so
    /// the dialog stops a point short of that and nothing it edits is lost to the round trip.
    fn limit(self, full: f64) -> f64 {
        self.display_of(999.0 / full, full)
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

/// One spacing the dialog edits: the key [`Spacing::get`] knows it by, its name and what it sets.
pub(crate) struct SpacingItem {
    pub(crate) key: &'static str,
    label: &'static str,
    hint: &'static str,
}

const fn item(key: &'static str, label: &'static str, hint: &'static str) -> SpacingItem {
    SpacingItem { key, label, hint }
}

/// The spacings grouped by what they set, in dialog order. Every key of [`Spacing::KEYS`] is in
/// exactly one group.
pub(crate) const SPACING_GROUPS: [(&str, &[SpacingItem]); 6] = [
    (
        "行与矩阵",
        &[
            item(
                "line-spacing",
                "行距",
                "行栈相邻两行基线之间的最小距离，逐行另设的行距优先",
            ),
            item(
                "matrix-row-spacing",
                "矩阵行间距",
                "矩阵与表格相邻两行基线之间的最小距离",
            ),
            item("matrix-col-gap", "矩阵列距", "矩阵相邻两列之间的最小间隔"),
            item(
                "matrix-rule-thickness",
                "矩阵分隔线粗细",
                "矩阵行列分隔线的线宽",
            ),
        ],
    ),
    (
        "分数",
        &[
            item("frac-rule-thickness", "分数线粗细", "分数线的线宽"),
            item("frac-gap", "分数线间隙", "分数线与分子、分母之间留的间隙"),
            item(
                "frac-nobar-gap",
                "无线分数间隙",
                "没有分数线时分子与分母之间留的间隙",
            ),
            item(
                "frac-slash-shift",
                "斜线分数错位",
                "斜线分数里分子上抬、分母下移的距离",
            ),
            item(
                "frac-slash-kern",
                "斜线分数间距",
                "斜线分数里分子、斜线、分母之间的间距",
            ),
        ],
    ),
    (
        "根号",
        &[
            item(
                "radical-rule-thickness",
                "根号横线粗细",
                "根号上方横线的线宽",
            ),
            item(
                "radical-gap",
                "根号横线间隙",
                "被开方式顶部与根号横线之间的间隙",
            ),
            item("radical-kern", "根号内侧间距", "根号与被开方式之间的间距"),
            item(
                "radical-index-gap",
                "根指数间隙",
                "抬高的根指数与根号横线之间的间隙",
            ),
        ],
    ),
    (
        "上下标与限",
        &[
            item(
                "script-offset",
                "上标抬升",
                "上标在标准抬升量之外再抬高的距离",
            ),
            item(
                "subscript-offset",
                "下标下降",
                "下标在基底深度之外再降低的距离",
            ),
            item(
                "script-kern",
                "上下标间距",
                "基底与它旁边的上下标之间的间距",
            ),
            item(
                "script-min-gap",
                "上标最小间隙",
                "上标与下标之间、上标与高基底顶部之间的最小间隙",
            ),
            item(
                "limit-gap",
                "上下限间隙",
                "基底与它上方、下方的上下限之间的间隙",
            ),
        ],
    ),
    (
        "括号与原子间距",
        &[
            item("thin-space", "窄间距", "原子类间距里最窄的一档"),
            item(
                "medium-space",
                "中间距",
                "二元运算符两侧等原子类间距里的中间一档",
            ),
            item(
                "thick-space",
                "宽间距",
                "关系符两侧等原子类间距里最宽的一档",
            ),
            item(
                "cjk-latin-space",
                "汉字与西文间距",
                "汉字与相邻的拉丁字母、数字之间的间距",
            ),
            item(
                "delimiter-space",
                "括号内侧间距",
                "以字符形式输入的括号与括号内材料之间的间距",
            ),
            item(
                "fence-kern",
                "定界符内收",
                "撑高的定界符向它所包围的内容靠拢的距离",
            ),
        ],
    ),
    (
        "重音",
        &[
            item(
                "accent-gap",
                "重音间隙",
                "重音符号与它所标注的基底之间的间隙",
            ),
            item(
                "accent-rule-thickness",
                "重音线粗细",
                "横线、删除线等用线画出的重音的线宽",
            ),
            item(
                "accent-double-rule-gap",
                "双线重音间隙",
                "双线重音两条线之间的间隙",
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
        let em = self.current.spaces.get(key).unwrap_or(0.0);
        unit.display_of(em, self.current.sizes.full)
    }

    /// Store `value`, typed in `unit`, under `key` and lay the equation out with it. A negative
    /// or non-finite value, and a key no spacing carries, change nothing.
    pub(crate) fn set_spacing_in(&mut self, key: &str, value: f64, unit: SpacingUnit) {
        if !value.is_finite() || value < 0.0 {
            return;
        }
        let em = unit.em_of(value, self.current.sizes.full);
        if self.current.spaces.set(key, em) {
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
            self.fail(format!("新公式偏好保存失败：{message}"));
        }
    }

    /// The Define Spacing dialog.
    pub(crate) fn show_define_spacing(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.define_spacing else {
            return;
        };
        let mut open = true;
        egui::Window::new("定义间距")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label("整条公式的间距定义，画布与导出都按这张表排版。写进 MTEF 流的只有行距与矩阵行间距。");
                ui.horizontal(|ui| {
                    ui.label("单位");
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
                            ui.heading(*group);
                            egui::Grid::new(format!("define-spacing-{group}"))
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
                    .checkbox(&mut for_new, "用于新公式")
                    .on_hover_text("把这张间距表存为新公式的默认间距，下次新建公式时生效")
                    .changed()
                {
                    self.set_spacing_for_new(for_new);
                }
                if ui
                    .button("工厂设置")
                    .on_hover_text("把整张间距表恢复到 MathType 的默认值")
                    .clicked()
                {
                    self.factory_spacing();
                }
            });
        self.define_spacing = open.then_some(dialog);
    }

    /// One row of the dialog: the name, the value and what it sets.
    fn spacing_row(&mut self, ui: &mut egui::Ui, item: &SpacingItem, unit: SpacingUnit) {
        let mut value = self.spacing_in(item.key, unit);
        ui.label(item.label);
        let full = self.current.sizes.full;
        let drag = egui::DragValue::new(&mut value)
            .speed(unit.display_of(0.01, full))
            .range(0.0..=unit.limit(full))
            // A value the read paths accept but the range does not cover shows as it is and
            // only lands in the range once the user edits it.
            .clamp_existing_to_range(false)
            .fixed_decimals(unit.decimals())
            .suffix(format!(" {}", unit.symbol()));
        if ui.add(drag).on_hover_text(item.hint).changed() {
            self.set_spacing_in(item.key, value, unit);
        }
        ui.weak(item.hint);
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
    fn every_spacing_is_in_exactly_one_group() {
        let mut keys: Vec<&str> = SPACING_GROUPS
            .iter()
            .flat_map(|(_, items)| items.iter().map(|item| item.key))
            .collect();
        assert_eq!(keys.len(), Spacing::KEYS.len());
        keys.sort_unstable();
        let mut expected = Spacing::KEYS.to_vec();
        expected.sort_unstable();
        assert_eq!(keys, expected);
    }

    #[test]
    fn units_convert_through_the_full_size() {
        let full = 12.0;
        assert_eq!(SpacingUnit::Percent.display_of(1.5, full), 150.0);
        assert_eq!(SpacingUnit::Point.display_of(1.5, full), 18.0);
        assert_eq!(SpacingUnit::Pica.display_of(1.5, full), 1.5);
        assert_eq!(SpacingUnit::Inch.display_of(6.0, full), 1.0);
        assert!((SpacingUnit::Centimeter.display_of(1.0, full) - 12.0 * 2.54 / 72.0).abs() < 1e-12);
        assert_eq!(SpacingUnit::Percent.em_of(150.0, full), 1.5);
        assert_eq!(SpacingUnit::Point.em_of(6.0, full), 0.5);
        assert_eq!(SpacingUnit::Pica.em_of(2.0, full), 2.0);
        assert_eq!(SpacingUnit::Inch.em_of(1.0, full), 6.0);
        assert!((SpacingUnit::Centimeter.em_of(2.54, full) - 6.0).abs() < 1e-12);
    }

    #[test]
    fn units_round_trip_at_any_full_size() {
        for full in [8.0, 12.0, 17.5] {
            for unit in SpacingUnit::ALL {
                for em in [0.0, 0.05, 0.37, 1.5, 9.0] {
                    let back = unit.em_of(unit.display_of(em, full), full);
                    assert!((back - em).abs() < 1e-12, "{unit:?} at {full} pt");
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
        mt_mtef::write_with_preferences(&math, &preferences)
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
        assert_eq!(app.style.spacing.line_spacing, 2.0);
        assert_eq!(app.current.spaces.line_spacing, 2.0);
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
        assert_eq!(app.current.spaces.matrix_row_spacing, 3.0);
        assert_ne!(app.preset_bytes(Format::Eps).expect("eps"), before);
    }

    #[test]
    fn a_value_in_an_absolute_unit_is_stored_as_ems_of_the_full_size() {
        let mut app = headless_app();
        app.current.sizes.full = 10.0;
        app.set_spacing_in("frac-gap", 1.0, SpacingUnit::Pica);
        assert_eq!(app.current.spaces.frac_rule_gap, 1.2);
        app.set_spacing_in("frac-gap", 0.5, SpacingUnit::Inch);
        assert_eq!(app.current.spaces.frac_rule_gap, 3.6);
        assert_eq!(app.spacing_in("frac-gap", SpacingUnit::Point), 36.0);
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
        assert_eq!(app.new_equation.spaces.line_spacing, 1.8);
        let (stored, failure) = load_new_equation(&path);
        assert_eq!(failure, None);
        assert_eq!(stored.spaces.line_spacing, 1.8);

        app.set_spacing_in("thin-space", 20.0, SpacingUnit::Percent);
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
            app.current.spaces.line_spacing, 1.8,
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
        app.set_spacing_in("radical-gap", 30.0, SpacingUnit::Percent);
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
        assert_eq!(stored.spaces.line_spacing, 1.8, "edits keep following");
    }

    #[test]
    fn the_drag_limit_holds_every_spacing_the_read_paths_accept() {
        // The read paths take spacings whose folded points stay under 1000 pt, so 960 pt is
        // one a stream can carry and the range has to cover it in every unit.
        for full in [8.0, 12.0, 17.5] {
            for unit in SpacingUnit::ALL {
                let limit = unit.limit(full);
                assert!(unit.em_of(limit, full) * full < 1000.0);
                assert!(unit.display_of(960.0 / full, full) <= limit);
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
        let copy = app.save_as_bytes(SaveFormat::Stream).expect("stream");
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
        assert_eq!(app.current.spaces.line_spacing, 2.5);
        assert_eq!(app.current.spaces.matrix_row_spacing, 2.5);
        assert_eq!(app.style.spacing.line_spacing, 2.5);
        assert_eq!(app.spacing_in("line-spacing", SpacingUnit::Percent), 250.0);
    }

    #[test]
    fn editing_after_opening_keeps_the_spacing_entries_the_engine_does_not_map() {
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
        assert_eq!(app.current.spaces.line_spacing, 0.11);

        app.set_spacing_in("line-spacing", 200.0, SpacingUnit::Percent);
        app.set_spacing_in("thin-space", 33.0, SpacingUnit::Percent);
        app.set_spacing_in("frac-rule-thickness", 12.0, SpacingUnit::Percent);
        let saved = saved_preferences(&app).spaces;
        assert_eq!(saved.len(), 30);
        assert_eq!(saved[0].value, "200", "the bridged entry is the edit");
        assert_eq!(saved[1..], custom[1..], "every other entry is the stream's");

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
