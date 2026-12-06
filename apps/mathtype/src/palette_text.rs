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

use crate::i18n::{Text, t};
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
    name: Text,
    short: Text,
}

/// The panel texts, in toolbar order followed by category order.
const PALETTE_TEXTS: [PaletteText; 26] = [
    PaletteText {
        id: "relations",
        name: Text::PaletteRelations,
        short: Text::PaletteRelations,
    },
    PaletteText {
        id: "spaces",
        name: Text::PaletteSpaces,
        short: Text::PaletteSpacesShort,
    },
    PaletteText {
        id: "embellishments",
        name: Text::PaletteEmbellishments,
        short: Text::PaletteEmbellishments,
    },
    PaletteText {
        id: "operators",
        name: Text::PaletteOperators,
        short: Text::PaletteOperators,
    },
    PaletteText {
        id: "arrows",
        name: Text::PaletteArrows,
        short: Text::PaletteArrows,
    },
    PaletteText {
        id: "logic",
        name: Text::PaletteLogic,
        short: Text::PaletteLogicShort,
    },
    PaletteText {
        id: "set-theory",
        name: Text::PaletteSetTheory,
        short: Text::PaletteSetTheory,
    },
    PaletteText {
        id: "miscellaneous",
        name: Text::PaletteMiscellaneous,
        short: Text::PaletteMiscellaneousShort,
    },
    PaletteText {
        id: "greek-lowercase",
        name: Text::PaletteGreekLowercase,
        short: Text::PaletteGreekLowercase,
    },
    PaletteText {
        id: "greek-uppercase",
        name: Text::PaletteGreekUppercase,
        short: Text::PaletteGreekUppercase,
    },
    PaletteText {
        id: "fences",
        name: Text::PaletteFences,
        short: Text::PaletteFences,
    },
    PaletteText {
        id: "fractions",
        name: Text::PaletteFractions,
        short: Text::PaletteFractionsShort,
    },
    PaletteText {
        id: "scripts",
        name: Text::PaletteScripts,
        short: Text::PaletteScriptsShort,
    },
    PaletteText {
        id: "summation",
        name: Text::PaletteSummation,
        short: Text::PaletteSummation,
    },
    PaletteText {
        id: "integrals",
        name: Text::PaletteIntegrals,
        short: Text::PaletteIntegrals,
    },
    PaletteText {
        id: "bars",
        name: Text::PaletteBars,
        short: Text::PaletteBars,
    },
    PaletteText {
        id: "labeled-arrows",
        name: Text::PaletteLabeledArrows,
        short: Text::PaletteLabeledArrowsShort,
    },
    PaletteText {
        id: "products",
        name: Text::PaletteProducts,
        short: Text::PaletteProductsShort,
    },
    PaletteText {
        id: "matrices",
        name: Text::PaletteMatrixTemplates,
        short: Text::PaletteMatrixTemplates,
    },
    PaletteText {
        id: "category:algebra",
        name: Text::CategoryAlgebra,
        short: Text::CategoryAlgebra,
    },
    PaletteText {
        id: "category:derivatives",
        name: Text::CategoryDerivatives,
        short: Text::CategoryDerivatives,
    },
    PaletteText {
        id: "category:statistics",
        name: Text::CategoryStatistics,
        short: Text::CategoryStatistics,
    },
    PaletteText {
        id: "category:matrices",
        name: Text::CategoryMatrices,
        short: Text::CategoryMatrices,
    },
    PaletteText {
        id: "category:sets",
        name: Text::CategorySets,
        short: Text::CategorySets,
    },
    PaletteText {
        id: "category:trigonometry",
        name: Text::CategoryTrigonometry,
        short: Text::CategoryTrigonometry,
    },
    PaletteText {
        id: "category:geometry",
        name: Text::CategoryGeometry,
        short: Text::CategoryGeometry,
    },
];

fn palette_text(id: &str) -> Option<&'static PaletteText> {
    PALETTE_TEXTS.iter().find(|text| text.id == id)
}

/// The full name of the panel with `id`, or the ID when the table has no entry.
pub(crate) fn palette_name(id: &str) -> String {
    palette_text(id).map_or_else(|| id.to_owned(), |text| t!(text.name).to_owned())
}

/// The compact label of the panel with `id`, or the ID when the table has no entry.
pub(crate) fn palette_short(id: &str) -> String {
    palette_text(id).map_or_else(|| id.to_owned(), |text| t!(text.short).to_owned())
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
                        t!(
                            Text::ItemTemplateDescription,
                            palette = palette_name(palette.id)
                        )
                    }
                    PaletteItem::Symbol { ch, .. } => t!(
                        Text::ItemSymbolDescription,
                        palette = palette_name(palette.id),
                        code = format!("{value:04X}", value = ch as u32)
                    ),
                    PaletteItem::Space(_) | PaletteItem::Align => {
                        t!(
                            Text::ItemEntryDescription,
                            palette = palette_name(palette.id)
                        )
                    }
                    _ => t!(
                        Text::ItemEntryDescription,
                        palette = palette_name(palette.id)
                    ),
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

/// The name of the entry for the shortcut settings list, or its ID when the table has no
/// entry.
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
                t!(
                    Text::ItemSymbolName,
                    code = format!("{value:04X}", value = ch as u32)
                )
            } else {
                t!(
                    Text::ItemSymbolNameWithFace,
                    code = format!("{value:04X}", value = ch as u32),
                    face = face
                )
            };
            (name, ch.to_string())
        }
        PaletteItem::Template(template) => (template_name(template), template.name().to_owned()),
        PaletteItem::Space(space) => (space_name(space), format!("{} space", space_width(space))),
        PaletteItem::Align => (
            t!(Text::ItemAlignName).to_owned(),
            "alignment mark".to_owned(),
        ),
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
        Space::ZeroWidth => t!(Text::SpaceZeroWidth).to_owned(),
        Space::OnePoint => t!(Text::SpaceOnePointName).to_owned(),
        other => {
            let eighteenths = (other.em(12.0) * 18.0).round() as i32;
            t!(Text::SpaceEmName, eighteenths = eighteenths)
        }
    }
}

fn matrix_kind_name(kind: MatrixKind) -> &'static str {
    match kind {
        MatrixKind::Matrix => t!(Text::LabelMatrix),
        MatrixKind::Cases => t!(Text::KindCases),
        MatrixKind::Aligned => t!(Text::KindAligned),
        MatrixKind::Array => t!(Text::KindArray),
        MatrixKind::Pile => t!(Text::KindPile),
        MatrixKind::LongDivision => t!(Text::KindLongDivision),
        _ => t!(Text::KindUnknown),
    }
}

fn accent_name(kind: AccentKind) -> &'static str {
    match kind {
        AccentKind::Hat => t!(Text::AccentHat),
        AccentKind::WideHat => t!(Text::AccentWideHat),
        AccentKind::Tilde => t!(Text::AccentTilde),
        AccentKind::WideTilde => t!(Text::AccentWideTilde),
        AccentKind::Bar => t!(Text::AccentBar),
        AccentKind::Vector => t!(Text::AccentVector),
        AccentKind::Dot => t!(Text::AccentDot),
        AccentKind::DoubleDot => t!(Text::AccentDoubleDot),
        AccentKind::TripleDot => t!(Text::AccentTripleDot),
        AccentKind::QuadDot => t!(Text::AccentQuadDot),
        AccentKind::Breve => t!(Text::AccentBreve),
        AccentKind::Check => t!(Text::AccentCheck),
        AccentKind::Acute => t!(Text::AccentAcute),
        AccentKind::Grave => t!(Text::AccentGrave),
        AccentKind::Circle => t!(Text::AccentCircle),
        AccentKind::OverBrace => t!(Text::AccentOverBrace),
        AccentKind::UnderBrace => t!(Text::AccentUnderBrace),
        AccentKind::OverBracket => t!(Text::AccentOverBracket),
        AccentKind::UnderBracket => t!(Text::AccentUnderBracket),
        AccentKind::OverParen => t!(Text::AccentOverParen),
        AccentKind::UnderParen => t!(Text::AccentUnderParen),
        AccentKind::ArrowRight => t!(Text::AccentArrowRight),
        AccentKind::ArrowLeft => t!(Text::AccentArrowLeft),
        AccentKind::HarpoonRight => t!(Text::AccentHarpoonRight),
        AccentKind::HarpoonLeft => t!(Text::AccentHarpoonLeft),
        AccentKind::DoubleArrow => t!(Text::AccentDoubleArrow),
        AccentKind::Line => t!(Text::AccentLine),
        AccentKind::Strike => t!(Text::AccentStrike),
        AccentKind::StrikeUp => t!(Text::AccentStrikeUp),
        AccentKind::StrikeDown => t!(Text::AccentStrikeDown),
        AccentKind::CrossStrike => t!(Text::AccentCrossStrike),
        AccentKind::Arc => t!(Text::AccentArc),
        AccentKind::JointStatus => t!(Text::AccentJointStatus),
        _ => t!(Text::AccentUnknown),
    }
}

fn arrow_name(kind: ArrowKind) -> &'static str {
    match kind {
        ArrowKind::Right => t!(Text::ArrowRight),
        ArrowKind::Left => t!(Text::ArrowLeft),
        ArrowKind::DoubleHeaded => t!(Text::ArrowDoubleHeaded),
        ArrowKind::Double => t!(Text::ArrowDouble),
        ArrowKind::LargeOverSmall => t!(Text::ArrowLargeOverSmall),
        ArrowKind::SmallOverLarge => t!(Text::ArrowSmallOverLarge),
        ArrowKind::Harpoons => t!(Text::ArrowHarpoons),
        ArrowKind::LargeOverSmallHarpoons => t!(Text::ArrowLargeOverSmallHarpoons),
        ArrowKind::SmallOverLargeHarpoons => t!(Text::ArrowSmallOverLargeHarpoons),
        _ => t!(Text::ArrowUnknown),
    }
}

fn big_operator_name(operator: BigOperator) -> &'static str {
    match operator {
        BigOperator::Sum => t!(Text::OpSum),
        BigOperator::Product => t!(Text::OpProduct),
        BigOperator::Coproduct => t!(Text::OpCoproduct),
        BigOperator::Intersection => t!(Text::OpIntersection),
        BigOperator::Union => t!(Text::OpUnion),
        BigOperator::Integral => t!(Text::OpIntegral),
        BigOperator::DoubleIntegral => t!(Text::OpDoubleIntegral),
        BigOperator::TripleIntegral => t!(Text::OpTripleIntegral),
        BigOperator::ContourIntegral => t!(Text::OpContourIntegral),
        BigOperator::AreaIntegral => t!(Text::OpAreaIntegral),
        BigOperator::VolumeIntegral => t!(Text::OpVolumeIntegral),
        BigOperator::CounterClockwiseLoop => t!(Text::OpCounterClockwiseLoop),
        BigOperator::ClockwiseLoop => t!(Text::OpClockwiseLoop),
    }
}

/// How a large operator's limits are written: above and below or as scripts, and which ones.
fn limits_text(limits: bool, sub: bool, sup: bool) -> &'static str {
    match (limits, sub, sup) {
        (true, true, true) => t!(Text::LabelLimitsBoth),
        (true, true, false) => t!(Text::LabelLimitBelow),
        (true, false, true) => t!(Text::LabelLimitAbove),
        (false, true, true) => t!(Text::LimitsScriptsBoth),
        (false, true, false) => t!(Text::LabelSubscript),
        (false, false, true) => t!(Text::LabelSuperscript),
        (_, false, false) => t!(Text::LimitsNone),
    }
}

fn labels_text(over: bool, under: bool) -> &'static str {
    match (over, under) {
        (true, true) => t!(Text::LabelsBoth),
        (true, false) => t!(Text::LabelAbove),
        (false, true) => t!(Text::LabelBelow),
        (false, false) => t!(Text::LabelsNone),
    }
}

/// The Chinese name of a template. Templates of one family keep their parameters in the name so
/// entries of that family stay apart.
fn template_name(template: Template) -> String {
    match template {
        Template::Fraction => t!(Text::TplFraction).to_owned(),
        Template::SmallFraction => t!(Text::TplSmallFraction).to_owned(),
        Template::DiagonalFraction => t!(Text::TplDiagonalFraction).to_owned(),
        Template::SmallDiagonalFraction => t!(Text::TplSmallDiagonalFraction).to_owned(),
        Template::SlashFraction => t!(Text::TplSlashFraction).to_owned(),
        Template::Binomial => t!(Text::TplBinomial).to_owned(),
        Template::SquareRoot => t!(Text::TplSquareRoot).to_owned(),
        Template::NthRoot => t!(Text::TplNthRoot).to_owned(),
        Template::LongDivision => t!(Text::KindLongDivision).to_owned(),
        Template::LongDivisionWithQuotient => t!(Text::TplLongDivisionWithQuotient).to_owned(),
        Template::Superscript => t!(Text::LabelSuperscript).to_owned(),
        Template::Subscript => t!(Text::LabelSubscript).to_owned(),
        Template::SubSuperscript => t!(Text::LimitsScriptsBoth).to_owned(),
        Template::LeftScripts { sub, sup } => {
            t!(Text::TplLeftScripts, scripts = limits_text(false, sub, sup))
        }
        Template::LimitAbove => t!(Text::LabelLimitAbove).to_owned(),
        Template::LimitBelow => t!(Text::LabelLimitBelow).to_owned(),
        Template::LimitBoth => t!(Text::LabelLimitsBoth).to_owned(),
        Template::BigOp {
            operator,
            limits,
            sub,
            sup,
        } => t!(
            Text::TplBigOperator,
            operator = big_operator_name(operator),
            limits = limits_text(limits, sub, sup)
        ),
        Template::LargeOperator { limits, sub, sup } => {
            t!(
                Text::TplLargeOperator,
                limits = limits_text(limits, sub, sup)
            )
        }
        Template::OverBar => t!(Text::TplOverBar).to_owned(),
        Template::UnderBar => t!(Text::TplUnderBar).to_owned(),
        Template::OverBrace => t!(Text::AccentOverBrace).to_owned(),
        Template::UnderBrace => t!(Text::AccentUnderBrace).to_owned(),
        Template::OverArrow => t!(Text::TplOverArrow).to_owned(),
        Template::UnderArrow => t!(Text::TplUnderArrow).to_owned(),
        Template::LabeledBrace(kind) => t!(Text::TplLabeledAccent, accent = accent_name(kind)),
        Template::Fence(open, close) => t!(Text::TplFence, pair = delim_text_pair(open, close)),
        Template::BraKet => t!(Text::TplBraKet).to_owned(),
        Template::Matrix {
            rows,
            cols,
            kind,
            delims,
        } => {
            let shape = t!(
                Text::TplMatrixShape,
                rows = rows,
                cols = cols,
                kind = matrix_kind_name(kind)
            );
            match delims {
                Some((open, close)) => format!("{shape} {}", delim_text_pair(open, close)),
                None => shape,
            }
        }
        Template::Accent(kind) => t!(Text::TplAccent, accent = accent_name(kind)),
        Template::UnderAccent(kind) => t!(Text::TplUnderAccent, accent = accent_name(kind)),
        Template::LabeledArrow { arrow, over, under } => {
            t!(
                Text::TplLabeledArrow,
                arrow = arrow_name(arrow),
                labels = labels_text(over, under)
            )
        }
        Template::Function(name) => t!(Text::TplFunction, name = name),
        Template::Pile => t!(Text::KindPile).to_owned(),
        _ => t!(Text::TplUnknown).to_owned(),
    }
}

fn delim_text_pair(open: Delim, close: Delim) -> String {
    let left = open
        .open()
        .map_or(t!(Text::DelimNone).to_owned(), |ch| ch.to_string());
    let right = close
        .close()
        .map_or(t!(Text::DelimNone).to_owned(), |ch| ch.to_string());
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
            assert!(!t!(text.name).is_empty(), "{} 的名称", palette.id);
            assert!(!t!(text.short).is_empty(), "{} 的短名称", palette.id);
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
