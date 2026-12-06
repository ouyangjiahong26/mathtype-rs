//! Geometry tests: concrete numbers and relations for every construct layout implements.

use mt_core::{
    Accent, AccentKind, ArrowKind, BigOp, Class, Delim, Fence, FenceAlign, Font, Frac, FracKind,
    LabeledArrow, Limits, LineStyle, Math, MathStyle, Matrix, MatrixKind, Node, Scripts, Side,
    Size, Space, Sqrt, StyleRef, Styled, VerticalAlign,
};
use mt_layout::{
    ApproxMetrics, Box as LBox, FontMetrics, GlyphVariant, LayoutStyle, PieceFace, Spacing,
    constants as c, layout, math_base,
};

/// A laid-out glyph, flattened out of the box tree for assertions.
#[derive(Clone, Copy, Debug)]
struct Glyph {
    ch: char,
    font: Font,
    x: f64,
    y: f64,
    size: f64,
    yscale: f64,
    xscale: f64,
    variant: u16,
}

/// A laid-out rule, flattened out of the box tree for assertions.
#[derive(Clone, Copy, Debug)]
struct Rule {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    depth: f64,
    dashed: bool,
}

fn style() -> LayoutStyle {
    LayoutStyle::display(10.0)
}

fn float(value: f64) -> f64 {
    value * 10.0
}

/// `value` percent of the test style's ten point full typesize.
fn pct(value: f64) -> f64 {
    value / 100.0 * 10.0
}

/// The factory spacing table the ten point test style lays out with.
fn spacing() -> mt_layout::Spacing {
    mt_layout::Spacing::default()
}

/// The script size at the test style's ten point full size, from MathType's 7/12 ratio.
fn script_size() -> f64 {
    7.0 / 12.0 * 10.0
}

/// The script-script size at the ten point full size, from MathType's 5/12 ratio.
fn script_script_size() -> f64 {
    5.0 / 12.0 * 10.0
}

/// The symbol size at the ten point full size, from MathType's 18/12 ratio.
fn symbol_size() -> f64 {
    18.0 / 12.0 * 10.0
}

fn lay(node: Node) -> LBox {
    layout(&Math::new(node), &ApproxMetrics, &style())
}

fn lay_with(node: Node, metrics: &dyn FontMetrics) -> LBox {
    layout(&Math::new(node), metrics, &style())
}

/// Metrics whose spacing accents sit entirely above the baseline, like the shipped math faces.
///
/// `height` and `depth` keep the clamped meaning every other caller relies on; `ink_bounds`
/// reports where the ink actually is.
struct RaisedAccents;

impl FontMetrics for RaisedAccents {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn ink_bounds(&self, ch: char, font: Font) -> (f64, f64) {
        if ch == '\u{02D9}' {
            (0.55, 0.65)
        } else {
            ApproxMetrics.ink_bounds(ch, font)
        }
    }
}

fn walk<'a>(node: &'a LBox, visit: &mut impl FnMut(&'a LBox)) {
    visit(node);
    if let LBox::HBox { items, .. } | LBox::VBox { items, .. } = node {
        for item in items {
            walk(item, visit);
        }
    }
}

fn glyphs(node: &LBox) -> Vec<Glyph> {
    let mut out = Vec::new();
    walk(node, &mut |part| {
        if let LBox::Glyph {
            ch,
            font,
            x,
            y,
            size,
            yscale,
            xscale,
            variant,
        } = part
        {
            out.push(Glyph {
                ch: *ch,
                font: *font,
                x: *x,
                y: *y,
                size: *size,
                yscale: *yscale,
                xscale: *xscale,
                variant: *variant,
            });
        }
    });
    out
}

fn glyph(node: &LBox, ch: char) -> Glyph {
    glyphs(node)
        .into_iter()
        .find(|glyph| glyph.ch == ch || math_base(glyph.ch) == Some(ch))
        .unwrap_or_else(|| panic!("no glyph {ch:?} in the box tree"))
}

fn rules(node: &LBox) -> Vec<Rule> {
    let mut out = Vec::new();
    walk(node, &mut |part| {
        if let LBox::Rule {
            x,
            y,
            width,
            height,
            depth,
            dashed,
        } = part
        {
            out.push(Rule {
                x: *x,
                y: *y,
                width: *width,
                height: *height,
                depth: *depth,
                dashed: *dashed,
            });
        }
    });
    out
}

fn kerns(node: &LBox) -> Vec<f64> {
    let mut out = Vec::new();
    walk(node, &mut |part| {
        if let LBox::Kern { width } = part {
            out.push(*width);
        }
    });
    out
}

/// A tall piece flattened out of the box tree for assertions.
#[derive(Clone, Copy, Debug)]
struct Piece {
    ch: char,
    x: f64,
    y: f64,
    size: f64,
}

fn fence_pieces(node: &LBox) -> Vec<Piece> {
    let mut out = Vec::new();
    walk(node, &mut |part| {
        if let LBox::FenceGlyph { ch, x, y, size, .. } = part {
            out.push(Piece {
                ch: *ch,
                x: *x,
                y: *y,
                size: *size,
            });
        }
    });
    out
}

/// The opening delimiter's pieces, the stack in the left half of a fence.
fn opening_pieces(node: &LBox) -> Vec<Piece> {
    let half = node.width() / 2.0;
    fence_pieces(node)
        .into_iter()
        .filter(|piece| piece.x < half)
        .collect()
}

/// A stroked polyline flattened out of the box tree for assertions.
fn strokes(node: &LBox) -> Vec<(Vec<[f64; 2]>, f64)> {
    let mut out = Vec::new();
    walk(node, &mut |part| {
        if let LBox::Stroke { points, thickness } = part {
            out.push((points.clone(), *thickness));
        }
    });
    out
}

#[track_caller]
fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

#[track_caller]
fn close_all(actual: &[f64], expected: &[f64]) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "length mismatch: {actual:?} vs {expected:?}"
    );
    for (actual, expected) in actual.iter().zip(expected) {
        close(*actual, *expected);
    }
}

/// `\frac{a}{b}`.
fn frac_of(numerator: Node, denominator: Node) -> Node {
    Node::Frac(Box::new(Frac::new(numerator, denominator)))
}

// -------------------------------------------------------------------------------------------
// Fractions
// -------------------------------------------------------------------------------------------

#[test]
fn fraction_rule_thickness_gaps_and_axis() {
    let spacing = spacing();
    let boxes = lay(frac_of(Node::variable('a'), Node::variable('b')));
    let rules = rules(&boxes);
    assert_eq!(rules.len(), 1, "a barred fraction draws exactly one rule");
    let rule = rules[0];
    assert!(!rule.dashed);
    // The arguments keep the surrounding size, so both are 5 points wide; the rule overhangs
    // them by the factory 8% of the full typesize on each side.
    close(rule.x, 0.0);
    close(rule.width, 5.0 + 2.0 * pct(spacing.fraction_bar_overhang));
    close(rule.height, pct(spacing.fraction_bar_thickness) / 2.0);
    close(rule.depth, pct(spacing.fraction_bar_thickness) / 2.0);
    close(
        rule.height + rule.depth,
        pct(spacing.fraction_bar_thickness),
    );
    // The rule sits on the math axis, which ApproxMetrics puts 0.25 em above the baseline.
    close(rule.y, -float(0.25));

    let numerator = glyph(&boxes, 'a');
    let denominator = glyph(&boxes, 'b');
    close(
        numerator.y,
        rule.y - rule.height - pct(spacing.numerator_height),
    );
    close(
        denominator.y,
        rule.y + rule.depth + pct(spacing.denominator_depth),
    );
    // Both sides are centred inside the overhanging rule.
    close(numerator.x, pct(spacing.fraction_bar_overhang));
    close(denominator.x, pct(spacing.fraction_bar_overhang));
    close(
        boxes.width(),
        5.0 + 2.0 * pct(spacing.fraction_bar_overhang),
    );
    close(
        boxes.height(),
        float(0.25)
            + pct(spacing.fraction_bar_thickness) / 2.0
            + pct(spacing.numerator_height)
            + 0.45 * 10.0,
    );
    close(
        boxes.depth(),
        -float(0.25) + pct(spacing.fraction_bar_thickness) / 2.0 + pct(spacing.denominator_depth),
    );
}

#[test]
fn a_small_fraction_uses_the_sub_fraction_bar_thickness() {
    let mut frac = Frac::new(Node::variable('a'), Node::variable('b'));
    frac.small = true;
    let mut style = style();
    style.spacing.sub_fraction_bar_thickness = 20.0;
    style.spacing.fraction_bar_thickness = 50.0;
    let boxes = layout(
        &Math::new(Node::Frac(Box::new(frac))),
        &ApproxMetrics,
        &style,
    );
    let rule = rules(&boxes).into_iter().next().expect("a rule");
    close(rule.height + rule.depth, 2.0);
}

#[test]
fn fraction_arguments_keep_the_surrounding_size() {
    let boxes = lay(frac_of(Node::variable('a'), Node::variable('b')));
    close(glyph(&boxes, 'a').size, 10.0);
    close(glyph(&boxes, 'b').size, 10.0);
    // A fraction inside a fraction stays at the surrounding size too; only scripts shrink.
    let nested = lay(frac_of(
        frac_of(Node::variable('a'), Node::variable('b')),
        Node::variable('c'),
    ));
    close(glyph(&nested, 'a').size, 10.0);
}

#[test]
fn unbarred_and_linear_fractions_keep_their_arguments() {
    let mut no_bar = Frac::new(Node::variable('a'), Node::variable('b'));
    no_bar.kind = mt_core::FracKind::NoBar;
    let boxes = lay(Node::Frac(Box::new(no_bar)));
    assert!(
        rules(&boxes).is_empty(),
        "a binomial coefficient draws no rule"
    );
    let numerator = glyph(&boxes, 'a');
    let denominator = glyph(&boxes, 'b');
    // No rule, so the two arguments keep one fraction gap on each side of the axis.
    close(
        (denominator.y - 0.45 * 10.0) - (numerator.y + 0.0),
        2.0 * pct(spacing().fraction_gap),
    );

    let mut linear = Frac::new(Node::variable('a'), Node::variable('b'));
    linear.kind = mt_core::FracKind::Linear;
    let boxes = lay(Node::Frac(Box::new(linear)));
    close(glyph(&boxes, 'a').size, 10.0);
    close(glyph(&boxes, 'a').y, 0.0);
    assert_eq!(glyph(&boxes, '/').y, 0.0);
    close(
        boxes.width(),
        5.0 + pct(spacing().fraction_gap) + 5.0 + pct(spacing().fraction_gap) + 5.0,
    );
}

/// A slash fraction, `a ⁄ b` set with a literal slash instead of a rule.
fn slash_frac_of(numerator: Node, denominator: Node) -> Node {
    let mut frac = Frac::new(numerator, denominator);
    frac.kind = mt_core::FracKind::Slash;
    Node::Frac(Box::new(frac))
}

#[test]
fn slash_fraction_places_the_slash_between_its_arguments() {
    let metrics = ApproxMetrics;
    let width = |glyph: Glyph| metrics.advance(glyph.ch, glyph.font) * glyph.size;
    let kern = pct(spacing().fraction_gap);

    // At the start of a line the fraction's origin is 0, so the slash must sit one kern after
    // the numerator and the denominator one kern after the slash.
    let boxes = lay(slash_frac_of(Node::variable('a'), Node::variable('b')));
    let (a, slash, b) = (glyph(&boxes, 'a'), glyph(&boxes, '/'), glyph(&boxes, 'b'));
    close(a.x, 0.0);
    close(slash.x, a.x + width(a) + kern);
    close(b.x, slash.x + width(slash) + kern);
    // The stacked-slash shift still applies vertically.
    close(a.y, -pct(spacing().frac_slash_shift));
    close(slash.y, 0.0);
    close(b.y, pct(spacing().frac_slash_shift));

    // Nested after a sibling: everything is offset by the fraction's origin, the slash included.
    let boxes = lay(Node::row([
        Node::variable('m'),
        slash_frac_of(Node::variable('a'), Node::variable('b')),
    ]));
    let (m, a, slash, b) = (
        glyph(&boxes, 'm'),
        glyph(&boxes, 'a'),
        glyph(&boxes, '/'),
        glyph(&boxes, 'b'),
    );
    close(m.x, 0.0);
    close(a.x, m.x + width(m));
    close(slash.x, a.x + width(a) + kern);
    close(b.x, slash.x + width(slash) + kern);
}

#[test]
fn fraction_grows_when_the_numerator_carries_limits() {
    let _metrics = ApproxMetrics;
    let plain = lay(frac_of(Node::variable('x'), Node::variable('b')));
    let limits = Limits {
        base: Node::symbol('\u{222B}', Class::Op),
        over: Some(Node::variable('b')),
        under: None,
        align: Side::Center,
    };
    let raised = lay(frac_of(Node::Limits(Box::new(limits)), Node::variable('b')));

    let growth = (raised.height() + raised.depth()) - (plain.height() + plain.depth());
    // The numerator is an integral at full size with a script-level limit above it.
    close(growth, 12.625);
    assert!(growth > 0.0);
}

#[test]
fn empty_slots_get_a_dashed_placeholder() {
    let boxes = lay(frac_of(
        Node::empty(),
        Node::row([Node::variable('a'), Node::variable('b')]),
    ));
    let rules = rules(&boxes);
    assert_eq!(rules.len(), 2, "the placeholder and the fraction rule");
    let placeholder = rules
        .iter()
        .find(|rule| rule.dashed)
        .expect("a placeholder");
    let bar = rules
        .iter()
        .find(|rule| !rule.dashed)
        .expect("a fraction rule");
    // The slot keeps the surrounding size, and so does its placeholder.
    close(placeholder.width, c::EMPTY_SLOT_WIDTH * 10.0);
    assert!(placeholder.width > 0.0);
    close(placeholder.height, c::EMPTY_SLOT_HEIGHT * 10.0);
    close(placeholder.depth, c::EMPTY_SLOT_DEPTH * 10.0);
    // The slot's bottom edge keeps the numerator height from the rule, as a real argument would.
    close(
        placeholder.y + placeholder.depth + pct(spacing().numerator_height),
        bar.y - bar.depth,
    );
    // The denominator's two glyphs are wider, so they set the content width; the rule overhangs.
    close(
        boxes.width(),
        10.0 + 2.0 * pct(spacing().fraction_bar_overhang),
    );
    close(bar.width, 10.0 + 2.0 * pct(spacing().fraction_bar_overhang));
}

// -------------------------------------------------------------------------------------------
// Scripts
// -------------------------------------------------------------------------------------------

#[test]
fn script_glyphs_use_the_script_scale() {
    let boxes = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::variable('x'),
        Some(Node::variable('i')),
        Some(Node::variable('2')),
    ))));
    close(glyph(&boxes, 'x').size, 10.0);
    close(glyph(&boxes, 'i').size, script_size());
    close(glyph(&boxes, '2').size, script_size());
    // Both scripts start the same distance after the base.
    close(glyph(&boxes, 'i').x, glyph(&boxes, '2').x);
    close(glyph(&boxes, 'i').x, 5.0 + pct(spacing().script_kern));
}

#[test]
fn a_superscript_uses_the_standard_raise() {
    let raised = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::variable('x'),
        None,
        Some(Node::variable('2')),
    ))));
    // The superscript's ink bottom sits the factory superscript height above the baseline.
    close(
        glyph(&raised, '2').y,
        -pct(spacing().superscript_height)
            - ApproxMetrics.depth('2', Font::Upright) * script_size(),
    );
    close(glyph(&raised, '2').y, -4.5);

    let lowered = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::variable('x'),
        Some(Node::variable('i')),
        None,
    ))));
    // The subscript's ink bottom sits the factory subscript depth below the baseline.
    close(glyph(&lowered, 'i').y, pct(spacing().subscript_depth));
    close(lowered.depth(), pct(spacing().subscript_depth));
    close(lowered.height(), float(0.45));
}

#[test]
fn spacing_percentages_use_the_full_typesize_at_every_level() {
    let inner = Node::Scripts(Box::new(Scripts::attach(
        Node::variable('n'),
        None,
        Some(Node::variable('m')),
    )));
    let boxes = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::variable('x'),
        None,
        Some(inner),
    ))));
    // Both superscripts take 45% of the ten point full size, not 45% of the script size the
    // inner one is set at. Neither letter has a descender, so both ink bottoms sit exactly 4.5
    // points above their own base.
    close(glyph(&boxes, 'm').y, -9.0);
}

#[test]
fn a_multi_line_limit_uses_the_limit_line_spacing() {
    let mut style = style();
    style.spacing.limit_line_spacing = 200.0;
    let math = Math::new(Node::Limits(Box::new(Limits {
        base: Node::variable('x'),
        over: Some(line_stack(
            MatrixKind::Pile,
            vec![vec![Node::variable('a')], vec![Node::variable('m')]],
        )),
        under: None,
        align: Side::Center,
    })));
    let boxes = layout(&math, &ApproxMetrics, &style);
    close(glyph(&boxes, 'm').y - glyph(&boxes, 'a').y, 20.0);
}

#[test]
fn the_character_width_widens_every_character() {
    let plain = lay(Node::row([Node::variable('a'), Node::variable('b')]));
    let mut style = style();
    style.spacing.character_width = 10.0;
    let wide = layout(
        &Math::new(Node::row([Node::variable('a'), Node::variable('b')])),
        &ApproxMetrics,
        &style,
    );
    close(wide.width(), plain.width() + 2.0);
}

#[test]
fn a_prime_sits_at_the_prime_height() {
    let boxes = lay(Node::symbol('\u{2032}', Class::Ord));
    let prime = glyph(&boxes, '\u{2032}');
    close(prime.y, -pct(spacing().prime_height));
    close(
        boxes.height(),
        pct(spacing().prime_height) + prime.size * 0.6,
    );
    close(boxes.depth(), 0.0);
}

#[test]
fn the_subsup_gap_keeps_the_scripts_apart() {
    let node = Node::Scripts(Box::new(Scripts::attach(
        Node::variable('x'),
        Some(Node::variable('i')),
        Some(Node::variable('2')),
    )));
    let plain = lay(node.clone());
    let mut style = style();
    style.spacing.subsup_gap = 500.0;
    let wide = layout(&Math::new(node), &ApproxMetrics, &style);
    assert!(
        glyph(&wide, '2').y < glyph(&plain, '2').y - 40.0,
        "a 50 point gap must raise the superscript clear of the subscript"
    );
}

#[test]
fn the_non_operator_factor_scales_the_thin_class() {
    let math = Math::new(Node::row([
        Node::variable('a'),
        Node::symbol(',', Class::Punct),
        Node::variable('b'),
    ]));
    let mut style = style();
    style.spacing.non_operator_spacing = 50.0;
    let boxes = layout(&math, &ApproxMetrics, &style);
    close_all(&kerns(&boxes), &[c::THIN_KERN * 0.5 * 10.0]);
}

#[test]
fn the_radical_width_factor_scales_the_sign() {
    let node = Node::Sqrt(Box::new(Sqrt::square(Node::variable('x'))));
    let plain = lay(node.clone());
    let mut style = style();
    style.spacing.radical_width = 200.0;
    let wide = layout(&Math::new(node), &ApproxMetrics, &style);
    let kern = pct(spacing().radical_gap_horizontal);
    close(
        glyph(&wide, 'x').x - kern,
        2.0 * (glyph(&plain, 'x').x - kern),
    );
    close(glyph(&wide, '\u{221A}').xscale, 2.0);
}

#[test]
fn second_nesting_level_uses_the_script_script_scale() {
    // `x` with a subscript, that subscript itself carrying a subscript: `{y_a}` inside `x_{...}`.
    let inner = Node::Scripts(Box::new(Scripts::attach(
        Node::variable('n'),
        Some(Node::variable('a')),
        None,
    )));
    let boxes = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::variable('x'),
        Some(inner),
        None,
    ))));
    close(glyph(&boxes, 'x').size, 10.0);
    close(glyph(&boxes, 'n').size, script_size());
    close(glyph(&boxes, 'a').size, script_script_size());
    // A fraction argument reaches the second level as well.
    let fraction = lay(frac_of(
        Node::variable('x'),
        Node::Scripts(Box::new(Scripts::attach(
            Node::variable('n'),
            Some(Node::variable('a')),
            None,
        ))),
    ));
    close(glyph(&fraction, 'a').size, script_size()); // a script inside the numerator
}

#[test]
fn a_superscript_on_a_tall_base_clears_its_top() {
    // A stretched bracket around three rows is several em tall, so the superscript cannot stay
    // centred on the base: MathType and TeX both raise it to the base's top.
    let base = fenced_body(Delim::Bracket, 3);
    let plain = lay(base.clone());
    for (sup, probe) in [
        (Node::variable('+'), '+'),
        (Node::row([Node::variable('-'), Node::variable('1')]), '-'),
    ] {
        let boxes = lay(Node::Scripts(Box::new(Scripts::attach(
            base.clone(),
            None,
            Some(sup),
        ))));
        let script = glyph(&boxes, probe);
        let bottom = script.y + ApproxMetrics.depth(probe, Font::Upright) * script.size;
        let gap = -plain.height() - bottom;
        assert!(
            gap >= -1e-9,
            "the superscript bottom {bottom} must clear the base top {}",
            -plain.height()
        );
        assert!(
            gap <= pct(spacing().minimum_gap) + 1e-9,
            "the {gap} clearance above the base top is wider than the minimum gap"
        );
    }
}

#[test]
fn a_tall_base_keeps_its_subscript_where_it_was() {
    let base = fenced_body(Delim::Bracket, 3);
    let plain = lay(base.clone());
    let boxes = lay(Node::Scripts(Box::new(Scripts::attach(
        base,
        Some(Node::variable('i')),
        Some(Node::variable('2')),
    ))));
    // A base deeper than the subscript depth carries the subscript with it.
    close(glyph(&boxes, 'i').y, plain.depth());
    // The superscript still clears the base's top with the subscript beside it.
    let two = glyph(&boxes, '2');
    let bottom = two.y + ApproxMetrics.depth('2', Font::Upright) * two.size;
    assert!(
        bottom <= -plain.height() + 1e-9,
        "the superscript bottom {bottom} must clear the base top {}",
        -plain.height()
    );
}

#[test]
fn a_superscript_on_an_ordinary_base_keeps_the_standard_raise() {
    // A parenthesis has an ordinary glyph height, so the base does not change the raise.
    let base = Node::Fence(Box::new(Fence {
        open: Delim::Paren,
        close: Delim::Paren,
        body: Node::variable('x'),
        align: FenceAlign::Contents,
    }));
    let boxes = lay(Node::Scripts(Box::new(Scripts::attach(
        base,
        None,
        Some(Node::variable('2')),
    ))));
    close(glyph(&boxes, '2').y, -pct(spacing().superscript_height));
    close(glyph(&boxes, '2').y, -4.5);
}

#[test]
fn an_accent_does_not_lift_the_superscript() {
    // A tilde over Z pushes the base box past TALL_BASE_HEIGHT. The accent is not material the
    // superscript has to clear, so it must not move the superscript.
    let plain = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::variable('Z'),
        None,
        Some(Node::variable('o')),
    ))));
    let accented = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::Accent(Box::new(Accent {
            kind: AccentKind::Tilde,
            base: Node::variable('Z'),
            under: false,
        })),
        None,
        Some(Node::variable('o')),
    ))));
    close(glyph(&accented, 'o').y, glyph(&plain, 'o').y);

    // The raise is fixed, so a shorter base with an accent of its own reaches the same height.
    let hatted = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::Accent(Box::new(Accent {
            kind: AccentKind::Hat,
            base: Node::variable('x'),
            under: false,
        })),
        None,
        Some(Node::variable('2')),
    ))));
    close(glyph(&hatted, '2').y, glyph(&plain, 'o').y);
}

#[test]
fn an_accent_inside_a_multi_item_row_does_not_lift_the_superscript() {
    // `{xy\tilde Z}^2` and `{\tilde W x}^2`: a row clears its items, and an accent anywhere in it
    // does not lift the superscript.
    let plain = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::variable('Z'),
        None,
        Some(Node::variable('2')),
    ))));
    let tilde = |ch| {
        Node::Accent(Box::new(Accent {
            kind: AccentKind::Tilde,
            base: Node::variable(ch),
            under: false,
        }))
    };
    for row in [
        Node::row([Node::variable('x'), Node::variable('y'), tilde('Z')]),
        Node::row([tilde('W'), Node::variable('x')]),
    ] {
        let grouped = lay(Node::Scripts(Box::new(Scripts::attach(
            row,
            None,
            Some(Node::variable('2')),
        ))));
        close(glyph(&grouped, '2').y, glyph(&plain, '2').y);
    }
}

/// Metrics in which the italic capital's ink overhangs its advance, like a Times italic `F`.
struct OverhangingCapital;

impl FontMetrics for OverhangingCapital {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn italic_correction(&self, ch: char, _font: Font) -> f64 {
        match math_base(ch) {
            Some('F') => 0.06,
            // A face can state a correction that would pull the superscript back; layout clamps
            // it so the script never moves left over the base.
            Some('G') => -0.04,
            _ => 0.0,
        }
    }
}

#[test]
fn a_superscript_clears_the_base_italic_correction() {
    // The superscript starts one italic correction past the base's advance; the subscript keeps
    // its place under the advance, where its own descender hangs.
    let boxes = lay_with(
        Node::Scripts(Box::new(Scripts::attach(
            Node::variable('F'),
            Some(Node::variable('j')),
            Some(Node::variable('2')),
        ))),
        &OverhangingCapital,
    );
    let advance = 0.7 * 10.0;
    let kern = pct(spacing().script_kern);
    close(glyph(&boxes, '2').x, advance + 0.06 * 10.0 + kern);
    close(glyph(&boxes, 'j').x, advance + kern);
}

#[test]
fn a_subscript_alone_keeps_the_base_advance() {
    // Without a superscript there is nothing the correction has to clear, so the width and the
    // subscript stay at the advance width.
    let plain = lay_with(Node::variable('F'), &OverhangingCapital);
    let boxes = lay_with(
        Node::Scripts(Box::new(Scripts::attach(
            Node::variable('F'),
            Some(Node::variable('j')),
            None,
        ))),
        &OverhangingCapital,
    );
    let kern = pct(spacing().script_kern);
    close(glyph(&boxes, 'j').x, 0.7 * 10.0 + kern);
    close(
        boxes.width(),
        plain.width() + kern + ApproxMetrics.advance('j', Font::Italic) * script_size(),
    );
}

#[test]
fn a_negative_correction_does_not_pull_the_superscript_back() {
    // The correction only ever opens a gap: a face that states a negative one moves nothing.
    let boxes = lay_with(
        Node::Scripts(Box::new(Scripts::attach(
            Node::variable('G'),
            None,
            Some(Node::variable('2')),
        ))),
        &OverhangingCapital,
    );
    close(
        glyph(&boxes, '2').x,
        0.7 * 10.0 + pct(spacing().script_kern),
    );
    close(
        boxes.width(),
        0.7 * 10.0
            + pct(spacing().script_kern)
            + ApproxMetrics.advance('2', Font::Upright) * script_size(),
    );
}

#[test]
fn an_italic_correction_widens_the_scripted_box() {
    // Material after the scripted element must not be pulled over the shifted superscript.
    let plain = lay_with(Node::variable('F'), &OverhangingCapital);
    let boxes = lay_with(
        Node::Scripts(Box::new(Scripts::attach(
            Node::variable('F'),
            None,
            Some(Node::variable('2')),
        ))),
        &OverhangingCapital,
    );
    close(
        boxes.width(),
        plain.width()
            + 0.06 * 10.0
            + pct(spacing().script_kern)
            + ApproxMetrics.advance('2', Font::Upright) * script_size(),
    );
}

#[test]
fn a_paren_fence_past_the_threshold_anchors_its_superscript() {
    // The rule keys off the base box's height, not off the kind of node it is. A delimiter is
    // centred on its body, so parens around a capital reach 0.85 em and cross the threshold, while
    // parens around a lowercase letter stay at 0.725 em and keep the standard raise.
    let base = Node::Fence(Box::new(Fence {
        open: Delim::Paren,
        close: Delim::Paren,
        body: Node::variable('A'),
        align: FenceAlign::Contents,
    }));
    let plain = lay(base.clone());
    close(plain.height(), 8.5);
    let boxes = lay(Node::Scripts(Box::new(Scripts::attach(
        base,
        None,
        Some(Node::variable('2')),
    ))));
    let two = glyph(&boxes, '2');
    let bottom = two.y + ApproxMetrics.depth('2', Font::Upright) * two.size;
    assert!(
        bottom <= -plain.height() + 1e-9,
        "the superscript bottom {bottom} must clear the base top {}",
        -plain.height()
    );
}

// -------------------------------------------------------------------------------------------
// Inter-atom spacing
// -------------------------------------------------------------------------------------------

#[test]
fn binary_operator_kerns() {
    let plain = lay(Node::row([Node::variable('x'), Node::variable('n')]));
    close(plain.width(), 10.0);
    assert!(kerns(&plain).is_empty(), "ordinary atoms are set solid");

    let sum = lay(Node::row([
        Node::variable('x'),
        Node::symbol('+', Class::Bin),
        Node::variable('n'),
    ]));
    close_all(
        &kerns(&sum),
        &[c::MEDIUM_KERN * 10.0, c::MEDIUM_KERN * 10.0],
    );
    // Besides the operator's own width, the pair of kerns is all that separates the two rows.
    close(
        sum.width() - plain.width() - float(0.78),
        2.0 * c::MEDIUM_KERN * 10.0,
    );

    // A leading binary operator has nothing to combine, so it is an ordinary atom.
    let leading = lay(Node::row([
        Node::symbol('+', Class::Bin),
        Node::variable('x'),
    ]));
    assert!(
        kerns(&leading).is_empty(),
        "no spacing after a leading binary operator"
    );
    close(leading.width(), float(0.78) + 5.0);

    // Relations get the thick space, large operators the thin one.
    let relation = lay(Node::row([
        Node::variable('x'),
        Node::symbol('=', Class::Rel),
        Node::variable('n'),
    ]));
    close_all(
        &kerns(&relation),
        &[c::THICK_KERN * 10.0, c::THICK_KERN * 10.0],
    );
    let operator = lay(Node::row([
        Node::variable('x'),
        Node::symbol('\u{2211}', Class::Op),
    ]));
    close_all(&kerns(&operator), &[c::THIN_KERN * 10.0]);

    // A punctuation mark takes a thin space after it and none before.
    let punctuation = lay(Node::row([
        Node::variable('x'),
        Node::symbol(',', Class::Punct),
        Node::variable('n'),
    ]));
    close_all(&kerns(&punctuation), &[c::THIN_KERN * 10.0]);
    let inner = lay(Node::row([
        frac_of(Node::variable('a'), Node::variable('b')),
        Node::variable('n'),
    ]));
    close_all(&kerns(&inner), &[c::THIN_KERN * 10.0]);
}

#[test]
fn punctuation_hugs_the_atom_on_its_left() {
    // A punctuation mark starts at the previous atom's edge and takes a thin space after itself.
    let built = lay(Node::row([
        Node::variable('a'),
        Node::symbol(';', Class::Punct),
        Node::variable('b'),
        Node::symbol(',', Class::Punct),
        Node::variable('c'),
    ]));
    close_all(&kerns(&built), &[c::THIN_KERN * 10.0, c::THIN_KERN * 10.0]);
    let a = glyph(&built, 'a');
    let b = glyph(&built, 'b');
    let semicolon = glyph(&built, ';');
    let comma = glyph(&built, ',');
    close(semicolon.x - a.x, 5.0);
    close(comma.x - b.x, 5.0);

    // The reported formula, parsed and set as the preview does.
    let parsed = layout(
        &mt_tex::parse("a;b, c").expect("the reported formula parses"),
        &ApproxMetrics,
        &style(),
    );
    close_all(&kerns(&parsed), &[c::THIN_KERN * 10.0, c::THIN_KERN * 10.0]);
}

#[test]
fn punctuation_after_inner_and_close_atoms() {
    // A punctuation mark takes a thin space after an inner atom and none after a close atom.
    // Fractions, tables and fenced groups are inner atoms.
    let inner = layout(
        &mt_tex::parse(r"\frac{a}{b},").expect("the formula parses"),
        &ApproxMetrics,
        &style(),
    );
    close_all(&kerns(&inner), &[c::THIN_KERN * 10.0]);
    let fenced = layout(
        &mt_tex::parse(r"\left(a\right),").expect("the formula parses"),
        &ApproxMetrics,
        &style(),
    );
    close_all(&kerns(&fenced), &[c::THIN_KERN * 10.0]);

    let close_atom = layout(
        &mt_tex::parse("(a),").expect("the formula parses"),
        &ApproxMetrics,
        &style(),
    );
    // The pair keeps its two inside spaces, and the comma still hugs the closing delimiter.
    close_all(
        &kerns(&close_atom),
        &[
            pct(spacing().horizontal_fence_gap),
            pct(spacing().horizontal_fence_gap),
        ],
    );
    let paren = glyph(&close_atom, ')');
    let comma = glyph(&close_atom, ',');
    close(comma.x, paren.x + float(0.389));
}

#[test]
fn adjacent_relations_are_set_solid() {
    // The TeXbook gives relations no space when another relation follows, which is what keeps a
    // colon and an equals sign together as the colon-equals relation MathType has no glyph for.
    let pair = lay(Node::row([
        Node::symbol(':', Class::Rel),
        Node::symbol('=', Class::Rel),
    ]));
    assert!(
        kerns(&pair).is_empty(),
        "relations next to each other take no kern"
    );
}

#[test]
fn a_trailing_binary_operator_is_an_ordinary_atom() {
    let boxes = lay(Node::row([
        Node::variable('x'),
        Node::symbol('+', Class::Bin),
    ]));
    assert!(kerns(&boxes).is_empty());
    close(boxes.width(), 5.0 + float(0.78));
}

#[test]
fn explicit_spaces_add_to_the_automatic_kerns() {
    let automatic = lay(Node::row([
        Node::variable('x'),
        Node::symbol('+', Class::Bin),
        Node::variable('n'),
    ]));
    let explicit = lay(Node::row([
        Node::variable('x'),
        Node::Space(Space::Medium),
        Node::symbol('+', Class::Bin),
        Node::Space(Space::Medium),
        Node::variable('n'),
    ]));
    close(
        explicit.width() - automatic.width(),
        2.0 * c::MEDIUM_KERN * 10.0,
    );

    let quad = lay(Node::Space(Space::Quad));
    close(quad.width(), 10.0);
    let thin = lay(Node::Space(Space::Thin));
    close(thin.width(), c::THIN_KERN * 10.0);
    let back = lay(Node::row([
        Node::variable('x'),
        Node::Space(Space::NegativeThin),
        Node::variable('x'),
    ]));
    close(back.width(), 10.0 - c::THIN_KERN * 10.0);
    close(back.height(), float(0.45));
}

#[test]
fn the_zero_width_space_takes_no_room_and_the_point_space_takes_one_point() {
    let zero = lay(Node::Space(Space::ZeroWidth));
    close(zero.width(), 0.0);
    // At the ten point setting one point is a tenth of an em, which is one unit here.
    let point = lay(Node::Space(Space::OnePoint));
    close(point.width(), 1.0);
    // The width is a point whatever the setting size, so a smaller size still takes one unit.
    let smaller = layout(
        &Math::new(Node::Space(Space::OnePoint)),
        &ApproxMetrics,
        &LayoutStyle::display(5.0),
    );
    close(smaller.width(), 1.0);
    // Around text the zero-width space leaves the width the letters take on their own.
    let letters = lay(Node::row([Node::variable('x'), Node::variable('y')]));
    let spaced = lay(Node::row([
        Node::variable('x'),
        Node::Space(Space::ZeroWidth),
        Node::variable('y'),
    ]));
    close(spaced.width(), letters.width());
}

// -------------------------------------------------------------------------------------------
// CJK/Latin spacing
// -------------------------------------------------------------------------------------------

/// Number of 1/4 em CJK kerns in `boxes`, leaving operator and script kerns out of the count.
fn quarter_em_kerns(boxes: &LBox) -> usize {
    kerns(boxes)
        .iter()
        .filter(|kern| (**kern - pct(spacing().cjk_latin_kern)).abs() < 1e-9)
        .count()
}

/// A CJK character laid out as literal text, as `\text{}` and a saved stream present it.
fn cjk(text: &str) -> Node {
    Node::text(text)
}

#[test]
fn chinese_and_latin_get_a_quarter_em_between_them() {
    // A Chinese character next to a Latin letter, a digit or an ordinary math variable gets the
    // 1/4 em CJK kern, on top of both glyph advances. The formula (21) boundaries are `b`|`为`,
    // `为`|`π` and `π_i`|`中`; a digit stands in for any Latin or numeric neighbour.
    for (left, right) in [
        (Node::variable('b'), cjk("为")),
        (cjk("为"), Node::variable('\u{03C0}')),
        (Node::char_with('1', Class::Ord, Font::Upright), cjk("中")),
        (cjk("中"), Node::variable('x')),
    ] {
        let boxes = lay(Node::row([left, right]));
        close_all(&kerns(&boxes), &[pct(spacing().cjk_latin_kern)]);
        close(boxes.width(), 5.0 + pct(spacing().cjk_latin_kern) + 5.0);
    }
}

#[test]
fn chinese_beside_an_operator_keeps_the_class_spacing() {
    // `为 + b`: the operator already carries its medium kerns, so the CJK kern must not stack.
    let boxes = lay(Node::row([
        cjk("为"),
        Node::symbol('+', Class::Bin),
        Node::variable('b'),
    ]));
    close_all(
        &kerns(&boxes),
        &[c::MEDIUM_KERN * 10.0, c::MEDIUM_KERN * 10.0],
    );
    assert_eq!(quarter_em_kerns(&boxes), 0);
}

#[test]
fn chinese_between_chinese_gets_no_extra_space() {
    let atoms = lay(Node::row([cjk("中"), cjk("的")]));
    assert!(
        kerns(&atoms).is_empty(),
        "Chinese keeps its face's own side bearing"
    );
    close(atoms.width(), 10.0);

    let run = lay(cjk("中的"));
    assert!(kerns(&run).is_empty(), "a run of Chinese is set solid");
    close(run.width(), 10.0);
}

#[test]
fn cjk_spacing_is_the_same_inside_and_outside_text_runs() {
    // Inside a text run, a Latin letter or digit next to Chinese gets the same kern.
    for run in ["为a", "a为", "为1", "1为"] {
        let boxes = lay(cjk(run));
        close_all(&kerns(&boxes), &[pct(spacing().cjk_latin_kern)]);
    }
    // A text atom next to a math variable gets the same kern as the run's own boundary.
    let row = lay(Node::row([cjk("为"), Node::variable('x')]));
    close_all(&kerns(&row), &[pct(spacing().cjk_latin_kern)]);
}

#[test]
fn cjk_spacing_follows_the_script_edge() {
    let script = Node::Scripts(Box::new(Scripts::attach(
        Node::variable('\u{03C0}'),
        Some(Node::variable('i')),
        None,
    )));
    // `为 π_i` kerns against the base's left edge, `π_i 中` against the subscript's right edge.
    let left = lay(Node::row([cjk("为"), script.clone()]));
    assert_eq!(quarter_em_kerns(&left), 1);
    let right = lay(Node::row([script, cjk("中")]));
    assert_eq!(quarter_em_kerns(&right), 1);
}

#[test]
fn the_chinese_in_formula_21_is_separated_from_the_math() {
    let script = Node::Scripts(Box::new(Scripts::attach(
        Node::variable('\u{03C0}'),
        Some(Node::variable('i')),
        None,
    )));
    let boxes = lay(Node::row([
        Node::variable('b'),
        cjk("为"),
        script,
        cjk("中的相邻事件"),
    ]));
    assert_eq!(
        quarter_em_kerns(&boxes),
        3,
        "b|为, 为|π_i and π_i|中 each get one kern"
    );
}

#[test]
fn formula_21_end_to_end_separates_chinese_from_the_math() {
    // The issue's formula, parsed and laid out as the preview would: at 12 pt the CJK kern is
    // 3 pt, and no other kern of the classic table is that wide, so the three boundaries `b`|`为`,
    // `为`|`π_i` and `π_i`|`中` appear as exactly three 3 pt kerns.
    let math =
        mt_tex::parse(r"W_{ab}=\sum_i w_i \mathbf{1}\{a\to b\text{为}\pi_i\text{中的相邻事件}\}")
            .expect("formula 21 parses");
    let boxes = layout(&math, &ApproxMetrics, &LayoutStyle::display(12.0));
    let wide = kerns(&boxes)
        .iter()
        .filter(|kern| (**kern - pct(spacing().cjk_latin_kern) * 1.2).abs() < 1e-9)
        .count();
    assert_eq!(wide, 3);
}

#[test]
fn the_cjk_kern_scales_with_the_style_spacing() {
    let mut style = LayoutStyle::display(10.0);
    style.spacing.cjk_latin_kern = 30.0;
    let boxes = layout(
        &Math::new(Node::row([Node::variable('b'), cjk("为")])),
        &ApproxMetrics,
        &style,
    );
    close_all(&kerns(&boxes), &[3.0]);
}

#[test]
fn a_western_formula_is_unaffected_by_the_cjk_rule() {
    let boxes = lay(Node::row([
        Node::variable('a'),
        Node::symbol('+', Class::Bin),
        Node::variable('b'),
        Node::symbol('=', Class::Rel),
        Node::variable('c'),
    ]));
    close_all(
        &kerns(&boxes),
        &[
            c::MEDIUM_KERN * 10.0,
            c::MEDIUM_KERN * 10.0,
            c::THICK_KERN * 10.0,
            c::THICK_KERN * 10.0,
        ],
    );
    assert_eq!(quarter_em_kerns(&boxes), 0);
}

#[test]
fn styled_edges_keep_their_own_classes() {
    let styled = |body: Node, class: Option<Class>| {
        let mut styled = Styled::new(body).with_font(Font::Bold);
        styled.class = class;
        Node::Styled(Box::new(styled))
    };
    // `\mathbf{a)}`: the right edge is `)`, a Close atom, so no CJK gap follows it, just as `a)`
    // without the style gets none.
    let closing = styled(
        Node::row([Node::variable('a'), Node::symbol(')', Class::Close)]),
        None,
    );
    assert_eq!(quarter_em_kerns(&lay(Node::row([closing, cjk("为")]))), 0);

    // `\mathbf{(a}`: the right edge is `a`, an ordinary atom, so the CJK gap follows it.
    let opening = styled(
        Node::row([Node::symbol('(', Class::Open), Node::variable('a')]),
        None,
    );
    assert_eq!(quarter_em_kerns(&lay(Node::row([opening, cjk("为")]))), 1);

    // An explicit class override applies to both edges.
    let overridden = styled(
        Node::row([Node::variable('a'), Node::symbol(')', Class::Close)]),
        Some(Class::Ord),
    );
    assert_eq!(
        quarter_em_kerns(&lay(Node::row([overridden, cjk("为")]))),
        1
    );
}

#[test]
fn a_typed_parenthesis_keeps_a_space_from_the_material_inside() {
    // MathType's preview of `(x)` leaves a gap between the delimiter and the letter, so the
    // material starts that gap after the opening glyph's advance and the closing glyph follows
    // the material by the same amount.
    let laid = lay(Node::row([
        Node::symbol('(', Class::Open),
        Node::variable('x'),
        Node::symbol(')', Class::Close),
    ]));
    let open = glyph(&laid, '(');
    let x = glyph(&laid, 'x');
    let close_glyph = glyph(&laid, ')');
    let inside = pct(spacing().horizontal_fence_gap);
    close(x.x, open.x + float(0.389) + inside);
    close(close_glyph.x, x.x + float(0.5) + inside);
}

#[test]
fn a_typed_delimiter_inside_a_script_keeps_the_full_size_gap() {
    let boxes = lay(Node::Scripts(Box::new(Scripts::attach(
        Node::variable('x'),
        None,
        Some(Node::row([
            Node::symbol('(', Class::Open),
            Node::variable('a'),
            Node::symbol(')', Class::Close),
        ])),
    ))));
    let open = glyph(&boxes, '(');
    let inner = glyph(&boxes, 'a');
    close(
        inner.x - open.x,
        ApproxMetrics.advance('(', Font::Upright) * script_size()
            + pct(spacing().horizontal_fence_gap),
    );
}

#[test]
fn a_typed_parenthesis_keeps_its_outside_bearing() {
    // The space goes inside the pair: a letter before `(` and after `)` still meets the
    // delimiter at the face's own advance.
    let opened = lay(Node::row([
        Node::variable('f'),
        Node::symbol('(', Class::Open),
        Node::variable('x'),
    ]));
    let f = glyph(&opened, 'f');
    close(glyph(&opened, '(').x, f.x + float(0.5));

    let closed = lay(Node::row([
        Node::variable('x'),
        Node::symbol(')', Class::Close),
        Node::variable('f'),
    ]));
    let close_glyph = glyph(&closed, ')');
    let f = glyph(&closed, 'f');
    close(f.x, close_glyph.x + float(0.389));
}

#[test]
fn a_fence_edge_takes_no_cjk_gap() {
    let fence = |open, close| {
        Node::Fence(Box::new(Fence {
            open,
            close,
            body: Node::variable('a'),
            align: FenceAlign::Contents,
        }))
    };
    // `( a )为` and `为( a )`: a delimiter is not an ordinary atom, so no CJK gap follows it.
    assert_eq!(
        quarter_em_kerns(&lay(Node::row([
            fence(Delim::Paren, Delim::Paren),
            cjk("为")
        ]))),
        0
    );
    assert_eq!(
        quarter_em_kerns(&lay(Node::row([
            cjk("为"),
            fence(Delim::Paren, Delim::Paren)
        ]))),
        0
    );

    // A missing delimiter drops both end points, so the fence takes no gap on either side.
    assert_eq!(
        quarter_em_kerns(&lay(Node::row([
            fence(Delim::None, Delim::Paren),
            cjk("为")
        ]))),
        0
    );
    assert_eq!(
        quarter_em_kerns(&lay(Node::row([
            cjk("为"),
            fence(Delim::None, Delim::Paren)
        ]))),
        0
    );
    assert_eq!(
        quarter_em_kerns(&lay(Node::row([
            fence(Delim::Paren, Delim::None),
            cjk("为")
        ]))),
        0
    );
}

// -------------------------------------------------------------------------------------------
// Delimiters
// -------------------------------------------------------------------------------------------

#[test]
fn fences_stretch_and_kern_towards_the_body() {
    let fenced = lay(Node::Fence(Box::new(Fence {
        open: Delim::Paren,
        close: Delim::Paren,
        body: Node::variable('x'),
        align: FenceAlign::Contents,
    })));
    assert_eq!(glyphs(&fenced).len(), 3);
    let open = glyph(&fenced, '(');
    let body = glyph(&fenced, 'x');
    let closing = glyph(&fenced, ')');
    close(open.x, 0.0);
    close(body.x, float(0.389) - pct(spacing().fence_kern));
    close(closing.x, body.x + 5.0 - pct(spacing().fence_kern));
    close(
        fenced.width(),
        2.0 * float(0.389) + 5.0 - 2.0 * pct(spacing().fence_kern),
    );
    // The delimiter is centred on the body, so it overhangs it on both sides.
    close(open.y, 0.25);
    close(fenced.height(), 7.25);
    close(fenced.depth(), 2.75);
}

#[test]
fn delimiters_absent_from_the_model_take_no_space() {
    let plain = lay(Node::Fence(Box::new(Fence {
        open: Delim::None,
        close: Delim::None,
        body: Node::variable('x'),
        align: FenceAlign::Contents,
    })));
    close(plain.width(), 5.0);
    assert_eq!(glyphs(&plain).len(), 1);

    let one_sided = lay(Node::Fence(Box::new(Fence {
        open: Delim::Brace,
        close: Delim::None,
        body: Node::variable('x'),
        align: FenceAlign::Contents,
    })));
    close(
        one_sided.width(),
        float(0.5) - pct(spacing().fence_kern) + 5.0,
    );
    close(glyph(&one_sided, '{').x, 0.0);
    close(
        glyph(&one_sided, 'x').x,
        float(0.5) - pct(spacing().fence_kern),
    );
}

#[test]
fn delimiters_grow_by_stretching_without_enlarging_the_font() {
    let mut stretches = Vec::new();
    for rows in 1..=4 {
        let mut matrix = Matrix::empty(rows, 1);
        for row in &mut matrix.rows {
            row[0] = Node::variable('a');
        }
        let fenced = lay(Node::Fence(Box::new(Fence {
            open: Delim::Bracket,
            close: Delim::Bracket,
            body: Node::Matrix(Box::new(matrix)),
            align: FenceAlign::Contents,
        })));
        let delimiter = glyph(&fenced, '[');
        // The font size never grows, so the stroke keeps its weight however tall the body is.
        close(delimiter.size, 10.0);
        assert_eq!(delimiter.variant, 0);
        stretches.push(delimiter.yscale);
    }
    close(stretches[0], 1.0);
    assert!(
        stretches[3] > stretches[0],
        "the tallest body stretches the delimiter: {stretches:?}"
    );
}

/// A face with two vertical size variants for parentheses, both taller and wider than the base.
struct GrowingDelimiters;

impl FontMetrics for GrowingDelimiters {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn variant_count(&self, ch: char, _font: Font) -> u16 {
        if ch == '(' { 2 } else { 0 }
    }

    fn variant(&self, ch: char, _font: Font, level: u16) -> Option<GlyphVariant> {
        if ch != '(' {
            return None;
        }
        Some(match level {
            1 => GlyphVariant::new(0.5, 1.2, 0.4, 0.0),
            2 => GlyphVariant::new(0.6, 2.0, 0.5, 0.0),
            _ => return None,
        })
    }
}

#[test]
fn a_growing_delimiter_uses_the_first_variant_that_covers_the_body() {
    let fenced = |rows: usize, cell: char| {
        let mut matrix = Matrix::empty(rows, 1);
        for row in &mut matrix.rows {
            row[0] = Node::variable(cell);
        }
        lay_with(
            Node::Fence(Box::new(Fence {
                open: Delim::Paren,
                close: Delim::Paren,
                body: Node::Matrix(Box::new(matrix)),
                align: FenceAlign::Contents,
            })),
            &GrowingDelimiters,
        )
    };

    // Two dot rows stay taller than the base glyph and inside the first prepared variant.
    let two_short_rows = glyph(&fenced(2, '.'), '(');
    close(two_short_rows.size, 10.0);
    // The fence overhang puts the two-row body past the first prepared variant.
    assert_eq!(two_short_rows.variant, 2);
    close(two_short_rows.yscale, 1.0);

    let six_rows = glyph(&fenced(6, 'a'), '(');
    close(six_rows.size, 10.0);
    assert_eq!(six_rows.variant, 2);
    assert!(
        six_rows.yscale > 1.0,
        "the tallest variant is stretched when it is still too short"
    );
}

// -------------------------------------------------------------------------------------------
// Delimiters assembled from the Symbol face
// -------------------------------------------------------------------------------------------

/// Metrics that carry the tall pieces, with the measurements of the faces themselves in em.
///
/// The Symbol face supplies the tall delimiter glyphs: `U+F0E6`/`F0E7`/`F0E8` the left
/// parenthesis hook, extension segment and foot, `U+F0F6`/`F0F7`/`F0F8` the right parenthesis,
/// `U+F0E9`/`F0EA`/`F0EB` and `U+F0F9`/`F0FA`/`F0FB` the brackets, and `U+F0EC`/`F0EF`/`F0ED`/
/// `F0EE` plus `U+F0FC`/`F0EF`/`F0FD`/`F0FE` the braces. The Fences face supplies the bar and the
/// floor and ceiling corners. The Symbol face also supplies the radical at its legacy position
/// `D6`, named `U+F0D6`: one whole glyph rather than a piece of a stack. The insets are the
/// standard Symbol face's, which places the right-hand pieces and the left brace's hook and
/// segment on their stem instead of where their outlines start. The ink left edges are the side
/// bearings the same face declares, which a left delimiter keeps on the base glyph's bearing.
struct Pieces;

impl FontMetrics for Pieces {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn ink_left(&self, ch: char, _font: Font) -> Option<f64> {
        Some(match ch {
            '(' => 0.041,
            '[' => 0.082,
            '{' => 0.103,
            '|' => 0.079,
            _ => return None,
        })
    }

    fn fence_piece(&self, face: PieceFace, ch: char) -> Option<GlyphVariant> {
        let (advance, height, depth, inset, ink_left, top_left) = match (face, ch) {
            (PieceFace::Symbol, '\u{F0E6}' | '\u{F0E7}' | '\u{F0E8}') => {
                (0.384, 0.926, 0.081, 0.0, 0.041, None)
            }
            (PieceFace::Symbol, '\u{F0F6}' | '\u{F0F7}' | '\u{F0F8}') => {
                (0.384, 0.926, 0.081, -0.107, -0.053, None)
            }
            (PieceFace::Symbol, '\u{F0E9}' | '\u{F0EA}' | '\u{F0EB}') => {
                (0.384, 0.926, 0.081, 0.0, 0.0, None)
            }
            (PieceFace::Symbol, '\u{F0F9}' | '\u{F0FB}') => (0.384, 0.926, 0.081, 0.0, 0.017, None),
            (PieceFace::Symbol, '\u{F0FA}') => (0.384, 0.926, 0.081, 0.313, 0.313, None),
            (PieceFace::Symbol, '\u{F0EC}') => (0.494, 0.926, 0.082, 0.205, 0.205, None),
            (PieceFace::Symbol, '\u{F0EF}') => (0.494, 0.926, 0.082, 0.205, 0.205, None),
            (PieceFace::Symbol, '\u{F0ED}' | '\u{F0EE}') => (0.494, 0.926, 0.082, 0.0, 0.014, None),
            (PieceFace::Symbol, '\u{F0FC}' | '\u{F0FD}' | '\u{F0FE}') => {
                (0.494, 0.926, 0.082, 0.0, 0.014, None)
            }
            (PieceFace::Fences, 'L' | 'M' | 'N' | 'O' | 'P' | 'Q') => {
                (0.192, 0.463, 0.040, 0.0, 0.0, None)
            }
            (PieceFace::Fences, '|') => (0.247, 0.468, 0.040, 0.0, 0.0, None),
            // The Symbol face's radical, a whole glyph: U+F0D6 is its legacy position D6.
            (PieceFace::Symbol, '\u{F0D6}') => (0.549, 0.913, 0.038, 0.0, 0.041, Some(0.472)),
            _ => return None,
        };
        let variant = GlyphVariant::new(advance, height, depth, ink_left).with_inset(inset);
        Some(match top_left {
            Some(top_left) => variant.with_top_left(top_left),
            None => variant,
        })
    }
}

/// The same tall pieces, from a face that does not report its horizontal bearing.
struct BearinglessPieces;

impl FontMetrics for BearinglessPieces {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn fence_piece(&self, face: PieceFace, ch: char) -> Option<GlyphVariant> {
        Pieces.fence_piece(face, ch)
    }
}

/// A Symbol face that carries the extension segment and none of the hooks.
struct SegmentOnlySymbol;

impl FontMetrics for SegmentOnlySymbol {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn fence_piece(&self, face: PieceFace, ch: char) -> Option<GlyphVariant> {
        if face != PieceFace::Symbol {
            return None;
        }
        (ch == '\u{F0EF}')
            .then_some(GlyphVariant::new(0.494, 0.926, 0.082, 0.205).with_inset(0.205))
    }
}

/// A one-column table of `rows` variables, the material each delimiter test encloses.
fn table_body(rows: usize) -> Node {
    let mut matrix = Matrix::empty(rows, 1);
    for row in &mut matrix.rows {
        row[0] = Node::variable('a');
    }
    Node::Matrix(Box::new(matrix))
}

fn fenced_body(delim: Delim, rows: usize) -> Node {
    Node::Fence(Box::new(Fence {
        open: delim,
        close: delim,
        body: table_body(rows),
        align: FenceAlign::Contents,
    }))
}

#[test]
fn fence_alignment_places_the_fence_and_contents_three_ways() {
    // Four rows are tall enough to need brace pieces, and the table's ink centre sits away from
    // the math axis, so the three alignments land in visibly different places.
    let body = table_body(4);
    let laid_body = lay_with(body.clone(), &Pieces);
    let axis = FontMetrics::axis_height(&Pieces) * 10.0;
    let build = |align| {
        lay_with(
            Node::Fence(Box::new(Fence {
                open: Delim::Brace,
                close: Delim::Brace,
                body: body.clone(),
                align,
            })),
            &Pieces,
        )
    };
    let on_axis = build(FenceAlign::Axis);
    let on_contents = build(FenceAlign::Contents);
    let centred = build(FenceAlign::Centered);
    let ink = |laid: &LBox| stack_ink(&opening_pieces(laid), &Pieces, PieceFace::Symbol);
    let (axis_top, axis_bottom) = ink(&on_axis);
    let (contents_top, contents_bottom) = ink(&on_contents);
    let (centred_top, centred_bottom) = ink(&centred);

    // Axis: the contents stay on the baseline and the fence is centred on the math axis.
    close(glyph(&on_axis, 'a').y, glyph(&on_contents, 'a').y);
    close((axis_top + axis_bottom) / 2.0, -axis);
    close(axis_top + axis_bottom, -2.0 * axis);
    // The fence grows symmetrically until both the height above the axis and the depth below it
    // fit inside.
    let half = (laid_body.height() - axis).max(laid_body.depth() + axis);
    close(
        axis_bottom - axis_top,
        2.0 * half + 2.0 * pct(spacing().fence_overhang),
    );

    // Contents: the contents stay on the baseline and the fence hugs them.
    close(glyph(&on_contents, 'a').y, glyph(&on_axis, 'a').y);
    close(
        (contents_top + contents_bottom) / 2.0,
        (laid_body.depth() - laid_body.height()) / 2.0,
    );
    close(
        contents_bottom - contents_top,
        laid_body.height() + laid_body.depth() + 2.0 * pct(spacing().fence_overhang),
    );
    assert!(
        (axis_top - contents_top).abs() > 1e-9,
        "the fence sits differently when centred on the axis"
    );

    // Centered: the contents move until their centre meets the math axis, and the fence follows
    // them.
    let body_y = (laid_body.height() - laid_body.depth()) / 2.0 - axis;
    close(glyph(&centred, 'a').y - glyph(&on_contents, 'a').y, body_y);
    close((centred_top + centred_bottom) / 2.0, -axis);
    close(
        centred_bottom - centred_top,
        laid_body.height() + laid_body.depth() + 2.0 * pct(spacing().fence_overhang),
    );
    close(glyph(&centred, 'a').y - glyph(&on_contents, 'a').y, body_y);
}

#[test]
fn a_tall_delimiter_is_assembled_from_symbol_pieces() {
    let laid = lay_with(fenced_body(Delim::Paren, 6), &Pieces);
    // The opening delimiter is drawn at the left edge; the closing one mirrors it further right.
    let pieces: Vec<Piece> = fence_pieces(&laid)
        .into_iter()
        .filter(|piece| piece.x == 0.0)
        .collect();
    assert!(
        pieces.len() >= 3,
        "a top hook, extension segments and a foot: {pieces:?}"
    );
    assert_eq!(pieces[0].ch, '\u{F0E6}');
    assert_eq!(pieces.last().unwrap().ch, '\u{F0E8}');
    assert!(
        pieces[1..pieces.len() - 1]
            .iter()
            .all(|piece| piece.ch == '\u{F0E7}'),
        "only the extension segment repeats: {pieces:?}"
    );
    for piece in &pieces {
        close(piece.size, 10.0);
    }
    // The joints stay closed: a piece sits at most one extension segment below the previous one,
    // and the whole stack is fitted to the material it covers.
    let step = (0.926 + 0.081) * 10.0 - 0.01;
    for pair in pieces.windows(2) {
        let offset = pair[1].y - pair[0].y;
        assert!(
            offset > 0.0 && offset <= step + 1e-6,
            "expected at most {step}, got {offset}"
        );
    }
    let body = lay_with(table_body(6), &Pieces);
    let centre = (body.depth() - body.height()) / 2.0;
    let top = pieces[0].y - 0.926 * 10.0;
    let bottom = pieces.last().unwrap().y + 0.081 * 10.0;
    close(
        bottom - top,
        body.height() + body.depth() + 2.0 * pct(spacing().fence_overhang),
    );
    close((top + bottom) / 2.0, centre);
    close(laid.height(), -top);
    close(laid.depth(), bottom);
}

#[test]
fn a_delimiter_that_fits_its_base_glyph_keeps_the_glyph() {
    let laid = lay_with(fenced_body(Delim::Paren, 1), &Pieces);
    assert!(fence_pieces(&laid).is_empty());
    let open = glyph(&laid, '(');
    close(open.size, 10.0);
    close(open.yscale, 1.0);
}

#[test]
fn a_missing_fence_face_stretches_the_base_glyph() {
    let laid = lay_with(fenced_body(Delim::Bracket, 3), &ApproxMetrics);
    assert!(fence_pieces(&laid).is_empty());
    let open = glyph(&laid, '[');
    close(open.size, 10.0);
    assert!(
        open.yscale > 1.0,
        "without the face the base glyph is stretched: {}",
        open.yscale
    );
}

#[test]
fn a_negative_space_eats_the_gap_but_not_the_fences_left_bearing() {
    // The issue's source: after the exponent there is no inter-atom space to eat, so the negative
    // thin space must not carry the opening bracket into the parenthesis.
    let math = mt_tex::parse(r"e^{-z_0(t)}\!\left[\frac{a}{b}\right]").expect("the source parses");
    let laid = layout(&math, &Pieces, &style());
    let paren = glyph(&laid, ')');
    let previous_end = paren.x + Pieces.advance(')', Font::Upright) * paren.size;
    let left = fence_pieces(&laid)
        .iter()
        .map(|piece| piece.x)
        .fold(f64::INFINITY, f64::min);
    assert!(
        left > previous_end,
        "the opening bracket starts at {left}, the previous atom ends at {previous_end}"
    );
}

#[test]
fn a_negative_space_before_an_open_character_keeps_its_cell() {
    let laid = lay(Node::row([
        Node::variable('x'),
        Node::Space(Space::NegativeThin),
        Node::symbol('(', Class::Open),
        Node::variable('y'),
    ]));
    let variable = glyph(&laid, 'x');
    close(glyph(&laid, '(').x, variable.x + 5.0);
}

#[test]
fn a_negative_space_before_a_wrapped_fence_keeps_its_left_bearing() {
    // `\mathbf{\left[\frac{a}{b}\right]}` arrives as a styled body, and a grouped construct as a
    // row. The clamp has to reach the opening delimiter through either wrapper.
    let styled = Node::Styled(Box::new(
        Styled::new(fenced_body(Delim::Bracket, 6)).with_font(Font::Bold),
    ));
    let row = Node::Row(vec![fenced_body(Delim::Bracket, 6), Node::variable('y')]);
    for wrapped in [styled, row] {
        let laid = lay_with(
            Node::row([
                Node::variable('x'),
                Node::Space(Space::NegativeThin),
                wrapped,
            ]),
            &Pieces,
        );
        let variable = glyph(&laid, 'x');
        let left = fence_pieces(&laid)
            .iter()
            .map(|piece| piece.x)
            .fold(f64::INFINITY, f64::min);
        close(left, variable.x + 5.0 + 0.082 * 10.0);
    }
}

#[test]
fn a_negative_space_before_a_default_fenced_matrix_keeps_its_cell() {
    let mut cases = Matrix::empty(1, 1);
    cases.kind = MatrixKind::Cases;
    cases.rows[0][0] = Node::variable('a');
    let laid = lay(Node::row([
        Node::variable('x'),
        Node::Space(Space::NegativeThin),
        Node::Matrix(Box::new(cases)),
    ]));
    let variable = glyph(&laid, 'x');
    close(glyph(&laid, '{').x, variable.x + 5.0);
}

#[test]
fn a_face_without_a_horizontal_bearing_keeps_the_assembled_placement() {
    // `ink_left` defaults to `None`: the tower keeps the placement its pieces declare, and the
    // fence keeps the width its cells had.
    let laid = lay_with(fenced_body(Delim::Bracket, 6), &BearinglessPieces);
    let opening = opening_pieces(&laid);
    close(opening[0].x, 0.0);
    close(
        laid.width(),
        2.0 * (float(0.384) - pct(spacing().fence_kern)) + 5.0,
    );
}

#[test]
fn a_negative_space_before_a_scripted_fence_keeps_its_left_bearing() {
    // `\left[...\right]^2` starts with its base; the clamp has to reach the fence through the
    // script wrapper.
    let scripted = Node::Scripts(Box::new(Scripts {
        base: fenced_body(Delim::Bracket, 6),
        sub: None,
        sup: Some(Node::symbol('2', Class::Ord)),
        precedes: false,
    }));
    let laid = lay_with(
        Node::row([
            Node::variable('x'),
            Node::Space(Space::NegativeThin),
            scripted,
        ]),
        &Pieces,
    );
    let variable = glyph(&laid, 'x');
    let left = fence_pieces(&laid)
        .iter()
        .map(|piece| piece.x)
        .fold(f64::INFINITY, f64::min);
    close(left, variable.x + 5.0 + 0.082 * 10.0);
}

#[test]
fn a_face_missing_a_named_piece_stretches_the_base_glyph() {
    // A brace names a top hook, a cusp and a foot besides its extension segment. A face that
    // carries the segment alone cannot draw the delimiter, and a partial assembly would show up
    // as a straight bar where a brace belongs.
    let laid = lay_with(fenced_body(Delim::Brace, 3), &SegmentOnlySymbol);
    assert!(fence_pieces(&laid).is_empty());
    let open = glyph(&laid, '{');
    close(open.size, 10.0);
    assert!(
        open.yscale > 1.0,
        "the missing hooks fall back to the stretched glyph: {}",
        open.yscale
    );
}

#[test]
fn the_extension_segments_repeat_without_changing_the_other_pieces() {
    let opening = |rows: usize| -> Vec<Piece> {
        opening_pieces(&lay_with(fenced_body(Delim::Bracket, rows), &Pieces))
    };
    let two = opening(5);
    let five = opening(8);
    assert!(
        five.len() > two.len(),
        "a taller body needs more segments: {two:?} then {five:?}"
    );
    for pieces in [&two, &five] {
        assert_eq!(pieces[0].ch, '\u{F0E9}');
        assert_eq!(pieces.last().unwrap().ch, '\u{F0EB}');
        assert!(
            pieces[1..pieces.len() - 1]
                .iter()
                .all(|piece| piece.ch == '\u{F0EA}'),
            "the stem always comes from the same segment: {pieces:?}"
        );
    }
}

#[test]
fn a_piece_is_placed_at_the_side_bearing_its_face_declares() {
    // The standard Symbol face stores the right bracket's segment at the left of its cell and
    // gives it the side bearing of the hooks' stem, 0.313 em. Placing it at the hook's own x
    // would put the repeating segment beside the stem instead of under it.
    let laid = lay_with(fenced_body(Delim::Bracket, 6), &Pieces);
    let pieces = fence_pieces(&laid);
    let hook = pieces
        .iter()
        .find(|piece| piece.ch == '\u{F0F9}')
        .expect("the right bracket starts with a hook")
        .x;
    let segments: Vec<f64> = pieces
        .iter()
        .filter(|piece| piece.ch == '\u{F0FA}')
        .map(|piece| piece.x)
        .collect();
    assert!(
        !segments.is_empty(),
        "a tall right bracket repeats its segment"
    );
    for x in segments {
        close(x - hook, 0.313 * 10.0);
    }

    // The left brace's hook and segment declare the same side bearing, so they start at the same
    // x. A hook placed at the pen and a segment placed at the bearing would draw the two halves
    // of the brace apart. The bearing is measured from the cusp, the piece that reaches furthest
    // left in the assembly.
    let brace = lay_with(fenced_body(Delim::Brace, 10), &Pieces);
    let pieces = fence_pieces(&brace);
    let hook = pieces
        .iter()
        .find(|piece| piece.ch == '\u{F0EC}')
        .expect("the left brace starts with a hook");
    let segment = pieces
        .iter()
        .filter(|piece| piece.ch == '\u{F0EF}')
        .find(|piece| piece.x < brace.width() / 2.0)
        .expect("the left brace repeats its segment");
    let cusp = pieces
        .iter()
        .find(|piece| piece.ch == '\u{F0ED}')
        .expect("a brace carries a cusp");
    close(hook.x, segment.x);
    close(hook.x - cusp.x, 0.205 * 10.0);
}

#[test]
fn a_brace_assembly_puts_its_cusp_on_the_centre() {
    let laid = lay_with(fenced_body(Delim::Brace, 4), &Pieces);
    // The opening brace's pieces are the ones in the left half; its hook and segment sit inside
    // the advance box at the side bearing, not at the pen.
    let pieces: Vec<Piece> = fence_pieces(&laid)
        .into_iter()
        .filter(|piece| piece.x < laid.width() / 2.0)
        .collect();
    assert_eq!(pieces[0].ch, '\u{F0EC}');
    assert_eq!(pieces.last().unwrap().ch, '\u{F0EE}');
    let cusp = pieces
        .iter()
        .position(|piece| piece.ch == '\u{F0ED}')
        .expect("a brace carries a cusp");
    let before = pieces[..cusp]
        .iter()
        .filter(|piece| piece.ch == '\u{F0EF}')
        .count();
    let after = pieces[cusp + 1..]
        .iter()
        .filter(|piece| piece.ch == '\u{F0EF}')
        .count();
    assert_eq!(
        before, after,
        "the cusp sits between equal runs of segments: {pieces:?}"
    );
}

#[test]
fn a_short_grown_brace_draws_its_base_glyph_stretched() {
    // The brace template with nothing typed yet. Its material is a little taller than the base
    // brace, far short of the top, cusp and bottom pieces' 2.01 em at the tightest joint.
    // Assembling it would run the cusp's stems into the hooks' curves and square off the ends.
    let laid = lay_with(
        Node::Fence(Box::new(Fence {
            open: Delim::Brace,
            close: Delim::Brace,
            body: Node::empty(),
            align: FenceAlign::Axis,
        })),
        &Pieces,
    );
    assert!(
        fence_pieces(&laid).is_empty(),
        "a short brace is drawn as one glyph per side, not pieces: {:?}",
        fence_pieces(&laid)
    );
    for ch in ['{', '}'] {
        let glyph = glyph(&laid, ch);
        assert!(
            glyph.yscale > 1.0,
            "the base glyph stretches to the material: {glyph:?}"
        );
    }
}

#[test]
fn a_brace_stack_closes_no_joint_further_than_half_its_step() {
    // The cusp's stem runs through its whole cell while a hook's covers about seven tenths. A
    // joint closed well under half the step runs the cusp's stem past the hook's straight part
    // into its curve. A brace too short for the pieces at half the step is one stretched glyph
    // instead.
    let short = [
        Node::empty(),
        Node::Scripts(Box::new(Scripts::attach(
            Node::variable('a'),
            None,
            Some(Node::variable('b')),
        ))),
        Node::Scripts(Box::new(Scripts::attach(
            Node::variable('a'),
            Some(Node::variable('b')),
            Some(Node::variable('c')),
        ))),
    ];
    let mut stretched = false;
    let mut assembled = false;
    let bodies = short.into_iter().chain((1..=12).map(table_body));
    for (index, body) in bodies.enumerate() {
        let material = lay_with(body.clone(), &Pieces);
        let laid = lay_with(
            Node::Fence(Box::new(Fence {
                open: Delim::Brace,
                close: Delim::Brace,
                body,
                align: FenceAlign::Contents,
            })),
            &Pieces,
        );
        let pieces = opening_pieces(&laid);
        if pieces.is_empty() {
            let glyph = glyph(&laid, '{');
            assert!(
                glyph.yscale >= 1.0,
                "body {index}: a brace that is not assembled is never squashed: {glyph:?}"
            );
            if glyph.yscale > 1.0 {
                stretched = true;
                // The stretched glyph covers exactly the material, like an assembled one does.
                close(
                    laid.height() + laid.depth(),
                    material.height() + material.depth() + 2.0 * pct(spacing().fence_overhang),
                );
            }
            continue;
        }
        assembled = true;
        assert!(
            pieces.iter().any(|piece| piece.ch == '\u{F0ED}'),
            "body {index}: a brace carries its cusp: {pieces:?}"
        );
        for pair in pieces.windows(2) {
            let advance = pair[1].y - pair[0].y;
            let step = metrics_step(&pair[0], &pair[1]);
            assert!(
                advance > 0.0,
                "body {index}: pieces stay ordered: {pieces:?}"
            );
            // The stack overlaps its pieces by a hair, 0.001 em, so the joint comes out a little
            // under the exact half.
            assert!(
                advance >= 0.5 * step - 0.02,
                "body {index}: the joint closes to {advance} of the {step} its pieces meet at: {pieces:?}"
            );
        }
    }
    assert!(
        stretched && assembled,
        "the bodies reach both the stretched glyph and the assembled stack"
    );
}

/// The tall pieces, with the variable `a` standing as tall as the wrapped value, in em, so that a
/// fence's material gets an exact height. A variable is laid out as its math italic glyph, so both
/// spellings count.
struct TallVariable(f64);

impl FontMetrics for TallVariable {
    fn advance(&self, ch: char, font: Font) -> f64 {
        Pieces.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        if ch == 'a' || math_base(ch) == Some('a') {
            self.0
        } else {
            Pieces.height(ch, font)
        }
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        Pieces.depth(ch, font)
    }

    fn ink_left(&self, ch: char, font: Font) -> Option<f64> {
        Pieces.ink_left(ch, font)
    }

    fn fence_piece(&self, face: PieceFace, ch: char) -> Option<GlyphVariant> {
        Pieces.fence_piece(face, ch)
    }
}

#[test]
fn a_brace_switches_from_the_stretched_glyph_to_pieces_at_two_em() {
    // The top, cusp and bottom pieces span 2.015 em at half the step: 0.926 em and 0.082 em of
    // their own extents around two joints of half a 1.007 em step. The material adds the fence
    // overhang, 0.08 em a side, so a variable 1.854 em tall falls just short of the switch and one
    // 1.856 em tall reaches it.
    let fence = |metrics: &dyn FontMetrics| {
        lay_with(
            Node::Fence(Box::new(Fence {
                open: Delim::Brace,
                close: Delim::Brace,
                body: Node::variable('a'),
                align: FenceAlign::Contents,
            })),
            metrics,
        )
    };
    let short = fence(&TallVariable(1.854));
    assert!(
        opening_pieces(&short).is_empty(),
        "just short of the switch the brace is one stretched glyph: {:?}",
        opening_pieces(&short)
    );
    assert!(glyph(&short, '{').yscale > 1.0);
    let tall = fence(&TallVariable(1.856));
    let pieces = opening_pieces(&tall);
    assert_eq!(
        pieces.len(),
        3,
        "at the switch the brace is three pieces: {pieces:?}"
    );
    assert!(pieces.iter().any(|piece| piece.ch == '\u{F0ED}'));
    for pair in pieces.windows(2) {
        let advance = pair[1].y - pair[0].y;
        assert!(
            advance >= 0.5 * metrics_step(&pair[0], &pair[1]) - 0.02,
            "the joint closes to {advance} of the {} its pieces meet at: {pieces:?}",
            metrics_step(&pair[0], &pair[1])
        );
    }
}

#[test]
fn a_tall_angle_bracket_is_drawn_with_two_strokes() {
    let laid = lay_with(fenced_body(Delim::Angle, 3), &Pieces);
    let strokes = strokes(&laid);
    assert_eq!(strokes.len(), 2, "one bracket per side");
    let body = lay_with(table_body(3), &Pieces);
    let need = body.height() + body.depth() + 2.0 * pct(spacing().fence_overhang);
    let width = c::ANGLE_STROKE_THICKNESS * 10.0 + (float(0.278) + need) / c::ANGLE_WIDTH_DIVISOR;
    for (points, thickness) in &strokes {
        assert_eq!(points.len(), 3);
        close(*thickness, c::ANGLE_STROKE_THICKNESS * 10.0);
        // The arms run from the outer edge to the vertex at mid-height.
        close((points[0][1] + points[2][1]) / 2.0, points[1][1]);
        close((points[0][0] - points[1][0]).abs(), width);
    }
    // The opening bracket points inwards, the closing one mirrors it.
    assert!(strokes[0].0[0][0] > strokes[0].0[1][0]);
    assert!(strokes[1].0[0][0] < strokes[1].0[1][0]);
}

#[test]
fn a_custom_angle_bracket_is_drawn_with_two_strokes() {
    // MathML and OMML read an unbalanced fence as a custom delimiter, so `⟨x|` arrives with
    // `Custom('⟨')` on the opening side and a bar on the closing one.
    let laid = lay_with(
        Node::Fence(Box::new(Fence {
            open: Delim::Custom('\u{27E8}'),
            close: Delim::Custom('|'),
            body: table_body(3),
            align: FenceAlign::Contents,
        })),
        &Pieces,
    );
    assert_eq!(strokes(&laid).len(), 1, "the bracket is stroked");
    assert!(
        fence_pieces(&laid).iter().any(|piece| piece.ch == '|'),
        "the bar is still assembled from pieces"
    );
}

#[test]
fn an_arrow_delimiter_keeps_its_glyph() {
    // An arrow delimiter opens with the same codepoint as an angle bracket. It keeps the drawn
    // glyph: only the angle bracket itself is drawn with strokes.
    let laid = lay_with(fenced_body(Delim::Arrow, 3), &Pieces);
    assert!(
        strokes(&laid).is_empty(),
        "an arrow is not an angle bracket"
    );
    let open = glyph(&laid, '\u{27E8}');
    close(open.size, 10.0);
}

#[test]
fn a_floor_and_a_ceiling_take_one_corner_and_the_stem() {
    let opening = |delim: Delim| -> Vec<Piece> {
        fence_pieces(&lay_with(fenced_body(delim, 3), &Pieces))
            .into_iter()
            .filter(|piece| piece.x == 0.0)
            .collect()
    };

    // A floor carries its arm at the bottom only; the ceiling mirrors it.
    let floor = opening(Delim::Floor);
    assert_eq!(floor.first().map(|piece| piece.ch), Some('M'));
    assert_eq!(floor.last().map(|piece| piece.ch), Some('N'));
    assert!(
        floor[..floor.len() - 1].iter().all(|piece| piece.ch == 'M'),
        "the floor is a stem with one corner: {floor:?}"
    );

    let ceiling = opening(Delim::Ceil);
    assert_eq!(ceiling.first().map(|piece| piece.ch), Some('L'));
    assert_eq!(ceiling.last().map(|piece| piece.ch), Some('M'));
    assert!(
        ceiling[1..].iter().all(|piece| piece.ch == 'M'),
        "the ceiling is one corner over a stem: {ceiling:?}"
    );
}

#[test]
fn a_vertical_bar_is_a_run_of_extension_segments() {
    let pieces: Vec<Piece> = opening_pieces(&lay_with(fenced_body(Delim::Abs, 3), &Pieces));
    assert!(
        pieces.len() >= 2,
        "a tall bar is drawn from segments: {pieces:?}"
    );
    assert!(
        pieces.iter().all(|piece| piece.ch == '|'),
        "a bar has no hook to cap it: {pieces:?}"
    );
    let step = (0.468 + 0.040) * 10.0 - 0.01;
    for pair in pieces.windows(2) {
        let offset = pair[1].y - pair[0].y;
        assert!(
            offset > 0.0 && offset <= step + 1e-6,
            "the segments stay joined, stepping {offset} at most {step}"
        );
    }
    let body = lay_with(table_body(3), &Pieces);
    let top = pieces[0].y - 0.468 * 10.0;
    let bottom = pieces.last().unwrap().y + 0.040 * 10.0;
    close(
        bottom - top,
        body.height() + body.depth() + 2.0 * pct(spacing().fence_overhang),
    );
}

/// Metrics whose plain double-bar character is the short text glyph, 0.694 em of ink sitting on
/// the baseline, like Times New Roman's `‖`.
struct ShortDoubleBar;

impl FontMetrics for ShortDoubleBar {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        if matches!(ch, '\u{2016}' | '\u{2225}') {
            0.694
        } else {
            ApproxMetrics.height(ch, font)
        }
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        if matches!(ch, '\u{2016}' | '\u{2225}') {
            0.0
        } else {
            ApproxMetrics.depth(ch, font)
        }
    }
}

#[test]
fn a_short_double_bar_keeps_its_minimum_height() {
    for size in [10.0, 16.0] {
        let style = LayoutStyle::display(size);
        let body = layout(&Math::new(table_body(1)), &ShortDoubleBar, &style);
        let laid = layout(
            &Math::new(fenced_body(Delim::DoubleBar, 1)),
            &ShortDoubleBar,
            &style,
        );
        let drawn = glyphs(&laid)
            .into_iter()
            .find(|glyph| glyph.ch == '\u{2016}')
            .expect("the fence draws the double bar");
        close(drawn.size, size);
        // The text glyph is too short, so it is stretched to the floor MathType keeps for its
        // expanded double bar, and the extra height is shared equally above and below the body.
        close(drawn.yscale, c::DOUBLE_BAR_MIN_EXTENT / 0.694);
        close(
            laid.height() + laid.depth(),
            c::DOUBLE_BAR_MIN_EXTENT * size,
        );
        let overhang = (c::DOUBLE_BAR_MIN_EXTENT * size - (body.height() + body.depth())) / 2.0;
        close(laid.height() - body.height(), overhang);
        close(laid.depth() - body.depth(), overhang);
    }
}

#[test]
fn a_parallel_sign_character_keeps_the_same_floor() {
    // A formula written as two plain parallel signs is drawn as characters, not as a fence, and
    // keeps the height of the expanded glyph MathType puts in its place.
    for size in [10.0, 16.0] {
        let style = LayoutStyle::display(size);
        let laid = layout(
            &Math::new(Node::row([
                Node::symbol('\u{2016}', Class::Open),
                Node::variable('a'),
                Node::symbol('\u{2016}', Class::Close),
            ])),
            &ShortDoubleBar,
            &style,
        );
        for sign in glyphs(&laid)
            .into_iter()
            .filter(|glyph| glyph.ch == '\u{2016}')
        {
            close(sign.yscale, c::DOUBLE_BAR_MIN_EXTENT / 0.694);
        }
        close(
            laid.height() + laid.depth(),
            c::DOUBLE_BAR_MIN_EXTENT * size,
        );
        close(laid.depth(), 0.0);
    }
}

#[test]
fn a_parallel_sign_written_as_u_2225_keeps_the_same_floor() {
    let style = LayoutStyle::display(12.0);
    let laid = layout(
        &Math::new(fenced_body(Delim::Custom('\u{2225}'), 1)),
        &ShortDoubleBar,
        &style,
    );
    let drawn = glyphs(&laid)
        .into_iter()
        .find(|glyph| glyph.ch == '\u{2225}')
        .expect("the fence draws the parallel sign");
    close(drawn.yscale, c::DOUBLE_BAR_MIN_EXTENT / 0.694);
    close(
        laid.height() + laid.depth(),
        c::DOUBLE_BAR_MIN_EXTENT * 12.0,
    );
}

#[test]
fn a_double_bar_taller_than_its_floor_still_fits_its_body() {
    let body = lay_with(table_body(3), &ShortDoubleBar);
    let laid = lay_with(fenced_body(Delim::DoubleBar, 3), &ShortDoubleBar);
    assert!(
        body.height() + body.depth() > c::DOUBLE_BAR_MIN_EXTENT * 10.0,
        "three rows reach past the floor"
    );
    close(laid.height(), body.height() + pct(spacing().fence_overhang));
    close(laid.depth(), body.depth() + pct(spacing().fence_overhang));
}

#[test]
fn a_small_radical_is_the_symbol_glyph_unstretched() {
    let laid = lay_with(
        Node::Sqrt(Box::new(Sqrt::square(Node::variable('x')))),
        &Pieces,
    );
    // MathType draws every radical from the Symbol face, so a radicand that fits the base
    // glyph takes the Symbol glyph too, at its own height.
    let roots: Vec<Glyph> = glyphs(&laid)
        .into_iter()
        .filter(|glyph| glyph.ch == '\u{F0D6}')
        .collect();
    assert_eq!(roots.len(), 1, "the radical is the Symbol glyph: {roots:?}");
    let sign = roots[0];
    close(sign.size, 10.0);
    close(sign.yscale, 1.0);
    assert!(
        glyphs(&laid).iter().all(|glyph| glyph.ch != '\u{221A}'),
        "the upright face's radical is not drawn beside it"
    );
    // The overbar begins at the left end of the diagonal's flat top (0.472 em into the Symbol
    // glyph, read from its outline), so the corner is square: a bar from the advance would
    // leave a gap past the diagonal, one a rule thickness before the ink right edge would stick
    // out past the flat top. It reaches the radicand's right edge.
    let bar = rules(&laid)
        .into_iter()
        .find(|rule| !rule.dashed)
        .expect("the radical draws an overbar");
    close(bar.x, 0.472 * sign.size);
    close(bar.x + bar.width, laid.width());
}

#[test]
fn a_fallback_radical_bar_covers_sign_and_radicand() {
    let radicand = quadratic_radicand();
    // Without the Symbol face the radical keeps the upright face's base glyph. Its bar starts
    // at the sign's left edge and must still reach the radicand's right edge.
    let laid = lay_with(Node::Sqrt(Box::new(Sqrt::square(radicand))), &ApproxMetrics);
    let sign = glyph(&laid, '\u{221A}');
    let bar = rules(&laid)
        .into_iter()
        .find(|rule| !rule.dashed)
        .expect("the radical draws an overbar");
    close(bar.x, sign.x);
    close(bar.x + bar.width, laid.width());
}

#[test]
fn a_radicand_that_fits_the_base_glyph_bar_starts_at_the_flat_top() {
    // `b^2-4ac` rises less than the upright face's radical under the real faces. That used to keep
    // the base glyph and a bar a sign's width short of the radicand.
    let laid = lay_with(
        Node::Sqrt(Box::new(Sqrt::square(quadratic_radicand()))),
        &Pieces,
    );
    let sign = glyph(&laid, '\u{F0D6}');
    assert!(glyphs(&laid).iter().all(|glyph| glyph.ch != '\u{221A}'));
    let bar = rules(&laid)
        .into_iter()
        .find(|rule| !rule.dashed)
        .expect("the radical draws an overbar");
    close(bar.x, 0.472 * sign.size);
    close(bar.x + bar.width, laid.width());
}

/// `b^2 - 4ac`, a radicand that fits the upright face's radical glyph.
fn quadratic_radicand() -> Node {
    Node::row(vec![
        Node::Scripts(Box::new(Scripts {
            base: Node::variable('b'),
            sub: None,
            sup: Some(Node::symbol('2', Class::Ord)),
            precedes: false,
        })),
        Node::symbol('-', Class::Bin),
        Node::symbol('4', Class::Ord),
        Node::variable('a'),
        Node::variable('c'),
    ])
}

#[test]
fn a_tall_radical_is_one_symbol_glyph() {
    let radicand = table_body(3);
    let laid = lay_with(
        Node::Sqrt(Box::new(Sqrt {
            index: None,
            radicand,
        })),
        &Pieces,
    );
    let roots: Vec<Glyph> = glyphs(&laid)
        .into_iter()
        .filter(|glyph| glyph.ch == '\u{F0D6}')
        .collect();
    assert_eq!(roots.len(), 1, "the radical is one whole glyph: {roots:?}");
    let sign = roots[0];
    assert_eq!(sign.font, Font::Symbol);
    assert_eq!(sign.ch, '\u{F0D6}', "the face's legacy radical position");
    close(sign.size, 10.0);
    assert!(
        sign.yscale > 1.0,
        "the whole glyph stretches to cover a tall radicand"
    );
    // The glyph's ink top meets the overbar's top edge.
    let overbar = rules(&laid)
        .into_iter()
        .find(|rule| !rule.dashed)
        .expect("the radical draws an overbar");
    close(
        sign.y - 0.913 * sign.size * sign.yscale,
        overbar.y - overbar.height,
    );
    // The bar starts at the diagonal's flat top, so the corner is square, and reaches the
    // radicand's right edge.
    close(overbar.x, 0.472 * sign.size);
    close(overbar.x + overbar.width, laid.width());

    // Without the Symbol face the radical keeps the upright face's base glyph, whose bar starts
    // at the sign's pen instead.
    let stretched = lay_with(
        Node::Sqrt(Box::new(Sqrt::square(table_body(3)))),
        &ApproxMetrics,
    );
    let bar = rules(&stretched)
        .into_iter()
        .find(|rule| !rule.dashed)
        .expect("the radical draws an overbar");
    close(bar.x, glyph(&stretched, '\u{221A}').x);
}

// -------------------------------------------------------------------------------------------
// Matrices
// -------------------------------------------------------------------------------------------

/// A one-column table whose rows are `cells`, with no delimiters and the given alignment.
fn table(cells: Vec<Node>, align: Side) -> Node {
    let mut matrix = Matrix::empty(cells.len(), 1);
    for (index, cell) in cells.into_iter().enumerate() {
        matrix.rows[index][0] = cell;
    }
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.kind = MatrixKind::Array;
    matrix.align = align;
    Node::Matrix(Box::new(matrix))
}

#[test]
fn matrix_column_alignment_moves_cells_inside_the_column() {
    let build = |align| table(vec![Node::text("xxx"), Node::variable('n')], align);
    let left = glyph(&lay(build(Side::Left)), 'n').x;
    let centre = glyph(&lay(build(Side::Center)), 'n').x;
    let right = glyph(&lay(build(Side::Right)), 'n').x;
    // The widest cell of the column is "xxx", 15 points; the narrow one is 5 points wide.
    close(left, 0.0);
    close(centre, 5.0);
    close(right, 10.0);
    assert!(left < centre && centre < right);
}

#[test]
fn matrix_columns_are_separated_and_rows_follow_the_line_spacing() {
    let mut matrix = Matrix::empty(1, 2);
    matrix.rows[0][0] = Node::variable('x');
    matrix.rows[0][1] = Node::variable('n');
    matrix.delims = Some((Delim::None, Delim::None));
    let boxes = lay(Node::Matrix(Box::new(matrix)));
    close(boxes.width(), 5.0 + pct(spacing().matrix_col_spacing) + 5.0);
    close(glyph(&boxes, 'n').x - glyph(&boxes, 'x').x, 15.0);

    let stacked = lay(table(
        vec![Node::variable('x'), Node::variable('n')],
        Side::Center,
    ));
    close(
        glyph(&stacked, 'n').y - glyph(&stacked, 'x').y,
        pct(spacing().matrix_row_spacing),
    );
}

#[test]
fn a_rows_own_line_spacing_replaces_the_default_step() {
    let mut matrix = Matrix::empty(3, 1);
    for (row, ch) in matrix.rows.iter_mut().zip(['a', 'm', 'c']) {
        row[0] = Node::variable(ch);
    }
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.line_spacings[0] = Some(30.0);
    let boxes = lay(Node::Matrix(Box::new(matrix)));
    close(glyph(&boxes, 'm').y - glyph(&boxes, 'a').y, 30.0);
    // The row without its own value keeps the matrix row spacing.
    close(
        glyph(&boxes, 'c').y - glyph(&boxes, 'm').y,
        pct(spacing().matrix_row_spacing),
    );
}

#[test]
fn line_spacing_and_matrix_row_spacing_are_separate_defaults() {
    let mut style = style();
    style.spacing.line_spacing = 200.0;
    style.spacing.matrix_row_spacing = 120.0;
    let stack = line_stack(
        MatrixKind::Pile,
        vec![vec![Node::variable('a')], vec![Node::variable('m')]],
    );
    let laid_stack = layout(&Math::new(stack), &ApproxMetrics, &style);
    close(glyph(&laid_stack, 'm').y - glyph(&laid_stack, 'a').y, 20.0);
    let matrix = table(vec![Node::variable('a'), Node::variable('m')], Side::Center);
    let laid_table = layout(&Math::new(matrix), &ApproxMetrics, &style);
    close(glyph(&laid_table, 'm').y - glyph(&laid_table, 'a').y, 12.0);

    // Changing one default leaves the other where it was.
    style.spacing.line_spacing = 170.0;
    let stack = line_stack(
        MatrixKind::Pile,
        vec![vec![Node::variable('a')], vec![Node::variable('m')]],
    );
    let laid_stack = layout(&Math::new(stack), &ApproxMetrics, &style);
    close(glyph(&laid_stack, 'm').y - glyph(&laid_stack, 'a').y, 17.0);
    let matrix = table(vec![Node::variable('a'), Node::variable('m')], Side::Center);
    let laid_table = layout(&Math::new(matrix), &ApproxMetrics, &style);
    close(glyph(&laid_table, 'm').y - glyph(&laid_table, 'a').y, 12.0);
}

#[test]
fn a_tall_matrix_row_is_kept_clear_of_the_next_row() {
    // A nested table makes the first row far taller than a line, so the fixed 150% step alone
    // would put the next row's baseline inside that row's ink.
    let inner = table(
        vec![
            Node::variable('x'),
            Node::variable('n'),
            Node::variable('m'),
        ],
        Side::Center,
    );
    let inner_laid = lay(inner.clone());
    let outer = lay(table(
        vec![Node::row([Node::variable('z'), inner]), Node::variable('a')],
        Side::Center,
    ));
    let tall = inner_laid.depth() + float(0.45) + c::LINE_STACK_GAP * 10.0;
    let expected = tall.max(pct(spacing().matrix_row_spacing));
    assert!(tall > pct(spacing().matrix_row_spacing));
    close(glyph(&outer, 'a').y - glyph(&outer, 'z').y, expected);
}

#[test]
fn a_tall_middle_matrix_row_stays_inside_the_table_extents() {
    // A fixed 150% step would let this middle row overrun the first row's height. The adaptive
    // advance keeps the row clear of the one above, so the first row's height and the last row's
    // depth still bound the table.
    let inner = table(
        vec![
            Node::variable('x'),
            Node::variable('n'),
            Node::variable('m'),
            Node::variable('o'),
        ],
        Side::Center,
    );
    let outer = lay(table(
        vec![Node::variable('q'), inner, Node::variable('y')],
        Side::Center,
    ));
    let top = glyph(&outer, 'x').y - float(0.45);
    let bottom = glyph(&outer, 'o').y;
    // The middle row keeps the clear gap below the first row's ink.
    close(
        top,
        glyph(&outer, 'q').y + float(0.2) + c::LINE_STACK_GAP * 10.0,
    );
    assert!(
        outer.height() >= -top,
        "the table covers the middle row's ink above its first row"
    );
    assert!(
        outer.depth() >= bottom,
        "the table covers the middle row's ink below its last row"
    );
}

#[test]
fn a_matrix_delimiter_is_assembled_from_symbol_pieces() {
    // `\begin{bmatrix}` keeps its delimiters on `Matrix.delims`, which must take the same path as
    // a fence's rather than stretching the base glyph. Four rows reach past the base glyph by more
    // than half a piece, so the delimiters assemble; three rows are short enough to take the
    // stretched base glyph and are covered by the fence regression test.
    let mut matrix = Matrix::empty(4, 1);
    for row in &mut matrix.rows {
        row[0] = Node::variable('a');
    }
    matrix.delims = Some((Delim::Bracket, Delim::Bracket));
    let laid = lay_with(Node::Matrix(Box::new(matrix)), &Pieces);

    let opening: Vec<Piece> = opening_pieces(&laid);
    assert_eq!(opening.first().map(|piece| piece.ch), Some('\u{F0E9}'));
    assert_eq!(opening.last().map(|piece| piece.ch), Some('\u{F0EB}'));
    assert!(
        glyphs(&laid).iter().all(|glyph| glyph.ch != '['),
        "the bracket is not drawn as a stretched base glyph"
    );
}

#[test]
fn a_matrix_sits_by_its_middle_line_and_draws_no_delimiters_of_their_own() {
    let mut matrix = Matrix::empty(1, 1);
    matrix.rows[0][0] = Node::variable('x');
    let boxes = lay(Node::Matrix(Box::new(matrix)));
    // A single row is its own middle line, so the cell keeps the baseline; a table without
    // delimiters adds nothing around it.
    close(glyph(&boxes, 'x').y, 0.0);
    assert_eq!(glyphs(&boxes).len(), 1, "the cell and nothing else");

    let mut cases = Matrix::empty(2, 2);
    cases.kind = MatrixKind::Cases;
    cases.rows[0][0] = Node::variable('x');
    let cases = lay(Node::Matrix(Box::new(cases)));
    // `MatrixKind::Cases` draws an opening brace, stretched to the two placeholder rows.
    close(glyph(&cases, '{').size, 10.0);
    assert!(
        glyph(&cases, '{').yscale > 1.0,
        "the brace stretches to the rows"
    );
    assert_eq!(glyphs(&cases).len(), 2, "the brace and the one filled cell");
    assert!(glyphs(&cases).iter().all(|glyph| glyph.ch != '}'));
    assert_eq!(rules(&cases).iter().filter(|rule| rule.dashed).count(), 3);
}

#[test]
fn a_table_draws_its_explicit_delimiters() {
    let mut matrix = Matrix::empty(1, 1);
    matrix.rows[0][0] = Node::variable('x');
    matrix.delims = Some((Delim::Paren, Delim::Paren));
    let boxes = lay(Node::Matrix(Box::new(matrix)));
    // The parentheses are centred on the table's centre, which sits on the baseline.
    close(boxes.height(), 7.25);
    close(boxes.depth(), 2.75);
    assert_eq!(glyphs(&boxes).len(), 3);
}

#[test]
fn matrix_partition_lines_follow_their_boundaries() {
    let mut matrix = Matrix::empty(2, 2);
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.row_lines = vec![LineStyle::Solid; 3];
    matrix.col_lines = vec![LineStyle::Solid; 3];
    let boxes = lay(Node::Matrix(Box::new(matrix.clone())));
    let solid: Vec<Rule> = rules(&boxes)
        .into_iter()
        .filter(|rule| !rule.dashed)
        .collect();
    assert_eq!(
        solid.len(),
        6,
        "three row boundaries and three column boundaries"
    );
    let thickness = pct(spacing().matrix_line_thickness);
    let horizontal: Vec<&Rule> = solid
        .iter()
        .filter(|rule| rule.width > rule.height)
        .collect();
    let vertical: Vec<&Rule> = solid
        .iter()
        .filter(|rule| rule.height > rule.width)
        .collect();
    assert_eq!(horizontal.len(), 3, "top, middle and bottom row lines");
    assert_eq!(vertical.len(), 3, "left, middle and right column lines");
    for rule in &horizontal {
        close(rule.height + rule.depth, thickness);
    }
    for rule in &vertical {
        close(rule.width, thickness);
        assert!(
            rule.height > rule.width,
            "the column line spans the whole table"
        );
    }
    let mut xs: Vec<f64> = vertical.iter().map(|rule| rule.x).collect();
    xs.sort_by(f64::total_cmp);
    assert!(
        xs[0] < xs[1] && xs[1] < xs[2],
        "the three column lines sit on distinct boundaries"
    );

    // A dashed boundary is a run of short rules, so a table with one draws more than one piece.
    matrix.row_lines = vec![LineStyle::None, LineStyle::Dashed, LineStyle::None];
    matrix.col_lines = vec![LineStyle::None; 3];
    let boxes = lay(Node::Matrix(Box::new(matrix)));
    let dashes: Vec<Rule> = rules(&boxes)
        .into_iter()
        .filter(|rule| !rule.dashed)
        .collect();
    assert!(
        dashes.len() > 1,
        "a dashed boundary is drawn in several pieces"
    );
    for dash in &dashes {
        close(dash.height + dash.depth, thickness);
    }
}

#[test]
fn a_line_stack_draws_its_column_lines_on_the_table_edges() {
    // Alignment points split the line into visual segments, but the table still has one
    // column; its column lines belong on the left and right edges.
    let mut matrix = Matrix::empty(1, 1);
    matrix.kind = MatrixKind::Aligned;
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.rows[0][0] = Node::Row(vec![Node::variable('a'), Node::Align, Node::variable('b')]);
    matrix.col_lines = vec![LineStyle::Solid, LineStyle::Solid];
    let boxes = lay(Node::Matrix(Box::new(matrix)));
    let vertical: Vec<Rule> = rules(&boxes)
        .into_iter()
        .filter(|rule| !rule.dashed && rule.height > rule.width)
        .collect();
    assert_eq!(vertical.len(), 2, "the left and right column lines");
    let mut xs: Vec<f64> = vertical.iter().map(|rule| rule.x).collect();
    xs.sort_by(f64::total_cmp);
    close(xs[0], 0.0);
    close(xs[1] + pct(spacing().matrix_line_thickness), boxes.width());
}

#[test]
fn cell_alignment_places_a_short_cell_against_the_row_edge() {
    let matrix_with = |align: VerticalAlign| {
        let mut matrix = Matrix::empty(1, 2);
        matrix.delims = Some((Delim::None, Delim::None));
        matrix.cell_align = align;
        matrix.rows[0][0] = frac_of(Node::variable('a'), Node::variable('b'));
        matrix.rows[0][1] = Node::variable('x');
        lay(Node::Matrix(Box::new(matrix)))
    };
    let baseline = glyph(&matrix_with(VerticalAlign::Center), 'x').y;
    let top = glyph(&matrix_with(VerticalAlign::Top), 'x').y;
    let bottom = glyph(&matrix_with(VerticalAlign::Bottom), 'x').y;
    assert!(
        top < baseline,
        "a top-aligned short cell moves above its baseline: {top} vs {baseline}"
    );
    assert!(
        bottom > baseline,
        "a bottom-aligned short cell moves below its baseline: {bottom} vs {baseline}"
    );
}

// -------------------------------------------------------------------------------------------
// Line stacks
// -------------------------------------------------------------------------------------------

/// A line stack: every row is one cell holding a row, with `Node::Align` marking its alignment
/// points.
fn line_stack(kind: MatrixKind, rows: Vec<Vec<Node>>) -> Node {
    let mut matrix = Matrix::empty(rows.len(), 1);
    for (r, row) in rows.into_iter().enumerate() {
        matrix.rows[r][0] = Node::Row(row);
    }
    matrix.kind = kind;
    matrix.delims = Some((Delim::None, Delim::None));
    Node::Matrix(Box::new(matrix))
}

/// `left & = right`, the shape `x &= 1` takes.
fn aligned_line(left: Node, right: Node) -> Vec<Node> {
    vec![left, Node::Align, Node::symbol('=', Class::Rel), right]
}

/// A line stack with an explicit whole-table alignment and vertical alignment.
fn aligned_stack(
    kind: MatrixKind,
    rows: Vec<Vec<Node>>,
    align: Side,
    vertical: VerticalAlign,
) -> Node {
    let mut matrix = Matrix::empty(rows.len(), 1);
    for (r, row) in rows.into_iter().enumerate() {
        matrix.rows[r][0] = Node::Row(row);
    }
    matrix.kind = kind;
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.align = align;
    matrix.stack_align = vertical;
    Node::Matrix(Box::new(matrix))
}

#[test]
fn an_aligned_line_splits_into_columns_at_its_alignment_points() {
    let body = line_stack(
        MatrixKind::Aligned,
        vec![
            aligned_line(Node::text("xx"), Node::variable('b')),
            aligned_line(Node::variable('a'), Node::variable('n')),
        ],
    );
    let boxes = lay(body);
    assert!(
        glyphs(&boxes)
            .iter()
            .all(|glyph| glyph.ch != '&' && glyph.ch != '\u{EF00}'),
        "the alignment point draws no glyph"
    );

    // The widest left cell is "xx", 10 points wide. The columns sit one em apart, so the
    // alignment point and the right column start at 20 points.
    let equals: Vec<Glyph> = glyphs(&boxes)
        .into_iter()
        .filter(|glyph| glyph.ch == '=')
        .collect();
    assert_eq!(equals.len(), 2, "one relation per line");
    close(equals[0].x, 20.0);
    close(equals[1].x, 20.0);
    // The left column is right-aligned: the narrow `a` moves right until its edge meets the
    // alignment point.
    close(glyph(&boxes, 'a').x, 5.0);
    // The right column is left-aligned, so both lines start their right material together.
    close(glyph(&boxes, 'b').x, glyph(&boxes, 'n').x);
    // The baselines keep MathType's line spacing: 150% of the full size.
    close(glyph(&boxes, 'a').y - glyph(&boxes, 'b').y, 15.0);
}

#[test]
fn a_line_with_several_alignment_points_alternates_its_columns() {
    let body = line_stack(
        MatrixKind::Aligned,
        vec![
            vec![
                Node::text("xx"),
                Node::Align,
                Node::symbol('=', Class::Rel),
                Node::Align,
                Node::variable('b'),
            ],
            vec![
                Node::variable('a'),
                Node::Align,
                Node::symbol('=', Class::Rel),
                Node::Align,
                Node::text("nn"),
            ],
        ],
    );
    let boxes = lay(body);
    // Column 0 is right-aligned over "xx", column 1 is the relation, column 2 is right-aligned
    // over "nn". Each column keeps the widest cell of both lines.
    close(glyph(&boxes, 'a').x, 5.0);
    let equals: Vec<Glyph> = glyphs(&boxes)
        .into_iter()
        .filter(|glyph| glyph.ch == '=')
        .collect();
    assert_eq!(equals.len(), 2, "one relation per line");
    close(equals[0].x, 20.0);
    close(equals[1].x, 20.0);
    close(
        glyph(&boxes, 'b').x,
        20.0 + 7.8 + pct(spacing().matrix_col_spacing) + 5.0,
    );
}

#[test]
fn a_relation_aligned_stack_splits_its_lines_at_the_first_relation() {
    let body = aligned_stack(
        MatrixKind::Pile,
        vec![
            vec![
                Node::variable('a'),
                Node::symbol('=', Class::Rel),
                Node::text("bb"),
            ],
            vec![
                Node::text("xy"),
                Node::symbol('=', Class::Rel),
                Node::variable('c'),
            ],
        ],
        Side::AtRelation,
        VerticalAlign::Center,
    );
    let boxes = lay(body);
    let equals: Vec<Glyph> = glyphs(&boxes)
        .into_iter()
        .filter(|glyph| glyph.ch == '=')
        .collect();
    assert_eq!(equals.len(), 2, "one relation per line");
    close(equals[0].x, equals[1].x);
    // The left halves are right-aligned: the narrow `a` ends where the wide `xy` does, and the
    // column is as wide as the widest of them plus the column separation.
    close(glyph(&boxes, 'a').x, 5.0);
    close(glyph(&boxes, 'x').x, 0.0);
    close(equals[0].x, 20.0);
    // The material after the relation starts the right column, so both lines agree on it.
    close(glyph(&boxes, 'b').x, glyph(&boxes, 'c').x);
    // The lines are split at the relation even without an alignment point.
    assert!(
        glyphs(&boxes).iter().all(|glyph| glyph.ch != '&'),
        "a relation split draws no alignment point"
    );
}

#[test]
fn a_decimal_aligned_stack_splits_its_lines_at_the_point() {
    let number = |spelled: &[char]| -> Vec<Node> {
        spelled
            .iter()
            .map(|ch| Node::symbol(*ch, Class::Ord))
            .collect()
    };
    let with_point = |integer: &[char], fraction: &[char]| -> Vec<Node> {
        let mut row = number(integer);
        row.push(Node::symbol('.', Class::Punct));
        row.extend(number(fraction));
        row
    };
    let body = aligned_stack(
        MatrixKind::Pile,
        vec![
            with_point(&['1'], &['5']),
            with_point(&['1', '2'], &['2', '5']),
        ],
        Side::AtDecimal,
        VerticalAlign::Center,
    );
    let boxes = lay(body);
    let points: Vec<Glyph> = glyphs(&boxes)
        .into_iter()
        .filter(|glyph| glyph.ch == '.')
        .collect();
    assert_eq!(points.len(), 2, "one point per line");
    close(points[0].x, points[1].x);
    // The widest integer part is `12`, ten points wide, and the point follows it directly.
    close(points[0].x, 10.0);
}

#[test]
fn a_relation_aligned_column_keeps_every_half_aligned() {
    let mut matrix = Matrix::empty(2, 1);
    matrix.kind = MatrixKind::Array;
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.align = Side::AtRelation;
    matrix.rows[0][0] = Node::Row(vec![
        Node::symbol('1', Class::Ord),
        Node::symbol('=', Class::Rel),
    ]);
    matrix.rows[1][0] = Node::Row(vec![
        Node::symbol('1', Class::Ord),
        Node::symbol('2', Class::Ord),
        Node::symbol('=', Class::Rel),
    ]);
    let boxes = lay(Node::Matrix(Box::new(matrix)));
    let equals: Vec<Glyph> = glyphs(&boxes)
        .into_iter()
        .filter(|glyph| glyph.ch == '=')
        .collect();
    assert_eq!(equals.len(), 2);
    close(equals[0].x, equals[1].x);
    // The widest left half is `12`, and a single column carries no separation after it.
    close(equals[0].x, 10.0);
    // The half after a trailing relation is an empty column, so it draws no empty-slot mark.
    assert!(
        rules(&boxes).iter().all(|rule| !rule.dashed),
        "an empty half draws no placeholder"
    );
}

#[test]
fn a_relation_aligned_column_still_fits_a_whole_cell() {
    let mut matrix = Matrix::empty(2, 1);
    matrix.kind = MatrixKind::Array;
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.align = Side::AtDecimal;
    matrix.rows[0][0] = Node::Row(vec![
        Node::symbol('1', Class::Ord),
        Node::symbol('.', Class::Punct),
        Node::symbol('5', Class::Ord),
    ]);
    matrix.rows[1][0] = Node::text("9999");
    let boxes = lay(Node::Matrix(Box::new(matrix)));
    // The cell without a decimal point keeps the column as wide as itself, and the point sits
    // where the split puts it.
    close(glyph(&boxes, '9').x, 0.0);
    close(glyph(&boxes, '.').x, 5.0);
}

#[test]
fn a_stack_sits_on_the_line_by_its_vertical_alignment() {
    let build = |vertical| {
        aligned_stack(
            MatrixKind::Pile,
            vec![
                vec![Node::variable('a')],
                vec![Node::variable('m')],
                vec![Node::variable('c')],
            ],
            Side::Center,
            vertical,
        )
    };
    close(glyph(&lay(build(VerticalAlign::Top)), 'a').y, 0.0);
    close(glyph(&lay(build(VerticalAlign::Center)), 'm').y, 0.0);
    close(glyph(&lay(build(VerticalAlign::Bottom)), 'c').y, 0.0);
    // The math axis keeps the centre of the whole stack on the axis.
    let axis = FontMetrics::axis_height(&ApproxMetrics) * 10.0;
    let laid = lay(build(VerticalAlign::Axis));
    close((laid.depth() - laid.height()) / 2.0, -axis);
}

/// Heights and depths of the stack's own lines, top to bottom.
///
/// The line stack draws one horizontal box per line inside a vertical box; no other vertical box
/// of the equation holds exactly this many lines.
fn stack_lines(root: &LBox, rows: usize) -> Vec<(f64, f64)> {
    fn find(node: &LBox, rows: usize, out: &mut Vec<(f64, f64)>) -> bool {
        if let LBox::VBox { items, .. } = node {
            if items.len() == rows {
                *out = items
                    .iter()
                    .map(|item| (item.height(), item.depth()))
                    .collect();
                return true;
            }
        }
        match node {
            LBox::HBox { items, .. } | LBox::VBox { items, .. } => {
                items.iter().any(|item| find(item, rows, out))
            }
            _ => false,
        }
    }
    let mut out = Vec::new();
    assert!(
        find(root, rows, &mut out),
        "no {rows}-line stack in the box tree"
    );
    out
}

#[test]
fn a_line_stack_keeps_its_baselines_a_full_line_apart() {
    let step = 15.0;
    for body in [
        line_stack(
            MatrixKind::Aligned,
            vec![
                aligned_line(Node::variable('a'), Node::variable('b')),
                aligned_line(Node::variable('m'), Node::variable('b')),
                aligned_line(Node::variable('c'), Node::variable('b')),
            ],
        ),
        line_stack(
            MatrixKind::Pile,
            vec![
                vec![Node::variable('a')],
                vec![Node::variable('m')],
                vec![Node::variable('c')],
            ],
        ),
    ] {
        let boxes = lay(body);
        let first = glyph(&boxes, 'a').y;
        let second = glyph(&boxes, 'm').y;
        let third = glyph(&boxes, 'c').y;
        close(second - first, step);
        close(third - second, step);
    }
}

#[test]
fn a_tall_line_in_a_line_stack_clears_its_neighbours() {
    let tall = Node::Frac(Box::new(Frac::new(
        Node::variable('p'),
        Node::variable('q'),
    )));
    let gap = c::LINE_STACK_GAP * 10.0;
    for body in [
        line_stack(
            MatrixKind::Aligned,
            vec![
                aligned_line(Node::variable('a'), Node::variable('b')),
                aligned_line(tall.clone(), Node::variable('m')),
                aligned_line(Node::variable('c'), Node::variable('b')),
            ],
        ),
        line_stack(
            MatrixKind::Pile,
            vec![
                vec![Node::variable('a')],
                vec![tall.clone(), Node::variable('m')],
                vec![Node::variable('c')],
            ],
        ),
    ] {
        let boxes = lay(body);
        let lines = stack_lines(&boxes, 3);
        let first = glyph(&boxes, 'a').y;
        let second = glyph(&boxes, 'm').y;
        let third = glyph(&boxes, 'c').y;
        // The fraction pushes the baselines apart so that its ink keeps half an em from the
        // lines above and below, and the plain line still sits a full line below it.
        assert!(
            second - first >= lines[0].1 + lines[1].0 + gap - 1e-9,
            "the tall line touches the line above: {} < {}",
            second - first,
            lines[0].1 + lines[1].0 + gap
        );
        assert!(
            second - first > 15.0,
            "the tall line did not push the line above"
        );
        assert!(
            third - second >= lines[1].1 + lines[2].0 + gap - 1e-9,
            "the tall line touches the line below: {} < {}",
            third - second,
            lines[1].1 + lines[2].0 + gap
        );
    }
}

/// The line a stack row anchor names, if its path is one or two indices whose leading ones are
/// zeros and whose last is below `rows`.
fn stack_line_index(path: &mt_core::Path, rows: usize) -> Option<usize> {
    let indices = path.as_slice();
    match indices {
        [line] if *line < rows => Some(*line),
        [0, line] if *line < rows => Some(*line),
        _ => None,
    }
}

#[test]
fn a_tall_line_in_a_six_line_block_does_not_touch_its_neighbours() {
    // The block from issue 104. `\|` stands in for the bare `\lVert` of the report, which the
    // LaTeX parser does not accept outside `\left`.
    let block = r"\begin{aligned}
&x_{j+1} = A_d x_j + B_d u_j, \qquad z_{j+1} = z_j - \alpha_d \sigma_j \\
&\| \dot{r}_j \| \le V_{\max}, \qquad \| E(r_j - r_N) \| \le c^T (r_j - r_N) \\
&\| u_j \| \le \sigma_j, \qquad \hat{n}^T u_j \ge \cos\theta\, \sigma_j \\
&\rho_1 e^{-z_{0,j}}\!\left[1 - \bigl(z_j - z_{0,j}\bigr) + \frac{\bigl(z_j - z_{0,j}\bigr)^2}{2}\right] \le \sigma_j \le \rho_2 e^{-z_{0,j}}\!\left[1 - \bigl(z_j - z_{0,j}\bigr)\right] \\
&z(0) = \ln m_0, \qquad z_N \ge \ln m_f \\
&x(0) \in \chi_0, \qquad x_N \in \chi_f
\end{aligned}";
    let math = mt_tex::parse(block).expect("the reported block parses");
    let (boxes, anchors) = mt_layout::layout_with_anchors(&math, &ApproxMetrics, &style());
    let rows = 6;
    let lines = stack_lines(&boxes, rows);
    // A cell of the stack sits at a path of one or two indices, all zero but the last.
    let mut baselines = vec![f64::NAN; rows];
    for anchor in &anchors {
        if let Some(r) = stack_line_index(&anchor.path, rows) {
            baselines[r] = anchor.origin.1;
        }
    }
    assert!(
        baselines.iter().all(|y| y.is_finite()),
        "the stack reports no baseline for some line"
    );
    for r in 1..rows {
        let above = baselines[r] - lines[r].0;
        let below = baselines[r - 1] + lines[r - 1].1;
        assert!(
            above >= below - 1e-9,
            "line {r} overlaps line {}: ink top {above} is above ink bottom {below}",
            r - 1
        );
    }
    // The tall bracketed line keeps half an em of clear space above it.
    let clearance = baselines[3] - lines[3].0 - (baselines[2] + lines[2].1);
    assert!(
        clearance >= c::LINE_STACK_GAP * 10.0 - 1e-9,
        "the tall line is only {clearance} from the line above"
    );
}

// -------------------------------------------------------------------------------------------
// Radicals
// -------------------------------------------------------------------------------------------

#[test]
fn radicals_stretch_to_their_radicand() {
    let boxes = lay(Node::Sqrt(Box::new(Sqrt::square(Node::variable('x')))));
    let sign = glyph(&boxes, '\u{221A}');
    close(sign.size, 10.0);
    close(sign.x, 0.0);
    let spacing = spacing();
    close(
        glyph(&boxes, 'x').x,
        float(0.8) + pct(spacing.radical_gap_horizontal),
    );
    let bar = rules(&boxes)
        .into_iter()
        .find(|rule| !rule.dashed)
        .expect("an overbar");
    close(
        bar.width,
        float(0.8) + 5.0 + pct(spacing.radical_gap_horizontal),
    );
    close(
        bar.height + bar.depth,
        pct(spacing.radical_stroke_thickness),
    );
    // The bar clears the radicand by the radical gap, and the sign reaches the bar's top.
    close(
        bar.y - bar.height,
        -(float(0.45) + pct(spacing.radical_gap_vertical) + pct(spacing.radical_stroke_thickness)),
    );
    close(
        boxes.height(),
        float(0.45) + pct(spacing.radical_gap_vertical) + pct(spacing.radical_stroke_thickness),
    );
}

#[test]
fn radicals_grow_by_stretching_without_enlarging_the_font() {
    let tall = Node::Sqrt(Box::new(Sqrt::square(frac_of(
        Node::variable('a'),
        Node::variable('b'),
    ))));
    let boxes = lay(tall);
    let sign = glyph(&boxes, '\u{221A}');
    // The sign keeps the surrounding size and reaches the radicand by stretching, so its strokes
    // keep their weight.
    close(sign.size, 10.0);
    assert_eq!(sign.variant, 0);
    assert!(sign.yscale > 1.0, "a tall radicand stretches the sign");
}

#[test]
fn radical_indices_are_set_small_and_raised() {
    let boxes = lay(Node::Sqrt(Box::new(Sqrt::nth(
        Node::variable('n'),
        Node::variable('x'),
    ))));
    let index = glyph(&boxes, 'n');
    let sign = glyph(&boxes, '\u{221A}');
    close(index.size, script_size());
    close(index.x, 0.0);
    close(sign.x, index.x + 0.5 * script_size());
    assert!(
        index.y < sign.y,
        "the index is raised above the radical sign"
    );
    close(boxes.width(), glyph(&boxes, 'x').x + 5.0);
}

#[test]
fn every_stream_spacing_changes_the_layout_it_drives() {
    let v = Node::variable;
    let frac = || frac_of(v('a'), v('b'));
    let no_bar = || {
        let mut frac = Frac::new(v('a'), v('b'));
        frac.kind = mt_core::FracKind::NoBar;
        Node::Frac(Box::new(frac))
    };
    let small_frac = || {
        let mut frac = Frac::new(v('a'), v('b'));
        frac.small = true;
        Node::Frac(Box::new(frac))
    };
    let mut matrix_row = Matrix::empty(2, 1);
    for cell in &mut matrix_row.rows {
        cell[0] = v('a');
    }
    let mut matrix_col = Matrix::empty(1, 2);
    matrix_col.rows[0][0] = v('a');
    matrix_col.rows[0][1] = v('b');
    let mut ruled = Matrix::empty(2, 2);
    ruled.row_lines = vec![LineStyle::Solid; 3];
    let pile = line_stack(MatrixKind::Pile, vec![vec![v('a')], vec![v('b')]]);
    let cases = vec![
        ("line-spacing", pile),
        (
            "matrix-row-spacing",
            table(vec![v('a'), v('b')], Side::Center),
        ),
        ("matrix-col-spacing", Node::Matrix(Box::new(matrix_col))),
        (
            "superscript-height",
            Node::Scripts(Box::new(Scripts::attach(v('x'), None, Some(v('2'))))),
        ),
        (
            "subscript-depth",
            Node::Scripts(Box::new(Scripts::attach(v('x'), Some(v('i')), None))),
        ),
        (
            "subsup-gap",
            Node::Scripts(Box::new(Scripts::attach(
                v('x'),
                Some(v('i')),
                Some(v('2')),
            ))),
        ),
        (
            "limit-height",
            Node::Limits(Box::new(Limits {
                base: v('x'),
                over: Some(v('n')),
                under: None,
                align: Side::Center,
            })),
        ),
        (
            "limit-depth",
            Node::Limits(Box::new(Limits {
                base: v('x'),
                over: None,
                under: Some(v('k')),
                align: Side::Center,
            })),
        ),
        (
            "limit-line-spacing",
            Node::Limits(Box::new(Limits {
                base: v('x'),
                over: Some(line_stack(
                    MatrixKind::Pile,
                    vec![vec![v('a')], vec![v('b')]],
                )),
                under: None,
                align: Side::Center,
            })),
        ),
        ("numerator-height", frac()),
        ("denominator-depth", frac()),
        ("fraction-bar-overhang", frac()),
        ("fraction-bar-thickness", frac()),
        ("sub-fraction-bar-thickness", small_frac()),
        ("fraction-gap", no_bar()),
        ("fence-overhang", fenced_body(Delim::Paren, 3)),
        (
            "operator-spacing",
            Node::row([v('a'), Node::symbol('=', Class::Rel), v('b')]),
        ),
        (
            "non-operator-spacing",
            Node::row([v('a'), Node::symbol(',', Class::Punct), v('b')]),
        ),
        ("character-width", Node::row([v('a'), v('b')])),
        (
            "minimum-gap",
            Node::Scripts(Box::new(Scripts::attach(
                fenced_body(Delim::Bracket, 3),
                None,
                Some(v('2')),
            ))),
        ),
        (
            "radical-gap-vertical",
            Node::Sqrt(Box::new(Sqrt::square(v('x')))),
        ),
        (
            "radical-gap-horizontal",
            Node::Sqrt(Box::new(Sqrt::square(v('x')))),
        ),
        ("radical-width", Node::Sqrt(Box::new(Sqrt::square(v('x'))))),
        (
            "embellishment-gap",
            Node::Accent(Box::new(Accent {
                kind: AccentKind::Tilde,
                base: v('x'),
                under: false,
            })),
        ),
        ("prime-height", Node::symbol('\u{2032}', Class::Ord)),
        (
            "strike-through-thickness",
            Node::Accent(Box::new(Accent {
                kind: AccentKind::Bar,
                base: v('x'),
                under: false,
            })),
        ),
        ("matrix-line-thickness", Node::Matrix(Box::new(ruled))),
        (
            "radical-stroke-thickness",
            Node::Sqrt(Box::new(Sqrt::square(v('x')))),
        ),
        (
            "horizontal-fence-gap",
            Node::row([
                Node::symbol('(', Class::Open),
                v('x'),
                Node::symbol(')', Class::Close),
            ]),
        ),
    ];
    assert_eq!(
        cases.len(),
        Spacing::MTEF_FIELDS - 1,
        "every item but the box"
    );
    for (key, node) in cases {
        let math = Math::new(node);
        let before = layout(&math, &ApproxMetrics, &style());
        let mut changed = style();
        let default = changed.spacing.get(key).expect(key);
        assert!(changed.spacing.set(key, default + 100.0), "{key}");
        let after = layout(&math, &ApproxMetrics, &changed);
        assert_ne!(before, after, "{key} must change the layout");
    }
}

// -------------------------------------------------------------------------------------------
// Accents, limits and style overrides
// -------------------------------------------------------------------------------------------

#[test]
fn accents_sit_above_the_base_with_a_gap() {
    let boxes = lay(Node::Accent(Box::new(Accent {
        kind: AccentKind::Tilde,
        base: Node::variable('x'),
        under: false,
    })));
    let tilde = glyph(&boxes, '~');
    let base = glyph(&boxes, 'x');
    // A single (non-wide) accent keeps its natural size and is centred on the base.
    close(tilde.size, 10.0);
    close(
        tilde.y,
        -(base.y + float(0.45) + pct(spacing().embellishment_gap)),
    );
    close(
        boxes.height(),
        float(0.45) + pct(spacing().embellishment_gap) + 0.25 * 10.0,
    );
    close(boxes.depth(), 0.0);
    // The narrow accent sits inside the base's width.
    close(tilde.x, (5.0 - 0.4 * 10.0) / 2.0);
    assert!(tilde.x > base.x);
}

/// The ink box the layout reserves for a hat stroke, `(left, right, bottom, top)` in points.
///
/// The stroke's points grown by half its thickness on every side. The filled outline lengthens
/// each segment along its own direction as well, so a drawn cap reaches a little further; the box
/// is what the layout sizes the accent by, and it is exact to the constants.
fn hat_ink(points: &[[f64; 2]], thickness: f64) -> (f64, f64, f64, f64) {
    let half = thickness / 2.0;
    let xs: Vec<f64> = points.iter().map(|point| point[0]).collect();
    let ys: Vec<f64> = points.iter().map(|point| point[1]).collect();
    let left = xs.iter().cloned().fold(f64::INFINITY, f64::min) - half;
    let right = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + half;
    let bottom = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + half;
    let top = ys.iter().cloned().fold(f64::INFINITY, f64::min) - half;
    (left, right, bottom, top)
}

#[test]
fn the_hat_is_two_thin_strokes_shaped_like_math_types() {
    let boxes = lay(Node::Accent(Box::new(Accent {
        kind: AccentKind::Hat,
        base: Node::variable('x'),
        under: false,
    })));
    assert!(
        glyphs(&boxes).iter().all(|glyph| glyph.ch != '\u{02C6}'),
        "the hat is drawn, not taken from a face"
    );
    let strokes = strokes(&boxes);
    assert_eq!(strokes.len(), 1, "one caret");
    let (points, thickness) = &strokes[0];
    assert_eq!(points.len(), 3, "two arms meeting at the apex");
    close(*thickness, c::ACCENT_HAT_THICKNESS * 10.0);
    // Above the base the arms' ends sit below the apex.
    assert!(points[1][1] < points[0][1], "the apex points up");
    close(points[0][1], points[2][1]);
    let (left, right, bottom, top) = hat_ink(points, *thickness);
    // MathType's hat is as wide and as tall as the constants say, and sits one gap above the
    // base's ink.
    close(right - left, c::ACCENT_HAT_WIDTH * 10.0);
    close(bottom - top, c::ACCENT_HAT_HEIGHT * 10.0);
    close(bottom, -(float(0.45) + pct(spacing().embellishment_gap)));
    // Centred on the base, inside its width.
    close((left + right) / 2.0, 2.5);
    assert!(left > 0.0 && right < 5.0);
    close(
        boxes.height(),
        float(0.45) + pct(spacing().embellishment_gap) + c::ACCENT_HAT_HEIGHT * 10.0,
    );
    close(boxes.depth(), 0.0);
    close(boxes.width(), 5.0);
}

#[test]
fn the_wide_hat_stretches_to_cover_its_base_without_growing_tall() {
    let boxes = lay(Node::Accent(Box::new(Accent {
        kind: AccentKind::WideHat,
        base: Node::row("xyz".chars().map(Node::variable)),
        under: false,
    })));
    let (points, thickness) = &strokes(&boxes)[0];
    close(*thickness, c::ACCENT_HAT_THICKNESS * 10.0);
    let (left, right, bottom, top) = hat_ink(points, *thickness);
    assert!(
        right - left >= 15.0,
        "the wide hat covers the three letters, got {}",
        right - left
    );
    close(bottom - top, c::ACCENT_HAT_HEIGHT * 10.0);
    close(bottom, -(float(0.45) + pct(spacing().embellishment_gap)));
    close(boxes.width(), right - left);
}

#[test]
fn an_under_hat_points_the_other_way() {
    let boxes = lay(Node::Accent(Box::new(Accent {
        kind: AccentKind::Hat,
        base: Node::variable('y'),
        under: true,
    })));
    let (points, thickness) = &strokes(&boxes)[0];
    // Under the base the apex points down, and the box grows below the baseline only.
    assert!(points[1][1] > points[0][1], "the apex points down");
    close(points[0][1], points[2][1]);
    let (left, right, bottom, top) = hat_ink(points, *thickness);
    close(top, float(0.2) + pct(spacing().embellishment_gap));
    close(bottom - top, c::ACCENT_HAT_HEIGHT * 10.0);
    close((left + right) / 2.0, 2.5);
    close(boxes.height(), float(0.45));
    close(
        boxes.depth(),
        float(0.2) + pct(spacing().embellishment_gap) + c::ACCENT_HAT_HEIGHT * 10.0,
    );
}

#[test]
fn accent_ink_keeps_one_gap_above_the_base() {
    let boxes = lay_with(
        Node::Accent(Box::new(Accent {
            kind: AccentKind::Dot,
            base: Node::variable('x'),
            under: false,
        })),
        &RaisedAccents,
    );
    let dot = glyph(&boxes, '\u{02D9}');
    let base = glyph(&boxes, 'x');
    // `y` grows downwards, so the base's ink top is `height` above its baseline and the dot's
    // ink bottom is its `ink_bounds` lower edge above its own baseline.
    let base_ink_top = base.y - float(0.45);
    let dot_ink_bottom = dot.y - 0.55 * dot.size;
    close(
        base_ink_top - dot_ink_bottom,
        pct(spacing().embellishment_gap),
    );
    // The box grows to the dot's ink top, not just past its baseline.
    close(
        boxes.height(),
        float(0.45) + pct(spacing().embellishment_gap) + (0.65 - 0.55) * 10.0,
    );
    close(boxes.depth(), 0.0);
}

#[test]
fn under_accent_ink_keeps_one_gap_below_the_base() {
    let boxes = lay_with(
        Node::Accent(Box::new(Accent {
            kind: AccentKind::Dot,
            base: Node::variable('y'),
            under: true,
        })),
        &RaisedAccents,
    );
    let dot = glyph(&boxes, '\u{02D9}');
    let base = glyph(&boxes, 'y');
    // The approximation gives `y` a 0.2 em descender.
    let base_ink_bottom = base.y + float(0.2);
    let dot_ink_top = dot.y - 0.65 * dot.size;
    close(
        dot_ink_top - base_ink_bottom,
        pct(spacing().embellishment_gap),
    );
    close(boxes.height(), float(0.45));
    close(
        boxes.depth(),
        float(0.2) + pct(spacing().embellishment_gap) + (0.65 - 0.55) * 10.0,
    );
}

#[test]
fn rule_accents_are_drawn_as_rules() {
    let over = lay(Node::Accent(Box::new(Accent {
        kind: AccentKind::Bar,
        base: Node::variable('x'),
        under: false,
    })));
    let rule = rules(&over).into_iter().next().expect("a bar");
    close(rule.width, 5.0);
    close(
        rule.height + rule.depth,
        pct(spacing().strike_through_thickness),
    );
    close(
        rule.y,
        -(float(0.45)
            + pct(spacing().embellishment_gap)
            + pct(spacing().strike_through_thickness) / 2.0),
    );
    close(
        over.height(),
        float(0.45) + pct(spacing().embellishment_gap) + pct(spacing().strike_through_thickness),
    );
    close(over.depth(), 0.0);

    let under = lay(Node::Accent(Box::new(Accent {
        kind: AccentKind::Bar,
        base: Node::variable('x'),
        under: true,
    })));
    let rule = rules(&under).into_iter().next().expect("an underline");
    close(
        rule.y,
        pct(spacing().embellishment_gap) + pct(spacing().strike_through_thickness) / 2.0,
    );
    close(under.height(), float(0.45));
    close(
        under.depth(),
        pct(spacing().embellishment_gap) + pct(spacing().strike_through_thickness),
    );
}

#[test]
fn a_double_line_accent_draws_two_rules() {
    let thickness = pct(spacing().strike_through_thickness);
    let pitch = thickness + pct(spacing().accent_double_rule_gap);
    let ink = pitch + thickness;

    let over = lay(Node::Accent(Box::new(Accent {
        kind: AccentKind::Line,
        base: Node::variable('x'),
        under: false,
    })));
    let mut drawn = rules(&over);
    assert_eq!(drawn.len(), 2, "a doubled line draws two rules");
    drawn.sort_by(|a, b| a.y.total_cmp(&b.y));
    let near = -(float(0.45) + pct(spacing().embellishment_gap) + thickness / 2.0);
    for (rule, centre) in drawn.iter().zip([near - pitch, near]) {
        close(rule.width, 5.0);
        close(rule.height + rule.depth, thickness);
        close(rule.y, centre);
    }
    close(
        over.height(),
        float(0.45) + pct(spacing().embellishment_gap) + ink,
    );
    close(over.depth(), 0.0);

    let under = lay(Node::Accent(Box::new(Accent {
        kind: AccentKind::Line,
        base: Node::variable('x'),
        under: true,
    })));
    let mut drawn = rules(&under);
    assert_eq!(drawn.len(), 2, "a doubled underline draws two rules");
    drawn.sort_by(|a, b| a.y.total_cmp(&b.y));
    let near = pct(spacing().embellishment_gap) + thickness / 2.0;
    for (rule, centre) in drawn.iter().zip([near, near + pitch]) {
        close(rule.width, 5.0);
        close(rule.height + rule.depth, thickness);
        close(rule.y, centre);
    }
    close(under.height(), float(0.45));
    close(under.depth(), pct(spacing().embellishment_gap) + ink);
}

#[test]
fn large_operators_place_limits_above_or_beside() {
    let beside = lay(Node::Big(Box::new(BigOp {
        base: Node::symbol('\u{2211}', Class::Op),
        sub: Some(Node::variable('k')),
        sup: Some(Node::variable('n')),
        limits: false,
    })));
    close(beside.height(), 0.75 * symbol_size());
    close(beside.depth(), 0.25 * symbol_size());
    close(
        beside.width(),
        symbol_size() + pct(spacing().script_kern) + 0.5 * script_size(),
    );
    close(glyph(&beside, 'k').size, script_size());
    close(glyph(&beside, 'k').y, 0.25 * symbol_size());

    let above = lay(Node::Big(Box::new(BigOp {
        base: Node::symbol('\u{2211}', Class::Op),
        sub: Some(Node::variable('k')),
        sup: Some(Node::variable('n')),
        limits: true,
    })));
    close(above.width(), 15.0);
    // The operator glyph is drawn at the symbol size, the limits stay at script size.
    close(glyph(&above, '\u{2211}').size, symbol_size());
    close(glyph(&above, 'n').size, script_size());
    // The operator is shifted down so its centre lands on the axis, which moves the limits with it.
    close(glyph(&above, '\u{2211}').y, 1.25);
    close(glyph(&above, 'n').y, -12.5);
    close(glyph(&above, 'k').y, 11.25);
    close(above.height(), 15.125);
    close(above.depth(), 11.25);
}

#[test]
fn big_operators_use_the_symbol_size_with_limits_beside_or_above() {
    let build = |limits| {
        lay(Node::Big(Box::new(BigOp {
            base: Node::symbol('\u{2211}', Class::Op),
            sub: Some(Node::variable('k')),
            sup: Some(Node::variable('n')),
            limits,
        })))
    };
    let beside = glyph(&build(false), '\u{2211}');
    let above = glyph(&build(true), '\u{2211}');
    // One symbol size serves both forms, as one typesize record in the stream does.
    close(beside.size, symbol_size());
    close(above.size, symbol_size());
    // Only the operator grows; its scripts keep the script size in both constructions.
    for boxes in [build(false), build(true)] {
        close(glyph(&boxes, 'k').size, script_size());
        close(glyph(&boxes, 'n').size, script_size());
    }
}

#[test]
fn stacked_limits_share_one_centre_on_the_axis() {
    let boxes = lay(Node::Big(Box::new(BigOp {
        base: Node::symbol('\u{2211}', Class::Op),
        sub: Some(Node::variable('k')),
        sup: Some(Node::variable('n')),
        limits: true,
    })));
    let base = glyph(&boxes, '\u{2211}');
    let over = glyph(&boxes, 'n');
    let under = glyph(&boxes, 'k');
    let metrics = ApproxMetrics;
    // The narrower operator is centred inside the wider limit, so one vertical line runs through
    // the base, the over-script and the under-script.
    let centre = |part: Glyph| part.x + 0.5 * metrics.advance(part.ch, part.font) * part.size;
    close(centre(over), centre(base));
    close(centre(under), centre(base));
    // And the math axis passes through the middle of the operator.
    close(
        base.y - 0.5 * (base.size * 0.75 - base.size * 0.25),
        -float(0.25),
    );
    assert!(
        (centre(base) - 7.5).abs() < 1e-9,
        "the construct is 15 points wide"
    );
}

#[test]
fn integrals_use_the_symbol_size() {
    let integral = |limits| {
        lay(Node::Big(Box::new(BigOp {
            base: Node::symbol('\u{222B}', Class::Op),
            sub: Some(Node::variable('a')),
            sup: Some(Node::variable('b')),
            limits,
        })))
    };
    let summation = lay(Node::Big(Box::new(BigOp {
        base: Node::symbol('\u{2211}', Class::Op),
        sub: Some(Node::variable('a')),
        sup: Some(Node::variable('b')),
        limits: true,
    })));
    // An integral takes the same symbol size as a summation, with the limits beside or above it.
    for limits in [false, true] {
        close(glyph(&integral(limits), '\u{222B}').size, symbol_size());
        close(glyph(&integral(limits), 'a').size, script_size());
    }
    close(
        glyph(&integral(false), '\u{222B}').size,
        glyph(&summation, '\u{2211}').size,
    );
}

#[test]
fn an_integral_with_its_limits_beside_it_keeps_the_symbol_size() {
    let boxes = layout(
        &mt_tex::parse("\\int_0^{t_f}").expect("the source parses"),
        &ApproxMetrics,
        &style(),
    );
    let integral = glyph(&boxes, '\u{222B}');
    close(integral.size, symbol_size());
    // The limits stay at the script size; the subscript of the superscript steps down again.
    for ch in ['0', 't'] {
        close(glyph(&boxes, ch).size, script_size());
    }
    close(glyph(&boxes, 'f').size, script_script_size());
}

#[test]
fn an_integrals_side_limits_hang_on_its_top_and_bottom_edges() {
    let boxes = layout(
        &mt_tex::parse("\\int_0^1\\,dx").expect("the source parses"),
        &ApproxMetrics,
        &style(),
    );
    let base = glyph(&boxes, '\u{222B}');
    let upper = glyph(&boxes, '1');
    let lower = glyph(&boxes, '0');
    let metrics = ApproxMetrics;
    let top = |part: Glyph| part.y - metrics.height(part.ch, part.font) * part.size;
    let bottom = |part: Glyph| part.y + metrics.depth(part.ch, part.font) * part.size;
    // MathType's integral template sets the upper limit against the top of the sign and the lower
    // limit against its bottom, not at the baseline's script positions.
    close(top(upper), top(base));
    close(bottom(lower), bottom(base));
    assert!(
        top(upper) < -0.5 * (metrics.height('\u{222B}', Font::Upright) * base.size),
        "the upper limit reaches above the sign's middle: {}",
        top(upper)
    );
    // The construct's extent is the sign's own: the limits no longer stick out below it.
    close(
        boxes.height(),
        metrics.height('\u{222B}', Font::Upright) * base.size,
    );
    close(
        boxes.depth(),
        metrics.depth('\u{222B}', Font::Upright) * base.size,
    );
    // The limits still start after the sign's advance and the script kern, at the script size.
    close(
        upper.x,
        metrics.advance('\u{222B}', Font::Upright) * base.size + pct(spacing().script_kern),
    );
    close(upper.size, script_size());
    close(lower.size, script_size());
}

#[test]
fn an_integral_template_hangs_its_empty_limits_on_the_signs_edges() {
    // The editor's templates wrap the operator glyph in a one-item row; the limits still hang on
    // the sign's edges.
    let boxes = lay(Node::Big(Box::new(BigOp {
        base: Node::row([Node::symbol('\u{222B}', Class::Op)]),
        sub: Some(Node::variable('a')),
        sup: Some(Node::variable('b')),
        limits: false,
    })));
    let base = glyph(&boxes, '\u{222B}');
    let upper = glyph(&boxes, 'b');
    let metrics = ApproxMetrics;
    close(
        upper.y - metrics.height('b', Font::Italic) * upper.size,
        base.y - metrics.height('\u{222B}', Font::Upright) * base.size,
    );
}

#[test]
fn limits_nodes_do_not_enlarge_their_base() {
    // `\lim` is an operator without a display glyph of its own (the model marks it `Op`), and
    // `\overset` is ordinary material: neither grows.
    let cases = lay(Node::Limits(Box::new(Limits {
        base: Node::Styled(Box::new(
            Styled::new(Node::text("lim")).with_class(Class::Op),
        )),
        over: None,
        under: Some(Node::variable('x')),
        align: Side::Center,
    })));
    for part in glyphs(&cases) {
        close(
            part.size,
            if math_base(part.ch) == Some('x') {
                script_size()
            } else {
                10.0
            },
        );
    }

    let operator = lay(Node::Limits(Box::new(Limits {
        base: Node::symbol('\u{2211}', Class::Op),
        over: Some(Node::variable('n')),
        under: Some(Node::variable('k')),
        align: Side::Center,
    })));
    close(glyph(&operator, '\u{2211}').size, 10.0);
    close(glyph(&operator, '\u{2211}').y, 0.0);
    close(glyph(&operator, 'n').size, script_size());
}

#[test]
fn limits_align_inside_the_widest_part() {
    let boxes = lay(Node::Limits(Box::new(Limits {
        base: Node::variable('x'),
        over: Some(Node::text("abc")),
        under: None,
        align: Side::Left,
    })));
    // The over-script is script size, so "abc" is 1.5 script ems wide against the base's 5.
    close(boxes.width(), 1.5 * script_size());
    close(glyph(&boxes, 'x').x, 0.0);
    close(glyph(&boxes, 'a').x, 0.0);
    let boxes = lay(Node::Limits(Box::new(Limits {
        base: Node::variable('x'),
        over: Some(Node::text("abc")),
        under: None,
        align: Side::Center,
    })));
    close(glyph(&boxes, 'x').x, (1.5 * script_size() - 5.0) / 2.0);
    close(glyph(&boxes, 'a').x, 0.0);
    close(
        boxes.height(),
        float(0.45) + pct(spacing().limit_height) + 0.45 * script_size(),
    );
}

#[test]
fn styled_overrides_style_font_and_class() {
    let boxes = lay(Node::Styled(Box::new(
        Styled::new(Node::variable('x'))
            .with_style(MathStyle::Script)
            .with_font(Font::Bold),
    )));
    close(glyph(&boxes, 'x').size, script_size());
    assert_eq!(glyph(&boxes, 'x').font, Font::Bold);

    let inner = || frac_of(Node::variable('a'), Node::variable('b'));
    let plain = lay(Node::row([inner(), Node::variable('n')]));
    let overridden = lay(Node::row([
        Node::Styled(Box::new(Styled::new(inner()).with_class(Class::Ord))),
        Node::variable('n'),
    ]));
    close(plain.width() - overridden.width(), c::THIN_KERN * 10.0);
    close(glyph(&plain, 'a').size, 10.0);
}

#[test]
fn error_nodes_are_previewed_as_text() {
    let boxes = lay(Node::Error("?".to_owned()));
    assert_eq!(glyphs(&boxes).len(), 1);
    close(boxes.width(), 5.0);
    close(lay(Node::Align).width(), 0.0);
}

/// The ink top and bottom of an assembled delimiter's left stack, in points.
fn stack_ink(pieces: &[Piece], metrics: &dyn FontMetrics, face: PieceFace) -> (f64, f64) {
    let first = pieces.first().expect("the stack has pieces");
    let last = pieces.last().expect("the stack has pieces");
    let top = metrics
        .fence_piece(face, first.ch)
        .expect("the piece has metrics");
    let bottom = metrics
        .fence_piece(face, last.ch)
        .expect("the piece has metrics");
    (
        first.y - top.height * first.size,
        last.y + bottom.depth * last.size,
    )
}

#[test]
fn an_assembled_delimiter_is_fitted_to_the_height_it_covers() {
    // Five rows reach a little past what six pieces span and well short of seven, so both the
    // fewest-pieces choice and the joint fit decide the height.
    let body = table_body(5);
    let laid_body = lay_with(body.clone(), &Pieces);
    let need = laid_body.height() + laid_body.depth() + 2.0 * pct(spacing().fence_overhang);
    let laid = lay_with(
        Node::Fence(Box::new(Fence {
            open: Delim::Paren,
            close: Delim::Paren,
            body,
            align: FenceAlign::Contents,
        })),
        &Pieces,
    );
    let pieces = opening_pieces(&laid);
    assert_eq!(
        pieces.len(),
        7,
        "a hook, five segments and a foot span the rows: {pieces:?}"
    );
    let (top, bottom) = stack_ink(&pieces, &Pieces, PieceFace::Symbol);
    close(bottom - top, need);
    close(laid.height(), -top);
    close(laid.depth(), bottom);
    close(-top, laid_body.height() + pct(spacing().fence_overhang));
    close(bottom, laid_body.depth() + pct(spacing().fence_overhang));
}

#[test]
fn every_assembled_delimiter_is_fitted_to_the_height_it_covers() {
    // Four rows are tall enough for pieces and still short of the next count, so the fit has to
    // close the joints and the resulting ink height is what the test reads.
    let body = table_body(4);
    let laid_body = lay_with(body.clone(), &Pieces);
    let need = laid_body.height() + laid_body.depth() + 2.0 * pct(spacing().fence_overhang);
    for (delim, face) in [
        (Delim::Paren, PieceFace::Symbol),
        (Delim::Bracket, PieceFace::Symbol),
        (Delim::Brace, PieceFace::Symbol),
        (Delim::Abs, PieceFace::Fences),
    ] {
        let laid = lay_with(
            Node::Fence(Box::new(Fence {
                open: delim,
                close: delim,
                body: body.clone(),
                align: FenceAlign::Contents,
            })),
            &Pieces,
        );
        let pieces = opening_pieces(&laid);
        assert!(pieces.len() >= 2, "{delim:?} has pieces: {pieces:?}");
        let (top, bottom) = stack_ink(&pieces, &Pieces, face);
        close(bottom - top, need);
        close(-top, laid_body.height() + pct(spacing().fence_overhang));
        close(bottom, laid_body.depth() + pct(spacing().fence_overhang));
    }
}

#[test]
fn a_fitted_assembly_keeps_its_pieces_joined() {
    // Seven rows need a brace with two extension segments, so the joints keep a real spacing and
    // the cusp's centring is not the symmetry of a three-piece stack.
    let body = table_body(7);
    let laid = lay_with(
        Node::Fence(Box::new(Fence {
            open: Delim::Brace,
            close: Delim::Brace,
            body,
            align: FenceAlign::Contents,
        })),
        &Pieces,
    );
    let pieces = opening_pieces(&laid);
    assert!(
        pieces
            .iter()
            .any(|piece| matches!(piece.ch, '\u{F0ED}' | '\u{F0FD}')),
        "a brace carries its cusp: {pieces:?}"
    );
    let stems = pieces.iter().filter(|piece| piece.ch == '\u{F0EF}').count();
    assert!(
        stems >= 2,
        "the stack keeps a real joint spacing: {pieces:?}"
    );
    for pair in pieces.windows(2) {
        let advance = pair[1].y - pair[0].y;
        let joined = metrics_step(&pair[0], &pair[1]);
        assert!(advance > 0.0, "pieces stay ordered: {pieces:?}");
        assert!(
            advance < joined,
            "the joint is closed by the fit, {advance} against the {joined} its pieces meet at"
        );
    }
    // The cusp sits in the middle of the stack, with as many pieces above as below and the two
    // joints around it equally tall.
    let cusp = pieces
        .iter()
        .position(|piece| matches!(piece.ch, '\u{F0ED}' | '\u{F0FD}'))
        .expect("the brace carries a cusp");
    assert_eq!(
        cusp,
        pieces.len() - 1 - cusp,
        "the cusp is centred: {pieces:?}"
    );
    close(
        pieces[cusp].y - pieces[cusp - 1].y,
        pieces[cusp + 1].y - pieces[cusp].y,
    );
}

/// The largest baseline advance two joined pieces take: their own extents, or one grid step.
fn metrics_step(previous: &Piece, next: &Piece) -> f64 {
    let previous = Pieces
        .fence_piece(PieceFace::Symbol, previous.ch)
        .expect("the piece has metrics");
    let next_extent = Pieces
        .fence_piece(PieceFace::Symbol, next.ch)
        .expect("the piece has metrics");
    (previous.depth + next_extent.height) * next.size
}

/// Metrics whose math face offers the horizontal brace variants Latin Modern Math carries.
struct BraceFace;

impl FontMetrics for BraceFace {
    fn advance(&self, ch: char, font: Font) -> f64 {
        if ch == '\u{23DF}' {
            0.5
        } else {
            ApproxMetrics.advance(ch, font)
        }
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn ink_bounds(&self, ch: char, font: Font) -> (f64, f64) {
        if ch == '\u{23DF}' {
            (-0.353, -0.109)
        } else {
            ApproxMetrics.ink_bounds(ch, font)
        }
    }

    fn horizontal_variant_count(&self, ch: char, _font: Font) -> u16 {
        if ch == '\u{23DF}' { 2 } else { 0 }
    }

    fn horizontal_variant(&self, ch: char, _font: Font, level: u16) -> Option<GlyphVariant> {
        if ch != '\u{23DF}' {
            return None;
        }
        let advance = match level {
            1 => 1.0,
            2 => 2.0,
            _ => return None,
        };
        Some(GlyphVariant::new(advance, 0.0, 0.353, 0.0))
    }
}

#[test]
fn an_underbrace_spans_its_base() {
    // Two variables are 1 em wide, which the first wider brace shape covers without stretching.
    let boxes = lay_with(
        Node::Accent(Box::new(Accent {
            kind: AccentKind::UnderBrace,
            base: Node::row([Node::variable('a'), Node::variable('b')]),
            under: true,
        })),
        &BraceFace,
    );
    let brace = glyph(&boxes, '\u{23DF}');
    let base = glyph(&boxes, 'a');
    assert_eq!(brace.variant, 1, "the first shape wide enough is used");
    close(brace.xscale, 1.0);
    // The brace spans the base and sits one accent gap below it.
    close(boxes.width(), 10.0);
    close(boxes.depth(), 3.53 + pct(spacing().embellishment_gap));
    assert!(brace.y > base.y, "the brace is drawn under the base");
    close(brace.x, 0.0);
}

#[test]
fn an_underbrace_wider_than_every_variant_is_stretched() {
    // Five variables are 2.5 em wide, past the widest shape's 2 em.
    let boxes = lay_with(
        Node::Accent(Box::new(Accent {
            kind: AccentKind::UnderBrace,
            base: Node::row([
                Node::variable('a'),
                Node::variable('b'),
                Node::variable('c'),
                Node::variable('d'),
                Node::variable('e'),
            ]),
            under: true,
        })),
        &BraceFace,
    );
    let brace = glyph(&boxes, '\u{23DF}');
    assert_eq!(brace.variant, 2, "the widest shape is the starting point");
    close(brace.xscale, 1.25);
    close(boxes.width(), 25.0);
}

#[test]
fn a_horizontal_bracket_is_drawn_with_its_own_glyph() {
    for (kind, under, ch) in [
        (AccentKind::UnderBracket, true, '\u{23B5}'),
        (AccentKind::OverBracket, false, '\u{23B4}'),
    ] {
        let boxes = lay_with(
            Node::Accent(Box::new(Accent {
                kind,
                base: Node::row([Node::variable('a'), Node::variable('b')]),
                under,
            })),
            &ApproxMetrics,
        );
        let bracket = glyph(&boxes, ch);
        let base = glyph(&boxes, 'a');
        close(bracket.size, 10.0);
        assert_eq!(
            under,
            bracket.y > base.y,
            "{kind:?} is drawn on the side its accent names"
        );
    }
}

#[test]
fn a_labelled_horizontal_bracket_keeps_its_glyph() {
    let boxes = lay_with(
        Node::Limits(Box::new(Limits {
            base: Node::Accent(Box::new(Accent {
                kind: AccentKind::UnderBracket,
                base: Node::row([Node::variable('a'), Node::variable('b')]),
                under: true,
            })),
            under: Some(Node::variable('T')),
            over: None,
            align: Side::Center,
        })),
        &ApproxMetrics,
    );
    let bracket = glyph(&boxes, '\u{23B5}');
    let label = glyph(&boxes, 'T');
    assert!(
        bracket.y < label.y,
        "the bracket sits between the base and its label"
    );
    assert!(label.size < 10.0, "a limit is set at script size");
}

#[test]
fn a_label_under_a_brace_is_centred_in_script_size() {
    let boxes = lay_with(
        Node::Limits(Box::new(Limits {
            base: Node::Accent(Box::new(Accent {
                kind: AccentKind::UnderBrace,
                base: Node::row([Node::variable('a'), Node::variable('b')]),
                under: true,
            })),
            under: Some(Node::variable('T')),
            over: None,
            align: Side::Center,
        })),
        &BraceFace,
    );
    let label = glyph(&boxes, 'T');
    assert!(label.size < 10.0, "a limit is set at script size");
    close(label.x + 0.7 * label.size / 2.0, 5.0);
}

#[test]
fn a_paren_accent_keeps_its_natural_width() {
    // Only the brace and bracket accents span their base; a paren accent keeps the fixed-width
    // centred shape it had before.
    let boxes = lay_with(
        Node::Accent(Box::new(Accent {
            kind: AccentKind::OverParen,
            base: Node::row([
                Node::variable('a'),
                Node::variable('b'),
                Node::variable('c'),
                Node::variable('d'),
                Node::variable('e'),
            ]),
            under: false,
        })),
        &BraceFace,
    );
    let paren = glyph(&boxes, '\u{23DC}');
    close(paren.size, 10.0);
    close(paren.xscale, 1.0);
    assert!(
        boxes.width() > 10.0,
        "the base is still wider than the mark"
    );
}

#[test]
fn a_short_grown_fence_draws_its_base_glyph_stretched() {
    // The reported formula: the fence's material is a little taller than the base parenthesis
    // (1.02 em here, 1.10 em with the real Symbol face), far short of the two hook pieces' 2.01
    // em. Assembling it would close the joint almost completely and leave the hooks detached.
    let math =
        mt_tex::parse(r"\left(gh_{p}+v_{0}^{2}+\sqrt{\Delta}\right)").expect("the formula parses");
    let mut root = math.body.clone();
    let fence = match &mut root {
        Node::Fence(fence) => fence,
        Node::Row(row) => match row.as_mut_slice() {
            [Node::Fence(fence)] => fence,
            other => panic!("expected one fence, got {other:?}"),
        },
        other => panic!("expected a fence, got {other:?}"),
    };
    // The fit under test covers exactly the body, which is the contents-aligned case.
    fence.align = FenceAlign::Contents;
    let body = lay_with(fence.body.clone(), &Pieces);
    let laid = lay_with(root, &Pieces);
    assert!(
        opening_pieces(&laid).is_empty(),
        "a {:.2} pt fence is drawn as one glyph, not pieces: {:?}",
        body.height() + body.depth(),
        opening_pieces(&laid)
    );
    let open = glyph(&laid, '(');
    close(open.size, 10.0);
    assert!(
        open.yscale > 1.0,
        "the base glyph stretches to the material"
    );
    close(open.x, 0.0);
    // The stretched glyph covers exactly the material, like an assembled one does.
    close(
        laid.height() + laid.depth(),
        body.height() + body.depth() + 2.0 * pct(spacing().fence_overhang),
    );
}

/// A character wrapped in a size class and a recorded size, as the style commands produce.
fn sized(style: Option<MathStyle>, size: Option<Size>) -> LBox {
    let mut styled = Styled::new(Node::variable('x'));
    styled.style = style;
    styled.size = size;
    lay(Node::Styled(Box::new(styled)))
}

#[test]
fn a_size_class_sets_the_points_a_character_is_drawn_at() {
    close(glyph(&sized(Some(MathStyle::User1), None), 'x').size, 7.5);
    close(glyph(&sized(Some(MathStyle::Symbol), None), 'x').size, 15.0);
    close(
        glyph(&sized(Some(MathStyle::SubSymbol), None), 'x').size,
        10.0,
    );
}

#[test]
fn a_recorded_delta_moves_the_size_of_its_class() {
    // One point above the subscript size at this style, 7 points at a 12 point full size.
    let laid = sized(Some(MathStyle::Script), Some(Size::delta(1.0)));
    close(glyph(&laid, 'x').size, script_size() + 1.0);
}

#[test]
fn a_recorded_point_size_replaces_the_class() {
    let laid = sized(Some(MathStyle::Script), Some(Size::points(14.0)));
    close(glyph(&laid, 'x').size, 14.0);
}

#[test]
fn a_user_style_draws_in_the_face_its_slot_names() {
    let mut style = style();
    style.fonts.user1 = Font::Bold;
    let math = Math::new(Node::Char(
        mt_core::Char::new('x', Class::Ord, Font::Italic).with_style_ref(StyleRef::User1),
    ));
    let laid = layout(&math, &ApproxMetrics, &style);
    assert_eq!(glyph(&laid, 'x').font, Font::Bold);
}

#[test]
fn a_script_class_steps_the_slots_inside_it_down() {
    let sup = lay(Node::Styled(Box::new(
        Styled::new(Node::Scripts(Box::new(Scripts {
            base: Node::variable('x'),
            sub: None,
            sup: Some(Node::variable('y')),
            precedes: false,
        })))
        .with_style(MathStyle::Script),
    )));
    close(glyph(&sup, 'x').size, script_size());
    close(glyph(&sup, 'y').size, script_script_size());
}

#[test]
fn a_script_class_sets_the_arguments_of_a_template_at_its_level() {
    let laid = lay(Node::Styled(Box::new(
        Styled::new(Node::Frac(Box::new(Frac {
            num: Node::variable('a'),
            den: Node::variable('b'),
            kind: FracKind::Bar,
            small: false,
        })))
        .with_style(MathStyle::Script),
    )));
    close(glyph(&laid, 'a').size, script_size());
    close(glyph(&laid, 'b').size, script_size());
}

#[test]
fn a_symbol_class_steps_its_scripts_to_the_subscript() {
    let laid = lay(Node::Styled(Box::new(
        Styled::new(Node::Scripts(Box::new(Scripts {
            base: Node::variable('x'),
            sub: None,
            sup: Some(Node::variable('y')),
            precedes: false,
        })))
        .with_style(MathStyle::Symbol),
    )));
    close(glyph(&laid, 'x').size, 15.0);
    close(glyph(&laid, 'y').size, script_size());
}

#[test]
fn a_sub_symbol_class_steps_its_scripts_to_the_sub_subscript() {
    let laid = lay(Node::Styled(Box::new(
        Styled::new(Node::Scripts(Box::new(Scripts {
            base: Node::variable('x'),
            sub: None,
            sup: Some(Node::variable('y')),
            precedes: false,
        })))
        .with_style(MathStyle::SubSymbol),
    )));
    close(glyph(&laid, 'x').size, 10.0);
    close(glyph(&laid, 'y').size, script_script_size());
}

#[test]
fn a_matrix_moves_between_the_three_line_alignments() {
    let build = |vertical| {
        let mut matrix = Matrix::empty(3, 2);
        matrix.rows[0][0] = Node::Row(vec![Node::symbol('1', Class::Ord)]);
        matrix.rows[1][0] = Node::Row(vec![Node::symbol('3', Class::Ord)]);
        matrix.rows[2][0] = Node::Row(vec![Node::symbol('5', Class::Ord)]);
        matrix.rows[0][1] = Node::Row(vec![Node::symbol('2', Class::Ord)]);
        matrix.rows[1][1] = Node::Row(vec![Node::symbol('4', Class::Ord)]);
        matrix.rows[2][1] = Node::Row(vec![Node::symbol('6', Class::Ord)]);
        matrix.delims = Some((Delim::None, Delim::None));
        matrix.stack_align = vertical;
        Node::Matrix(Box::new(matrix))
    };
    let top = glyph(&lay(build(VerticalAlign::Top)), '1').y;
    let middle = glyph(&lay(build(VerticalAlign::Center)), '3').y;
    let bottom = glyph(&lay(build(VerticalAlign::Bottom)), '5').y;
    close(top, 0.0);
    close(middle, 0.0);
    close(bottom, 0.0);
    // The first row sits one line lower in the centred table than in the top-aligned one.
    let first = |vertical| glyph(&lay(build(vertical)), '1').y;
    close(first(VerticalAlign::Top), 0.0);
    close(first(VerticalAlign::Center), -15.0);
    close(first(VerticalAlign::Bottom), -30.0);
}

/// Whether the box tree draws a stroke, which the path-drawn accents use.
fn has_stroke(node: &LBox) -> bool {
    let mut found = false;
    walk(node, &mut |part| {
        found |= matches!(part, LBox::Stroke { .. })
    });
    found
}

#[test]
fn a_pre_script_sits_left_of_its_base() {
    let boxes = lay(Node::Scripts(Box::new(Scripts::attach_preceding(
        Node::variable('x'),
        Some(Node::variable('i')),
        Some(Node::variable('2')),
    ))));
    let base = glyph(&boxes, 'x');
    let sub = glyph(&boxes, 'i');
    let sup = glyph(&boxes, '2');
    assert!(
        sub.x < base.x && sup.x < base.x,
        "the scripts start at {} and {}, the base at {}",
        sub.x,
        sup.x,
        base.x
    );
    // The base follows the widest script and the script kern.
    let widest = ApproxMetrics
        .advance('i', Font::Italic)
        .max(ApproxMetrics.advance('2', Font::Upright))
        * script_size();
    close(base.x, widest + pct(spacing().script_kern));
}

#[test]
fn a_small_fraction_sets_its_slots_a_preset_down() {
    let full = lay(Node::Frac(Box::new(Frac::new(
        Node::variable('a'),
        Node::variable('b'),
    ))));
    let small = lay(Node::Frac(Box::new(Frac {
        small: true,
        ..Frac::new(Node::variable('a'), Node::variable('b'))
    })));
    let full_a = glyph(&full, 'a').size;
    let small_a = glyph(&small, 'a').size;
    assert!(
        small_a < full_a,
        "the reduced fraction sets its slot at {small_a} instead of {full_a}"
    );
}

#[test]
fn a_labeled_arrow_puts_its_labels_above_and_below_the_arrow() {
    let boxes = lay(Node::LabeledArrow(Box::new(LabeledArrow {
        arrow: ArrowKind::Right,
        over: Some(Node::variable('u')),
        under: Some(Node::variable('l')),
    })));
    let arrow = glyph(&boxes, '\u{2192}');
    let over = glyph(&boxes, 'u');
    let under = glyph(&boxes, 'l');
    assert!(
        over.y < arrow.y && arrow.y < under.y,
        "the labels sit at {} and {}, the arrow at {}",
        over.y,
        under.y,
        arrow.y
    );
    assert!(
        arrow.xscale > 1.0,
        "the arrow stretches to the label width, xscale {}",
        arrow.xscale
    );
}

#[test]
fn a_labeled_arrow_keeps_one_label_on_its_own_side() {
    for (over, under) in [(true, false), (false, true)] {
        let boxes = lay(Node::LabeledArrow(Box::new(LabeledArrow {
            arrow: ArrowKind::Right,
            over: over.then(|| Node::variable('u')),
            under: under.then(|| Node::variable('l')),
        })));
        let arrow = glyph(&boxes, '\u{2192}');
        if over {
            assert!(glyph(&boxes, 'u').y < arrow.y);
        } else {
            assert!(glyph(&boxes, 'l').y > arrow.y);
        }
    }
}

#[test]
fn the_path_drawn_accents_have_ink() {
    for kind in [
        AccentKind::Arc,
        AccentKind::JointStatus,
        AccentKind::StrikeUp,
        AccentKind::StrikeDown,
        AccentKind::CrossStrike,
    ] {
        let boxes = lay(Node::Accent(Box::new(Accent {
            kind,
            base: Node::variable('x'),
            under: false,
        })));
        assert!(has_stroke(&boxes), "{kind:?} draws no stroke");
    }
    for kind in [
        AccentKind::HarpoonRight,
        AccentKind::HarpoonLeft,
        AccentKind::DoubleArrow,
    ] {
        let boxes = lay(Node::Accent(Box::new(Accent {
            kind,
            base: Node::variable('x'),
            under: false,
        })));
        assert!(boxes.height() > 0.0, "{kind:?} draws nothing");
    }
}

#[test]
fn the_area_volume_and_loop_integrals_lay_out_as_large_operators() {
    for ch in ['\u{222F}', '\u{2230}', '\u{2232}', '\u{2233}'] {
        let boxes = lay(Node::Big(Box::new(BigOp {
            base: Node::row([Node::symbol(ch, Class::Op)]),
            sub: Some(Node::variable('i')),
            sup: Some(Node::variable('n')),
            limits: false,
        })));
        let glyph = glyph(&boxes, ch);
        close(glyph.size, symbol_size());
    }
}

#[test]
fn a_nudge_shifts_the_glyph_without_changing_the_row_width() {
    let plain = lay(Node::variable('x'));
    let nudged = lay(Node::Styled(Box::new(
        Styled::new(Node::variable('x')).with_nudge(mt_core::Nudge::new(16, 32)),
    )));
    let before = glyph(&plain, 'x');
    let after = glyph(&nudged, 'x');
    close(after.x - before.x, 0.5);
    // The stream counts a positive vertical offset upwards while box coordinates grow down.
    close(after.y - before.y, -1.0);
    close(nudged.width(), plain.width());
}

#[test]
fn a_nudge_moves_the_caret_anchors_with_its_glyphs() {
    let math = Math::new(Node::row([Node::Styled(Box::new(
        Styled::new(Node::row([Node::variable('x')])).with_nudge(mt_core::Nudge::new(32, 0)),
    ))]));
    let (_, anchors) = mt_layout::layout_with_anchors(&math, &ApproxMetrics, &style());
    let inner = anchors
        .iter()
        .find(|anchor| anchor.path == mt_core::Path::root().child(0).child(0))
        .expect("the row inside the wrapper has an anchor");
    close(inner.origin.0, 1.0);
}
