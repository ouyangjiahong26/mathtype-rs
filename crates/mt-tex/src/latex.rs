//! Serialisation of the equation tree back to LaTeX.
//!
//! [`Flavor::Dialect`] output is chosen so that re-parsing it yields a tree equal to the input
//! after [`mt_core::Node::normalize`], except where the lossy exceptions below say otherwise. In
//! particular every macro the parser understands has a canonical spelling here.
//!
//! # Flavors
//!
//! [`Flavor::Standard`] targets a document that loads amsmath and amssymb and is intentionally
//! lossy. It drops [`mt_core::Font::Symbol`] and [`mt_core::Font::Extra`], restores script
//! letters stored in MathType's private use area as `\mathcal`, writes slashed and rule-less
//! fractions inline, replaces a multi-column pile with `matrix`, promotes scripted set operators
//! to the large operator, and writes arrow or custom non-delimiter fences as ordinary symbols
//! beside the body. Characters with no standard spelling are written literally, which needs an
//! engine that handles Unicode. Use it
//! when the output must compile, and the dialect flavor when the tree must round trip.
//!
//! # Canonical forms
//!
//! A few [`mt_core::Font`] faces have no standard LaTeX spelling. Rather than fold them onto an
//! unrelated macro (which would silently change the face on re-read) every face the parser can
//! name gets a distinct canonical control word, [`Font::SansSerifBold`] as `\mathsfbf` and
//! [`Font::Extra`] as `\mathextra` for example; the parser accepts exactly the names this module
//! writes. See [`push_font_wrapper`]. The faces an equation stream defines for itself, Fences,
//! Euclid, Euclid Symbol and Euclid Extra, have no control word of their own: the four Euclid
//! styles are written with the standard macro of their weight and slant, and a run in any of the
//! other three is written bare. The lossy exceptions below say what a reader gets back.
//!
//! [`mt_core::Delim::Arrow`] is written as the `→` character, matching mt-mathml and mt-omml, and
//! is read back as `Delim::Arrow` rather than as a custom character.
//!
//! # Lossy exceptions
//!
//! A few nodes have no LaTeX spelling the parser reads back to the same tree. They are written
//! so the output at least parses, and the resulting difference is listed here:
//!
//! - [`mt_core::Node::Align`] is written as ` & ` only inside the cells of an `aligned`
//!   environment, where it reads back as an alignment point. Anywhere else it has no parseable
//!   spelling, so it is written as `\;` and reads back as a [`mt_core::Space::Thick`] space.
//! - [`mt_core::Node::Error`] is written as `\text{...}` with the text escaped, so the output
//!   parses; the fact that the markup was an error is lost on re-read.
//! - A fence with [`mt_core::Delim::Custom`] reads back as the delimiter the character spells
//!   when the parser treats that character specially: `Custom('{')` becomes
//!   [`mt_core::Delim::Brace`], `Custom('(')` becomes [`mt_core::Delim::Paren`], `Custom('|')`
//!   becomes [`mt_core::Delim::Abs`], `Custom('⟨')` becomes [`mt_core::Delim::Angle`], and so
//!   on. Custom characters the parser has no spelling for round-trip unchanged.
//! - A [`mt_core::Char`] whose class was forced to `Op` or `Inner` (classes with no `\math…`
//!   macro) is written without the class, which is lost on re-read. The six classes with
//!   macros (`\mathord`, `\mathbin`, `\mathrel`, `\mathopen`, `\mathclose`, `\mathpunct`) are
//!   written and round-trip.
//! - A doubled line accent ([`mt_core::AccentKind::Line`]) has no LaTeX macro of its own. It is
//!   written as `\overline` or `\underline`, which read back as the single bar
//!   [`mt_core::AccentKind::Bar`] on the same side.
//! - An accent drawn under the base whose kind has no under macro of its own (the dot groups,
//!   the tilde and the arrows) is written as its mark stacked under the base, `\underset{\cdot}`
//!   and the like. It reads back as material stacked under the base rather than as an accent
//!   with `under` set, which keeps the mark below the base.
//! - `≔` has no macro defined by amsmath or amssymb. The standard flavor writes `\mathrel{:=}`,
//!   which reads back as the colon and equals sign the relation spells; the dialect flavor keeps
//!   the `\coloneqq` spelling.
//! - The faces an equation stream names for itself, Fences, Euclid, Euclid Symbol and Euclid
//!   Extra, have no control word of their own in either flavor. The four Euclid styles are
//!   written with the standard macro of their weight and slant, so they read back as the standard
//!   face of that weight and slant. Fences, Euclid Symbol and Euclid Extra have neither, so their
//!   letters read back as the default italic face and their symbols as the upright one.
//! - The symbol and user size classes, and a size recorded in points, name a size rather than a
//!   structure, and LaTeX has only the four structural macros. They are written at full size
//!   (`\displaystyle`), so the script structure survives and the size itself does not. The same
//!   holds for a size recorded on a subtree: it is dropped, because there is no macro for it.
//! - A character in a user style is written in its explicit face, since LaTeX has no style slot
//!   to name; the style itself is lost on re-read.
//! - A pre-script ([`mt_core::Scripts::precedes`]) has no standard macro. It is written as an
//!   ordinary script and reads back on the right.
//! - A reduced-size bar fraction ([`mt_core::Frac::small`]) is written as `\tfrac` and reads back
//!   with the flag set. The diagonal and slash forms have no such macro and read back full-size.
//! - A [`mt_core::LabeledArrow`] is written with the mathtools `\x…` macros and reads back as the
//!   labeled arrow. The large-over-small and small-over-large pairs have no macro and read back as
//!   the plain pair.
//! - [`mt_core::AccentKind::CrossStrike`] is written as `\not` and reads back as the upward slash.
//!   [`mt_core::AccentKind::JointStatus`] is written as `\overline` and reads back as
//!   [`mt_core::AccentKind::Bar`].

use mt_core::{
    Accent, AccentKind, BigOp, Char, Class, Delim, Fence, FenceAlign, Font, Frac, FracKind, Limits,
    LineStyle, MathStyle, Matrix, MatrixKind, Node, Path, Report, Scripts, Side, Space, Styled,
    TextRun, VerticalAlign, Written,
};

use crate::{parse::char_class, symbols};

/// Which spelling the serialiser writes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flavor {
    /// Canonical MathType spelling, chosen so every macro reads back to the same tree.
    Dialect,
    /// Standard LaTeX, chosen so the output compiles under amsmath and amssymb.
    Standard,
}

/// [`Flavor`] plus whether the current cell is inside an `aligned` environment, the one context
/// where [`Node::Align`] has a parseable spelling.
#[derive(Clone, Copy)]
struct Ctx {
    flavor: Flavor,
    aligned: bool,
}

/// Render a node to a LaTeX fragment, together with what the fragment cannot carry.
pub(crate) fn render_to_string(node: &Node, flavor: Flavor) -> Written<String> {
    let mut out = String::new();
    let mut report = Report::new();
    render(
        node,
        &mut out,
        Ctx {
            flavor,
            aligned: false,
        },
        &mut report,
        &Path::root(),
    );
    Written::new(out, report)
}

fn render(node: &Node, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    match node {
        Node::Row(row) => {
            for (index, item) in row.iter().enumerate() {
                render(item, out, ctx, report, &path.child(index));
            }
        }
        Node::Char(ch) => render_char_node(ch, out, ctx),
        Node::Text(text) => render_text(text, out),
        Node::Space(space) => push_delim(out, space_tex(*space)),
        Node::Frac(frac) => render_frac(frac, out, ctx, report, path),
        Node::Sqrt(sqrt) => {
            out.push_str("\\sqrt");
            // A root with an index exposes the index as slot 0 and the radicand as slot 1, the
            // order `Node::slot` names; a square root exposes the radicand alone.
            let radicand_path = if sqrt.index.is_some() {
                path.child(1)
            } else {
                path.child(0)
            };
            if let Some(index) = &sqrt.index {
                out.push('[');
                render(index, out, ctx, report, &path.child(0));
                out.push(']');
            }
            render_always(&sqrt.radicand, out, ctx, report, &radicand_path);
        }
        Node::Scripts(scripts) => render_scripts(scripts, out, ctx, report, path),
        Node::Limits(limits) => render_limits(limits, out, ctx, report, path),
        Node::Fence(fence) => render_fence(fence, out, ctx, report, path),
        Node::Matrix(matrix) => render_matrix(matrix, out, ctx, report, path),
        Node::Accent(accent) => render_accent(accent, out, ctx, report, path),
        Node::LabeledArrow(arrow) => render_labeled_arrow(arrow, out, ctx, report, path),
        Node::Big(big) => render_big(big, out, ctx, report, path),
        Node::Styled(styled) => render_styled(styled, out, ctx, report, path),
        Node::Align => {
            if ctx.aligned {
                out.push_str(" & ");
            } else {
                // Outside an `aligned` cell there is no parseable spelling; see the module docs.
                out.push_str("\\;");
            }
        }
        Node::Error(text) => {
            // Written as escaped text so the output parses; see the module docs.
            out.push_str("\\text{");
            escape_text(text, out);
            out.push('}');
        }
        // A node variant this version does not know has no LaTeX spelling, so it is recorded
        // and left out rather than written as some other node.
        _ => report.lose(
            path.to_string(),
            "node",
            "a node variant this version does not know has no LaTeX spelling",
        ),
    }
}

/// Write a labeled arrow with the mathtools `\x…` macros.
///
/// The size pairs have no macro of their own and are written as their plain pair, which reads
/// back as the plain shape.
fn render_labeled_arrow(
    arrow: &mt_core::LabeledArrow,
    out: &mut String,
    ctx: Ctx,
    report: &mut Report,
    path: &Path,
) {
    use mt_core::ArrowKind;
    // The slots of a labeled arrow are the over material first when it is present, then the
    // under material, matching `LabeledArrow::slot`.
    let over_path = path.child(0);
    let under_path = if arrow.over.is_some() {
        path.child(1)
    } else {
        path.child(0)
    };
    if ctx.flavor == Flavor::Standard {
        // The standard flavor loads amsmath and amssymb but not mathtools, so the `\x…` macros
        // are not available. Stack the labels over a standard arrow macro instead.
        let mut base = String::from(match arrow.arrow {
            ArrowKind::Left => "\\leftarrow",
            ArrowKind::DoubleHeaded => "\\leftrightarrow",
            ArrowKind::Double | ArrowKind::LargeOverSmall | ArrowKind::SmallOverLarge => {
                "\\rightleftarrows"
            }
            ArrowKind::Harpoons
            | ArrowKind::LargeOverSmallHarpoons
            | ArrowKind::SmallOverLargeHarpoons => "\\rightleftharpoons",
            ArrowKind::Right => "\\rightarrow",
            // An arrow shape this version does not know is written as the plain right arrow.
            _ => "\\rightarrow",
        });
        if let Some(over) = &arrow.over {
            let mut wrapped = String::from("\\overset{");
            render_always(over, &mut wrapped, ctx, report, &over_path);
            wrapped.push_str("}{");
            wrapped.push_str(&base);
            wrapped.push('}');
            base = wrapped;
        }
        if let Some(under) = &arrow.under {
            let mut wrapped = String::from("\\underset{");
            render_always(under, &mut wrapped, ctx, report, &under_path);
            wrapped.push_str("}{");
            wrapped.push_str(&base);
            wrapped.push('}');
            base = wrapped;
        }
        out.push_str(&base);
        // A macro name must not run into the next letter, so a bare arrow ends with a space.
        if base.ends_with(|ch: char| ch.is_ascii_alphabetic()) {
            out.push(' ');
        }
        return;
    }
    let name = match arrow.arrow {
        ArrowKind::Left => "xleftarrow",
        ArrowKind::DoubleHeaded => "xleftrightarrow",
        ArrowKind::Double | ArrowKind::LargeOverSmall | ArrowKind::SmallOverLarge => {
            "xrightleftarrows"
        }
        ArrowKind::Harpoons
        | ArrowKind::LargeOverSmallHarpoons
        | ArrowKind::SmallOverLargeHarpoons => "xrightleftharpoons",
        ArrowKind::Right => "xrightarrow",
        // An arrow shape this version does not know is written as the plain right arrow.
        _ => "xrightarrow",
    };
    push_macro(out, name);
    if let Some(under) = &arrow.under {
        out.push('[');
        render_always(under, out, ctx, report, &under_path);
        out.push(']');
    }
    out.push('{');
    if let Some(over) = &arrow.over {
        render_always(over, out, ctx, report, &over_path);
    }
    out.push('}');
}

fn render_scripts(scripts: &Scripts, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    // In standard LaTeX a set operator with a script is the large operator, not the binary one.
    // `\cup_{c\in J}` would still draw a small cup.
    if ctx.flavor == Flavor::Standard && (scripts.sub.is_some() || scripts.sup.is_some()) {
        if let Node::Char(ch) = &scripts.base {
            if let Some(name) = symbols::big_op_alternative(ch.ch) {
                out.push('\\');
                out.push_str(name);
                if let Some(sub) = &scripts.sub {
                    out.push('_');
                    render_braced(sub, out, ctx, report, &path.child(1));
                }
                if let Some(sup) = &scripts.sup {
                    out.push('^');
                    render_braced(sup, out, ctx, report, &path.child(2));
                }
                return;
            }
        }
    }
    render_braced(&scripts.base, out, ctx, report, &path.child(0));
    if let Some(sub) = &scripts.sub {
        out.push('_');
        render_braced(sub, out, ctx, report, &path.child(1));
    }
    if let Some(sup) = &scripts.sup {
        out.push('^');
        render_braced(sup, out, ctx, report, &path.child(2));
    }
}

/// Render `node`, wrapping it in braces when a bare rendering would not bind as one argument.
///
/// A [`Node::Row`] renders as several atoms; [`Node::Scripts`] and [`Node::Big`] render as one
/// atom followed by their own scripts. Both must be delimited, otherwise `a^{b^c}` is written
/// `a^b^c` and rejected on re-read as a double superscript.
fn render_braced(node: &Node, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    if node.is_row() || matches!(node, Node::Scripts(_) | Node::Big(_)) {
        out.push('{');
        render(node, out, ctx, report, path);
        out.push('}');
    } else {
        render(node, out, ctx, report, path);
    }
}

/// Render a template argument, always delimited so a control word cannot absorb it and its
/// shape (bare node versus row) is irrelevant. Re-parsing strips the braces back to the
/// canonical form of the argument.
fn render_always(node: &Node, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    out.push('{');
    render(node, out, ctx, report, path);
    out.push('}');
}

/// Append a control-word name, terminating it when the next character could extend it.
///
/// A trailing space is skipped by the parser, so it never changes the parsed tree.
fn push_macro(out: &mut String, name: &str) {
    out.push('\\');
    out.push_str(name);
    if name.ends_with(|c: char| c.is_ascii_alphabetic()) {
        out.push(' ');
    }
}

/// Append a delimiter, which may be a bare character or a control word.
fn push_delim(out: &mut String, text: &str) {
    out.push_str(text);
    if text.ends_with(|c: char| c.is_ascii_alphabetic()) {
        out.push(' ');
    }
}

fn render_char(ch: char, out: &mut String, ctx: Ctx) {
    // mathtools defines `\coloneqq`; amsmath and amssymb do not, so the standard flavor writes
    // the colon and equals sign the character spells.
    if ctx.flavor == Flavor::Standard && ch == '\u{2254}' {
        out.push_str("\\mathrel{:=}");
        return;
    }
    // `\degree` is not defined by amsmath or amssymb, so the standard flavor writes its shape.
    if ctx.flavor == Flavor::Standard && ch == '°' {
        out.push_str("^{\\circ}");
        return;
    }
    // In math mode `\^` and `\~` are accents that need an argument, not literal glyphs.
    if ctx.flavor == Flavor::Standard {
        match ch {
            '^' => {
                out.push_str("\\text{\\textasciicircum}");
                return;
            }
            '~' => {
                out.push_str("\\text{\\textasciitilde}");
                return;
            }
            // LaTeX defines no `\omicron`. The Latin letter draws the same shape.
            'ο' => {
                out.push('o');
                return;
            }
            _ => {}
        }
    }
    if let Some(name) = symbols::macro_for(ch) {
        push_macro(out, name);
    } else if ctx.flavor == Flavor::Standard {
        // mt-mathml leaves a large operator without scripts as a plain character. The symbol
        // table does not hold it, so the large-operator table is the next spelling to try.
        if let Some(name) = symbols::big_op_macro(ch) {
            push_macro(out, name);
        } else {
            push_literal_char(ch, out);
        }
    } else {
        push_literal_char(ch, out);
    }
}

/// Write a character that has no control word, escaping the ones TeX reserves.
fn push_literal_char(ch: char, out: &mut String) {
    if ch == '\\' {
        // `\\` means a row separator, so a literal backslash needs its own control word.
        out.push_str("\\backslash");
    } else if matches!(ch, '{' | '}' | '$' | '%' | '&' | '#' | '_' | '^' | '~') {
        out.push('\\');
        out.push(ch);
    } else {
        out.push(ch);
    }
}

/// The class the parser gives the bare character before any explicit class macro.
fn natural_class(ch: char) -> Class {
    symbols::lookup_by_char(ch)
        .map(|(_, class)| class)
        .unwrap_or_else(|| char_class(ch))
}

/// Control word forcing an atom class; `Op` and `Inner` have none (see the module docs).
fn class_macro(class: Class) -> Option<&'static str> {
    Some(match class {
        Class::Ord => "mathord",
        Class::Bin => "mathbin",
        Class::Rel => "mathrel",
        Class::Open => "mathopen",
        Class::Close => "mathclose",
        Class::Punct => "mathpunct",
        _ => return None,
    })
}

/// Render a character, wrapping it in the canonical font and class macros when it differs from
/// what the parser would give the bare character. A character in its default font and class
/// writes directly; anything else is wrapped so the font and class survive a re-read.
fn render_char_node(ch: &Char, out: &mut String, ctx: Ctx) {
    // MathType stores script letters as private-use glyphs. The standard flavor restores the
    // letter and its face; the dialect flavor keeps the glyph so the tree round trips.
    let mapped;
    let ch = match symbols::script_letter(ch.ch) {
        Some(letter) if ctx.flavor == Flavor::Standard => {
            mapped = Char::new(letter, Class::Ord, Font::Script);
            &mapped
        }
        _ => ch,
    };
    let natural = natural_class(ch.ch);
    let default_font = symbols::char_font(ch.ch);
    // A face with no standard counterpart is dropped rather than written with an undefined macro.
    let font = if ctx.flavor == Flavor::Standard && matches!(ch.font, Font::Symbol | Font::Extra) {
        default_font
    } else {
        ch.font
    };
    if ch.class == natural && font == default_font {
        return render_char(ch.ch, out, ctx);
    }
    let mut depth = 0;
    if ch.class != natural {
        if let Some(name) = class_macro(ch.class) {
            push_macro(out, name);
            out.push('{');
            depth += 1;
        }
    }
    if font != default_font {
        depth += push_font_wrapper(font, out, ctx.flavor, ctx.flavor == Flavor::Dialect);
    }
    render_char(ch.ch, out, ctx);
    for _ in 0..depth {
        out.push('}');
    }
}

fn render_text(text: &TextRun, out: &mut String) {
    let macro_name = match text.font {
        Font::Bold => "\\textbf",
        Font::Italic => "\\textit",
        Font::Monospace => "\\texttt",
        Font::SansSerif => "\\textsf",
        _ => "\\text",
    };
    out.push_str(macro_name);
    out.push('{');
    escape_text(&text.text, out);
    out.push('}');
}

/// Render `\operatorname{...}` / `\operatorname*{...}`.
fn render_operatorname(text: &TextRun, star: bool, out: &mut String) {
    out.push_str("\\operatorname");
    if star {
        out.push('*');
    }
    out.push('{');
    escape_text(&text.text, out);
    out.push('}');
}

/// Write text-mode content with the characters TeX reserves escaped.
fn escape_text(text: &str, out: &mut String) {
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\backslash"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '$' => out.push_str("\\$"),
            '%' => out.push_str("\\%"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            other => out.push(other),
        }
    }
}

fn render_frac(frac: &Frac, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    // Only the stacked bar form has a small-size control word (`\tfrac`). The bevelled and
    // inline forms lose the size preset.
    if frac.small && frac.kind != FracKind::Bar {
        report.lose(
            path.to_string(),
            "Frac.small",
            "LaTeX has no small-size spelling for this fraction kind",
        );
    }
    if ctx.flavor == Flavor::Standard
        && matches!(
            frac.kind,
            FracKind::Linear | FracKind::Slash | FracKind::NoBar
        )
    {
        // Standard LaTeX has no bevelled fraction and `\genfrac` with an empty thickness draws
        // a rule. An inline slash matches the preview and needs no package.
        render_braced(&frac.num, out, ctx, report, &path.child(0));
        out.push('/');
        render_braced(&frac.den, out, ctx, report, &path.child(1));
        return;
    }
    match frac.kind {
        FracKind::Bar => {
            out.push_str(if frac.small { "\\tfrac" } else { "\\frac" });
        }
        FracKind::Linear => {
            out.push('{');
            render(&frac.num, out, ctx, report, &path.child(0));
            out.push_str("}/{");
            render(&frac.den, out, ctx, report, &path.child(1));
            out.push('}');
            return;
        }
        _ => {
            // No rule: the general form, which the parser reads back as a rule-less fraction.
            out.push_str("\\genfrac{}{}{}{}");
        }
    }
    render_always(&frac.num, out, ctx, report, &path.child(0));
    render_always(&frac.den, out, ctx, report, &path.child(1));
}

fn render_fence(fence: &Fence, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    if fence.align != FenceAlign::Axis {
        report.lose(
            path.to_string(),
            "Fence.align",
            format!(
                "LaTeX has no fence alignment, so {:?} is not written",
                fence.align
            ),
        );
    }
    let body_path = path.child(0);
    if fence.open == Delim::Paren && fence.close == Delim::Paren {
        let (inner, inner_path) = match &fence.body {
            Node::Row(row) if row.len() == 1 => (&row[0], body_path.child(0)),
            other => (other, body_path.clone()),
        };
        if let Node::Frac(frac) = inner {
            if frac.kind == FracKind::NoBar {
                if frac.small {
                    report.lose(
                        inner_path.to_string(),
                        "Frac.small",
                        "LaTeX has no small-size spelling for a binomial coefficient",
                    );
                }
                out.push_str("\\binom");
                render_always(&frac.num, out, ctx, report, &inner_path.child(0));
                render_always(&frac.den, out, ctx, report, &inner_path.child(1));
                return;
            }
        }
    }
    // TeX has no horizontal arrow delimiter: `\left\rightarrow` is rejected. A custom delimiter
    // character may have no delimiter spelling either. Write those as ordinary symbols beside the
    // body instead, so the standard output compiles; a custom character that is a delimiter keeps
    // the stretchy form.
    if ctx.flavor == Flavor::Standard
        && [fence.open, fence.close]
            .iter()
            .any(|delim| needs_symbol_fence(*delim))
    {
        if fence.open != Delim::None {
            push_delim(out, &delim_open_tex(fence.open, ctx.flavor));
        }
        render(&fence.body, out, ctx, report, &body_path);
        if fence.close != Delim::None {
            push_delim(out, &delim_close_tex(fence.close, ctx.flavor));
        }
        return;
    }
    out.push_str("\\left");
    push_delim(out, &delim_open_tex(fence.open, ctx.flavor));
    render(&fence.body, out, ctx, report, &body_path);
    out.push_str("\\right");
    push_delim(out, &delim_close_tex(fence.close, ctx.flavor));
}

fn render_limits(limits: &Limits, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    let base_path = path.child(0);
    let under_path = path.child(1);
    let over_path = path.child(2);
    if let Node::Accent(accent) = &limits.base {
        let (name, under_side) = match accent.kind {
            AccentKind::UnderBrace => ("underbrace", true),
            AccentKind::OverBrace => ("overbrace", false),
            _ => ("", false),
        };
        if !name.is_empty() {
            out.push('\\');
            out.push_str(name);
            render_braced(&accent.base, out, ctx, report, &base_path.child(0));
            let labels = if under_side {
                [
                    limits.under.as_ref().map(|node| ('_', node, &under_path)),
                    limits.over.as_ref().map(|node| ('^', node, &over_path)),
                ]
            } else {
                [
                    limits.over.as_ref().map(|node| ('^', node, &over_path)),
                    limits.under.as_ref().map(|node| ('_', node, &under_path)),
                ]
            };
            for (mark, label, label_path) in labels.into_iter().flatten() {
                out.push(mark);
                render_braced(label, out, ctx, report, label_path);
            }
            return;
        }
    }
    if limits.under.is_none() {
        if let Some(Node::Char(ch)) = limits.over.as_ref() {
            if ch.ch == '↔' {
                out.push_str("\\overleftrightarrow");
                render_always(&limits.base, out, ctx, report, &base_path);
                return;
            }
        }
    }
    match (&limits.under, &limits.over) {
        (None, Some(over)) => {
            out.push_str("\\overset");
            render_always(over, out, ctx, report, &over_path);
            render_always(&limits.base, out, ctx, report, &base_path);
        }
        (Some(under), None) => {
            out.push_str("\\underset");
            render_always(under, out, ctx, report, &under_path);
            render_always(&limits.base, out, ctx, report, &base_path);
        }
        (Some(under), Some(over)) => {
            out.push_str("\\overset");
            render_always(over, out, ctx, report, &over_path);
            out.push('{');
            out.push_str("\\underset");
            render_always(under, out, ctx, report, &under_path);
            render_always(&limits.base, out, ctx, report, &base_path);
            out.push('}');
        }
        (None, None) => render_always(&limits.base, out, ctx, report, &base_path),
    }
}

fn render_accent(accent: &Accent, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    let base_path = path.child(0);
    if accent.under {
        if let Some(mark) = under_mark(accent.kind) {
            // LaTeX has no macro that draws these marks under the base, so the mark is stacked
            // beneath it. The bar and the doubled line have one, `\underline`, and take the
            // macro path below instead.
            push_macro(out, "underset");
            out.push('{');
            out.push_str(mark);
            out.push('}');
            render_always(&accent.base, out, ctx, report, &base_path);
            return;
        }
    }
    if let Some(mark) = stacked_mark(accent.kind) {
        push_macro(out, if accent.under { "underset" } else { "overset" });
        out.push('{');
        out.push_str(mark);
        out.push('}');
        render_always(&accent.base, out, ctx, report, &base_path);
        return;
    }
    push_macro(out, accent_macro(accent.kind, accent.under, ctx.flavor));
    render_always(&accent.base, out, ctx, report, &base_path);
}

/// The material a mark is written as when it sits under the base and no macro draws it there.
///
/// MathType's under-dot groups are runs of dots, and the under tilde and under arrows are the
/// matching symbols. Every other kind keeps its over macro.
fn under_mark(kind: AccentKind) -> Option<&'static str> {
    Some(match kind {
        AccentKind::Dot => "\\cdot",
        AccentKind::DoubleDot => "\\cdot\\cdot",
        AccentKind::TripleDot => "\\cdot\\cdot\\cdot",
        AccentKind::QuadDot => "\\cdot\\cdot\\cdot\\cdot",
        AccentKind::Tilde => "\\sim",
        AccentKind::ArrowRight => "\\rightarrow",
        AccentKind::ArrowLeft => "\\leftarrow",
        _ => return None,
    })
}

/// The symbol a mark without an accent macro is stacked with.
fn stacked_mark(kind: AccentKind) -> Option<&'static str> {
    Some(match kind {
        AccentKind::HarpoonRight => "\\rightharpoonup",
        AccentKind::HarpoonLeft => "\\leftharpoonup",
        AccentKind::DoubleArrow => "\\leftrightarrow",
        AccentKind::Arc => "\\frown",
        AccentKind::StrikeDown => "\\backslash",
        _ => return None,
    })
}

fn accent_macro(kind: AccentKind, under: bool, flavor: Flavor) -> &'static str {
    if flavor == Flavor::Standard {
        match kind {
            // mathtools defines the bracket accents and MathType's paren accents have no
            // standard macro. The horizontal decorations are the closest compiled shapes.
            AccentKind::OverBracket => return "overline",
            AccentKind::UnderBracket => return "underline",
            AccentKind::OverParen => return "overbrace",
            AccentKind::UnderParen => return "underbrace",
            // mathtools defines the quadruple dot accent, not the packages the standard flavor
            // may assume. Three dots is the closest compiled shape.
            AccentKind::QuadDot => return "dddot",
            _ => {}
        }
    }
    match kind {
        AccentKind::Hat => "hat",
        AccentKind::WideHat => "widehat",
        AccentKind::Tilde => "tilde",
        AccentKind::WideTilde => "widetilde",
        AccentKind::Bar => {
            if under {
                "underline"
            } else {
                "bar"
            }
        }
        AccentKind::Vector => "vec",
        AccentKind::Dot => "dot",
        AccentKind::DoubleDot => "ddot",
        AccentKind::TripleDot => "dddot",
        AccentKind::QuadDot => "ddddot",
        AccentKind::Breve => "breve",
        AccentKind::Check => "check",
        AccentKind::Acute => "acute",
        AccentKind::Grave => "grave",
        AccentKind::Circle => "mathring",
        AccentKind::Line => {
            if under {
                "underline"
            } else {
                "overline"
            }
        }
        AccentKind::OverBrace => "overbrace",
        AccentKind::UnderBrace => "underbrace",
        AccentKind::ArrowRight => "overrightarrow",
        AccentKind::ArrowLeft => "overleftarrow",
        AccentKind::Strike => "not",
        AccentKind::OverBracket => "overbracket",
        AccentKind::UnderBracket => "underbracket",
        AccentKind::OverParen => "overparen",
        AccentKind::UnderParen => "underparen",
        // The up slash is what `\not` draws; the X and the joint status rule have no macro of
        // their own and take the closest compiled shape.
        AccentKind::StrikeUp | AccentKind::CrossStrike => "not",
        AccentKind::JointStatus => "overline",
        AccentKind::HarpoonRight
        | AccentKind::HarpoonLeft
        | AccentKind::DoubleArrow
        | AccentKind::Arc
        | AccentKind::StrikeDown => {
            // Reached only through `stacked_mark`, which handles these kinds itself.
            "overset"
        }
        // An accent this version does not know is written as stacked material.
        _ => "overset",
    }
}

fn render_big(big: &BigOp, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    let base_path = path.child(0);
    let default_limits = match &big.base {
        Node::Char(ch) => {
            if let Some(name) = symbols::big_op_macro(ch.ch) {
                push_macro(out, name);
            } else {
                render_char(ch.ch, out, ctx);
            }
            symbols::big_op_limits(ch.ch).unwrap_or(true)
        }
        Node::Text(text) => {
            if let Some(limits) = symbols::named_op(&text.text) {
                push_macro(out, &text.text);
                limits
            } else {
                render_operatorname(text, big.limits, out);
                true
            }
        }
        other => {
            render_braced(other, out, ctx, report, &base_path);
            true
        }
    };
    if big.limits != default_limits {
        out.push_str(if big.limits { "\\limits" } else { "\\nolimits" });
    }
    if let Some(sub) = &big.sub {
        out.push('_');
        render_braced(sub, out, ctx, report, &path.child(1));
    }
    if let Some(sup) = &big.sup {
        out.push('^');
        render_braced(sup, out, ctx, report, &path.child(2));
    }
}

fn render_styled(styled: &Styled, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    // A recorded size and a positional offset have no LaTeX spelling; the size class and the
    // face do. A class without a `\math…` macro is dropped too.
    if styled.size.is_some() {
        report.lose(
            path.to_string(),
            "Styled.size",
            "LaTeX has no size adjustment on a subtree",
        );
    }
    if styled.nudge.is_some() {
        report.lose(
            path.to_string(),
            "Styled.nudge",
            "LaTeX has no positional offset on a subtree",
        );
    }
    // The symbol and user size classes have no LaTeX control word and are written at full size.
    if let Some(style) = styled.style {
        if !matches!(
            style,
            MathStyle::Full | MathStyle::Text | MathStyle::Script | MathStyle::ScriptScript
        ) {
            report.lose(
                path.to_string(),
                "Styled.style",
                "LaTeX has no size class for this style and writes it at full size",
            );
        }
    }
    // `Op` over literal text is carried by `\operatorname`, which reads back as the same wrapper.
    let class_carried = styled.class.is_some_and(|class| {
        class_macro(class).is_some() || (class == Class::Op && matches!(styled.body, Node::Text(_)))
    });
    if styled.class.is_some() && !class_carried {
        report.lose(
            path.to_string(),
            "Styled.class",
            "LaTeX has no class macro for this atom class",
        );
    }
    // The class macro scopes the whole atom, so it wraps every other wrapper; `Op` and `Inner`
    // have no macro (module docs) and fall through.
    if let Some(name) = styled.class.and_then(class_macro) {
        push_macro(out, name);
        out.push('{');
        render_styled_body(styled, out, ctx, report, path);
        out.push('}');
        return;
    }
    render_styled_body(styled, out, ctx, report, path);
}

fn render_styled_body(
    styled: &Styled,
    out: &mut String,
    ctx: Ctx,
    report: &mut Report,
    path: &Path,
) {
    let body_path = path.child(0);
    if let Some(font) = styled.font {
        let depth = push_font_wrapper(font, out, ctx.flavor, false);
        if depth == 0 {
            report.lose(
                path.to_string(),
                "Styled.font",
                "LaTeX has no control word for this face",
            );
        }
        render(&styled.body, out, ctx, report, &body_path);
        for _ in 0..depth {
            out.push('}');
        }
        return;
    }
    if styled.class == Some(Class::Op) {
        if let Node::Text(text) = &styled.body {
            render_operatorname(text, false, out);
            return;
        }
    }
    if let Some(style) = styled.style {
        if let Node::Frac(frac) = &styled.body {
            if frac.kind == FracKind::Bar {
                match style {
                    MathStyle::Full => {
                        out.push_str("\\dfrac");
                        render_always(&frac.num, out, ctx, report, &body_path.child(0));
                        render_always(&frac.den, out, ctx, report, &body_path.child(1));
                        return;
                    }
                    MathStyle::Text => {
                        out.push_str("\\tfrac");
                        render_always(&frac.num, out, ctx, report, &body_path.child(0));
                        render_always(&frac.den, out, ctx, report, &body_path.child(1));
                        return;
                    }
                    _ => {}
                }
            }
        }
        out.push('{');
        out.push_str(style_macro(style));
        out.push(' ');
        render(&styled.body, out, ctx, report, &body_path);
        out.push('}');
        return;
    }
    render(&styled.body, out, ctx, report, &body_path);
}

fn style_macro(style: MathStyle) -> &'static str {
    match style {
        MathStyle::Full => "\\displaystyle",
        MathStyle::Text => "\\textstyle",
        MathStyle::Script => "\\scriptstyle",
        MathStyle::ScriptScript => "\\scriptscriptstyle",
        // The symbol and user classes name a size rather than a structure, and LaTeX has no
        // structure there: they write at full size rather than posing as a script.
        MathStyle::Symbol | MathStyle::SubSymbol | MathStyle::User1 | MathStyle::User2 => {
            "\\displaystyle"
        }
        // A size class this version does not know is written at full size.
        _ => "\\displaystyle",
    }
}

/// Open the macros that spell a font, returning how many braces must be closed.
///
/// The dialect flavor writes the canonical control words of [`parse::font_macro`], which round
/// trip every face that has one. The standard flavor uses only macros amsmath, amssymb or the
/// LaTeX kernel define, nesting a bold macro around the closest standard face when the face
/// itself has none.
fn push_font_wrapper(font: Font, out: &mut String, flavor: Flavor, spaced: bool) -> usize {
    let names: &[&str] = match flavor {
        Flavor::Dialect => match font {
            Font::DoubleStruck => &["mathbb"],
            Font::Script => &["mathcal"],
            Font::BoldScript => &["mathbfcal"],
            Font::Fraktur => &["mathfrak"],
            Font::BoldFraktur => &["mathbffrak"],
            Font::Bold => &["mathbf"],
            Font::Italic => &["mathit"],
            Font::BoldItalic => &["boldsymbol"],
            Font::Upright => &["mathrm"],
            Font::SansSerif => &["mathsf"],
            Font::SansSerifBold => &["mathsfbf"],
            Font::SansSerifItalic => &["mathsfit"],
            Font::SansSerifBoldItalic => &["mathsfbfit"],
            Font::Monospace => &["mathtt"],
            Font::Symbol => &["mathsymbol"],
            Font::Extra => &["mathextra"],
            // The four Euclid styles keep their weight and slant, the way the MathML and OMML
            // writers keep them. The face itself has no control word.
            Font::Euclid => &["mathrm"],
            Font::EuclidItalic => &["mathit"],
            Font::EuclidBold => &["mathbf"],
            Font::EuclidBoldItalic => &["boldsymbol"],
            Font::Fences
            | Font::EuclidSymbol
            | Font::EuclidSymbolItalic
            | Font::EuclidSymbolBold
            | Font::EuclidSymbolBoldItalic
            | Font::EuclidExtra
            | Font::EuclidExtraBold => &[],
            // A face this version does not know has no dialect control word.
            _ => &[],
        },
        Flavor::Standard => match font {
            Font::DoubleStruck => &["mathbb"],
            Font::Script => &["mathcal"],
            Font::BoldScript => &["boldsymbol", "mathcal"],
            Font::Fraktur => &["mathfrak"],
            Font::BoldFraktur => &["boldsymbol", "mathfrak"],
            Font::Bold => &["mathbf"],
            Font::Italic => &["mathit"],
            Font::BoldItalic => &["boldsymbol"],
            Font::Upright => &["mathrm"],
            Font::SansSerif => &["mathsf"],
            Font::SansSerifBold => &["boldsymbol", "mathsf"],
            Font::SansSerifItalic => &["mathsf"],
            Font::SansSerifBoldItalic => &["boldsymbol", "mathsf"],
            Font::Monospace => &["mathtt"],
            // The four Euclid styles keep their weight and slant through the standard macros.
            // Symbol and Extra have no standard counterpart, so their runs keep their own face.
            Font::Euclid => &["mathrm"],
            Font::EuclidItalic => &["mathit"],
            Font::EuclidBold => &["mathbf"],
            Font::EuclidBoldItalic => &["boldsymbol"],
            Font::Symbol
            | Font::Extra
            | Font::Fences
            | Font::EuclidSymbol
            | Font::EuclidSymbolItalic
            | Font::EuclidSymbolBold
            | Font::EuclidSymbolBoldItalic
            | Font::EuclidExtra
            | Font::EuclidExtraBold => &[],
            // A face this version does not know has no standard macro either.
            _ => &[],
        },
    };
    for name in names {
        if spaced {
            push_macro(out, name);
        } else {
            out.push('\\');
            out.push_str(name);
        }
        out.push('{');
    }
    names.len()
}

/// Record the table properties a LaTeX environment cannot express.
///
/// A table written as an `array` still spells its column alignment, and every matrix environment
/// keeps its delimiters and cells, so only the boundary rules, the explicit row distances and the
/// two vertical alignments are lost.
fn report_matrix_losses(matrix: &Matrix, report: &mut Report, path: &Path) {
    let mut lose = |field: &'static str, detail: &str| report.lose(path.to_string(), field, detail);
    if matrix.row_lines.iter().any(|line| *line != LineStyle::None) {
        lose(
            "Matrix.row_lines",
            "LaTeX has no partition rules between table rows",
        );
    }
    if matrix.col_lines.iter().any(|line| *line != LineStyle::None) {
        lose(
            "Matrix.col_lines",
            "LaTeX has no partition rules between table columns",
        );
    }
    if matrix.line_spacings.iter().any(Option::is_some) {
        lose(
            "Matrix.line_spacings",
            "LaTeX has no explicit baseline-to-baseline distance between rows",
        );
    }
    if matrix.stack_align != VerticalAlign::Center {
        lose(
            "Matrix.stack_align",
            "LaTeX has no alignment of the table against the surrounding line",
        );
    }
    if matrix.cell_align != VerticalAlign::Center {
        lose(
            "Matrix.cell_align",
            "LaTeX has no cell alignment within a row",
        );
    }
}

fn render_matrix(matrix: &Matrix, out: &mut String, ctx: Ctx, report: &mut Report, path: &Path) {
    report_matrix_losses(matrix, report, path);
    // A table that spells its own delimiters as a matrix environment, or as cases, draws them
    // itself. Every other kind keeps the delimiters around the environment.
    let wrapped = matrix
        .delims
        .filter(|_| !matches!(matrix.kind, MatrixKind::Matrix | MatrixKind::Cases));
    // A horizontal arrow or an unspellable custom character cannot follow `\left` or `\right`.
    // The standard flavour writes those delimiters as ordinary symbols.
    let symbol_fence = wrapped.is_some_and(|(open, close)| {
        ctx.flavor == Flavor::Standard && (needs_symbol_fence(open) || needs_symbol_fence(close))
    });
    if let Some((open, _)) = wrapped {
        if symbol_fence {
            if open != Delim::None {
                push_delim(out, &delim_open_tex(open, ctx.flavor));
            }
        } else {
            out.push_str("\\left");
            push_delim(out, &delim_open_tex(open, ctx.flavor));
        }
    }
    let (name, spec) = if matrix.kind == MatrixKind::Array {
        ("array", Some(column_spec(matrix)))
    } else {
        (environment_name(matrix, ctx.flavor), None)
    };
    out.push_str("\\begin{");
    out.push_str(name);
    out.push('}');
    if let Some(spec) = spec {
        out.push('{');
        out.push_str(&spec);
        out.push('}');
    }
    // Inside an `aligned` row a `&` spells an alignment point, the one context where
    // `Node::Align` has a parseable spelling.
    let aligned = matrix.kind == MatrixKind::Aligned;
    let cell_ctx = Ctx { aligned, ..ctx };
    let mut slot = 0;
    for (row_index, row) in matrix.rows.iter().enumerate() {
        if row_index > 0 {
            out.push_str(" \\\\ ");
        }
        for (cell_index, cell) in row.iter().enumerate() {
            if cell_index > 0 {
                out.push_str(" & ");
            }
            render(cell, out, cell_ctx, report, &path.child(slot));
            slot += 1;
        }
    }
    out.push_str("\\end{");
    out.push_str(name);
    out.push('}');
    if let Some((_, close)) = wrapped {
        if symbol_fence {
            if close != Delim::None {
                push_delim(out, &delim_close_tex(close, ctx.flavor));
            }
        } else {
            out.push_str("\\right");
            push_delim(out, &delim_close_tex(close, ctx.flavor));
        }
    }
}

fn environment_name(matrix: &Matrix, flavor: Flavor) -> &'static str {
    match matrix.kind {
        MatrixKind::Matrix => match matrix.delims {
            Some((Delim::Paren, Delim::Paren)) => "pmatrix",
            Some((Delim::Bracket, Delim::Bracket)) => "bmatrix",
            Some((Delim::Brace, Delim::Brace)) => "Bmatrix",
            Some((Delim::Abs, Delim::Abs)) => "vmatrix",
            Some((Delim::Norm, Delim::Norm)) => "Vmatrix",
            _ => "matrix",
        },
        MatrixKind::Cases => "cases",
        MatrixKind::Aligned => "aligned",
        // A standard `gathered` takes one alignment column. A pile with several cells per row
        // needs `matrix`, which accepts every `&`; nested matrices keep their own cells.
        MatrixKind::Pile
            if flavor == Flavor::Standard && matrix.rows.iter().any(|row| row.len() > 1) =>
        {
            "matrix"
        }
        MatrixKind::Pile => "gathered",
        MatrixKind::Array | MatrixKind::LongDivision => "array",
        // A table kind this version does not know is written as a plain matrix.
        _ => "matrix",
    }
}

fn column_spec(matrix: &Matrix) -> String {
    if !matrix.columns.is_empty() {
        return matrix
            .columns
            .iter()
            .map(|side| match side {
                Side::Left => 'l',
                Side::Center => 'c',
                Side::Right => 'r',
                // A relation or decimal alignment has no array column letter: `aligned` carries it
                // with its alignment points, so a plain array falls back to centred columns.
                Side::AtRelation | Side::AtDecimal => 'c',
                // An alignment this version does not know falls back to centred columns.
                _ => 'c',
            })
            .collect();
    }
    let count = matrix.col_count().max(1);
    let ch = match matrix.align {
        Side::Left => 'l',
        Side::Center => 'c',
        Side::Right => 'r',
        Side::AtRelation | Side::AtDecimal => 'c',
        // An alignment this version does not know falls back to centred columns.
        _ => 'c',
    };
    std::iter::repeat_n(ch, count).collect()
}

fn delim_open_tex(delim: Delim, flavor: Flavor) -> String {
    match delim {
        Delim::Custom(ch) => return custom_delim_tex(ch, flavor),
        Delim::Paren => "(",
        Delim::Bracket => "[",
        Delim::Brace => "\\{",
        Delim::Abs => "|",
        Delim::Norm => "\\|",
        Delim::Angle => "\\langle",
        Delim::Floor => "\\lfloor",
        Delim::Ceil => "\\lceil",
        Delim::None => ".",
        Delim::Arrow if flavor == Flavor::Standard => "\\rightarrow",
        Delim::Arrow => "→",
        Delim::DoubleBar => "\\|",
        // A delimiter this version does not know is written as an empty delimiter.
        _ => ".",
    }
    .to_owned()
}

fn delim_close_tex(delim: Delim, flavor: Flavor) -> String {
    match delim {
        Delim::Custom(ch) => return custom_delim_tex(ch, flavor),
        Delim::Paren => ")",
        Delim::Bracket => "]",
        Delim::Brace => "\\}",
        Delim::Abs => "|",
        Delim::Norm => "\\|",
        Delim::Angle => "\\rangle",
        Delim::Floor => "\\rfloor",
        Delim::Ceil => "\\rceil",
        Delim::None => ".",
        Delim::Arrow if flavor == Flavor::Standard => "\\rightarrow",
        Delim::Arrow => "→",
        Delim::DoubleBar => "\\|",
        // A delimiter this version does not know is written as an empty delimiter.
        _ => ".",
    }
    .to_owned()
}

/// Whether a fence side must be written beside the body instead of after `\left` or `\right`.
fn needs_symbol_fence(delim: Delim) -> bool {
    match delim {
        Delim::Arrow => true,
        Delim::Custom(ch) => custom_delim_spelling(ch).is_none(),
        _ => false,
    }
}

/// TeX delimiter spelling for a custom character, or `None` when the character cannot follow
/// `\left` or `\right`.
fn custom_delim_spelling(ch: char) -> Option<&'static str> {
    Some(match ch {
        '(' => "(",
        ')' => ")",
        '[' => "[",
        ']' => "]",
        '{' => "\\{",
        '}' => "\\}",
        '|' => "|",
        '‖' => "\\|",
        '⟨' => "\\langle",
        '⟩' => "\\rangle",
        '⌊' => "\\lfloor",
        '⌋' => "\\rfloor",
        '⌈' => "\\lceil",
        '⌉' => "\\rceil",
        '/' => "/",
        '\\' => "\\backslash",
        '↑' => "\\uparrow",
        '↓' => "\\downarrow",
        '↕' => "\\updownarrow",
        _ => return None,
    })
}

/// LaTeX for a custom delimiter character, preferring its macro spelling.
///
/// The standard flavor reuses the character rewrites of [`render_char`] so a delimiter never
/// writes a macro that amsmath or amssymb does not define, and escapes characters TeX reserves.
fn custom_delim_tex(ch: char, flavor: Flavor) -> String {
    if flavor == Flavor::Standard {
        if let Some(spelling) = custom_delim_spelling(ch) {
            return spelling.to_owned();
        }
        return match ch {
            '°' => "\\circ".to_owned(),
            'ο' => "o".to_owned(),
            '^' => "\\text{\\textasciicircum}".to_owned(),
            '~' => "\\text{\\textasciitilde}".to_owned(),
            _ => {
                if let Some(name) = symbols::macro_for(ch).or_else(|| symbols::big_op_macro(ch)) {
                    format!("\\{name}")
                } else {
                    let mut out = String::new();
                    push_literal_char(ch, &mut out);
                    out
                }
            }
        };
    }
    match symbols::macro_for(ch) {
        Some(name) => format!("\\{name}"),
        None => ch.to_string(),
    }
}

fn space_tex(space: Space) -> &'static str {
    match space {
        Space::Thin => "\\,",
        Space::Medium => "\\:",
        Space::Thick => "\\;",
        Space::Sixteenth => "\\ ",
        Space::Quad => "\\quad",
        Space::DoubleQuad => "\\qquad",
        Space::ZeroWidth => "\\hspace{0pt}",
        Space::OnePoint => "\\hspace{1pt}",
        Space::NegativeThin => "\\!",
        Space::NegativeMedium => "\\hspace{-0.2222em}",
        Space::NegativeThick => "\\hspace{-0.2778em}",
        // A spacing kind this version does not know writes no space.
        _ => "",
    }
}
