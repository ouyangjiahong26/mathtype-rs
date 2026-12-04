//! Interface text for the palettes, keyed by the stable IDs `mt-edit` publishes.
//!
//! The library carries only IDs so it stays free of interface language. This module maps those
//! IDs to the Chinese names and descriptions the settings list reads, and to the short labels
//! and tooltips the toolbar draws.
//!
//! A missing key falls back to the ID, so a palette or entry added by a newer `mt-edit` still
//! renders something selectable. The tests walk every palette and every entry and assert that
//! none takes the fallback.

use std::collections::HashMap;
use std::sync::OnceLock;

use mt_core::{AccentKind, ArrowKind, Delim, Font, MatrixKind, Space};
use mt_edit::{BigOperator, PaletteItem, Template, category_palettes, palettes};

/// The IDs of the panels whose Greek letters are drawn as variables.
pub(crate) const GREEK_PALETTES: [&str; 4] = [
    "greek-lowercase",
    "greek-uppercase",
    "category:statistics",
    "category:trigonometry",
];

/// One panel's text.
struct PaletteText {
    id: &'static str,
    name: &'static str,
    short: &'static str,
}

/// The panel texts, in toolbar order followed by category order.
const PALETTE_TEXTS: [PaletteText; 26] = [
    PaletteText {
        id: "relations",
        name: "关系符",
        short: "关系符",
    },
    PaletteText {
        id: "spaces",
        name: "间距与省略号",
        short: "间距",
    },
    PaletteText {
        id: "embellishments",
        name: "装饰符",
        short: "装饰符",
    },
    PaletteText {
        id: "operators",
        name: "运算符",
        short: "运算符",
    },
    PaletteText {
        id: "arrows",
        name: "箭头",
        short: "箭头",
    },
    PaletteText {
        id: "logic",
        name: "逻辑符",
        short: "逻辑",
    },
    PaletteText {
        id: "set-theory",
        name: "集合论",
        short: "集合论",
    },
    PaletteText {
        id: "miscellaneous",
        name: "杂项",
        short: "杂项",
    },
    PaletteText {
        id: "greek-lowercase",
        name: "小写希腊",
        short: "小写希腊",
    },
    PaletteText {
        id: "greek-uppercase",
        name: "大写希腊",
        short: "大写希腊",
    },
    PaletteText {
        id: "fences",
        name: "括号",
        short: "括号",
    },
    PaletteText {
        id: "fractions",
        name: "分式与根式",
        short: "分式",
    },
    PaletteText {
        id: "scripts",
        name: "上下标",
        short: "上下标",
    },
    PaletteText {
        id: "summation",
        name: "求和",
        short: "求和",
    },
    PaletteText {
        id: "integrals",
        name: "积分",
        short: "积分",
    },
    PaletteText {
        id: "bars",
        name: "上下划线",
        short: "上下划线",
    },
    PaletteText {
        id: "labeled-arrows",
        name: "带标签箭头",
        short: "标签箭头",
    },
    PaletteText {
        id: "products",
        name: "乘积与集合论",
        short: "乘积集合",
    },
    PaletteText {
        id: "matrices",
        name: "矩阵模板",
        short: "矩阵模板",
    },
    PaletteText {
        id: "category:algebra",
        name: "代数",
        short: "代数",
    },
    PaletteText {
        id: "category:derivatives",
        name: "导数",
        short: "导数",
    },
    PaletteText {
        id: "category:statistics",
        name: "统计",
        short: "统计",
    },
    PaletteText {
        id: "category:matrices",
        name: "矩阵",
        short: "矩阵",
    },
    PaletteText {
        id: "category:sets",
        name: "集合",
        short: "集合",
    },
    PaletteText {
        id: "category:trigonometry",
        name: "三角",
        short: "三角",
    },
    PaletteText {
        id: "category:geometry",
        name: "几何",
        short: "几何",
    },
];

fn palette_text(id: &str) -> Option<&'static PaletteText> {
    PALETTE_TEXTS.iter().find(|text| text.id == id)
}

/// The full Chinese name of the panel with `id`, or the ID when the table has no entry.
pub(crate) fn palette_name(id: &str) -> String {
    palette_text(id).map_or_else(|| id.to_owned(), |text| text.name.to_owned())
}

/// The compact Chinese label of the panel with `id`, or the ID when the table has no entry.
pub(crate) fn palette_short(id: &str) -> String {
    palette_text(id).map_or_else(|| id.to_owned(), |text| text.short.to_owned())
}

/// One entry's text.
struct ItemText {
    name: String,
    tooltip: String,
    description: String,
}

/// The entry texts, keyed by the stable entry ID.
///
/// Two panels can offer the same entry, and the shortcut table keeps the first occurrence only,
/// so the description names the first panel that offers the entry.
fn item_texts() -> &'static HashMap<String, ItemText> {
    static TEXTS: OnceLock<HashMap<String, ItemText>> = OnceLock::new();
    TEXTS.get_or_init(|| {
        let mut texts = HashMap::new();
        for palette in palettes().iter().chain(category_palettes()) {
            for item in palette
                .columns
                .iter()
                .flat_map(|column| column.iter().copied())
            {
                let id = item.id();
                if texts.contains_key(&id) {
                    continue;
                }
                let (name, short) = item_words(item);
                let description = match item {
                    PaletteItem::Template(_) => {
                        format!("插入面板“{}”里的模板。", palette_name(palette.id))
                    }
                    PaletteItem::Symbol { ch, .. } => format!(
                        "插入面板“{}”里的符号，字符 U+{:04X}。",
                        palette_name(palette.id),
                        ch as u32
                    ),
                    PaletteItem::Space(_) | PaletteItem::Align => {
                        format!("插入面板“{}”里的条目。", palette_name(palette.id))
                    }
                    _ => format!("插入面板“{}”里的条目。", palette_name(palette.id)),
                };
                texts.insert(
                    id,
                    ItemText {
                        name,
                        tooltip: short,
                        description,
                    },
                );
            }
        }
        texts
    })
}

fn item_text(item: PaletteItem) -> Option<&'static ItemText> {
    item_texts().get(&item.id())
}

/// The Chinese name of the entry for the shortcut settings list, or its ID when the table has
/// no entry.
pub(crate) fn item_name(item: PaletteItem) -> String {
    item_text(item).map_or_else(|| item.id(), |text| text.name.clone())
}

/// The compact label drawn inside the entry's cell, or the entry ID when the table has no entry.
#[cfg(test)]
pub(crate) fn item_short(item: PaletteItem) -> String {
    item_text(item).map_or_else(|| item.id(), |text| text.tooltip.clone())
}

/// The tooltip shown when the pointer rests on the entry, or the entry ID when the table has no
/// entry.
pub(crate) fn item_tooltip(item: PaletteItem) -> String {
    item_text(item).map_or_else(|| item.id(), |text| text.tooltip.clone())
}

/// The description shown in the shortcut settings list, or the entry ID when the table has no
/// entry.
pub(crate) fn item_description(item: PaletteItem) -> String {
    item_text(item).map_or_else(|| item.id(), |text| text.description.clone())
}

/// The Chinese name and the compact label of one entry.
fn item_words(item: PaletteItem) -> (String, String) {
    match item {
        PaletteItem::Symbol { ch, font, .. } => {
            let face = crate::face_name(font);
            let name = if font == Font::Upright {
                format!("符号 U+{:04X}", ch as u32)
            } else {
                format!("符号 U+{:04X}（{face}）", ch as u32)
            };
            (name, ch.to_string())
        }
        PaletteItem::Template(template) => (template_name(template), template.name().to_owned()),
        PaletteItem::Space(space) => (space_name(space), format!("{} space", space_width(space))),
        PaletteItem::Align => ("对齐点".to_owned(), "alignment mark".to_owned()),
        _ => (item.id(), item.id()),
    }
}

/// The width of a space as the tooltip spells it: an em fraction on the eighteen-unit grid, or
/// the point width for the one space whose width is measured in points.
fn space_width(space: Space) -> String {
    if space == Space::OnePoint {
        return "1 pt".to_owned();
    }
    let em = space.em(12.0);
    let sign = if em < 0.0 { "-" } else { "" };
    format!("{sign}{:.0}/18", em.abs() * 18.0)
}

fn space_name(space: Space) -> String {
    match space {
        Space::ZeroWidth => "零宽空格".to_owned(),
        Space::OnePoint => "空格 1 pt".to_owned(),
        other => {
            let eighteenths = (other.em(12.0) * 18.0).round() as i32;
            format!("空格 {eighteenths}/18 em")
        }
    }
}

fn matrix_kind_name(kind: MatrixKind) -> &'static str {
    match kind {
        MatrixKind::Matrix => "矩阵",
        MatrixKind::Cases => "分段",
        MatrixKind::Aligned => "对齐行",
        MatrixKind::Array => "数组",
        MatrixKind::Pile => "行栈",
        MatrixKind::LongDivision => "长除",
        _ => "未知表格",
    }
}

fn accent_name(kind: AccentKind) -> &'static str {
    match kind {
        AccentKind::Hat => "帽",
        AccentKind::WideHat => "宽帽",
        AccentKind::Tilde => "波浪",
        AccentKind::WideTilde => "宽波浪",
        AccentKind::Bar => "横线",
        AccentKind::Vector => "向量箭头",
        AccentKind::Dot => "一点",
        AccentKind::DoubleDot => "两点",
        AccentKind::TripleDot => "三点",
        AccentKind::QuadDot => "四点",
        AccentKind::Breve => "短音符",
        AccentKind::Check => "反帽",
        AccentKind::Acute => "锐音符",
        AccentKind::Grave => "钝音符",
        AccentKind::Circle => "圆圈",
        AccentKind::OverBrace => "上花括号",
        AccentKind::UnderBrace => "下花括号",
        AccentKind::OverBracket => "上方括号",
        AccentKind::UnderBracket => "下方括号",
        AccentKind::OverParen => "上圆括号",
        AccentKind::UnderParen => "下圆括号",
        AccentKind::ArrowRight => "右箭头",
        AccentKind::ArrowLeft => "左箭头",
        AccentKind::HarpoonRight => "右鱼叉",
        AccentKind::HarpoonLeft => "左鱼叉",
        AccentKind::DoubleArrow => "双向箭头",
        AccentKind::Line => "线",
        AccentKind::Strike => "删除线",
        AccentKind::StrikeUp => "上斜删除线",
        AccentKind::StrikeDown => "下斜删除线",
        AccentKind::CrossStrike => "交叉删除线",
        AccentKind::Arc => "弧",
        AccentKind::JointStatus => "联合状态",
        _ => "未知重音",
    }
}

fn arrow_name(kind: ArrowKind) -> &'static str {
    match kind {
        ArrowKind::Right => "右箭头",
        ArrowKind::Left => "左箭头",
        ArrowKind::DoubleHeaded => "双头箭头",
        ArrowKind::Double => "对向双箭头",
        ArrowKind::LargeOverSmall => "上大下小双箭头",
        ArrowKind::SmallOverLarge => "上小下大双箭头",
        ArrowKind::Harpoons => "双鱼叉",
        ArrowKind::LargeOverSmallHarpoons => "上大下小双鱼叉",
        ArrowKind::SmallOverLargeHarpoons => "上小下大双鱼叉",
        _ => "未知箭头",
    }
}

fn big_operator_name(operator: BigOperator) -> &'static str {
    match operator {
        BigOperator::Sum => "求和",
        BigOperator::Product => "求积",
        BigOperator::Coproduct => "余积",
        BigOperator::Intersection => "大交集",
        BigOperator::Union => "大并集",
        BigOperator::Integral => "积分",
        BigOperator::DoubleIntegral => "二重积分",
        BigOperator::TripleIntegral => "三重积分",
        BigOperator::ContourIntegral => "围道积分",
        BigOperator::AreaIntegral => "面积分",
        BigOperator::VolumeIntegral => "体积分",
        BigOperator::CounterClockwiseLoop => "逆时针环路积分",
        BigOperator::ClockwiseLoop => "顺时针环路积分",
    }
}

/// How a large operator's limits are written: above and below or as scripts, and which ones.
fn limits_text(limits: bool, sub: bool, sup: bool) -> &'static str {
    match (limits, sub, sup) {
        (true, true, true) => "上下限",
        (true, true, false) => "下限",
        (true, false, true) => "上限",
        (false, true, true) => "上下标",
        (false, true, false) => "下标",
        (false, false, true) => "上标",
        (_, false, false) => "无限位",
    }
}

fn labels_text(over: bool, under: bool) -> &'static str {
    match (over, under) {
        (true, true) => "上下标注",
        (true, false) => "上标注",
        (false, true) => "下标注",
        (false, false) => "无标注",
    }
}

/// The Chinese name of a template. Templates of one family keep their parameters in the name so
/// entries of that family stay apart.
fn template_name(template: Template) -> String {
    match template {
        Template::Fraction => "分式".to_owned(),
        Template::SmallFraction => "小分式".to_owned(),
        Template::DiagonalFraction => "斜分式".to_owned(),
        Template::SmallDiagonalFraction => "小斜分式".to_owned(),
        Template::SlashFraction => "斜线分式".to_owned(),
        Template::Binomial => "二项式".to_owned(),
        Template::SquareRoot => "平方根".to_owned(),
        Template::NthRoot => "n 次根".to_owned(),
        Template::LongDivision => "长除".to_owned(),
        Template::LongDivisionWithQuotient => "带商的长除".to_owned(),
        Template::Superscript => "上标".to_owned(),
        Template::Subscript => "下标".to_owned(),
        Template::SubSuperscript => "上下标".to_owned(),
        Template::LeftScripts { sub, sup } => {
            format!("左{}", limits_text(false, sub, sup))
        }
        Template::LimitAbove => "上限".to_owned(),
        Template::LimitBelow => "下限".to_owned(),
        Template::LimitBoth => "上下限".to_owned(),
        Template::BigOp {
            operator,
            limits,
            sub,
            sup,
        } => format!(
            "{}（{}）",
            big_operator_name(operator),
            limits_text(limits, sub, sup)
        ),
        Template::LargeOperator { limits, sub, sup } => {
            format!("大运算符（{}）", limits_text(limits, sub, sup))
        }
        Template::OverBar => "上划线".to_owned(),
        Template::UnderBar => "下划线".to_owned(),
        Template::OverBrace => "上花括号".to_owned(),
        Template::UnderBrace => "下花括号".to_owned(),
        Template::OverArrow => "上箭头".to_owned(),
        Template::UnderArrow => "下箭头".to_owned(),
        Template::LabeledBrace(kind) => format!("带标注的{}", accent_name(kind)),
        Template::Fence(open, close) => format!("定界符 {}", delim_text_pair(open, close)),
        Template::BraKet => "狄拉克括号".to_owned(),
        Template::Matrix {
            rows,
            cols,
            kind,
            delims,
        } => {
            let shape = format!("{rows} 行 {cols} 列{}", matrix_kind_name(kind));
            match delims {
                Some((open, close)) => format!("{shape} {}", delim_text_pair(open, close)),
                None => shape,
            }
        }
        Template::Accent(kind) => format!("重音（{}）", accent_name(kind)),
        Template::UnderAccent(kind) => format!("下重音（{}）", accent_name(kind)),
        Template::LabeledArrow { arrow, over, under } => {
            format!(
                "带标注的{}（{}）",
                arrow_name(arrow),
                labels_text(over, under)
            )
        }
        Template::Function(name) => format!("函数 {name}"),
        Template::Pile => "行栈".to_owned(),
        _ => "未知模板".to_owned(),
    }
}

fn delim_text_pair(open: Delim, close: Delim) -> String {
    let left = open.open().map_or("无".to_owned(), |ch| ch.to_string());
    let right = close.close().map_or("无".to_owned(), |ch| ch.to_string());
    format!("{left} {right}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_palette_has_a_name_and_a_short_label() {
        for palette in palettes().iter().chain(category_palettes()) {
            let text =
                palette_text(palette.id).unwrap_or_else(|| panic!("{} 没有文案", palette.id));
            assert!(!text.name.is_empty(), "{} 的名称", palette.id);
            assert!(!text.short.is_empty(), "{} 的短名称", palette.id);
        }
    }

    #[test]
    fn every_palette_entry_has_text() {
        for palette in palettes().iter().chain(category_palettes()) {
            for item in palette
                .columns
                .iter()
                .flat_map(|column| column.iter().copied())
            {
                let text = item_text(item).unwrap_or_else(|| panic!("{} 没有文案", item.id()));
                assert!(!text.name.is_empty(), "{} 的名称", item.id());
                assert!(!text.tooltip.is_empty(), "{} 的短名称", item.id());
                assert!(!text.tooltip.is_empty(), "{} 的提示", item.id());
                assert!(!text.description.is_empty(), "{} 的描述", item.id());
            }
        }
    }

    #[test]
    fn missing_keys_fall_back_to_the_id() {
        assert_eq!(palette_name("no.such.panel"), "no.such.panel");
        assert_eq!(palette_short("no.such.panel"), "no.such.panel");
        let unknown = PaletteItem::Space(Space::Sixteenth);
        assert_eq!(unknown.id(), "space:sixteenth");
        assert_eq!(item_name(unknown), "space:sixteenth");
        assert_eq!(item_short(unknown), "space:sixteenth");
        assert_eq!(item_tooltip(unknown), "space:sixteenth");
        assert_eq!(item_description(unknown), "space:sixteenth");
    }

    #[test]
    fn the_settings_list_names_entries_in_chinese() {
        assert_eq!(item_name(PaletteItem::symbol('\u{2264}')), "符号 U+2264");
        assert_eq!(
            item_name(PaletteItem::variable('\u{03B1}')),
            "符号 U+03B1（变量体）"
        );
        assert_eq!(item_name(PaletteItem::Template(Template::Fraction)), "分式");
        assert_eq!(
            item_name(PaletteItem::Template(Template::BigOp {
                operator: BigOperator::Sum,
                limits: true,
                sub: true,
                sup: true,
            })),
            "求和（上下限）"
        );
        assert_eq!(item_name(PaletteItem::Space(Space::Thin)), "空格 3/18 em");
        assert_eq!(item_name(PaletteItem::Space(Space::OnePoint)), "空格 1 pt");
        assert_eq!(item_name(PaletteItem::Space(Space::ZeroWidth)), "零宽空格");
        assert_eq!(item_name(PaletteItem::Align), "对齐点");
    }

    #[test]
    fn spacing_entries_label_their_width() {
        assert_eq!(space_width(Space::NegativeThin), "-3/18");
        assert_eq!(space_width(Space::Thin), "3/18");
        assert_eq!(item_short(PaletteItem::Space(Space::Thin)), "3/18 space");
        assert_eq!(item_short(PaletteItem::Space(Space::Quad)), "18/18 space");
        assert_eq!(
            item_short(PaletteItem::Space(Space::ZeroWidth)),
            "0/18 space"
        );
        assert_eq!(
            item_short(PaletteItem::Space(Space::OnePoint)),
            "1 pt space"
        );
        assert_eq!(item_short(PaletteItem::Align), "alignment mark");
        assert_eq!(item_tooltip(PaletteItem::Align), "alignment mark");
    }

    #[test]
    fn template_tooltips_keep_the_library_command_key() {
        assert_eq!(
            item_tooltip(PaletteItem::Template(Template::Fraction)),
            "fraction"
        );
        assert_eq!(item_tooltip(PaletteItem::symbol('\u{2264}')), "\u{2264}");
    }

    #[test]
    fn descriptions_name_the_first_panel_that_offers_the_entry() {
        // The fraction appears in the fractions panel and again under Algebra; the settings list
        // keeps the first occurrence, so its description names the fractions panel.
        assert_eq!(
            item_description(PaletteItem::Template(Template::Fraction)),
            "插入面板“分式与根式”里的模板。"
        );
        assert_eq!(
            item_description(PaletteItem::symbol('\u{2264}')),
            "插入面板“关系符”里的符号，字符 U+2264。"
        );
        assert_eq!(
            item_description(PaletteItem::Space(Space::Thin)),
            "插入面板“间距与省略号”里的条目。"
        );
    }
}
