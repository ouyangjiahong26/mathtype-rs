//! Editing model: where the caret sits in the equation tree, how typing and palette commands
//! mutate it, and how those mutations are undone.
//!
//! The model is deliberately independent of any windowing toolkit: it owns an [`mt_core::Math`]
//! plus a caret, and every command returns nothing but leaves the state consistent.
//!
//! ```
//! use mt_edit::{Editor, Template};
//!
//! let mut editor = Editor::new();
//! editor.insert_char('a');
//! editor.insert_template(Template::Fraction);
//! editor.insert_char('1');
//! assert_eq!(editor.math().body.slot_count(), 2);
//! ```

pub mod palette;

use mt_core::{
    Accent, AccentKind, ArrowKind, BigOp, Char, Class, Delim, Fence, FenceAlign, Font, Frac,
    FracKind, LineStyle, Math, MathStyle, Matrix, MatrixKind, Node, Nudge, Path, Row, Scripts,
    Side, Size, Space, Sqrt, StyleRef, Styled, TextRun, VerticalAlign,
};

pub use palette::{Palette, PaletteItem, PaletteKind, category_palettes, palettes};

/// Number of undo steps kept.
const HISTORY_LIMIT: usize = 256;

/// Caret position: a row, plus the insertion index inside that row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// Path of the row the caret sits in.
    pub path: Path,
    /// Insertion index inside that row, `0..=row.len()`.
    pub index: usize,
}

impl Cursor {
    /// Caret at the start of the equation body.
    pub fn start() -> Self {
        Self {
            path: Path::root(),
            index: 0,
        }
    }

    /// Caret inside the slot `slot` of the node at `path`, at the start of that slot's row.
    pub fn in_slot(path: &Path, slot: usize) -> Self {
        Self {
            path: path.child(slot),
            index: 0,
        }
    }

    /// Caret in the current row, moved to `index`.
    pub fn at(&self, index: usize) -> Self {
        Self {
            path: self.path.clone(),
            index,
        }
    }
}

/// A template the palette can insert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Template {
    /// Stacked fraction with a rule.
    Fraction,
    /// Stacked fraction whose slots are set one size preset down.
    SmallFraction,
    /// Stacked fraction with a diagonal rule.
    DiagonalFraction,
    /// Diagonal fraction whose slots are set one size preset down.
    SmallDiagonalFraction,
    /// Fraction written inline with a slash.
    SlashFraction,
    /// Binomial coefficient, stacked without a rule.
    Binomial,
    /// Square root.
    SquareRoot,
    /// Root with an index slot.
    NthRoot,
    /// Long division, without a quotient.
    LongDivision,
    /// Long division with a quotient slot.
    LongDivisionWithQuotient,
    /// Right superscript.
    Superscript,
    /// Right subscript.
    Subscript,
    /// Right subscript and superscript.
    SubSuperscript,
    /// Left scripts; the flags say which are present.
    LeftScripts {
        sub: bool,
        sup: bool,
    },
    /// Material stacked above a base.
    LimitAbove,
    /// Material stacked below a base.
    LimitBelow,
    /// Material stacked above and below a base.
    LimitBoth,
    /// Large operator with a limit arrangement.
    BigOp {
        operator: BigOperator,
        limits: bool,
        sub: bool,
        sup: bool,
    },
    /// Large operator whose glyph the author types, with a limit arrangement.
    LargeOperator {
        limits: bool,
        sub: bool,
        sup: bool,
    },
    OverBar,
    UnderBar,
    OverBrace,
    UnderBrace,
    OverArrow,
    UnderArrow,
    /// Horizontal brace or bracket with a label slot on the construct's side.
    LabeledBrace(AccentKind),
    /// Delimiters around a body.
    Fence(Delim, Delim),
    /// A full bra-ket: angle brackets around two arguments separated by a vertical bar.
    BraKet,
    /// Table with the given shape.
    Matrix {
        rows: usize,
        cols: usize,
        kind: MatrixKind,
        delims: Option<(Delim, Delim)>,
    },
    /// Accent over a base.
    Accent(AccentKind),
    /// Accent drawn under a base, such as the under-dot group.
    UnderAccent(AccentKind),
    /// Arrow carrying text above, below or on both sides.
    LabeledArrow {
        arrow: ArrowKind,
        over: bool,
        under: bool,
    },
    /// Upright function name followed by an empty argument.
    Function(&'static str),
    /// Vertical stack of rows, centred.
    Pile,
}

/// The large operators the template palette inserts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BigOperator {
    Sum,
    Product,
    Coproduct,
    Intersection,
    Union,
    Integral,
    DoubleIntegral,
    TripleIntegral,
    ContourIntegral,
    AreaIntegral,
    VolumeIntegral,
    CounterClockwiseLoop,
    ClockwiseLoop,
}

impl BigOperator {
    /// The character the operator is drawn from.
    pub fn char(self) -> char {
        match self {
            BigOperator::Sum => '\u{2211}',
            BigOperator::Product => '\u{220F}',
            BigOperator::Coproduct => '\u{2210}',
            BigOperator::Intersection => '\u{22C2}',
            BigOperator::Union => '\u{22C3}',
            BigOperator::Integral => '\u{222B}',
            BigOperator::DoubleIntegral => '\u{222C}',
            BigOperator::TripleIntegral => '\u{222D}',
            BigOperator::ContourIntegral => '\u{222E}',
            BigOperator::AreaIntegral => '\u{222F}',
            BigOperator::VolumeIntegral => '\u{2230}',
            BigOperator::CounterClockwiseLoop => '\u{2233}',
            BigOperator::ClockwiseLoop => '\u{2232}',
        }
    }

    /// Stable command key used by diagnostics and the palette sheet. The application's language
    /// table supplies the text users see.
    pub fn name(self) -> &'static str {
        match self {
            BigOperator::Sum => "summation",
            BigOperator::Product => "product",
            BigOperator::Coproduct => "coproduct",
            BigOperator::Intersection => "intersection",
            BigOperator::Union => "union",
            BigOperator::Integral => "integral",
            BigOperator::DoubleIntegral => "double integral",
            BigOperator::TripleIntegral => "triple integral",
            BigOperator::ContourIntegral => "contour integral",
            BigOperator::AreaIntegral => "area integral",
            BigOperator::VolumeIntegral => "volume integral",
            BigOperator::CounterClockwiseLoop => "counter-clockwise loop integral",
            BigOperator::ClockwiseLoop => "clockwise loop integral",
        }
    }
}

impl Template {
    /// Build the node and report the slot path the caret should move to, relative to the node.
    pub fn build(self) -> (Node, Vec<usize>) {
        match self {
            Template::Fraction => (fraction(FracKind::Bar, false), vec![0]),
            Template::SmallFraction => (fraction(FracKind::Bar, true), vec![0]),
            Template::DiagonalFraction => (fraction(FracKind::Slash, false), vec![0]),
            Template::SmallDiagonalFraction => (fraction(FracKind::Slash, true), vec![0]),
            Template::SlashFraction => (fraction(FracKind::Linear, false), vec![0]),
            Template::Binomial => (fraction(FracKind::NoBar, false), vec![0]),
            Template::SquareRoot => (Node::Sqrt(Box::new(Sqrt::square(Node::empty()))), vec![0]),
            Template::NthRoot => (
                Node::Sqrt(Box::new(Sqrt::nth(Node::empty(), Node::empty()))),
                vec![1],
            ),
            Template::LongDivision => (long_division(false), vec![0]),
            Template::LongDivisionWithQuotient => (long_division(true), vec![0]),
            Template::Superscript => (
                Node::Scripts(Box::new(Scripts {
                    base: Node::empty(),
                    sub: None,
                    sup: Some(Node::empty()),
                    precedes: false,
                })),
                vec![2],
            ),
            Template::Subscript => (
                Node::Scripts(Box::new(Scripts {
                    base: Node::empty(),
                    sub: Some(Node::empty()),
                    sup: None,
                    precedes: false,
                })),
                vec![1],
            ),
            Template::SubSuperscript => (
                Node::Scripts(Box::new(Scripts {
                    base: Node::empty(),
                    sub: Some(Node::empty()),
                    sup: Some(Node::empty()),
                    precedes: false,
                })),
                vec![0],
            ),
            Template::LeftScripts { sub, sup } => (
                Node::Scripts(Box::new(Scripts::attach_preceding(
                    Node::empty(),
                    sub.then(Node::empty),
                    sup.then(Node::empty),
                ))),
                vec![0],
            ),
            Template::LimitBelow => (limits(false, true), vec![0]),
            Template::LimitAbove => (limits(true, false), vec![0]),
            Template::LimitBoth => (limits(true, true), vec![0]),
            Template::BigOp {
                operator,
                limits,
                sub,
                sup,
            } => (big_op(operator.char(), limits, sub, sup), vec![0]),
            Template::LargeOperator { limits, sub, sup } => (
                Node::Big(Box::new(BigOp {
                    base: Node::empty(),
                    sub: sub.then(Node::empty),
                    sup: sup.then(Node::empty),
                    limits,
                })),
                vec![0],
            ),
            Template::OverBar => (accent(AccentKind::Bar, false), vec![0]),
            Template::UnderBar => (accent(AccentKind::Bar, true), vec![0]),
            Template::OverBrace => (accent(AccentKind::OverBrace, false), vec![0]),
            Template::UnderBrace => (accent(AccentKind::UnderBrace, true), vec![0]),
            Template::OverArrow => (accent(AccentKind::ArrowRight, false), vec![0]),
            Template::UnderArrow => (accent(AccentKind::ArrowRight, true), vec![0]),
            Template::LabeledBrace(kind) => (labeled_brace(kind), vec![0]),
            Template::Fence(open, close) => (fence(open, close), vec![0]),
            Template::BraKet => (
                Node::Fence(Box::new(Fence {
                    open: Delim::Angle,
                    close: Delim::Angle,
                    body: Node::row([Node::empty(), Node::symbol('|', Class::Ord), Node::empty()]),
                    align: FenceAlign::Axis,
                })),
                vec![0, 0],
            ),
            Template::Matrix {
                rows,
                cols,
                kind,
                delims,
            } => {
                let mut matrix = Matrix::empty(rows.max(1), cols.max(1));
                matrix.delims = delims;
                matrix.kind = kind;
                matrix.align = default_alignment(kind);
                // An array template draws its cells' lines, as it always has.
                if kind == MatrixKind::Array {
                    matrix.row_lines.fill(LineStyle::Solid);
                    matrix.col_lines.fill(LineStyle::Solid);
                }
                (Node::Matrix(Box::new(matrix)), vec![0])
            }
            Template::Accent(kind) => (accent(kind, false), vec![0]),
            Template::UnderAccent(kind) => (accent(kind, true), vec![0]),
            Template::LabeledArrow { arrow, over, under } => (
                Node::LabeledArrow(Box::new(mt_core::LabeledArrow {
                    arrow,
                    over: over.then(Node::empty),
                    under: under.then(Node::empty),
                })),
                vec![0],
            ),
            Template::Function(name) => (
                Node::row([
                    Node::Text(Box::new(TextRun {
                        text: name.to_owned(),
                        font: Font::Upright,
                    })),
                    Node::Fence(Box::new(Fence {
                        open: Delim::None,
                        close: Delim::None,
                        body: Node::empty(),
                        align: FenceAlign::Axis,
                    })),
                ]),
                vec![1, 0],
            ),
            Template::Pile => {
                let mut matrix = Matrix::empty(2, 1);
                matrix.kind = MatrixKind::Pile;
                (Node::Matrix(Box::new(matrix)), vec![0])
            }
        }
    }

    /// Stable command key used by diagnostics and the palette sheet. The application's language
    /// table supplies the text users see.
    pub fn name(self) -> &'static str {
        match self {
            Template::Fraction => "fraction",
            Template::SmallFraction => "small fraction",
            Template::DiagonalFraction => "diagonal fraction",
            Template::SmallDiagonalFraction => "small diagonal fraction",
            Template::SlashFraction => "slash fraction",
            Template::Binomial => "binomial",
            Template::SquareRoot => "square root",
            Template::NthRoot => "nth root",
            Template::LongDivision => "long division",
            Template::LongDivisionWithQuotient => "long division with quotient",
            Template::Superscript => "superscript",
            Template::Subscript => "subscript",
            Template::SubSuperscript => "sub and superscript",
            Template::LeftScripts {
                sub: true,
                sup: true,
            } => "left sub and superscript",
            Template::LeftScripts {
                sub: true,
                sup: false,
            } => "left subscript",
            Template::LeftScripts {
                sub: false,
                sup: true,
            } => "left superscript",
            Template::LeftScripts { .. } => "left scripts",
            Template::LimitBelow => "limit below",
            Template::LimitAbove => "limit above",
            Template::LimitBoth => "limits above and below",
            Template::BigOp { operator, .. } => operator.name(),
            Template::LargeOperator {
                limits: false,
                sub: false,
                sup: true,
            } => "large operator with superscript limit",
            Template::LargeOperator {
                limits: false,
                sub: true,
                sup: false,
            } => "large operator with subscript limit",
            Template::LargeOperator {
                limits: false,
                sub: true,
                sup: true,
            } => "large operator with subscript and superscript limits",
            Template::LargeOperator {
                limits: true,
                sub: false,
                sup: true,
            } => "large operator with overscript limit",
            Template::LargeOperator {
                limits: true,
                sub: true,
                sup: false,
            } => "large operator with underscript limit",
            Template::LargeOperator {
                limits: true,
                sub: true,
                sup: true,
            } => "large operator with over- and underscript limits",
            Template::LargeOperator { .. } => "large operator",
            Template::OverBar => "overbar",
            Template::UnderBar => "underbar",
            Template::OverBrace => "overbrace",
            Template::UnderBrace => "underbrace",
            Template::OverArrow => "over arrow",
            Template::UnderArrow => "under arrow",
            Template::LabeledBrace(AccentKind::OverBrace) => "overbrace with label",
            Template::LabeledBrace(AccentKind::UnderBrace) => "underbrace with label",
            Template::LabeledBrace(AccentKind::OverBracket) => "overbracket with label",
            Template::LabeledBrace(AccentKind::UnderBracket) => "underbracket with label",
            Template::LabeledBrace(_) => "labelled brace",
            Template::Fence(..) => "fence",
            Template::BraKet => "bra-ket",
            Template::Matrix { .. } => "matrix",
            Template::Accent(_) => "accent",
            Template::UnderAccent(_) => "under accent",
            Template::LabeledArrow {
                arrow: ArrowKind::Right,
                over: true,
                under: true,
            } => "right arrow with upper and lower labels",
            Template::LabeledArrow {
                arrow: ArrowKind::Right,
                over: true,
                under: false,
            } => "right arrow with upper label",
            Template::LabeledArrow {
                arrow: ArrowKind::Right,
                over: false,
                under: true,
            } => "right arrow with lower label",
            Template::LabeledArrow { .. } => "labelled arrow",
            Template::Function(_) => "function",
            Template::Pile => "pile",
        }
    }
}

fn fraction(kind: FracKind, small: bool) -> Node {
    Node::Frac(Box::new(Frac {
        num: Node::empty(),
        den: Node::empty(),
        kind,
        small,
    }))
}

fn long_division(quotient: bool) -> Node {
    let mut matrix = Matrix::empty(if quotient { 2 } else { 1 }, 1);
    matrix.kind = MatrixKind::LongDivision;
    Node::Matrix(Box::new(matrix))
}

fn limits(over: bool, under: bool) -> Node {
    Node::Limits(Box::new(mt_core::Limits {
        base: Node::empty(),
        under: under.then(Node::empty),
        over: over.then(Node::empty),
        align: Side::Center,
    }))
}

fn labeled_brace(kind: AccentKind) -> Node {
    let under = matches!(kind, AccentKind::UnderBrace | AccentKind::UnderBracket);
    Node::Limits(Box::new(mt_core::Limits {
        base: accent(kind, under),
        under: under.then(Node::empty),
        over: (!under).then(Node::empty),
        align: Side::Center,
    }))
}

fn big_op(op: char, limits: bool, sub: bool, sup: bool) -> Node {
    Node::Big(Box::new(BigOp {
        base: Node::row([Node::symbol(op, Class::Op)]),
        sub: sub.then(Node::empty),
        sup: sup.then(Node::empty),
        limits,
    }))
}

fn accent(kind: AccentKind, under: bool) -> Node {
    Node::Accent(Box::new(Accent {
        kind,
        base: Node::empty(),
        under,
    }))
}

fn fence(open: Delim, close: Delim) -> Node {
    Node::Fence(Box::new(Fence {
        open,
        close,
        body: Node::empty(),
        align: FenceAlign::Axis,
    }))
}

fn default_alignment(kind: MatrixKind) -> Side {
    match kind {
        MatrixKind::Cases | MatrixKind::Aligned => Side::Left,
        _ => Side::Center,
    }
}

/// Editor state: the equation, the caret, an optional selection anchor and the undo history.
#[derive(Clone, Debug)]
pub struct Editor {
    math: Math,
    cursor: Cursor,
    anchor: Option<Cursor>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Font applied to characters typed next, as chosen in the toolbar.
    typing_font: Font,
    /// Size style wrapped around the next node inserted at the caret, as chosen in the toolbar.
    typing_style: Option<MathStyle>,
    /// Size on top of the class, as chosen by the smaller and larger commands or by Other Size.
    typing_size: Option<Size>,
    /// User style recorded on the next characters typed.
    typing_style_ref: Option<StyleRef>,
    /// Atom class forced on the next characters typed, as the function style does.
    typing_class: Option<Class>,
    /// Function names typing recognises in the math style. The caller supplies the list.
    recognized_functions: Vec<String>,
    /// Whether typed letters take automatic styles, as they do in the math style. An explicit
    /// style command clears it until the math style is chosen again.
    automatic_style: bool,
    /// Whether letters typed next take their Greek counterpart, as the Greek style does.
    typing_greek: bool,
    /// A style the next typed character takes instead of the recorded one (manual 5.2.3).
    one_shot: Option<OneShot>,
}

/// A one-shot style: the style of the next character only, leaving the current style alone.
///
/// The names follow the style menu, whose commands the one-shots reuse (manual 5.2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OneShot {
    /// Letters map to Greek, anything else takes the Symbol face.
    GreekSymbol,
    VectorMatrix,
    User1,
    User2,
}

/// 归约到一行之内的选区，见 [`Editor::selection_target`]。
struct Reduced {
    /// 目标行的路径。
    path: Path,
    start: usize,
    end: usize,
    /// 光标是否在锚点之后。
    forward: bool,
}

/// What the fence alignment command acts on.
enum FenceTarget {
    /// A fence template node.
    Fence(Path),
    /// A table whose delimiters sit on `Matrix::delims`.
    Matrix(Path),
}

#[derive(Clone, Debug)]
struct Snapshot {
    math: Math,
    cursor: Cursor,
    anchor: Option<Cursor>,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

impl Editor {
    /// Empty equation, caret at the start.
    pub fn new() -> Self {
        Self {
            math: Math::new(Node::empty()),
            cursor: Cursor::start(),
            anchor: None,
            undo: Vec::new(),
            redo: Vec::new(),
            typing_font: Font::Italic,
            typing_style: None,
            typing_size: None,
            typing_style_ref: None,
            typing_class: None,
            recognized_functions: Vec::new(),
            automatic_style: true,
            typing_greek: false,
            one_shot: None,
        }
    }

    /// Load an existing equation and put the caret at its start.
    pub fn from_math(mut math: Math) -> Self {
        if !math.body.is_row() {
            math.body = Node::row([math.body]);
        }
        math.body.normalize();
        row_cells(&mut math.body);
        Self {
            math,
            ..Self::new()
        }
    }

    pub fn math(&self) -> &Math {
        &self.math
    }

    /// Whether the equation is placed inline in the host document rather than on a line of its
    /// own.
    pub fn inline(&self) -> bool {
        self.math.inline
    }

    /// Set whether the equation is placed inline, as one undoable step. Returns whether the flag
    /// changed.
    pub fn set_inline(&mut self, inline: bool) -> bool {
        if self.math.inline == inline {
            return false;
        }
        self.push_undo();
        self.math.inline = inline;
        true
    }

    pub fn cursor(&self) -> &Cursor {
        &self.cursor
    }

    pub fn typing_font(&self) -> Font {
        self.typing_font
    }

    /// Choose the font used for characters typed next.
    pub fn set_typing_font(&mut self, font: Font) {
        self.typing_font = font;
        self.typing_greek = false;
        self.one_shot = None;
    }

    /// Whether letters typed next take their Greek counterpart.
    pub fn typing_greek(&self) -> bool {
        self.typing_greek
    }

    /// The one-shot style waiting for the next typed character, if any.
    pub fn one_shot(&self) -> Option<OneShot> {
        self.one_shot
    }

    /// Record a one-shot style: the next character takes it, later ones keep the current style.
    pub fn set_one_shot(&mut self, one_shot: OneShot) {
        self.one_shot = Some(one_shot);
    }

    /// Size preset recorded for the next insertion, if any.
    pub fn typing_style(&self) -> Option<MathStyle> {
        self.typing_style
    }

    /// Size recorded on top of the class for the next insertion, if any.
    pub fn typing_size(&self) -> Option<Size> {
        self.typing_size
    }

    /// User style recorded for the next characters typed.
    pub fn typing_style_ref(&self) -> Option<StyleRef> {
        self.typing_style_ref
    }

    /// Atom class forced on the next characters typed, as the function style does.
    pub fn typing_class(&self) -> Option<Class> {
        self.typing_class
    }

    /// The function names typing recognises, longest match first.
    pub fn recognized_functions(&self) -> &[String] {
        &self.recognized_functions
    }

    /// Replace the function names typing recognises. An empty list turns recognition off.
    pub fn set_recognized_functions(&mut self, functions: Vec<String>) {
        self.recognized_functions = functions;
    }

    /// Whether typed letters take automatic styles. The math style turns this on, an explicit
    /// style command turns it off.
    pub fn automatic_style(&self) -> bool {
        self.automatic_style
    }

    /// The row the caret sits in, if the caret is still valid.
    pub fn row(&self) -> Option<&Row> {
        match self.math.node_at(&self.cursor.path) {
            Some(Node::Row(row)) => Some(row),
            _ => None,
        }
    }

    /// 选区在目标行内的下标区间，没有选区时为 `None`。
    ///
    /// 目标行由 [`Editor::selection_target`] 给出。锚点与光标在同一行时就是这一行内的区间，
    /// 跨槽位时是最近公共祖先行里覆盖两端的区间，见 [`Editor::selection_target`]。
    pub fn selection(&self) -> Option<(usize, usize)> {
        self.selection_target().map(|(_, start, end)| (start, end))
    }

    /// 选区归约后的目标：所在行的路径，以及该行内的半开区间 `start..end`。
    ///
    /// 编辑器保留真实的锚点与光标，继续拖动或回缩时端点按原样还原。选区本身按下面的规则
    /// 归约成一段连续的节点。
    ///
    /// 锚点与光标在同一行时，目标行就是这一行，区间是两个下标之间的部分。路径不同时，
    /// 取两条路径的最近公共祖先行为目标行，把每个端点映射到该行内：端点就在目标行里时取
    /// 它的下标，端点在目标行某个子节点之内时取整个子节点。区间覆盖两端映射的并集，所以
    /// 跨越某个模板的选区总是把这个模板整块选中，不会选到半截模板。
    ///
    /// 删除、剪切、复制、样式、字号、微调、重置微调、替换模板与包裹模板，以及键入、粘贴、
    /// 插入模板等替换选区的操作，都作用在这个归约后的区间上。删除与剪切之后光标落在目标行
    /// 的区间起点，选区消失。样式、字号与微调写到区间内每个节点上，区间内的模板整体受影响。
    /// 复制得到的公式以区间内的节点为主体。这些操作各自是一步撤销，撤销与重做同时还原锚点与光标。
    /// 样式、字号与微调之后选区保持不变，跨槽位的锚点与光标收到目标行的区间两端。
    pub fn selection_target(&self) -> Option<(Path, usize, usize)> {
        self.reduced_selection()
            .map(|reduced| (reduced.path, reduced.start, reduced.end))
    }

    fn reduced_selection(&self) -> Option<Reduced> {
        let anchor = self.anchor.as_ref()?;
        let cursor = &self.cursor;
        if anchor.path == cursor.path {
            let (start, end) = (
                anchor.index.min(cursor.index),
                anchor.index.max(cursor.index),
            );
            return (start != end).then(|| Reduced {
                path: cursor.path.clone(),
                start,
                end,
                forward: cursor.index > anchor.index,
            });
        }
        let (a, b) = (anchor.path.as_slice(), cursor.path.as_slice());
        let mut depth = a.iter().zip(b).take_while(|(x, y)| x == y).count();
        let (path, row) = loop {
            let path: Path = a[..depth].iter().copied().collect();
            if let Some(Node::Row(row)) = self.math.node_at(&path) {
                break (path, row);
            }
            depth = depth.checked_sub(1)?;
        };
        let bounds = |end: &Cursor| -> Option<(usize, usize)> {
            match end.path.as_slice().get(depth) {
                None => (end.index <= row.len()).then_some((end.index, end.index)),
                Some(&child) => (child < row.len()).then_some((child, child + 1)),
            }
        };
        let (a, b) = (bounds(anchor)?, bounds(cursor)?);
        Some(Reduced {
            path,
            start: a.0.min(b.0),
            end: a.1.max(b.1),
            forward: b >= a,
        })
    }

    /// 修改了选区内的节点之后，把跨路径的锚点与光标收到目标行的区间两端。
    ///
    /// 样式与微调会把节点包进新的外层，原先指向模板内部槽位的路径随之失效。收到目标行里
    /// 的端点仍然是良构的位置，选区保持不变，方向也保持。同一行内的选区原样不动。
    fn settle_selection(&mut self, reduced: &Reduced) {
        if self
            .anchor
            .as_ref()
            .is_some_and(|anchor| anchor.path != self.cursor.path)
        {
            let (from, to) = if reduced.forward {
                (reduced.start, reduced.end)
            } else {
                (reduced.end, reduced.start)
            };
            self.anchor = Some(Cursor {
                path: reduced.path.clone(),
                index: from,
            });
            self.cursor = Cursor {
                path: reduced.path.clone(),
                index: to,
            };
        }
    }

    /// Drop the selection anchor.
    pub fn clear_selection(&mut self) {
        self.anchor = None;
    }

    /// Place the caret, for click-to-position and other non-keyboard navigation.
    pub fn set_cursor(&mut self, cursor: Cursor) {
        let valid = matches!(self.math.node_at(&cursor.path), Some(Node::Row(row)) if cursor.index <= row.len());
        if valid {
            self.cursor = cursor;
            self.anchor = None;
        }
    }

    /// Place the caret and extend the selection from where it already was.
    pub fn extend_to(&mut self, cursor: Cursor) {
        let valid = matches!(self.math.node_at(&cursor.path), Some(Node::Row(row)) if cursor.index <= row.len());
        if valid {
            self.select_to(cursor);
        }
    }

    /// Extend the selection to the current caret.
    pub fn select_to(&mut self, cursor: Cursor) {
        if self.anchor.is_none() {
            self.anchor = Some(self.cursor.clone());
        }
        self.cursor = cursor;
    }

    /// Select the whole equation as one range, the way Select All does.
    ///
    /// The root row is taken whole, so a template counts as one item and the selection never
    /// reaches inside it. An equation with nothing in it has no range to select.
    pub fn select_all(&mut self) {
        let end = match self.math.node_at(&Path::root()) {
            Some(Node::Row(row)) => row.len(),
            _ => 0,
        };
        self.cursor = Cursor {
            path: Path::root(),
            index: end,
        };
        self.anchor = Some(Cursor {
            path: Path::root(),
            index: 0,
        });
    }

    /// The selected items as an equation of their own, for the commands that act on a selection.
    pub fn selected_math(&self) -> Option<Math> {
        let (path, start, end) = self.selection_target()?;
        let Some(Node::Row(row)) = self.math.node_at(&path) else {
            return None;
        };
        Some(
            Math::new(Node::row(row[start..end].to_vec()))
                .with_style(self.math.style)
                .with_inline(self.math.inline),
        )
    }

    /// Delete the selected items, reporting whether anything was removed.
    pub fn delete_selection(&mut self) -> bool {
        if self.selection().is_none() {
            return false;
        }
        self.push_undo();
        self.delete_selection_in_place();
        true
    }

    // ---- mutation ----------------------------------------------------------------------

    /// Insert a character, classifying it the way an author expects from a keyboard.
    ///
    /// A one-shot style, and the Greek style's letter mapping, decide this character alone.
    /// The recorded face, class and user style apply to every other character.
    pub fn insert_char(&mut self, ch: char) -> bool {
        let node = match self.one_shot.take() {
            Some(OneShot::GreekSymbol) => greek_node(ch),
            Some(OneShot::VectorMatrix) => classify(ch, Font::Bold),
            Some(OneShot::User1) => {
                classify(ch, self.typing_font).map(|node| with_style_ref(node, StyleRef::User1))
            }
            Some(OneShot::User2) => {
                classify(ch, self.typing_font).map(|node| with_style_ref(node, StyleRef::User2))
            }
            None => {
                let mut node = if self.typing_greek {
                    greek_node(ch)
                } else {
                    classify(ch, self.typing_font)
                };
                if let (Some(class), Some(Node::Char(character))) =
                    (self.typing_class, node.as_mut())
                {
                    character.class = class;
                }
                if let Some(Node::Char(character)) = node.as_mut() {
                    character.style_ref = self.typing_style_ref;
                }
                node
            }
        };
        let Some(node) = node else {
            return false;
        };
        self.insert_node(node);
        if self.automatic_style && ch.is_alphabetic() {
            self.recognize_functions();
        }
        true
    }

    /// Give the alphabetic run ending at the caret the styles the function list calls for.
    ///
    /// The run is the consecutive characters before the caret that automatic typing could have
    /// produced. Its longest prefix that names a recognised function becomes the function style,
    /// upright in the operator class. The rest stays in the variable style. A run with no
    /// recognised prefix returns to the variable style, which also undoes a recognition left
    /// behind after a backspace.
    fn recognize_functions(&mut self) {
        if self.recognized_functions.is_empty() {
            return;
        }
        let variable_font = self.typing_font;
        let path = self.cursor.path.clone();
        let Some(Node::Row(row)) = self.math.node_at(&path) else {
            return;
        };
        let end = self.cursor.index.min(row.len());
        let mut start = end;
        while start > 0 {
            if run_char(&row[start - 1], variable_font).is_none() {
                break;
            }
            start -= 1;
        }
        if start == end {
            return;
        }
        let text: String = row[start..end]
            .iter()
            .filter_map(|node| run_char(node, variable_font).map(|character| character.ch))
            .collect();
        let matched = self
            .recognized_functions
            .iter()
            .filter(|name| text.starts_with(name.as_str()))
            .map(String::len)
            .max()
            .unwrap_or(0);
        let Some(Node::Row(row)) = self.math.node_at_mut(&path) else {
            return;
        };
        let mut consumed = 0;
        for node in &mut row[start..end] {
            let Some(character) = run_char_mut(node) else {
                continue;
            };
            let length = character.ch.len_utf8();
            if consumed + length <= matched {
                character.class = Class::Op;
                character.font = Font::Upright;
            } else {
                character.class = Class::Ord;
                character.font = variable_font;
            }
            consumed += length;
        }
    }

    /// Insert a character with an explicit class and font, as palette symbols do.
    pub fn insert_symbol(&mut self, ch: char, class: Class, font: Font) {
        self.insert_node(Node::Char(Char::new(ch, class, font)));
    }

    /// Insert literal upright text, e.g. a function name.
    pub fn insert_text(&mut self, text: &str) {
        let node = Node::Text(Box::new(TextRun {
            text: text.to_owned(),
            font: Font::Upright,
        }));
        self.insert_node(node);
    }

    /// Insert an explicit space of the given kind.
    pub fn insert_space(&mut self, space: Space) {
        self.insert_node(Node::Space(space));
    }

    /// Insert an alignment point at the caret.
    pub fn insert_align(&mut self) {
        self.insert_node(Node::Align);
    }

    /// Insert a node at the caret and move past it.
    pub fn insert_node(&mut self, node: Node) {
        let node = if self.typing_style.is_some() || self.typing_size.is_some() {
            let mut styled = Styled::new(node);
            if let Some(style) = self.typing_style {
                styled = styled.with_style(style);
            }
            if let Some(size) = self.typing_size {
                styled = styled.with_size(size);
            }
            Node::Styled(Box::new(styled))
        } else {
            node
        };
        self.insert_raw(node);
    }

    fn insert_raw(&mut self, mut node: Node) {
        row_cells(&mut node);
        self.push_undo();
        self.delete_selection_in_place();
        let index = self.cursor.index;
        if let Some(Node::Row(row)) = self.math.node_at_mut(&self.cursor.path) {
            let index = index.min(row.len());
            row.insert(index, node);
            self.cursor.index = index + 1;
            self.anchor = None;
        }
    }

    /// Insert a table of cells as a matrix at the caret, replacing any selection.
    pub fn insert_matrix(&mut self, rows: Vec<Vec<Node>>) {
        let row_count = rows.len();
        let column_count = rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut matrix = Matrix::empty(row_count, column_count);
        matrix.rows = rows;
        self.insert_raw(Node::Matrix(Box::new(matrix)));
    }

    /// Insert another equation's body at the caret as one undo step, replacing any selection.
    ///
    /// This is what a paste does (manual 6.9, 8.3.2): the clipboard's equation goes in at the
    /// insertion point, so pasting twice yields two copies instead of replacing the equation.
    /// Reports whether anything was inserted, which an empty clipboard equation is not.
    pub fn insert_math(&mut self, math: &Math) -> bool {
        let nodes: Vec<Node> = match &math.body {
            Node::Row(row) => row.clone(),
            other => vec![other.clone()],
        };
        if nodes.is_empty() {
            return false;
        }
        self.push_undo();
        self.delete_selection_in_place();
        let index = self.cursor.index;
        let Some(Node::Row(row)) = self.math.node_at_mut(&self.cursor.path) else {
            self.pop_undo();
            return false;
        };
        let index = index.min(row.len());
        let count = nodes.len();
        for (offset, node) in nodes.into_iter().enumerate() {
            row.insert(index + offset, node);
        }
        self.cursor.index = index + count;
        self.anchor = None;
        true
    }

    /// Insert a template, put the caret in its entry slot and select the old selection into it.
    pub fn insert_template(&mut self, template: Template) {
        self.push_undo();
        let selected = self.take_selection();
        let (node, entry) = template.build();
        let index = self.cursor.index;
        if let Some(Node::Row(row)) = self.math.node_at_mut(&self.cursor.path) {
            let index = index.min(row.len());
            row.insert(index, node);
            let node_path = self.cursor.path.child(index);
            let mut target = node_path;
            for slot in &entry {
                target = target.child(*slot);
            }
            if let Some(selected) = selected {
                if !entry.is_empty() {
                    // Walk the full entry path so nested templates keep their surrounding slots.
                    if let Some(slot) = self.math.node_at_mut(&target) {
                        *slot = Node::Row(selected);
                    }
                }
            }
            self.cursor = Cursor {
                path: target,
                index: 0,
            };
            self.anchor = None;
        }
    }

    /// Apply a template around the current selection, keeping the selection as its content.
    pub fn wrap_with(&mut self, template: Template) {
        self.insert_template(template);
    }

    /// Replace the template the caret sits in, or the template the selection covers, with
    /// `template`, moving slot contents over in slot order.
    ///
    /// Content moves by slot order, except where a target slot is fixed decoration. A function
    /// row takes the first source slot in its argument body. A large operator keeps its operator,
    /// the first source slot follows it in the base row, and the rest fill the limits. A target
    /// with fewer content slots drops the extra source slots, a target with more slots leaves the
    /// extras empty. The caret lands in the target's entry slot. Reports whether anything was
    /// replaced.
    pub fn replace_template(&mut self, template: Template) -> bool {
        let Some(path) = self.template_to_replace() else {
            return false;
        };
        let Some(source) = self.math.node_at(&path).cloned() else {
            return false;
        };
        let (mut node, entry) = template.build();
        let mut entry_path = Path::root();
        for slot in &entry {
            entry_path = entry_path.child(*slot);
        }
        if node.is_row() {
            // A row target (a function) keeps its fixed parts: only the entry slot takes content.
            if let Some(content) = source.slot(0).cloned() {
                if let Some(slot) = node.node_at_mut(&entry_path) {
                    *slot = content;
                }
            }
        } else if matches!(node, Node::Big(_)) {
            // The operator is fixed in slot 0 of both source and target: source content follows
            // the target operator in the base row, slots 1 and 2 take the limits.
            let base_content = match &source {
                Node::Big(source_big) => match &source_big.base {
                    Node::Row(row) => row.iter().skip(1).cloned().collect::<Vec<_>>(),
                    _ => Vec::new(),
                },
                other => match other.slot(0).cloned() {
                    Some(Node::Row(row)) => row,
                    Some(item) => vec![item],
                    None => Vec::new(),
                },
            };
            if let Some(Node::Row(base)) = node.slot_mut(0) {
                base.extend(base_content);
            }
            for index in 1..source.slot_count().min(3) {
                if let Some(content) = source.slot(index).cloned() {
                    if let Some(slot) = node.slot_mut(index) {
                        *slot = content;
                    }
                }
            }
        } else {
            for index in 0..source.slot_count() {
                if let Some(content) = source.slot(index).cloned() {
                    if let Some(slot) = node.slot_mut(index) {
                        *slot = content;
                    }
                }
            }
        }
        self.push_undo();
        if self.math.body.replace_at(&path, node).is_none() {
            self.pop_undo();
            return false;
        }
        let mut target = path;
        for slot in &entry {
            target = target.child(*slot);
        }
        self.cursor = Cursor {
            path: target,
            index: 0,
        };
        self.anchor = None;
        true
    }

    /// Path of the template a replacement should target, if any.
    fn template_to_replace(&self) -> Option<Path> {
        if let Some((row, start, end)) = self.selection_target() {
            if end != start + 1 {
                return None;
            }
            let path = row.child(start);
            return self
                .math
                .node_at(&path)
                .is_some_and(is_template)
                .then_some(path);
        }
        let (owner, _slot) = self.cursor.path.split_last()?;
        self.math
            .node_at(&owner)
            .is_some_and(is_template)
            .then(|| owner.clone())
    }

    /// Typing that replaces the selection, returning the removed nodes.
    fn take_selection(&mut self) -> Option<Vec<Node>> {
        let (path, start, end) = self.selection_target()?;
        let removed = match self.math.node_at_mut(&path) {
            Some(Node::Row(row)) => row.drain(start..end).collect::<Vec<_>>(),
            _ => return None,
        };
        self.cursor = Cursor { path, index: start };
        self.anchor = None;
        Some(removed)
    }

    fn delete_selection_in_place(&mut self) {
        if let Some((path, start, end)) = self.selection_target() {
            if let Some(Node::Row(row)) = self.math.node_at_mut(&path) {
                row.drain(start..end);
                self.cursor = Cursor { path, index: start };
            }
            self.anchor = None;
        }
    }

    /// Delete the item before the caret, or leave an empty template behind.
    pub fn backspace(&mut self) -> bool {
        if self.selection().is_some() {
            self.push_undo();
            self.delete_selection_in_place();
            return true;
        }
        if self.cursor.index > 0 {
            self.push_undo();
            if let Some(Node::Row(row)) = self.math.node_at_mut(&self.cursor.path) {
                let index = self.cursor.index - 1;
                if index < row.len() {
                    row.remove(index);
                    self.cursor.index = index;
                    return true;
                }
            }
            return false;
        }
        self.leave_empty_template()
    }

    /// Delete the item after the caret.
    pub fn delete(&mut self) -> bool {
        if self.selection().is_some() {
            self.push_undo();
            self.delete_selection_in_place();
            return true;
        }
        self.push_undo();
        if let Some(Node::Row(row)) = self.math.node_at_mut(&self.cursor.path) {
            if self.cursor.index < row.len() {
                row.remove(self.cursor.index);
                return true;
            }
        }
        self.pop_undo();
        false
    }

    /// When the caret sits at the start of an empty slot, remove the owning template and put the
    /// caret where the template was. Reports whether anything was removed.
    fn leave_empty_template(&mut self) -> bool {
        let Some((owner_path, _slot)) = self.cursor.path.split_last() else {
            return false;
        };
        if !matches!(self.math.node_at(&self.cursor.path), Some(Node::Row(row)) if row.is_empty()) {
            return false;
        }
        // The owning template sits in the row named by dropping one more index.
        let Some((row_path, owner_index)) = owner_path.split_last() else {
            return false;
        };
        // A template is removable exactly when every slot it owns is still empty. Asking the node's
        // own slot interface keeps this in step with any template added to `mt-core` later; the
        // owner cannot be a plain row, which is not a template and is left in place.
        let removable = self.math.node_at(&owner_path).is_some_and(|owner| {
            !owner.is_row()
                && !owner.slots().is_empty()
                && owner.slots().iter().all(|slot| slot.is_empty_slot())
        });
        if !removable {
            return false;
        }
        self.push_undo();
        if let Some(Node::Row(row)) = self.math.node_at_mut(&row_path) {
            if owner_index < row.len() {
                row.remove(owner_index);
                self.cursor = Cursor {
                    path: row_path,
                    index: owner_index,
                };
                self.anchor = None;
                return true;
            }
        }
        self.pop_undo();
        false
    }

    // ---- navigation --------------------------------------------------------------------

    /// Move one position left, entering the construct to the left or leaving the current slot.
    pub fn move_left(&mut self) {
        self.anchor = None;
        self.step_left();
    }

    /// 光标左移一个位置并保留选区锚点。
    ///
    /// 模板算一项：越过它时整块选中，不进入它的槽位。光标在槽位行首时越出槽位，落在槽位所属
    /// 模板左侧，锚点留在原处，选区按 [`Editor::selection_target`] 归约成覆盖该模板的区间。
    pub fn extend_left(&mut self) {
        if self.cursor.index == 0 {
            self.extend_out_of_slot(true);
            return;
        }
        let before = self.cursor.clone();
        self.cursor.index -= 1;
        self.anchor.get_or_insert(before);
    }

    /// 光标右移一个位置并保留选区锚点。光标在槽位行尾时越出槽位，落在所属模板右侧。
    pub fn extend_right(&mut self) {
        let len = self.row().map_or(0, Row::len);
        if self.cursor.index >= len {
            self.extend_out_of_slot(false);
            return;
        }
        let before = self.cursor.clone();
        self.cursor.index += 1;
        self.anchor.get_or_insert(before);
    }

    /// 光标跳到上一个词的词首并保留选区锚点。光标在行首时越出槽位，同 [`Editor::extend_left`]。
    pub fn extend_word_left(&mut self) {
        if self.cursor.index == 0 {
            self.extend_out_of_slot(true);
            return;
        }
        let before = self.cursor.clone();
        self.step_word_left();
        self.anchor.get_or_insert(before);
    }

    /// 光标跳到下一个词的词尾并保留选区锚点。光标在行尾时越出槽位，同 [`Editor::extend_right`]。
    pub fn extend_word_right(&mut self) {
        let len = self.row().map_or(0, Row::len);
        if self.cursor.index >= len {
            self.extend_out_of_slot(false);
            return;
        }
        let before = self.cursor.clone();
        self.step_word_right();
        self.anchor.get_or_insert(before);
    }

    /// 垂直扩选：光标移到相邻槽位并保留选区锚点，没有锚点时以移动前的光标为锚点。
    ///
    /// 选区按 [`Editor::selection_target`] 归约，所以从分子扩到分母选中整个分式。光标回到
    /// 锚点所在的槽位时回到锚点的位置，选区随之收缩为空。光标没有可去的相邻槽位时什么也不做。
    pub fn extend_vertical(&mut self, up: bool) {
        let before = self.cursor.clone();
        self.step_vertical(up);
        if self.cursor == before {
            return;
        }
        let anchor = self.anchor.get_or_insert(before);
        if anchor.path == self.cursor.path {
            self.cursor.index = anchor.index;
        }
    }

    /// 光标越出当前槽位，落在所属模板的左侧或右侧，同时保留选区锚点。
    ///
    /// 光标所在行的祖先里最近的一行是模板所在的行，光标落在这一行里该模板之前或之后。
    /// 已在最外层行时什么也不做。
    fn extend_out_of_slot(&mut self, left: bool) {
        let mut path = self.cursor.path.clone();
        let (row, child) = loop {
            let Some((parent, child)) = path.split_last() else {
                return;
            };
            if matches!(self.math.node_at(&parent), Some(Node::Row(_))) {
                break (parent, child);
            }
            path = parent;
        };
        let before = self.cursor.clone();
        self.cursor = Cursor {
            path: row,
            index: if left { child } else { child + 1 },
        };
        self.anchor.get_or_insert(before);
    }

    /// Skip to the start of the previous word.
    pub fn move_word_left(&mut self) {
        self.anchor = None;
        self.step_word_left();
    }

    /// Skip to the end of the next word.
    pub fn move_word_right(&mut self) {
        self.anchor = None;
        self.step_word_right();
    }

    /// Select the whole slot the caret sits in, which is the row's contents.
    ///
    /// Returns whether there was anything to select: an empty slot stays empty.
    pub fn select_slot(&mut self) -> bool {
        let len = self.row().map_or(0, Row::len);
        if len == 0 {
            self.anchor = None;
            return false;
        }
        let path = self.cursor.path.clone();
        self.cursor = Cursor {
            path: path.clone(),
            index: len,
        };
        self.anchor = Some(Cursor { path, index: 0 });
        true
    }

    /// Move one position left inside the caret's row, or leave the slot at its start.
    fn step_left(&mut self) {
        if self.cursor.index > 0 {
            let previous = self.cursor.index - 1;
            if self
                .node_at_index(previous)
                .is_some_and(|node| node.slot_count() > 0)
            {
                let path = self.deepest_last_slot(&self.cursor.path.child(previous));
                // The deepest slot may end on a template node itself, not a row we can enter.
                if self.math.node_at(&path).is_some_and(Node::is_row) {
                    self.cursor = Cursor { path, index: 0 };
                    let len = self.row().map_or(0, Row::len);
                    self.cursor.index = len;
                } else {
                    self.cursor.index = previous;
                }
            } else {
                self.cursor.index = previous;
            }
            return;
        }
        if let Some((parent_path, slot)) = self.cursor.path.split_last() {
            self.cursor = Cursor {
                path: parent_path,
                index: slot,
            };
        }
    }

    /// Move one position right, entering the construct to the right or leaving the current slot.
    pub fn move_right(&mut self) {
        self.anchor = None;
        self.step_right();
    }

    /// Skip to the start of the previous word in the caret's row.
    ///
    /// The jump crosses the items between the caret and that word, so a sign between two words
    /// is passed over rather than stepped through.
    fn step_word_left(&mut self) {
        if self.cursor.index == 0 {
            self.step_left();
            return;
        }
        let mut index = self.cursor.index;
        if self.word_at(index - 1) {
            while index > 0 && self.word_at(index - 1) {
                index -= 1;
            }
        } else {
            while index > 0 && !self.word_at(index - 1) {
                index -= 1;
            }
            while index > 0 && self.word_at(index - 1) {
                index -= 1;
            }
        }
        self.cursor.index = index;
    }

    /// Skip to the end of the next word in the caret's row.
    fn step_word_right(&mut self) {
        let len = self.row().map_or(0, Row::len);
        if self.cursor.index >= len {
            self.step_right();
            return;
        }
        let mut index = self.cursor.index;
        if self.word_at(index) {
            while index < len && self.word_at(index) {
                index += 1;
            }
        } else {
            while index < len && !self.word_at(index) {
                index += 1;
            }
            while index < len && self.word_at(index) {
                index += 1;
            }
        }
        self.cursor.index = index;
    }

    /// Whether the item at `index` in the caret's row is part of a word.
    fn word_at(&self, index: usize) -> bool {
        self.node_at_index(index)
            .is_some_and(|node| word_char(node).is_some())
    }

    /// Move one position right inside the caret's row, or leave the slot at its end.
    fn step_right(&mut self) {
        let len = self.row().map_or(0, Row::len);
        if self.cursor.index < len {
            let next = self.cursor.index;
            if self
                .node_at_index(next)
                .is_some_and(|node| node.slot_count() > 0)
            {
                let path = self.deepest_first_slot(&self.cursor.path.child(next));
                // The deepest slot may end on a template node itself, not a row we can enter.
                if self.math.node_at(&path).is_some_and(Node::is_row) {
                    self.cursor = Cursor { path, index: 0 };
                } else {
                    self.cursor.index = next + 1;
                }
            } else {
                self.cursor.index = next + 1;
            }
            return;
        }
        if let Some((parent_path, slot)) = self.cursor.path.split_last() {
            self.cursor = Cursor {
                path: parent_path,
                index: slot + 1,
            };
        }
    }

    fn node_at_index(&self, index: usize) -> Option<&Node> {
        self.row()?.get(index)
    }

    /// Deepest slot reachable by always taking the first slot, stopping at non-row slots.
    fn deepest_first_slot(&self, path: &Path) -> Path {
        let mut current = path.clone();
        while let Some(Node::Row(_)) = self.math.node_at(&current).and_then(|node| node.slot(0)) {
            current = current.child(0);
        }
        current
    }

    /// Deepest slot reachable by always taking the last slot, stopping at non-row slots.
    fn deepest_last_slot(&self, path: &Path) -> Path {
        let mut current = path.clone();
        while let Some(node) = self.math.node_at(&current) {
            let Some(last) = node.slot_count().checked_sub(1) else {
                break;
            };
            match node.slot(last) {
                Some(Node::Row(_)) => current = current.child(last),
                _ => break,
            }
        }
        current
    }

    /// Move the caret to the start of the row.
    pub fn move_line_start(&mut self) {
        self.anchor = None;
        self.cursor.index = 0;
    }

    /// Move the caret past the last item of the row.
    pub fn move_line_end(&mut self) {
        self.anchor = None;
        let len = self.row().map_or(0, Row::len);
        self.cursor.index = len;
    }

    /// Move between the stacked parts of the construct the caret is inside.
    pub fn move_vertical(&mut self, up: bool) {
        self.anchor = None;
        self.step_vertical(up);
    }

    /// 在所处模板的堆叠部分之间移动光标，不动选区锚点。
    fn step_vertical(&mut self, up: bool) {
        let Some((parent_path, slot)) = self.cursor.path.split_last() else {
            return;
        };
        let target = match self.math.node_at(&parent_path) {
            Some(Node::Frac(_)) => Some(if slot == 0 { 1 } else { 0 }),
            Some(Node::Scripts(_)) | Some(Node::Big(_)) | Some(Node::Limits(_)) => {
                script_step(slot, up)
            }
            Some(Node::LabeledArrow(arrow)) => match (slot, up) {
                (0, false) if arrow.under.is_some() => Some(1),
                (1, true) => Some(0),
                _ => None,
            },
            Some(Node::Sqrt(sqrt)) if sqrt.index.is_some() => Some(if slot == 0 { 1 } else { 0 }),
            Some(Node::Matrix(matrix)) => matrix_step(matrix, slot, up),
            _ => None,
        };
        let Some(target) = target else { return };
        let target_path = parent_path.child(target);
        // Single-script templates have a missing sibling slot; only move into an existing row.
        if !self.math.node_at(&target_path).is_some_and(Node::is_row) {
            return;
        }
        let index = self.cursor.index.min(self.row_len(&target_path));
        self.cursor = Cursor {
            path: target_path,
            index,
        };
    }

    fn row_len(&self, path: &Path) -> usize {
        match self.math.node_at(path) {
            Some(Node::Row(row)) => row.len(),
            _ => 0,
        }
    }

    /// Move to the next slot row in document order, wrapping at the end.
    pub fn tab(&mut self, forward: bool) {
        self.anchor = None;
        let mut rows = Vec::new();
        collect_rows(&self.math, &Path::root(), &mut rows);
        if rows.is_empty() {
            return;
        }
        let position = rows.iter().position(|path| *path == self.cursor.path);
        let next = match position {
            Some(position) if forward => (position + 1) % rows.len(),
            Some(position) => (position + rows.len() - 1) % rows.len(),
            None => 0,
        };
        self.cursor = Cursor {
            path: rows[next].clone(),
            index: 0,
        };
    }

    // ---- styling -----------------------------------------------------------------------

    /// Apply a face to the current selection, or record it for the next keystroke.
    ///
    /// A face is explicit formatting: it drops any user style the character carried, because the
    /// style would name a slot and the face would be ignored.
    pub fn apply_font(&mut self, font: Font) {
        self.typing_font = font;
        self.typing_style_ref = None;
        self.typing_class = None;
        self.automatic_style = false;
        self.typing_greek = false;
        self.one_shot = None;
        self.restyle_selection(|change| change.font(font));
    }

    /// Apply the function style: the upright face in the operator class, which layout resolves
    /// through the function slot.
    pub fn apply_function_style(&mut self) {
        self.typing_font = Font::Upright;
        self.typing_class = Some(Class::Op);
        self.typing_style_ref = None;
        self.automatic_style = false;
        self.typing_greek = false;
        self.one_shot = None;
        self.restyle_selection(|change| change.font(Font::Upright).class(Class::Op));
    }

    /// Apply the automatic math style: the explicit face and the user style are cleared, so the
    /// character draws through the preset's slots again.
    pub fn apply_math_style(&mut self) {
        self.typing_font = Font::Italic;
        self.typing_class = None;
        self.typing_style_ref = None;
        self.typing_size = None;
        self.automatic_style = true;
        self.typing_greek = false;
        self.one_shot = None;
        self.restyle_selection(Restyle::math);
    }

    /// Apply a user style to the current selection, or record it for the next keystrokes.
    pub fn apply_style_ref(&mut self, style: StyleRef) {
        self.typing_style_ref = Some(style);
        self.typing_class = None;
        self.automatic_style = false;
        self.typing_greek = false;
        self.one_shot = None;
        self.restyle_selection(|change| change.style_ref(style));
    }

    /// Apply the Greek style: letters typed next take their Greek counterpart.
    ///
    /// The style menu's Greek item and the Ctrl+G one-shot share this mapping, so both entries
    /// put the same letters in the equation (manual 8.3.8 and 5.2.3).
    pub fn apply_greek_style(&mut self) {
        self.typing_font = Font::Italic;
        self.typing_style_ref = None;
        self.typing_class = None;
        self.automatic_style = false;
        self.typing_greek = true;
        self.one_shot = None;
        self.restyle_selection(|change| change.font(Font::Italic));
    }

    /// Apply a size class to the current selection, or record it for the next insertion.
    ///
    /// The class replaces any size recorded on top of the old one: a class is the size, and the
    /// smaller and larger commands then move from it.
    pub fn apply_style(&mut self, style: MathStyle) {
        self.typing_style = Some(style);
        self.typing_size = None;
        self.restyle_selection(|change| change.tier(style).clear_size());
    }

    /// Set an explicit point size on the current selection, or record it for the next insertion.
    pub fn apply_size(&mut self, points: f64) {
        let size = Size::points(points);
        self.typing_size = Some(size);
        self.restyle_selection(|change| change.size(size));
    }

    /// Move the selection's size by `points`, from the class it is set in.
    ///
    /// A size already recorded in points stays in points: a delta is measured from a class, and
    /// an explicit size has none.
    pub fn adjust_size(&mut self, points: f64) {
        let delta = delta_points(points);
        self.typing_size = Some(match self.typing_size {
            Some(Size::Delta(value)) => Size::Delta(value + delta),
            Some(Size::Points(value)) => Size::Points(value + delta),
            // Without a recorded class the offset is measured from the size the material's
            // position gives it, so a character in a script moves from the script size.
            None => Size::Delta(delta),
            // A size this version does not know cannot be measured against, so the command is
            // refused rather than replacing it with a size of a different kind.
            Some(_) => return,
        });
        let Some(selection) = self.reduced_selection() else {
            return;
        };
        self.push_undo();
        let (start, end) = (selection.start, selection.end);
        if let Some(Node::Row(row)) = self.math.node_at_mut(&selection.path) {
            for node in row.iter_mut().take(end).skip(start) {
                change_size(node, delta);
            }
        }
        self.settle_selection(&selection);
    }

    /// Drop the recorded size on the selection, returning it to its class.
    pub fn reset_size(&mut self) {
        self.typing_size = None;
        self.restyle_selection(Restyle::clear_size);
    }

    // ---- nudging -----------------------------------------------------------------------

    /// Move the selected items by `(dx, dy)` in 32nds of a point, as one undoable step.
    ///
    /// Each selected item carries its own offset, so a later nudge adds to the one already
    /// recorded. The offsets do not change the space the items take in their row.
    pub fn nudge_selection(&mut self, dx: i32, dy: i32) -> bool {
        if dx == 0 && dy == 0 {
            return false;
        }
        let Some(selection) = self.reduced_selection() else {
            return false;
        };
        self.push_undo();
        let (start, end) = (selection.start, selection.end);
        if let Some(Node::Row(row)) = self.math.node_at_mut(&selection.path) {
            for node in row.iter_mut().take(end).skip(start) {
                nudge_node(node, dx, dy);
            }
            self.settle_selection(&selection);
            true
        } else {
            self.pop_undo();
            false
        }
    }

    /// Clear the offsets of the selected items, as Reset Nudge does.
    ///
    /// A wrapper that carried only the offset is removed, so the item reads as it did before it
    /// was nudged. Returns whether anything changed.
    pub fn reset_nudge(&mut self) -> bool {
        let Some(selection) = self.reduced_selection() else {
            return false;
        };
        let (start, end) = (selection.start, selection.end);
        let path = selection.path.clone();
        let Some(Node::Row(row)) = self.math.node_at(&path) else {
            return false;
        };
        let changed = row[start.min(row.len())..end.min(row.len())]
            .iter()
            .any(carries_nudge);
        if !changed {
            return false;
        }
        self.push_undo();
        if let Some(Node::Row(row)) = self.math.node_at_mut(&path) {
            for node in row.iter_mut().take(end).skip(start) {
                clear_nudge(node);
            }
        }
        self.settle_selection(&selection);
        true
    }

    /// Apply one change to every selected node.
    fn restyle_selection(&mut self, change: impl Fn(Restyle) -> Restyle) {
        let Some(selection) = self.reduced_selection() else {
            return;
        };
        self.push_undo();
        let (start, end) = (selection.start, selection.end);
        if let Some(Node::Row(row)) = self.math.node_at_mut(&selection.path) {
            for node in row.iter_mut().take(end).skip(start) {
                restyle(node, change(Restyle::default()));
            }
        }
        self.settle_selection(&selection);
    }

    // ---- table formatting --------------------------------------------------------------

    /// Set the whole-table horizontal alignment of the innermost table around the caret.
    ///
    /// A per-column rule would override the whole-table one, so setting it drops those rules and
    /// every column follows the new value. Returns `false` when the caret is not in a table.
    pub fn set_align(&mut self, side: Side) -> bool {
        let Some(matrix) = self.table() else {
            return false;
        };
        if matrix.align == side && matrix.columns.is_empty() {
            return true;
        }
        self.change_matrix(|matrix| {
            matrix.align = side;
            matrix.columns.clear();
        })
    }

    /// The alignments of the innermost table around the caret, for a menu to mark as active.
    pub fn table_alignment(&self) -> Option<(Side, VerticalAlign)> {
        let path = self.enclosing_matrix()?;
        let Some(Node::Matrix(matrix)) = self.math.node_at(&path) else {
            return None;
        };
        Some((matrix.align, matrix.stack_align))
    }

    /// Set how the innermost table around the caret sits on the line that holds it.
    pub fn set_stack_align(&mut self, align: VerticalAlign) -> bool {
        self.change_matrix(|matrix| matrix.stack_align = align)
    }

    /// Set how the cells of the innermost table sit within their rows.
    ///
    /// Only the three cell alignments have a field in the format; the other two values are
    /// table alignment only and report `false`.
    pub fn set_cell_align(&mut self, align: VerticalAlign) -> bool {
        if !matches!(
            align,
            VerticalAlign::Top | VerticalAlign::Center | VerticalAlign::Bottom
        ) {
            return false;
        }
        let Some(matrix) = self.table() else {
            return false;
        };
        // A line stack holds one cell per line, so there is no other cell in the row to place
        // this one against.
        if matches!(matrix.kind, MatrixKind::Pile | MatrixKind::Aligned) && matrix.col_count() <= 1
        {
            return false;
        }
        self.change_matrix(|matrix| matrix.cell_align = align)
    }

    /// The innermost table around the caret, when there is one.
    pub fn table(&self) -> Option<&Matrix> {
        let path = self.enclosing_matrix()?;
        match self.math.node_at(&path) {
            Some(Node::Matrix(matrix)) => Some(matrix),
            _ => None,
        }
    }

    /// Path of the innermost table around the caret, when there is one.
    pub fn table_path(&self) -> Option<Path> {
        self.enclosing_matrix()
    }

    /// Row and column of the cell the caret sits in, within the innermost table.
    pub fn table_cell(&self) -> Option<(usize, usize)> {
        let path = self.enclosing_matrix()?;
        let Some(Node::Matrix(matrix)) = self.math.node_at(&path) else {
            return None;
        };
        let cell = *self.cursor.path.as_slice().get(path.len())?;
        matrix.cell_position(cell)
    }

    /// Set the style of one row boundary, counting the top edge as boundary 0.
    pub fn set_row_line(&mut self, boundary: usize, style: LineStyle) -> bool {
        let Some(matrix) = self.table() else {
            return false;
        };
        if boundary > matrix.row_count() {
            return false;
        }
        if matrix.row_lines.get(boundary) == Some(&style) {
            return true;
        }
        self.change_matrix(|matrix| {
            let boundaries = matrix.rows.len() + 1;
            matrix.row_lines.resize(boundaries, LineStyle::None);
            matrix.row_lines[boundary] = style;
        })
    }

    /// Set the style of one column boundary, counting the left edge as boundary 0.
    pub fn set_col_line(&mut self, boundary: usize, style: LineStyle) -> bool {
        let Some(matrix) = self.table() else {
            return false;
        };
        if boundary > matrix.col_count() {
            return false;
        }
        if matrix.col_lines.get(boundary) == Some(&style) {
            return true;
        }
        self.change_matrix(|matrix| {
            let columns = matrix.col_count();
            matrix.col_lines.resize(columns + 1, LineStyle::None);
            matrix.col_lines[boundary] = style;
        })
    }

    /// Insert an empty row above or below the row holding the caret.
    ///
    /// The row takes the caret's column and the caret moves into its empty cell. Reports
    /// whether the caret was in a table.
    pub fn insert_row(&mut self, above: bool) -> bool {
        let Some(matrix_path) = self.enclosing_matrix() else {
            return false;
        };
        let Some((row, column)) = self.table_cell() else {
            return false;
        };
        let target = if above { row } else { row + 1 };
        let mut flat = 0;
        let changed = self.change_matrix(|matrix| {
            let columns = normalize_cells(matrix);
            matrix.rows.insert(target, vec![Node::empty(); columns]);
            matrix.line_spacings.insert(target, None);
            add_row_boundary(matrix, target);
            flat = target * columns + column;
        });
        self.move_to_cell(&matrix_path, flat, changed)
    }

    /// Insert an empty column left or right of the column holding the caret.
    ///
    /// Every row gets a cell at that position; the caret moves into the new cell of its row.
    pub fn insert_column(&mut self, left: bool) -> bool {
        let Some(matrix_path) = self.enclosing_matrix() else {
            return false;
        };
        let Some((row, column)) = self.table_cell() else {
            return false;
        };
        let target = if left { column } else { column + 1 };
        let mut flat = 0;
        let changed = self.change_matrix(|matrix| {
            normalize_cells(matrix);
            for cells in &mut matrix.rows {
                cells.insert(target, Node::empty());
            }
            let side = default_column_side(matrix);
            if !matrix.columns.is_empty() {
                matrix.columns.insert(target, side);
            }
            add_column_boundary(matrix, target);
            flat = row * matrix.col_count() + target;
        });
        self.move_to_cell(&matrix_path, flat, changed)
    }

    /// Delete the row holding the caret, moving the caret into the row that takes its place.
    ///
    /// A table keeps at least one row, so a one-row table reports `false`.
    pub fn delete_row(&mut self) -> bool {
        let Some(matrix_path) = self.enclosing_matrix() else {
            return false;
        };
        let Some((row, column)) = self.table_cell() else {
            return false;
        };
        let table = self.table().expect("the caret is in a table");
        if table.row_count() <= 1 {
            return false;
        }
        let mut flat = 0;
        let changed = self.change_matrix(|matrix| {
            normalize_cells(matrix);
            matrix.rows.remove(row);
            if row < matrix.line_spacings.len() {
                matrix.line_spacings.remove(row);
            }
            remove_row_boundary(matrix, row);
            let columns = matrix.col_count();
            let row = row.min(matrix.rows.len() - 1);
            flat = row * columns + column.min(columns - 1);
        });
        self.move_to_cell(&matrix_path, flat, changed)
    }

    /// Delete the column holding the caret, moving the caret into the column that takes its
    /// place. A table keeps at least one column.
    pub fn delete_column(&mut self) -> bool {
        let Some(matrix_path) = self.enclosing_matrix() else {
            return false;
        };
        let Some((row, column)) = self.table_cell() else {
            return false;
        };
        let table = self.table().expect("the caret is in a table");
        if table.col_count() <= 1 {
            return false;
        }
        let mut flat = 0;
        let changed = self.change_matrix(|matrix| {
            normalize_cells(matrix);
            for cells in &mut matrix.rows {
                cells.remove(column);
            }
            if !matrix.columns.is_empty() {
                matrix.columns.remove(column);
            }
            remove_column_boundary(matrix, column);
            let columns = matrix.col_count();
            let column = column.min(columns - 1);
            flat = row * columns + column;
        });
        self.move_to_cell(&matrix_path, flat, changed)
    }

    /// Set the row and column counts of the innermost table, keeping its top-left block.
    ///
    /// Cells dropped by a smaller count are discarded with their content. Reports whether the
    /// caret was in a table; a count of zero is refused, and an unchanged count is a no-op.
    pub fn set_matrix_size(&mut self, rows: usize, columns: usize) -> bool {
        if rows == 0 || columns == 0 {
            return false;
        }
        let Some(matrix_path) = self.enclosing_matrix() else {
            return false;
        };
        let Some((row, column)) = self.table_cell() else {
            return false;
        };
        let table = self.table().expect("the caret is in a table");
        if table.row_count() == rows && table.col_count() == columns {
            return true;
        }
        let mut flat = 0;
        let changed = self.change_matrix(|matrix| {
            normalize_cells(matrix);
            while matrix.rows.len() < rows {
                let at = matrix.rows.len();
                let columns = matrix.col_count();
                matrix.rows.push(vec![Node::empty(); columns]);
                matrix.line_spacings.push(None);
                add_row_boundary(matrix, at);
            }
            while matrix.rows.len() > rows {
                let at = matrix.rows.len() - 1;
                matrix.rows.pop();
                matrix.line_spacings.pop();
                remove_row_boundary(matrix, at);
            }
            while matrix.col_count() < columns {
                let at = matrix.col_count();
                for cells in &mut matrix.rows {
                    cells.push(Node::empty());
                }
                let side = default_column_side(matrix);
                if !matrix.columns.is_empty() {
                    matrix.columns.push(side);
                }
                add_column_boundary(matrix, at);
            }
            while matrix.col_count() > columns {
                let at = matrix.col_count() - 1;
                for cells in &mut matrix.rows {
                    cells.pop();
                }
                if !matrix.columns.is_empty() {
                    matrix.columns.pop();
                }
                remove_column_boundary(matrix, at);
            }
            let row = row.min(rows - 1);
            let column = column.min(columns - 1);
            flat = row * columns + column;
        });
        self.move_to_cell(&matrix_path, flat, changed)
    }

    /// Put the caret in the cell at `flat` of the table, when the edit went through.
    fn move_to_cell(&mut self, matrix_path: &Path, flat: usize, changed: bool) -> bool {
        if changed {
            self.cursor = Cursor {
                path: matrix_path.child(flat),
                index: 0,
            };
            self.anchor = None;
        }
        changed
    }

    /// Apply `change` to the innermost table around the caret, as one undoable step.
    fn change_matrix(&mut self, change: impl FnOnce(&mut Matrix)) -> bool {
        let Some(path) = self.enclosing_matrix() else {
            return false;
        };
        self.push_undo();
        let Some(Node::Matrix(matrix)) = self.math.node_at_mut(&path) else {
            self.pop_undo();
            return false;
        };
        change(matrix);
        true
    }

    /// The explicit line spacing of the row holding the caret, in points.
    ///
    /// `Some(None)` means the row uses the style's default, `None` means the caret is not in a
    /// table row.
    pub fn line_spacing(&self) -> Option<Option<f64>> {
        let (path, row) = self.enclosing_matrix_row()?;
        let Some(Node::Matrix(matrix)) = self.math.node_at(&path) else {
            return None;
        };
        Some(matrix.line_spacings.get(row).copied().flatten())
    }

    /// Whether the row holding the caret takes its default from the matrix row spacing.
    ///
    /// Line stacks ([`MatrixKind::Aligned`], [`MatrixKind::Pile`]) use the style's line spacing,
    /// matrices and tables its matrix row spacing. `None` means the caret is not in a table row.
    pub fn row_uses_matrix_row_spacing(&self) -> Option<bool> {
        let (path, _) = self.enclosing_matrix_row()?;
        let Some(Node::Matrix(matrix)) = self.math.node_at(&path) else {
            return None;
        };
        Some(!matches!(
            matrix.kind,
            MatrixKind::Aligned | MatrixKind::Pile
        ))
    }

    /// Set the line spacing of the row holding the caret, in points, as one undoable step.
    ///
    /// The distance runs from this row's baseline to the next row's. `None` returns the row to
    /// the style's default. Returns `false` when the caret is not in a table row or the value is
    /// not a distance.
    pub fn set_line_spacing(&mut self, points: Option<f64>) -> bool {
        if points.is_some_and(|value| !value.is_finite() || value < 0.0) {
            return false;
        }
        let Some((path, row)) = self.enclosing_matrix_row() else {
            return false;
        };
        if self.line_spacing() == Some(points) {
            return false;
        }
        self.push_undo();
        let Some(Node::Matrix(matrix)) = self.math.node_at_mut(&path) else {
            self.pop_undo();
            return false;
        };
        matrix.line_spacings.resize(matrix.rows.len(), None);
        matrix.line_spacings[row] = points;
        true
    }

    /// The alignment of the fence around the caret, or of the selected fence template.
    ///
    /// A table that carries its delimiters on `Matrix::delims` reads as the default alignment.
    pub fn fence_align(&self) -> Option<FenceAlign> {
        match self.fence_target()? {
            FenceTarget::Fence(path) => match self.math.node_at(&path) {
                Some(Node::Fence(fence)) => Some(fence.align),
                _ => None,
            },
            FenceTarget::Matrix(_) => Some(FenceAlign::Axis),
        }
    }

    /// Cycle the fence's alignment: axis, contents, centered, then axis again.
    ///
    /// Returns whether a fence was in reach and took a new alignment.
    pub fn rotate_fence_align(&mut self) -> bool {
        let Some(current) = self.fence_align() else {
            return false;
        };
        let next = match current {
            FenceAlign::Axis => FenceAlign::Contents,
            FenceAlign::Contents => FenceAlign::Centered,
            FenceAlign::Centered => FenceAlign::Axis,
            // The cycle is defined for the alignments this version knows. An alignment from a
            // later version is left alone instead of being replaced by a known one.
            _ => return false,
        };
        self.set_fence_align(next)
    }

    /// Set the alignment of the fence around the caret, or of the selected fence template, as one
    /// undoable step. Returns `false` when no fence is in reach or it already uses `align`.
    ///
    /// A table whose delimiters sit on `Matrix::delims` has no alignment field of its own. Giving
    /// it a non-default alignment moves the delimiters into a [`Fence`] around the table, which
    /// is the shape a stream with that option reads back as.
    pub fn set_fence_align(&mut self, align: FenceAlign) -> bool {
        let Some(target) = self.fence_target() else {
            return false;
        };
        match target {
            FenceTarget::Fence(path) => {
                if matches!(self.math.node_at(&path), Some(Node::Fence(fence)) if fence.align == align)
                {
                    return false;
                }
                self.push_undo();
                let Some(Node::Fence(fence)) = self.math.node_at_mut(&path) else {
                    self.pop_undo();
                    return false;
                };
                fence.align = align;
                true
            }
            FenceTarget::Matrix(path) => {
                if align == FenceAlign::Axis {
                    return false;
                }
                self.push_undo();
                let Some(Node::Matrix(mut matrix)) =
                    self.math.body.replace_at(&path, Node::empty())
                else {
                    self.pop_undo();
                    return false;
                };
                let Some((open, close)) = matrix.delims.take() else {
                    self.pop_undo();
                    return false;
                };
                // Cases draws its left brace from the kind when no delimiters are stored, so the
                // fence would draw a second one. The kind a stream reads back has the same
                // delimiters on an ordinary table, which is that shape.
                if matrix.kind == MatrixKind::Cases {
                    matrix.kind = MatrixKind::Matrix;
                }
                let fence = Node::Fence(Box::new(Fence {
                    open,
                    close,
                    body: Node::Matrix(matrix),
                    align,
                }));
                self.math.body.replace_at(&path, fence);
                self.descend_into_fence(&path);
                true
            }
        }
    }

    /// The fence at the caret or in the selection: a fence template, or a table whose
    /// delimiters it carries.
    fn fence_target(&self) -> Option<FenceTarget> {
        if let Some(target) = self.selected_fence_target() {
            return Some(target);
        }
        let mut path = self.cursor.path.clone();
        loop {
            match self.math.node_at(&path) {
                Some(Node::Fence(_)) => return Some(FenceTarget::Fence(path)),
                Some(Node::Matrix(matrix)) if matrix.delims.is_some() => {
                    return Some(FenceTarget::Matrix(path));
                }
                _ => {}
            }
            path = path.parent()?;
        }
    }

    /// The selected item, when the selection is exactly one fence or one delimited table.
    fn selected_fence_target(&self) -> Option<FenceTarget> {
        let (row, start, end) = self.selection_target()?;
        if end != start + 1 {
            return None;
        }
        let path = row.child(start);
        match self.math.node_at(&path) {
            Some(Node::Fence(_)) => Some(FenceTarget::Fence(path)),
            Some(Node::Matrix(matrix)) if matrix.delims.is_some() => {
                Some(FenceTarget::Matrix(path))
            }
            _ => None,
        }
    }

    /// Move the caret and selection one level deeper when the node at `path` became a fence.
    fn descend_into_fence(&mut self, path: &Path) {
        let descend = |cursor: &mut Cursor| {
            let indices = cursor.path.as_slice();
            if indices.len() > path.len() && indices.starts_with(path.as_slice()) {
                let mut moved = indices.to_vec();
                moved.insert(path.len(), 0);
                cursor.path = moved.into_iter().collect();
            }
        };
        descend(&mut self.cursor);
        if let Some(anchor) = self.anchor.as_mut() {
            descend(anchor);
        }
    }

    /// Path of the innermost table around the caret and the row holding the caret.
    fn enclosing_matrix_row(&self) -> Option<(Path, usize)> {
        let mut path = self.cursor.path.clone();
        let mut cell = None;
        loop {
            if let Some(Node::Matrix(matrix)) = self.math.node_at(&path) {
                let cell = cell?;
                let mut start = 0;
                for (row, cells) in matrix.rows.iter().enumerate() {
                    if cell < start + cells.len() {
                        return Some((path, row));
                    }
                    start += cells.len();
                }
                return None;
            }
            cell = path.last();
            path = path.parent()?;
        }
    }

    /// Path of the innermost table the caret sits in.
    fn enclosing_matrix(&self) -> Option<Path> {
        let mut path = self.cursor.path.clone();
        loop {
            if matches!(self.math.node_at(&path), Some(Node::Matrix(_))) {
                return Some(path);
            }
            path = path.parent()?;
        }
    }

    // ---- history -----------------------------------------------------------------------

    fn push_undo(&mut self) {
        self.undo.push(Snapshot {
            math: self.math.clone(),
            cursor: self.cursor.clone(),
            anchor: self.anchor.clone(),
        });
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn pop_undo(&mut self) {
        self.undo.pop();
    }

    /// Undo the last command, reporting whether anything changed.
    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };
        self.redo.push(Snapshot {
            math: self.math.clone(),
            cursor: self.cursor.clone(),
            anchor: self.anchor.clone(),
        });
        self.restore(snapshot);
        true
    }

    /// Redo the last undone command, reporting whether anything changed.
    pub fn redo(&mut self) -> bool {
        let Some(snapshot) = self.redo.pop() else {
            return false;
        };
        self.undo.push(Snapshot {
            math: self.math.clone(),
            cursor: self.cursor.clone(),
            anchor: self.anchor.clone(),
        });
        self.restore(snapshot);
        true
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.math = snapshot.math;
        self.cursor = snapshot.cursor;
        self.anchor = snapshot.anchor;
        if self.math.node_at(&self.cursor.path).is_none() {
            self.cursor = Cursor::start();
        }
    }

    /// Replace the equation, resetting history.
    pub fn set_math(&mut self, math: Math) {
        // The function names belong to the session, not to the equation being replaced. The
        // rest of the typing state returns to the automatic math style.
        let functions = std::mem::take(&mut self.recognized_functions);
        *self = Self::from_math(math);
        self.recognized_functions = functions;
    }
}

/// The alignment a column takes when the table carries no rule for it.
fn default_column_side(matrix: &Matrix) -> Side {
    match matrix.kind {
        MatrixKind::Cases | MatrixKind::Aligned => Side::Left,
        MatrixKind::LongDivision => Side::Right,
        _ => matrix.align,
    }
}

/// Pad every row to the table's widest row and return the column count, at least one.
///
/// A cell holds a row of its own, so a table the editor works on has an addressable cell in
/// every position. The boundary lists are extended with no line. Per-column rules, when the
/// table carries any, are extended over the same columns so a column change stays aligned with
/// the material.
fn normalize_cells(matrix: &mut Matrix) -> usize {
    let columns = matrix.col_count().max(1);
    for cell_row in &mut matrix.rows {
        while cell_row.len() < columns {
            cell_row.push(Node::empty());
        }
    }
    matrix
        .row_lines
        .resize(matrix.rows.len() + 1, LineStyle::None);
    matrix.col_lines.resize(columns + 1, LineStyle::None);
    matrix.line_spacings.resize(matrix.rows.len(), None);
    if !matrix.columns.is_empty() {
        let side = default_column_side(matrix);
        matrix.columns.resize(columns, side);
    }
    columns
}

/// Add the boundary a new row brings, keeping the table's outer edges on the outside.
fn add_row_boundary(matrix: &mut Matrix, at: usize) {
    let rows = matrix.rows.len();
    add_boundary(&mut matrix.row_lines, rows, at);
}

/// Drop the boundary a removed row takes with it, keeping the table's outer edges.
fn remove_row_boundary(matrix: &mut Matrix, at: usize) {
    let rows = matrix.rows.len();
    remove_boundary(&mut matrix.row_lines, rows, at);
}

/// Add the boundary a new column brings, keeping the table's outer edges on the outside.
fn add_column_boundary(matrix: &mut Matrix, at: usize) {
    let columns = matrix.col_count();
    add_boundary(&mut matrix.col_lines, columns, at);
}

/// Drop the boundary a removed column takes with it, keeping the table's outer edges.
fn remove_column_boundary(matrix: &mut Matrix, at: usize) {
    let columns = matrix.col_count();
    remove_boundary(&mut matrix.col_lines, columns, at);
}

/// Add the boundary a new row or column brings.
///
/// `count` is the number of rows or columns after the insert, and the new one sits at `at`. The
/// boundary is placed so the table keeps its outer edges on the outside.
fn add_boundary(lines: &mut Vec<LineStyle>, count: usize, at: usize) {
    let index = if at == 0 {
        1
    } else if at == count - 1 {
        at
    } else {
        at + 1
    };
    lines.insert(index.min(lines.len()), LineStyle::None);
}

/// Drop the boundary a removed row or column takes with it.
///
/// `count` is the number of rows or columns still there, and the one removed was at `at`. The
/// boundary dropped is the one [`add_boundary`] would have added, so inserting a row and deleting
/// it again restores the lines.
fn remove_boundary(lines: &mut Vec<LineStyle>, count: usize, at: usize) {
    let index = if at == 0 {
        1
    } else if at == count {
        at
    } else {
        at + 1
    };
    if index < lines.len() {
        lines.remove(index);
    }
}

/// Give every table cell a row of its own.
///
/// A cell holding a single item arrives from the parsers and the clipboard as that item, but the
/// caret addresses rows: without a row inside the cell there is no insertion point to click into.
fn row_cells(node: &mut Node) {
    if let Node::Matrix(matrix) = node {
        for row in &mut matrix.rows {
            for cell in row.iter_mut() {
                if !cell.is_row() {
                    *cell = Node::row([std::mem::take(cell)]);
                }
                row_cells(cell);
            }
        }
        return;
    }
    for index in 0..node.slot_count() {
        if let Some(slot) = node.slot_mut(index) {
            row_cells(slot);
        }
    }
}

fn is_template(node: &Node) -> bool {
    !node.is_row() && !matches!(node, Node::Styled(_)) && node.slot_count() > 0
}

fn script_step(slot: usize, up: bool) -> Option<usize> {
    match (slot, up) {
        (0, true) => Some(2),
        (0, false) => Some(1),
        (1, true) => Some(0),
        (1, false) => Some(1),
        (2, true) => Some(2),
        (2, false) => Some(0),
        _ => None,
    }
}

fn matrix_step(matrix: &Matrix, slot: usize, up: bool) -> Option<usize> {
    let cols = matrix.col_count();
    if cols == 0 {
        return None;
    }
    let (row, col) = (slot / cols, slot % cols);
    let target_row = if up { row.checked_sub(1)? } else { row + 1 };
    let target = target_row * cols + col;
    let cells: usize = matrix.rows.iter().map(Row::len).sum();
    (target < cells).then_some(target)
}

fn collect_rows(math: &Math, path: &Path, rows: &mut Vec<Path>) {
    let Some(node) = math.node_at(path) else {
        return;
    };
    if node.is_row() {
        rows.push(path.clone());
    }
    for slot in 0..node.slot_count() {
        collect_rows(math, &path.child(slot), rows);
    }
}

/// What one style command changes on a node.
#[derive(Clone, Copy, Default)]
struct Restyle {
    font: Option<Font>,
    class: Option<Class>,
    style_ref: Option<StyleRef>,
    /// Clear the user style and the explicit face, returning to automatic classification.
    math: bool,
    tier: Option<MathStyle>,
    /// `Some(Some(size))` records a size, `Some(None)` drops it, `None` leaves it alone.
    size: Option<Option<Size>>,
}

impl Restyle {
    fn font(mut self, font: Font) -> Self {
        self.font = Some(font);
        self
    }

    fn class(mut self, class: Class) -> Self {
        self.class = Some(class);
        self
    }

    fn style_ref(mut self, style: StyleRef) -> Self {
        self.style_ref = Some(style);
        self
    }

    fn tier(mut self, tier: MathStyle) -> Self {
        self.tier = Some(tier);
        self
    }

    fn size(mut self, size: Size) -> Self {
        self.size = Some(Some(size));
        self
    }

    fn clear_size(mut self) -> Self {
        self.size = Some(None);
        self
    }

    fn math(mut self) -> Self {
        self.math = true;
        self
    }
}

fn restyle(node: &mut Node, change: Restyle) {
    if change.math {
        clear_math(node);
    }
    if let Some(font) = change.font {
        set_font(node, font);
    }
    if let Some(class) = change.class {
        set_class(node, class);
    }
    if let Some(style_ref) = change.style_ref {
        set_style_ref(node, style_ref);
    }
    if change.tier.is_some() || change.size.is_some() {
        set_tier_size(node, change.tier, change.size);
    }
}

/// Points to 32nds of a point, the unit a recorded size uses.
fn delta_points(points: f64) -> i32 {
    (points * 32.0).round() as i32
}

/// Set the explicit face of every character under `node`, dropping any user style.
fn set_font(node: &mut Node, font: Font) {
    match node {
        Node::Char(character) => {
            character.font = font;
            character.style_ref = None;
        }
        Node::Text(run) => run.font = font,
        Node::Styled(styled) => {
            styled.font = None;
            set_font(&mut styled.body, font);
        }
        other => {
            for index in 0..other.slot_count() {
                if let Some(child) = other.slot_mut(index) {
                    set_font(child, font);
                }
            }
        }
    }
}

/// Set the atom class of every character under `node`.
fn set_class(node: &mut Node, class: Class) {
    match node {
        Node::Char(character) => character.class = class,
        Node::Styled(styled) => set_class(&mut styled.body, class),
        other => {
            for index in 0..other.slot_count() {
                if let Some(child) = other.slot_mut(index) {
                    set_class(child, class);
                }
            }
        }
    }
}

/// Record a user style on every character under `node`.
fn set_style_ref(node: &mut Node, style: StyleRef) {
    match node {
        Node::Char(character) => character.style_ref = Some(style),
        Node::Styled(styled) => set_style_ref(&mut styled.body, style),
        other => {
            for index in 0..other.slot_count() {
                if let Some(child) = other.slot_mut(index) {
                    set_style_ref(child, style);
                }
            }
        }
    }
}

/// Return characters to automatic classification and drop the faces and user styles recorded on
/// the way down, keeping the size class and the recorded size.
fn clear_math(node: &mut Node) {
    match node {
        Node::Char(character) => {
            character.style_ref = None;
            character.font = if character.ch.is_alphabetic() {
                Font::Italic
            } else {
                Font::Upright
            };
        }
        Node::Text(run) => run.font = Font::Upright,
        Node::Styled(styled) => {
            clear_math(&mut styled.body);
            styled.font = None;
            styled.class = None;
            if styled.style.is_none() && styled.size.is_none() && styled.nudge.is_none() {
                let body = std::mem::replace(&mut styled.body, Node::empty());
                *node = body;
            }
        }
        other => {
            for index in 0..other.slot_count() {
                if let Some(child) = other.slot_mut(index) {
                    clear_math(child);
                }
            }
        }
    }
}

/// Record a size class and a size on `node`, merging them with the wrapper it already has.
fn set_tier_size(node: &mut Node, tier: Option<MathStyle>, size: Option<Option<Size>>) {
    if let Node::Styled(styled) = node {
        if styled.font.is_none() && styled.class.is_none() {
            if let Some(tier) = tier {
                styled.style = Some(tier);
            }
            if let Some(size) = size {
                styled.size = size;
            }
            return;
        }
    }
    let existing = match node {
        Node::Styled(styled) if styled.font.is_none() && styled.class.is_none() => {
            (styled.style, styled.size)
        }
        _ => (None, None),
    };
    let body = std::mem::replace(node, Node::empty());
    let mut styled = Styled::new(body);
    if let Some(style) = tier.or(existing.0) {
        styled = styled.with_style(style);
    }
    if let Some(size) = size.unwrap_or(existing.1) {
        styled = styled.with_size(size);
    }
    *node = Node::Styled(Box::new(styled));
}

/// Move a node's recorded size by `delta` 32nds of a point, measuring from the class it is set in.
///
/// A size already recorded in points stays in points: a delta is measured from a class, and an
/// explicit size has none.
fn change_size(node: &mut Node, delta: i32) {
    if let Node::Styled(styled) = node {
        styled.size = Some(match styled.size {
            Some(Size::Delta(value)) => Size::Delta(value + delta),
            Some(Size::Points(value)) => Size::Points(value + delta),
            // The offset is measured from whatever size the material has here, which layout
            // knows and the editor does not: a character in a script moves from the script size.
            None => Size::Delta(delta),
            // A size this version does not know is kept as recorded; the node is skipped.
            Some(other) => other,
        });
        return;
    }
    let body = std::mem::replace(node, Node::empty());
    *node = Node::Styled(Box::new(Styled::new(body).with_size(Size::Delta(delta))));
}

/// The character an automatic run takes from `node`, if automatic typing could have produced
/// it. A size class or point size wraps each typed character in a size record, so the wrapper is
/// seen through: it carries a size, not a style.
fn run_char(node: &Node, variable_font: Font) -> Option<&Char> {
    let character = match node {
        Node::Char(character) => character,
        Node::Styled(styled) if styled.font.is_none() && styled.class.is_none() => {
            match &styled.body {
                Node::Char(character) => character,
                _ => return None,
            }
        }
        _ => return None,
    };
    automatic_char(character, variable_font).then_some(character)
}

/// Whether automatic typing could have produced `character`: a variable in the automatic face,
/// or a character a recognised function already put in the function style. A character in any
/// other face or class was set explicitly and ends the run.
fn automatic_char(character: &Char, variable_font: Font) -> bool {
    character.ch.is_alphabetic()
        && character.style_ref.is_none()
        && ((character.class == Class::Ord && character.font == variable_font)
            || (character.class == Class::Op && character.font == Font::Upright))
}

/// The character inside `node` that a run may restyle, seeing through a size-only wrapper.
fn run_char_mut(node: &mut Node) -> Option<&mut Char> {
    match node {
        Node::Char(character) => Some(character),
        Node::Styled(styled) if styled.font.is_none() && styled.class.is_none() => {
            match &mut styled.body {
                Node::Char(character) => Some(character),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Add `(dx, dy)` to a node's position offset, wrapping a bare node in the generic style wrapper.
fn nudge_node(node: &mut Node, dx: i32, dy: i32) {
    if let Node::Styled(styled) = node {
        let current = styled.nudge.unwrap_or(Nudge { dx: 0, dy: 0 });
        let sum = Nudge {
            dx: current.dx.saturating_add(dx),
            dy: current.dy.saturating_add(dy),
        };
        styled.nudge = (!sum.is_zero()).then_some(sum);
        return;
    }
    let body = std::mem::replace(node, Node::empty());
    *node = Node::Styled(Box::new(Styled::new(body).with_nudge(Nudge::new(dx, dy))));
}

/// Whether a node or any wrapper around it carries a position offset.
///
/// A size wrapper goes outside the offset wrapper, so the offset is not always on the outermost
/// `Styled`.
fn carries_nudge(node: &Node) -> bool {
    match node {
        Node::Styled(styled) => styled.nudge.is_some() || carries_nudge(&styled.body),
        _ => false,
    }
}

/// Remove a node's position offset, dropping wrappers that carried nothing else.
fn clear_nudge(node: &mut Node) {
    let Node::Styled(styled) = node else {
        return;
    };
    styled.nudge = None;
    clear_nudge(&mut styled.body);
    if styled.style.is_none()
        && styled.font.is_none()
        && styled.class.is_none()
        && styled.size.is_none()
    {
        let body = std::mem::replace(&mut styled.body, Node::empty());
        *node = body;
    }
}

/// Classify a typed character the way it should appear in an equation.
pub fn classify(ch: char, current_font: Font) -> Option<Node> {
    if ch.is_whitespace() {
        return Some(Node::Space(Space::Medium));
    }
    let class = match ch {
        '+' | '-' | '\u{2212}' | '\u{00B1}' | '\u{2213}' | '*' | '\u{00D7}' | '\u{00F7}'
        | '\u{22C5}' | '\u{2217}' | '\u{2229}' | '\u{222A}' => Class::Bin,
        '=' | '<' | '>' | '\u{2264}' | '\u{2265}' | '\u{2260}' | '\u{2248}' | '\u{2261}'
        | '\u{223C}' | '\u{221D}' | '\u{2282}' | '\u{2283}' | '\u{2286}' | '\u{2287}'
        | '\u{2208}' | '\u{2209}' => Class::Rel,
        '(' | '[' | '{' | '\u{2308}' | '\u{230A}' | '\u{27E8}' => Class::Open,
        ')' | ']' | '}' | '\u{2309}' | '\u{230B}' | '\u{27E9}' => Class::Close,
        ',' | ';' | ':' => Class::Punct,
        '\u{2211}' | '\u{220F}' | '\u{222B}' | '\u{222E}' | '\u{2210}' => Class::Op,
        _ => Class::Ord,
    };
    let font = if class == Class::Ord && ch.is_alphabetic() {
        current_font
    } else {
        Font::Upright
    };
    Some(Node::Char(Char::new(ch, class, font)))
}

/// A typed character as the Greek style draws it.
///
/// A letter takes its Greek counterpart, the mapping the manual gives the Ctrl+G shortcuts
/// (8.5.7.10 and 8.5.7.11). Anything else takes the Symbol face, which is the style the manual
/// assigns the rest of the keyboard in the Greek style.
fn greek_node(ch: char) -> Option<Node> {
    if let Some(letter) = greek_letter(ch) {
        return Some(Node::Char(Char::new(letter, Class::Ord, Font::Italic)));
    }
    let node = classify(ch, Font::Italic)?;
    // The manual gives the Symbol style to anything that is not a letter. A letter outside the
    // Latin keys, a Greek one among them, is already drawn by the style's own face.
    if ch.is_alphabetic() {
        return Some(node);
    }
    match node {
        Node::Char(mut character) => {
            character.font = Font::Symbol;
            Some(Node::Char(character))
        }
        other => Some(other),
    }
}

/// The Greek letter a Latin key stands for in the Greek style.
fn greek_letter(ch: char) -> Option<char> {
    Some(match ch {
        'a' => 'α',
        'b' => 'β',
        'c' => 'χ',
        'd' => 'δ',
        'e' => 'ε',
        'f' => 'ϕ',
        'g' => 'γ',
        'h' => 'η',
        'i' => 'ι',
        'j' => 'φ',
        'k' => 'κ',
        'l' => 'λ',
        'm' => 'μ',
        'n' => 'ν',
        'o' => 'ο',
        'p' => 'π',
        'q' => 'θ',
        'r' => 'ρ',
        's' => 'σ',
        't' => 'τ',
        'u' => 'υ',
        'v' => 'ϖ',
        'w' => 'ω',
        'x' => 'ξ',
        'y' => 'ψ',
        'z' => 'ζ',
        'A' => 'Α',
        'B' => 'Β',
        'C' => 'Χ',
        'D' => 'Δ',
        'E' => 'Ε',
        'F' => 'Φ',
        'G' => 'Γ',
        'H' => 'Η',
        'I' => 'Ι',
        'J' => 'ϑ',
        'K' => 'Κ',
        'L' => 'Λ',
        'M' => 'Μ',
        'N' => 'Ν',
        'O' => 'Ο',
        'P' => 'Π',
        'Q' => 'Θ',
        'R' => 'Ρ',
        'S' => 'Σ',
        'T' => 'Τ',
        'U' => 'Υ',
        'V' => 'ϒ',
        'W' => 'Ω',
        'X' => 'Ξ',
        'Y' => 'Ψ',
        'Z' => 'Ζ',
        _ => return None,
    })
}

/// A node carrying a user style, as the User 1 and User 2 one-shots assign it.
fn with_style_ref(node: Node, style_ref: StyleRef) -> Node {
    match node {
        Node::Char(mut character) => {
            character.style_ref = Some(style_ref);
            Node::Char(character)
        }
        other => other,
    }
}

/// The character a node contributes to a word, when it is part of one.
///
/// A word is a run of adjacent letters or digits, which is what Skip Left and Skip Right move
/// over. Every other node, a template or a symbol, counts as one step of its own.
fn word_char(node: &Node) -> Option<char> {
    match node {
        Node::Char(character) if character.ch.is_alphanumeric() => Some(character.ch),
        Node::Text(run) if !run.text.is_empty() && run.text.chars().all(char::is_alphanumeric) => {
            run.text.chars().next()
        }
        Node::Styled(styled) => word_char(&styled.body),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(editor: &Editor) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) {
            for node in row {
                match node {
                    Node::Char(Char { ch, .. }) => out.push(ch.to_string()),
                    Node::Text(run) => out.push(run.text.clone()),
                    other => out.push(format!("<{}>", other.slot_count())),
                }
            }
        }
        out
    }

    /// The first node of the root row, for the style assertions.
    fn first(editor: &Editor) -> Node {
        match editor.math().node_at(&Path::root()) {
            Some(Node::Row(row)) => row.first().cloned().unwrap_or_default(),
            other => other.cloned().unwrap_or_default(),
        }
    }

    /// The characters of the root row, for the recognition assertions.
    fn root_chars(editor: &Editor) -> Vec<Char> {
        match editor.math().node_at(&Path::root()) {
            Some(Node::Row(row)) => row
                .iter()
                .filter_map(|node| match node {
                    Node::Char(character) => Some(*character),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn with_functions(names: &[&str]) -> Editor {
        let mut editor = Editor::new();
        editor.set_recognized_functions(names.iter().map(|name| (*name).to_owned()).collect());
        editor
    }

    fn type_str(editor: &mut Editor, text: &str) {
        for ch in text.chars() {
            assert!(editor.insert_char(ch));
        }
    }

    #[test]
    fn the_function_style_makes_typed_letters_operators() {
        let mut editor = Editor::new();
        editor.apply_function_style();
        editor.insert_char('s');
        let Node::Char(character) = first(&editor) else {
            panic!("expected a character");
        };
        assert_eq!(character.class, Class::Op);
        assert_eq!(character.font, Font::Upright);
    }

    #[test]
    fn typed_letters_that_name_a_function_become_the_function_style() {
        let mut editor = with_functions(&["sin", "cos"]);
        type_str(&mut editor, "sin");
        for character in root_chars(&editor) {
            assert_eq!(character.class, Class::Op);
            assert_eq!(character.font, Font::Upright);
        }
    }

    #[test]
    fn a_letter_after_a_recognised_function_stays_a_variable() {
        let mut editor = with_functions(&["sin"]);
        type_str(&mut editor, "sinx");
        let characters = root_chars(&editor);
        assert_eq!(characters.len(), 4);
        for character in &characters[..3] {
            assert_eq!(character.class, Class::Op);
            assert_eq!(character.font, Font::Upright);
        }
        assert_eq!(characters[3].class, Class::Ord);
        assert_eq!(characters[3].font, Font::Italic);
    }

    #[test]
    fn a_prefix_of_a_function_name_stays_variables() {
        let mut editor = with_functions(&["sin"]);
        type_str(&mut editor, "si");
        for character in root_chars(&editor) {
            assert_eq!(character.class, Class::Ord);
            assert_eq!(character.font, Font::Italic);
        }
    }

    #[test]
    fn the_longest_function_name_wins() {
        let mut editor = with_functions(&["sin", "sinh"]);
        type_str(&mut editor, "sinh");
        let characters = root_chars(&editor);
        assert_eq!(characters.len(), 4);
        assert!(
            characters
                .iter()
                .all(|character| character.class == Class::Op && character.font == Font::Upright),
            "sinh is recognised whole, not as sin plus a variable"
        );
    }

    #[test]
    fn a_multi_byte_function_name_is_recognised_whole() {
        let mut editor = with_functions(&["αβ"]);
        type_str(&mut editor, "αβ");
        for character in root_chars(&editor) {
            assert_eq!(character.class, Class::Op);
            assert_eq!(character.font, Font::Upright);
        }
    }

    #[test]
    fn an_explicit_style_turns_recognition_off() {
        let mut editor = with_functions(&["sin"]);
        editor.apply_font(Font::Italic);
        type_str(&mut editor, "sin");
        for character in root_chars(&editor) {
            assert_eq!(character.class, Class::Ord);
            assert_eq!(character.font, Font::Italic);
        }
        let mut editor = with_functions(&["sin"]);
        editor.apply_math_style();
        type_str(&mut editor, "sin");
        assert!(
            root_chars(&editor)
                .iter()
                .all(|character| character.class == Class::Op),
            "the math style turns recognition back on"
        );
    }

    #[test]
    fn undo_takes_back_the_recognition_with_the_typed_character() {
        let mut editor = with_functions(&["sin"]);
        type_str(&mut editor, "sin");
        assert!(editor.undo());
        let characters = root_chars(&editor);
        assert_eq!(characters.len(), 2, "the last letter is gone");
        for character in characters {
            assert_eq!(character.class, Class::Ord, "the run is variables again");
            assert_eq!(character.font, Font::Italic);
        }
    }

    #[test]
    fn a_size_class_does_not_hide_the_function_recognition() {
        let mut editor = with_functions(&["sin"]);
        editor.apply_style(MathStyle::Script);
        type_str(&mut editor, "sin");
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("the root is a row");
        };
        for node in row {
            let Node::Styled(styled) = node else {
                panic!("a size class wraps the typed character: {node:?}");
            };
            assert_eq!(styled.style, Some(MathStyle::Script), "档位留在外层");
            let Node::Char(character) = &styled.body else {
                panic!("the wrapper holds a character");
            };
            assert_eq!(character.class, Class::Op);
            assert_eq!(character.font, Font::Upright);
        }
    }

    #[test]
    fn loading_an_equation_keeps_the_function_list() {
        let mut editor = with_functions(&["sin"]);
        type_str(&mut editor, "x");
        editor.set_math(Math::new(Node::empty()));
        assert_eq!(editor.recognized_functions(), ["sin".to_owned()]);
        type_str(&mut editor, "sin");
        assert!(
            root_chars(&editor)
                .iter()
                .all(|character| character.class == Class::Op),
            "装入另一条公式后仍按函数样式排版"
        );
    }

    #[test]
    fn a_point_size_does_not_hide_the_function_recognition() {
        let mut editor = with_functions(&["sin"]);
        editor.apply_size(10.0);
        type_str(&mut editor, "sin");
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("the root is a row");
        };
        for node in row {
            let Node::Styled(styled) = node else {
                panic!("a point size wraps the typed character: {node:?}");
            };
            assert_eq!(styled.size, Some(Size::points(10.0)), "磅值留在外层");
            let Node::Char(character) = &styled.body else {
                panic!("the wrapper holds a character");
            };
            assert_eq!(character.class, Class::Op);
            assert_eq!(character.font, Font::Upright);
        }
    }

    #[test]
    fn a_text_style_run_is_not_clobbered_when_the_math_style_resumes() {
        let mut editor = with_functions(&["sin"]);
        editor.apply_font(Font::Upright);
        type_str(&mut editor, "ab");
        editor.apply_math_style();
        editor.insert_char('c');
        let characters = root_chars(&editor);
        assert_eq!(characters.len(), 3);
        for character in &characters[..2] {
            assert_eq!(character.class, Class::Ord, "文本样式的字符不被改写");
            assert_eq!(character.font, Font::Upright);
        }
        assert_eq!(characters[2].class, Class::Ord);
        assert_eq!(characters[2].font, Font::Italic);
    }

    #[test]
    fn deleting_a_letter_does_not_restyle_on_its_own_but_typing_continues_the_run() {
        let mut editor = with_functions(&["sin"]);
        type_str(&mut editor, "sin");
        assert!(editor.backspace());
        assert!(
            root_chars(&editor)
                .iter()
                .all(|character| character.class == Class::Op),
            "the backspace alone leaves the run as it was"
        );
        type_str(&mut editor, "x");
        assert!(
            root_chars(&editor)
                .iter()
                .all(|character| character.class == Class::Ord),
            "the run is re-read when typing continues, and six is no function"
        );
    }

    #[test]
    fn a_user_style_is_recorded_on_the_characters_typed() {
        let mut editor = Editor::new();
        editor.apply_style_ref(StyleRef::User1);
        editor.insert_char('x');
        let Node::Char(character) = first(&editor) else {
            panic!("expected a character");
        };
        assert_eq!(character.style_ref, Some(StyleRef::User1));
        assert_eq!(editor.typing_style_ref(), Some(StyleRef::User1));
    }

    #[test]
    fn the_math_style_clears_a_recorded_face_and_user_style() {
        let mut editor = Editor::new();
        editor.apply_style_ref(StyleRef::User2);
        editor.insert_char('x');
        editor.select_to(Cursor::start());
        editor.apply_math_style();
        let Node::Char(character) = first(&editor) else {
            panic!("expected a character");
        };
        assert_eq!(character.style_ref, None);
        assert_eq!(character.font, Font::Italic);
    }

    #[test]
    fn the_smaller_and_larger_commands_move_the_recorded_size() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        editor.select_to(Cursor::start());
        editor.apply_style(MathStyle::Script);
        editor.adjust_size(1.0);
        let Node::Styled(styled) = first(&editor) else {
            panic!("expected a styled node");
        };
        assert_eq!(styled.style, Some(MathStyle::Script));
        assert_eq!(styled.size, Some(Size::delta(1.0)));
        editor.adjust_size(1.0);
        let Node::Styled(styled) = first(&editor) else {
            panic!("expected a styled node");
        };
        assert_eq!(styled.size, Some(Size::delta(2.0)));
        editor.reset_size();
        let Node::Styled(styled) = first(&editor) else {
            panic!("expected a styled node");
        };
        assert_eq!(styled.size, None);
        assert_eq!(styled.style, Some(MathStyle::Script));
    }

    #[test]
    fn an_explicit_size_is_recorded_for_the_characters_typed() {
        let mut editor = Editor::new();
        editor.apply_size(14.0);
        editor.insert_char('x');
        let Node::Styled(styled) = first(&editor) else {
            panic!("expected a styled node");
        };
        assert_eq!(styled.size, Some(Size::points(14.0)));
    }

    #[test]
    fn a_size_class_clears_the_recorded_size() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        editor.select_to(Cursor::start());
        editor.apply_size(14.0);
        editor.apply_style(MathStyle::User2);
        let Node::Styled(styled) = first(&editor) else {
            panic!("expected a styled node");
        };
        assert_eq!(styled.style, Some(MathStyle::User2));
        assert_eq!(styled.size, None);
        assert_eq!(editor.typing_size(), None);
    }

    #[test]
    fn typing_classifies_characters() {
        let mut editor = Editor::new();
        for ch in "a+b=1".chars() {
            assert!(editor.insert_char(ch));
        }
        assert_eq!(flat(&editor), ["a", "+", "b", "=", "1"]);
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row[1], Node::symbol('+', Class::Bin));
        assert_eq!(row[0], Node::variable('a'));
        assert_eq!(row[3], Node::symbol('=', Class::Rel));
    }

    #[test]
    fn whitespace_becomes_an_explicit_space() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_char(' ');
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row[1], Node::Space(Space::Medium));
    }

    #[test]
    fn the_spacing_and_alignment_entries_insert_what_they_name() {
        let mut editor = Editor::new();
        editor.insert_space(Space::ZeroWidth);
        editor.insert_space(Space::OnePoint);
        editor.insert_align();
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(
            row,
            &vec![
                Node::Space(Space::ZeroWidth),
                Node::Space(Space::OnePoint),
                Node::Align,
            ]
        );
    }

    #[test]
    fn fraction_moves_caret_into_the_numerator() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        assert_eq!(editor.cursor().path.to_string(), "0.0");
        editor.insert_char('x');
        editor.move_vertical(false);
        assert_eq!(editor.cursor().path.to_string(), "0.1");
        editor.insert_char('y');
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 1);
        let Node::Frac(frac) = &row[0] else {
            panic!("expected a fraction, got {:?}", row[0])
        };
        assert_eq!(frac.num, Node::row([Node::variable('x')]));
        assert_eq!(frac.den, Node::row([Node::variable('y')]));
    }

    #[test]
    fn nth_root_puts_the_caret_in_the_radicand() {
        let mut editor = Editor::new();
        editor.insert_template(Template::NthRoot);
        assert_eq!(editor.cursor().path.to_string(), "0.1");
        editor.insert_char('x');
        editor.move_vertical(true);
        assert_eq!(editor.cursor().path.to_string(), "0.0");
        editor.insert_char('3');
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Sqrt(sqrt) = &row[0] else {
            panic!("expected a radical")
        };
        assert_eq!(sqrt.radicand, Node::row([Node::variable('x')]));
        assert_eq!(
            sqrt.index.as_ref(),
            Some(&Node::row([Node::symbol('3', Class::Ord)]))
        );
    }

    #[test]
    fn script_template_navigates_between_base_and_scripts() {
        let mut editor = Editor::new();
        editor.insert_template(Template::SubSuperscript);
        editor.insert_char('n');
        editor.move_vertical(false);
        assert_eq!(editor.cursor().path.to_string(), "0.1");
        editor.insert_char('i');
        editor.move_vertical(true);
        assert_eq!(editor.cursor().path.to_string(), "0.0");
        editor.move_vertical(true);
        assert_eq!(editor.cursor().path.to_string(), "0.2");
        editor.insert_char('2');
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Scripts(scripts) = &row[0] else {
            panic!("expected scripts")
        };
        assert_eq!(scripts.base, Node::row([Node::variable('n')]));
        assert_eq!(scripts.sub, Some(Node::row([Node::variable('i')])));
        assert_eq!(
            scripts.sup,
            Some(Node::row([Node::symbol('2', Class::Ord)]))
        );
    }

    #[test]
    fn a_labeled_arrow_moves_between_its_labels() {
        let mut editor = Editor::new();
        editor.insert_template(Template::LabeledArrow {
            arrow: mt_core::ArrowKind::Right,
            over: true,
            under: true,
        });
        editor.insert_char('u');
        editor.move_vertical(false);
        assert_eq!(editor.cursor().path.to_string(), "0.1");
        editor.insert_char('l');
        editor.move_vertical(true);
        assert_eq!(editor.cursor().path.to_string(), "0.0");
    }

    #[test]
    fn inserting_an_empty_template_then_leaving_removes_it() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        assert_eq!(editor.math().body.slot_count(), 1);
        assert!(editor.backspace());
        assert_eq!(editor.math().body.slot_count(), 0);
        assert_eq!(editor.cursor().path.to_string(), ".");
    }

    #[test]
    fn a_recorded_style_wraps_the_next_inserted_node() {
        let mut editor = Editor::new();
        editor.apply_style(MathStyle::Script);
        editor.insert_char('x');
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 1);
        let Node::Styled(styled) = &row[0] else {
            panic!("expected a styled node, got {:?}", row[0])
        };
        assert_eq!(styled.style, Some(MathStyle::Script));
        assert_eq!(styled.body, Node::variable('x'));
    }

    #[test]
    fn backspace_keeps_a_matrix_holding_one_filled_cell() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Matrix {
            rows: 2,
            cols: 2,
            kind: MatrixKind::Matrix,
            delims: None,
        });
        editor.insert_char('a');
        // Park the caret in a still-empty cell and try to leave the template.
        editor.cursor = Cursor {
            path: Path::root().child(0).child(1),
            index: 0,
        };
        assert!(
            !editor.backspace(),
            "a matrix with a filled cell must not be deleted"
        );
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 1);
        let Node::Matrix(matrix) = &row[0] else {
            panic!("expected a matrix, got {:?}", row[0])
        };
        assert_eq!(matrix.rows[0][0], Node::row([Node::variable('a')]));
    }

    #[test]
    fn backspace_keeps_a_partly_filled_template() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        editor.insert_char('x');
        editor.move_vertical(false);
        editor.backspace();
        assert_eq!(editor.math().body.slot_count(), 1);
        assert!(matches!(editor.math().body.slot(0), Some(Node::Frac(_))));
    }

    #[test]
    fn selection_wraps_into_a_template() {
        let mut editor = Editor::new();
        for ch in "ab".chars() {
            editor.insert_char(ch);
        }
        let start = Cursor {
            path: Path::root(),
            index: 0,
        };
        editor.cursor = start.clone();
        editor.anchor = Some(start);
        editor.cursor = Cursor {
            path: Path::root(),
            index: 2,
        };
        assert_eq!(editor.selection(), Some((0, 2)));
        editor.wrap_with(Template::SquareRoot);
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 1);
        let Node::Sqrt(sqrt) = &row[0] else {
            panic!("expected a radical")
        };
        assert_eq!(
            sqrt.radicand,
            Node::row([Node::variable('a'), Node::variable('b')])
        );
    }

    #[test]
    fn typing_replaces_the_selection() {
        let mut editor = Editor::new();
        for ch in "abc".chars() {
            editor.insert_char(ch);
        }
        editor.cursor = Cursor {
            path: Path::root(),
            index: 1,
        };
        editor.anchor = Some(Cursor {
            path: Path::root(),
            index: 0,
        });
        editor.insert_char('z');
        assert_eq!(flat(&editor), ["z", "b", "c"]);
    }

    #[test]
    fn arrow_keys_cross_slot_boundaries() {
        fn caret(editor: &Editor) -> (String, usize) {
            (editor.cursor().path.to_string(), editor.cursor().index)
        }

        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_template(Template::SquareRoot);
        editor.insert_char('x');
        assert_eq!(caret(&editor), ("1.0".to_owned(), 1));
        editor.move_left();
        assert_eq!(caret(&editor), ("1.0".to_owned(), 0));
        editor.move_left();
        assert_eq!(caret(&editor), ("1".to_owned(), 0));
        editor.move_left();
        assert_eq!(caret(&editor), (".".to_owned(), 1));
        editor.move_right();
        assert_eq!(caret(&editor), ("1.0".to_owned(), 0));
    }

    #[test]
    fn tab_visits_rows_in_document_order() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        let visited = {
            let mut seen = vec![editor.cursor().path.to_string()];
            for _ in 0..4 {
                editor.tab(true);
                seen.push(editor.cursor().path.to_string());
            }
            seen
        };
        assert_eq!(visited, ["0.0", "0.1", ".", "0.0", "0.1"]);
        editor.tab(false);
        assert_eq!(editor.cursor().path.to_string(), "0.0");
    }

    #[test]
    fn undo_and_redo_restore_equation_and_caret() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_template(Template::Fraction);
        editor.insert_char('1');
        assert_eq!(editor.cursor().path.to_string(), "1.0");
        assert!(editor.undo());
        assert_eq!(flat(&editor), ["a", "<2>"]);
        assert!(editor.undo());
        assert_eq!(flat(&editor), ["a"]);
        assert!(editor.redo());
        assert_eq!(flat(&editor), ["a", "<2>"]);
        assert_eq!(editor.cursor().path.to_string(), "1.0");
    }

    #[test]
    fn applying_a_font_restyles_the_selection() {
        let mut editor = Editor::new();
        for ch in "ab".chars() {
            editor.insert_char(ch);
        }
        editor.cursor = Cursor {
            path: Path::root(),
            index: 2,
        };
        editor.anchor = Some(Cursor {
            path: Path::root(),
            index: 0,
        });
        editor.apply_font(Font::BoldItalic);
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row[0], Node::char_with('a', Class::Ord, Font::BoldItalic));
        assert_eq!(row[1], Node::char_with('b', Class::Ord, Font::BoldItalic));
        assert_eq!(editor.typing_font(), Font::BoldItalic);
    }

    #[test]
    fn matrix_navigation_moves_between_rows() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Matrix {
            rows: 2,
            cols: 2,
            kind: MatrixKind::Matrix,
            delims: Some((Delim::Paren, Delim::Paren)),
        });
        assert_eq!(editor.cursor().path.to_string(), "0.0");
        editor.move_vertical(false);
        assert_eq!(editor.cursor().path.to_string(), "0.2");
        editor.move_vertical(false);
        assert_eq!(editor.cursor().path.to_string(), "0.2");
        editor.move_vertical(true);
        assert_eq!(editor.cursor().path.to_string(), "0.0");
    }

    #[test]
    fn vertical_move_stays_put_when_the_target_slot_does_not_exist() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Superscript);
        // Park the caret in the base and try to move down into the missing subscript.
        editor.cursor = Cursor {
            path: Path::root().child(0).child(0),
            index: 0,
        };
        editor.move_vertical(false);
        assert_eq!(editor.cursor().path.to_string(), "0.0");
        editor.insert_char('x');
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Scripts(scripts) = &row[0] else {
            panic!("expected scripts")
        };
        assert_eq!(scripts.base, Node::row([Node::variable('x')]));
        assert_eq!(scripts.sub, None);
    }

    #[test]
    fn move_left_falls_back_when_the_deepest_slot_is_not_a_row() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_template(Template::LimitBelow);
        editor.insert_char('x');
        editor.move_right();
        editor.move_right();
        editor.insert_char('b');
        // Moving left twice: first past 'b', then onto the limit below; its last slot (over)
        // is missing, so the caret must fall back to the position before the template instead
        // of a dead path.
        editor.move_left();
        editor.move_left();
        assert_eq!(editor.cursor().path.to_string(), ".");
        assert_eq!(editor.cursor().index, 1);
        editor.insert_char('z');
        assert_eq!(flat(&editor), ["a", "z", "<3>", "b"]);
    }

    #[test]
    fn move_right_falls_back_when_the_deepest_slot_is_not_a_row() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.apply_style(MathStyle::Script);
        editor.insert_char('x');
        editor.cursor = Cursor {
            path: Path::root(),
            index: 0,
        };
        // Moving right onto the styled character must not park the caret on the Styled node.
        editor.move_right();
        assert_eq!(editor.cursor().path.to_string(), ".");
        assert_eq!(editor.cursor().index, 1);
        editor.move_right();
        assert_eq!(editor.cursor().path.to_string(), ".");
        assert_eq!(editor.cursor().index, 2);
        editor.typing_style = None;
        editor.insert_char('y');
        assert_eq!(flat(&editor), ["a", "<1>", "y"]);
    }

    #[test]
    fn a_selection_transfers_into_a_function_body_keeping_the_fence() {
        let mut editor = Editor::new();
        for ch in "ab".chars() {
            editor.insert_char(ch);
        }
        editor.cursor = Cursor {
            path: Path::root(),
            index: 2,
        };
        editor.anchor = Some(Cursor {
            path: Path::root(),
            index: 0,
        });
        editor.wrap_with(Template::Function("sin"));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 1);
        let Node::Fence(fence) = row[0].slot(1).unwrap() else {
            panic!("expected a fence, got {:?}", row[0])
        };
        assert_eq!(
            fence.body,
            Node::row([Node::variable('a'), Node::variable('b')])
        );
        assert_eq!(editor.cursor().path.to_string(), "0.1.0");
    }

    #[test]
    fn select_all_takes_the_whole_equation_as_one_selection() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_char('+');
        editor.insert_template(Template::Fraction);
        editor.insert_char('b');
        editor.select_all();
        assert_eq!(editor.selection(), Some((0, 3)));
        assert_eq!(editor.cursor().path, Path::root());
        assert_eq!(editor.cursor().index, 3);
    }

    #[test]
    fn select_all_leaves_an_empty_equation_without_a_selection() {
        let mut editor = Editor::new();
        editor.select_all();
        assert_eq!(editor.selection(), None);
    }

    #[test]
    fn the_selection_reads_back_as_an_equation() {
        let mut editor = Editor::new();
        for ch in "a+b".chars() {
            editor.insert_char(ch);
        }
        editor.cursor = Cursor {
            path: Path::root(),
            index: 3,
        };
        editor.anchor = Some(Cursor {
            path: Path::root(),
            index: 1,
        });
        let selected = editor.selected_math().expect("a selection");
        assert_eq!(
            selected.body,
            Node::row([Node::symbol('+', Class::Bin), Node::variable('b')])
        );
        assert_eq!(selected.style, editor.math().style);
    }

    #[test]
    fn no_selection_reads_back_as_no_equation() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        assert!(editor.selected_math().is_none());
    }

    #[test]
    fn deleting_a_selection_is_one_undo_step() {
        let mut editor = Editor::new();
        for ch in "a+b".chars() {
            editor.insert_char(ch);
        }
        editor.select_all();
        assert!(editor.delete_selection());
        assert_eq!(flat(&editor), Vec::<String>::new());
        assert!(editor.undo());
        assert_eq!(flat(&editor), ["a", "+", "b"]);
        assert_eq!(editor.selection(), Some((0, 3)));
    }

    #[test]
    fn deleting_without_a_selection_changes_nothing() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        assert!(!editor.delete_selection());
        assert_eq!(flat(&editor), ["a"]);
        // The only step on the stack is the typed character, so the refused delete added none.
        assert!(editor.undo());
        assert_eq!(flat(&editor), Vec::<String>::new());
    }

    #[test]
    fn inserting_an_equation_puts_it_at_the_caret() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        let pasted = mt_core::Math::new(Node::row([
            Node::variable('x'),
            Node::symbol('+', Class::Bin),
            Node::symbol('1', Class::Ord),
        ]));
        assert!(editor.insert_math(&pasted));
        assert_eq!(flat(&editor), ["a", "x", "+", "1"]);
        assert_eq!(editor.cursor().index, 4);
        // 再粘一次得到第二份，撤销一步只撤掉这一次粘贴。
        assert!(editor.insert_math(&pasted));
        assert_eq!(flat(&editor), ["a", "x", "+", "1", "x", "+", "1"]);
        assert!(editor.undo());
        assert_eq!(flat(&editor), ["a", "x", "+", "1"]);
    }

    #[test]
    fn pasting_over_a_selection_replaces_it() {
        let mut editor = Editor::new();
        for ch in "ab".chars() {
            editor.insert_char(ch);
        }
        editor.select_all();
        let pasted = mt_core::Math::new(Node::row([Node::variable('z')]));
        assert!(editor.insert_math(&pasted));
        assert_eq!(flat(&editor), ["z"]);
    }

    #[test]
    fn an_empty_paste_inserts_nothing() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        let empty = mt_core::Math::new(Node::empty());
        assert!(!editor.insert_math(&empty));
        assert_eq!(flat(&editor), ["a"]);
        // 没有插入就不该留下撤销步骤。
        assert!(editor.undo());
        assert_eq!(flat(&editor), Vec::<String>::new());
    }

    #[test]
    fn applying_a_style_wraps_plain_characters() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        editor.cursor = Cursor {
            path: Path::root(),
            index: 1,
        };
        editor.anchor = Some(Cursor {
            path: Path::root(),
            index: 0,
        });
        editor.apply_style(MathStyle::Script);
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Styled(styled) = &row[0] else {
            panic!("expected a styled node, got {:?}", row[0])
        };
        assert_eq!(styled.style, Some(MathStyle::Script));
        assert_eq!(styled.body, Node::variable('x'));
    }

    #[test]
    fn replacing_a_fraction_with_a_root_keeps_the_numerator_and_drops_the_denominator() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        editor.insert_char('a');
        editor.move_vertical(false);
        editor.insert_char('b');
        assert!(editor.replace_template(Template::SquareRoot));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 1);
        let Node::Sqrt(sqrt) = &row[0] else {
            panic!("expected a radical, got {:?}", row[0])
        };
        assert_eq!(sqrt.radicand, Node::row([Node::variable('a')]));
        assert_eq!(sqrt.index, None);
        assert_eq!(editor.cursor().path.to_string(), "0.0");
    }

    #[test]
    fn replacing_a_root_with_a_fraction_leaves_the_denominator_empty() {
        let mut editor = Editor::new();
        editor.insert_template(Template::SquareRoot);
        editor.insert_char('x');
        assert!(editor.replace_template(Template::Fraction));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Frac(frac) = &row[0] else {
            panic!("expected a fraction, got {:?}", row[0])
        };
        assert_eq!(frac.num, Node::row([Node::variable('x')]));
        assert!(frac.den.is_empty_slot());
        assert_eq!(editor.cursor().path.to_string(), "0.0");
    }

    #[test]
    fn replacing_uses_the_selected_template() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_template(Template::Fraction);
        editor.insert_char('n');
        editor.move_vertical(false);
        editor.insert_char('d');
        editor.cursor = Cursor {
            path: Path::root(),
            index: 2,
        };
        editor.anchor = Some(Cursor {
            path: Path::root(),
            index: 1,
        });
        assert_eq!(editor.selection(), Some((1, 2)));
        assert!(editor.replace_template(Template::SlashFraction));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(
            row.len(),
            2,
            "the replacement must not add a second template"
        );
        let Node::Frac(frac) = &row[1] else {
            panic!("expected a fraction, got {:?}", row[1])
        };
        assert_eq!(frac.kind, FracKind::Linear);
        assert_eq!(frac.num, Node::row([Node::variable('n')]));
        assert_eq!(frac.den, Node::row([Node::variable('d')]));
    }

    #[test]
    fn replacing_outside_a_template_changes_nothing() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        let before = editor.math().clone();
        assert!(!editor.replace_template(Template::Fraction));
        assert_eq!(editor.math(), &before);
        // One undo step from typing remains, and the failed replacement adds none.
        assert!(editor.undo());
        assert!(!editor.undo());
    }

    #[test]
    fn replacing_a_template_is_one_undo_step() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        editor.insert_char('x');
        editor.move_vertical(false);
        editor.insert_char('y');
        assert!(editor.replace_template(Template::Binomial));
        assert!(editor.undo());
        assert_eq!(editor.cursor().path.to_string(), "0.1");
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Frac(frac) = &row[0] else {
            panic!("expected a fraction, got {:?}", row[0])
        };
        assert_eq!(frac.kind, FracKind::Bar);
        assert_eq!(frac.num, Node::row([Node::variable('x')]));
        assert_eq!(frac.den, Node::row([Node::variable('y')]));
        assert!(editor.redo());
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Frac(frac) = &row[0] else {
            panic!("expected a fraction, got {:?}", row[0])
        };
        assert_eq!(frac.kind, FracKind::NoBar);
    }

    #[test]
    fn replacing_puts_the_caret_where_inserting_the_template_would() {
        let mut replaced = Editor::new();
        replaced.insert_template(Template::Fraction);
        replaced.insert_char('x');
        replaced.move_vertical(false);
        replaced.replace_template(Template::SquareRoot);
        let mut inserted = Editor::new();
        inserted.insert_template(Template::SquareRoot);
        assert_eq!(replaced.cursor().path, inserted.cursor().path);
    }

    #[test]
    fn replacing_with_a_function_keeps_the_name_and_takes_the_first_slot() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        editor.insert_char('x');
        editor.move_vertical(false);
        editor.insert_char('y');
        assert!(editor.replace_template(Template::Function("sin")));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 1);
        let Node::Row(function) = &row[0] else {
            panic!("expected a function row, got {:?}", row[0])
        };
        assert_eq!(function.len(), 2);
        assert_eq!(function[0], Node::text("sin"));
        let Node::Fence(fence) = &function[1] else {
            panic!("expected the argument fence, got {:?}", function[1])
        };
        assert_eq!(fence.body, Node::row([Node::variable('x')]));
        assert_eq!(editor.cursor().path.to_string(), "0.1.0");
        assert!(editor.insert_char('z'));
        let Node::Row(function) = editor.math().node_at(&Path::root().child(0)).unwrap() else {
            unreachable!()
        };
        let Node::Fence(fence) = &function[1] else {
            panic!("expected the argument fence, got {:?}", function[1])
        };
        assert_eq!(
            fence.body,
            Node::row([Node::variable('z'), Node::variable('x')])
        );
    }

    #[test]
    fn replacing_with_a_large_operator_keeps_the_operator() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        editor.insert_char('x');
        editor.move_vertical(false);
        editor.insert_char('n');
        assert!(editor.replace_template(Template::BigOp {
            operator: BigOperator::Sum,
            limits: true,
            sub: true,
            sup: true,
        }));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Big(big) = &row[0] else {
            panic!("expected a large operator, got {:?}", row[0])
        };
        let Node::Row(base) = &big.base else {
            panic!("expected a base row, got {:?}", big.base)
        };
        assert_eq!(base[0], Node::symbol('\u{2211}', Class::Op));
        assert_eq!(base[1..], [Node::variable('x')]);
        assert_eq!(big.sub, Some(Node::row([Node::variable('n')])));
        assert_eq!(big.sup, Some(Node::empty()));
    }

    #[test]
    fn replacing_a_large_operator_with_another_keeps_one_operator() {
        let mut editor = Editor::new();
        editor.insert_template(Template::BigOp {
            operator: BigOperator::Sum,
            limits: true,
            sub: true,
            sup: true,
        });
        editor.move_line_end();
        editor.insert_char('x');
        editor.move_vertical(false);
        editor.insert_char('n');
        assert!(editor.replace_template(Template::BigOp {
            operator: BigOperator::Product,
            limits: true,
            sub: true,
            sup: true,
        }));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Big(big) = &row[0] else {
            panic!("expected a large operator, got {:?}", row[0])
        };
        let Node::Row(base) = &big.base else {
            panic!("expected a base row, got {:?}", big.base)
        };
        assert_eq!(
            base,
            &vec![Node::symbol('\u{220F}', Class::Op), Node::variable('x')],
            "the source operator is dropped, only the target operator stays"
        );
        assert_eq!(big.sub, Some(Node::row([Node::variable('n')])));
    }

    #[test]
    fn inserting_a_table_matrix_is_one_undo_step() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.cursor = Cursor {
            path: Path::root(),
            index: 0,
        };
        editor.insert_matrix(vec![
            vec![Node::row([Node::variable('x')]), Node::empty()],
            vec![Node::empty(), Node::row([Node::symbol('1', Class::Ord)])],
        ]);
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 2);
        let Node::Matrix(matrix) = &row[0] else {
            panic!("expected a matrix, got {:?}", row[0])
        };
        assert_eq!(matrix.row_count(), 2);
        assert_eq!(matrix.col_count(), 2);
        assert_eq!(matrix.rows[0][0], Node::row([Node::variable('x')]));
        assert!(matrix.rows[0][1].is_empty_slot());
        assert!(matrix.rows[1][0].is_empty_slot());
        assert_eq!(
            matrix.rows[1][1],
            Node::row([Node::symbol('1', Class::Ord)])
        );
        assert!(editor.undo());
        assert_eq!(editor.cursor().path.to_string(), ".");
        assert_eq!(editor.cursor().index, 0);
        assert_eq!(flat(&editor), ["a"]);
    }

    #[test]
    fn the_current_alignment_of_the_table_is_readable() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        assert_eq!(editor.table_alignment(), None, "no table around the caret");
        editor.insert_template(Template::Matrix {
            rows: 1,
            cols: 1,
            kind: MatrixKind::Pile,
            delims: None,
        });
        assert_eq!(
            editor.table_alignment(),
            Some((Side::Center, VerticalAlign::Center))
        );
        assert!(editor.set_stack_align(VerticalAlign::Bottom));
        assert_eq!(
            editor.table_alignment(),
            Some((Side::Center, VerticalAlign::Bottom))
        );
    }

    #[test]
    fn the_line_spacing_command_reaches_the_row_holding_the_caret() {
        let mut matrix = Matrix::empty(3, 1);
        for (row, ch) in matrix.rows.iter_mut().zip(['a', 'n', 'm']) {
            row[0] = Node::row([Node::variable(ch)]);
        }
        let mut editor = Editor::from_math(Math::new(Node::Matrix(Box::new(matrix))));
        editor.cursor = Cursor {
            path: Path::root().child(0).child(1),
            index: 0,
        };
        assert_eq!(
            editor.line_spacing(),
            Some(None),
            "the row uses the default"
        );
        assert!(editor.set_line_spacing(Some(30.0)));
        assert_eq!(editor.line_spacing(), Some(Some(30.0)));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &row[0] else {
            unreachable!()
        };
        assert_eq!(
            matrix.line_spacings,
            vec![None, Some(30.0), None],
            "only the caret's row takes the value"
        );

        editor.cursor = Cursor {
            path: Path::root().child(0).child(2),
            index: 0,
        };
        assert!(editor.set_line_spacing(Some(18.0)));
        assert_eq!(editor.line_spacing(), Some(Some(18.0)));
        assert!(editor.undo());
        assert_eq!(editor.line_spacing(), Some(None), "the value is undoable");

        assert!(editor.set_line_spacing(Some(18.0)));
        assert!(editor.set_line_spacing(None));
        assert_eq!(
            editor.line_spacing(),
            Some(None),
            "None returns to the default"
        );
        assert!(!editor.set_line_spacing(Some(-1.0)));
        assert!(!editor.set_line_spacing(Some(f64::NAN)));
    }

    #[test]
    fn the_line_spacing_command_needs_a_table_row() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        assert_eq!(editor.line_spacing(), None);
        assert!(!editor.set_line_spacing(Some(20.0)));
    }

    #[test]
    fn the_fence_alignment_command_reaches_the_fence_around_the_caret() {
        let fence = || {
            Node::Fence(Box::new(Fence {
                open: Delim::Paren,
                close: Delim::Paren,
                body: Node::row([Node::variable('x')]),
                align: FenceAlign::Axis,
            }))
        };
        let mut editor = Editor::from_math(Math::new(fence()));
        editor.cursor = Cursor {
            path: Path::root().child(0).child(0),
            index: 0,
        };
        assert_eq!(editor.fence_align(), Some(FenceAlign::Axis));
        assert!(editor.set_fence_align(FenceAlign::Contents));
        assert_eq!(editor.fence_align(), Some(FenceAlign::Contents));
        assert!(editor.undo());
        assert_eq!(editor.fence_align(), Some(FenceAlign::Axis));

        // Selecting the whole template reaches it from the row that holds it.
        editor.cursor = Cursor {
            path: Path::root(),
            index: 1,
        };
        editor.anchor = Some(Cursor {
            path: Path::root(),
            index: 0,
        });
        assert_eq!(editor.fence_align(), Some(FenceAlign::Axis));
        assert!(editor.set_fence_align(FenceAlign::Centered));
        assert!(!editor.set_fence_align(FenceAlign::Centered), "no change");
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Fence(fence) = &row[0] else {
            unreachable!()
        };
        assert_eq!(fence.align, FenceAlign::Centered);
    }

    #[test]
    fn a_delimited_table_takes_a_fence_alignment_by_gaining_a_fence() {
        let mut matrix = Matrix::empty(2, 1);
        matrix.rows[0][0] = Node::variable('a');
        matrix.rows[1][0] = Node::variable('n');
        matrix.delims = Some((Delim::Paren, Delim::Paren));
        let mut editor = Editor::from_math(Math::new(Node::Matrix(Box::new(matrix))));
        editor.cursor = Cursor {
            path: Path::root().child(0).child(0),
            index: 0,
        };
        assert_eq!(editor.fence_align(), Some(FenceAlign::Axis));
        assert!(!editor.set_fence_align(FenceAlign::Axis), "no change");

        assert!(editor.set_fence_align(FenceAlign::Contents));
        let Node::Row(root) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Fence(fence) = &root[0] else {
            panic!("the table is wrapped in a fence: {:?}", root[0]);
        };
        assert_eq!(fence.open, Delim::Paren);
        assert_eq!(fence.close, Delim::Paren);
        assert_eq!(fence.align, FenceAlign::Contents);
        let Node::Matrix(matrix) = &fence.body else {
            panic!("the fence holds the table: {:?}", fence.body);
        };
        assert_eq!(matrix.delims, None, "the delimiters moved to the fence");
        assert_eq!(
            editor.cursor().path.to_string(),
            "0.0.0",
            "the caret stays in its cell one level deeper"
        );
        assert_eq!(editor.fence_align(), Some(FenceAlign::Contents));
        assert!(editor.insert_char('x'), "the caret still edits the cell");

        assert!(editor.undo(), "the typed character");
        assert!(editor.undo(), "the wrapping");
        assert_eq!(editor.fence_align(), Some(FenceAlign::Axis));
        let Node::Row(root) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &root[0] else {
            unreachable!()
        };
        assert_eq!(matrix.delims, Some((Delim::Paren, Delim::Paren)));
    }

    #[test]
    fn a_cases_table_moves_its_implicit_brace_into_the_fence() {
        let mut matrix = Matrix::empty(1, 1);
        matrix.rows[0][0] = Node::variable('a');
        matrix.kind = MatrixKind::Cases;
        matrix.delims = Some((Delim::Brace, Delim::None));
        matrix.align = Side::Left;
        let mut editor = Editor::from_math(Math::new(Node::Matrix(Box::new(matrix))));
        editor.cursor = Cursor {
            path: Path::root().child(0).child(0),
            index: 0,
        };
        assert!(editor.set_fence_align(FenceAlign::Contents));
        let Node::Row(root) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Fence(fence) = &root[0] else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &fence.body else {
            unreachable!()
        };
        assert_eq!(matrix.delims, None);
        assert_eq!(
            matrix.kind,
            MatrixKind::Matrix,
            "the kind no longer draws a brace of its own"
        );
        assert_eq!(fence.open, Delim::Brace);
        assert_eq!(fence.close, Delim::None);
    }

    #[test]
    fn selecting_a_delimited_table_reaches_its_delimiters() {
        let mut matrix = Matrix::empty(1, 1);
        matrix.rows[0][0] = Node::variable('a');
        matrix.delims = Some((Delim::Bracket, Delim::Bracket));
        let mut editor = Editor::from_math(Math::new(Node::Matrix(Box::new(matrix))));
        editor.cursor = Cursor {
            path: Path::root(),
            index: 1,
        };
        editor.anchor = Some(Cursor {
            path: Path::root(),
            index: 0,
        });
        assert_eq!(editor.fence_align(), Some(FenceAlign::Axis));
        assert!(editor.set_fence_align(FenceAlign::Centered));
        let Node::Row(root) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Fence(fence) = &root[0] else {
            unreachable!()
        };
        assert_eq!(fence.align, FenceAlign::Centered);
        assert_eq!(editor.selection(), Some((0, 1)));
    }

    #[test]
    fn the_fence_alignment_command_needs_a_fence() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        assert_eq!(editor.fence_align(), None);
        assert!(!editor.set_fence_align(FenceAlign::Centered));
        assert!(!editor.rotate_fence_align());
    }

    #[test]
    fn rotating_the_fence_alignment_walks_the_three_levels_and_wraps() {
        let mut editor = Editor::from_math(Math::new(Node::Fence(Box::new(Fence {
            open: Delim::Paren,
            close: Delim::Paren,
            body: Node::row([Node::variable('x')]),
            align: FenceAlign::Axis,
        }))));
        editor.cursor = Cursor {
            path: Path::root().child(0).child(0),
            index: 0,
        };
        assert!(editor.rotate_fence_align());
        assert_eq!(editor.fence_align(), Some(FenceAlign::Contents));
        assert!(editor.rotate_fence_align());
        assert_eq!(editor.fence_align(), Some(FenceAlign::Centered));
        assert!(editor.rotate_fence_align());
        assert_eq!(editor.fence_align(), Some(FenceAlign::Axis));
    }

    #[test]
    fn a_loaded_table_cell_gets_a_row_the_caret_can_enter() {
        let mut matrix = Matrix::empty(1, 2);
        matrix.rows[0][0] = Node::variable('a');
        matrix.rows[0][1] = Node::symbol('=', Class::Rel);
        let mut editor = Editor::from_math(Math::new(Node::Matrix(Box::new(matrix))));
        let Node::Row(body) = &editor.math().body else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &body[0] else {
            unreachable!()
        };
        assert!(matrix.rows[0][0].is_row(), "the bare cell gained a row");
        assert!(matrix.rows[0][1].is_row());
        // The caret enters the first cell and types into it.
        editor.cursor = Cursor {
            path: Path::root().child(0).child(0),
            index: 0,
        };
        assert!(editor.insert_char('x'));
        let Node::Row(body) = &editor.math().body else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &body[0] else {
            unreachable!()
        };
        let Node::Row(cell) = &matrix.rows[0][0] else {
            unreachable!()
        };
        assert_eq!(cell[0], Node::variable('x'));
        assert!(
            editor.set_stack_align(VerticalAlign::Bottom),
            "the caret is in the table"
        );
    }

    #[test]
    fn a_pasted_table_cell_gets_a_row_too() {
        let mut editor = Editor::new();
        editor.insert_matrix(vec![vec![Node::text("1"), Node::variable('a')]]);
        let Node::Row(body) = &editor.math().body else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &body[0] else {
            unreachable!()
        };
        assert!(matrix.rows[0][0].is_row());
        assert!(matrix.rows[0][1].is_row());
    }

    #[test]
    fn the_alignment_commands_reach_the_table_around_the_caret() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        assert!(
            !editor.set_align(Side::Left),
            "there is no table around the caret"
        );
        assert!(!editor.set_stack_align(VerticalAlign::Top));

        editor.insert_template(Template::Matrix {
            rows: 2,
            cols: 2,
            kind: MatrixKind::Pile,
            delims: None,
        });
        assert!(editor.set_align(Side::AtRelation));
        assert!(editor.set_stack_align(VerticalAlign::Bottom));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &row[1] else {
            panic!("the template sits after the character: {row:?}")
        };
        assert_eq!(matrix.align, Side::AtRelation);
        assert_eq!(matrix.stack_align, VerticalAlign::Bottom);
    }

    #[test]
    fn the_alignment_commands_reach_the_innermost_table() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Matrix {
            rows: 1,
            cols: 1,
            kind: MatrixKind::Pile,
            delims: None,
        });
        editor.insert_template(Template::Matrix {
            rows: 1,
            cols: 1,
            kind: MatrixKind::Pile,
            delims: None,
        });
        assert!(editor.set_align(Side::Left));
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Matrix(outer) = &row[0] else {
            unreachable!()
        };
        assert_eq!(outer.align, Side::Center, "the outer table is untouched");
        let Node::Row(cell) = &outer.rows[0][0] else {
            panic!("the cell holds the inner table: {:?}", outer.rows[0][0])
        };
        let Node::Matrix(inner) = &cell[0] else {
            panic!("the cell holds the inner table: {cell:?}")
        };
        assert_eq!(inner.align, Side::Left);
    }

    #[test]
    fn setting_the_alignment_clears_the_per_column_rules() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Matrix {
            rows: 1,
            cols: 2,
            kind: MatrixKind::Matrix,
            delims: None,
        });
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &row[0] else {
            unreachable!()
        };
        let path = Path::root().child(0);
        let mut with_columns = matrix.as_ref().clone();
        with_columns.columns = vec![Side::Left, Side::Right];
        editor.math.body = Node::row([Node::Matrix(Box::new(with_columns))]);
        editor.cursor = Cursor {
            path: path.child(0),
            index: 0,
        };
        assert!(editor.set_align(Side::Center));
        let Some(Node::Matrix(matrix)) = editor.math().node_at(&path) else {
            unreachable!()
        };
        assert!(matrix.columns.is_empty(), "the whole-table value wins");
    }

    #[test]
    fn an_alignment_change_is_one_undo_step() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Matrix {
            rows: 2,
            cols: 1,
            kind: MatrixKind::Pile,
            delims: None,
        });
        assert!(editor.set_align(Side::Right));
        assert!(editor.set_stack_align(VerticalAlign::Top));
        assert!(editor.undo());
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &row[0] else {
            unreachable!()
        };
        assert_eq!(matrix.stack_align, VerticalAlign::Center, "one step back");
        assert_eq!(matrix.align, Side::Right);
        assert!(editor.undo());
        let Node::Row(row) = editor.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &row[0] else {
            unreachable!()
        };
        assert_eq!(matrix.align, Side::Center, "the earlier step");
    }

    #[test]
    fn the_placement_flag_is_one_undo_step() {
        let mut editor = Editor::new();
        assert!(!editor.inline(), "a new equation is a display equation");
        assert!(editor.set_inline(true));
        assert!(editor.inline());
        assert!(!editor.set_inline(true), "the same value changes nothing");
        assert!(editor.undo());
        assert!(!editor.inline());
        assert!(editor.redo());
        assert!(editor.inline());
    }

    /// A two-by-two table of single letters, with the caret in its first cell.
    fn letter_table() -> Editor {
        let mut editor = Editor::new();
        editor.insert_matrix(vec![
            vec![
                Node::row([Node::variable('a')]),
                Node::row([Node::variable('b')]),
            ],
            vec![
                Node::row([Node::variable('c')]),
                Node::row([Node::variable('d')]),
            ],
        ]);
        editor.cursor = Cursor {
            path: Path::root().child(0).child(0),
            index: 0,
        };
        editor
    }

    /// The table at the start of the equation.
    fn table_of(editor: &Editor) -> &Matrix {
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &row[0] else {
            panic!("the equation starts with a table: {row:?}")
        };
        matrix
    }

    fn letter(ch: char) -> Node {
        Node::row([Node::variable(ch)])
    }

    #[test]
    fn inserting_a_row_adds_an_empty_row_and_moves_the_caret_into_it() {
        let mut editor = letter_table();
        assert!(editor.insert_row(true));
        let table = table_of(&editor);
        assert_eq!(table.row_count(), 3);
        assert_eq!(table.col_count(), 2);
        assert_eq!(table.rows[0], vec![Node::empty(); 2]);
        assert_eq!(table.rows[1][0], letter('a'));
        assert_eq!(
            editor.table_cell(),
            Some((0, 0)),
            "the caret is in the new row"
        );
        assert_eq!(editor.cursor().index, 0, "in the empty slot");

        assert!(editor.undo());
        let table = table_of(&editor);
        assert_eq!(table.row_count(), 2);
        assert_eq!(table.rows[0][0], letter('a'));
        assert_eq!(table.rows[1][1], letter('d'));
    }

    #[test]
    fn inserting_a_row_below_puts_the_caret_in_the_new_row_and_keeps_the_content() {
        let mut editor = letter_table();
        editor.cursor = Cursor {
            path: Path::root().child(0).child(2),
            index: 0,
        };
        assert!(editor.insert_row(false));
        let table = table_of(&editor);
        assert_eq!(table.row_count(), 3);
        assert_eq!(table.rows[0][0], letter('a'));
        assert_eq!(table.rows[1][0], letter('c'));
        assert_eq!(table.rows[2], vec![Node::empty(); 2]);
        assert_eq!(editor.table_cell(), Some((2, 0)));
    }

    #[test]
    fn inserting_a_column_adds_a_cell_to_every_row() {
        let mut editor = letter_table();
        editor.cursor = Cursor {
            path: Path::root().child(0).child(1),
            index: 0,
        };
        assert!(editor.insert_column(false));
        let table = table_of(&editor);
        assert_eq!(table.col_count(), 3);
        assert_eq!(table.rows[0], vec![letter('a'), letter('b'), Node::empty()]);
        assert_eq!(table.rows[1], vec![letter('c'), letter('d'), Node::empty()]);
        assert_eq!(
            editor.table_cell(),
            Some((0, 2)),
            "the caret is in the new column"
        );

        assert!(editor.undo());
        let table = table_of(&editor);
        assert_eq!(table.col_count(), 2);
        assert_eq!(table.rows[1], vec![letter('c'), letter('d')]);
    }

    #[test]
    fn inserting_a_column_to_the_left_puts_the_caret_in_the_new_column() {
        let mut editor = letter_table();
        editor.cursor = Cursor {
            path: Path::root().child(0).child(1),
            index: 0,
        };
        assert!(editor.insert_column(true));
        let table = table_of(&editor);
        assert_eq!(table.col_count(), 3);
        assert_eq!(table.rows[0], vec![letter('a'), Node::empty(), letter('b')]);
        assert_eq!(editor.table_cell(), Some((0, 1)));
    }

    #[test]
    fn deleting_a_row_or_column_discards_it_and_undo_restores_it() {
        let mut editor = letter_table();
        assert!(editor.delete_row());
        let table = table_of(&editor);
        assert_eq!(table.row_count(), 1);
        assert_eq!(table.rows[0], vec![letter('c'), letter('d')]);
        assert_eq!(editor.table_cell(), Some((0, 0)));
        assert!(editor.undo());
        let table = table_of(&editor);
        assert_eq!(table.row_count(), 2);
        assert_eq!(table.rows[0], vec![letter('a'), letter('b')]);
        assert_eq!(table.rows[1], vec![letter('c'), letter('d')]);

        let mut editor = letter_table();
        assert!(editor.delete_column());
        let table = table_of(&editor);
        assert_eq!(table.col_count(), 1);
        assert_eq!(table.rows[0], vec![letter('b')]);
        assert_eq!(table.rows[1], vec![letter('d')]);
        assert!(editor.undo());
        let table = table_of(&editor);
        assert_eq!(table.col_count(), 2);
        assert_eq!(table.rows[0], vec![letter('a'), letter('b')]);
        assert_eq!(table.rows[1], vec![letter('c'), letter('d')]);
    }

    #[test]
    fn table_commands_refuse_a_caret_outside_a_table_and_a_zero_shape() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        assert!(!editor.insert_row(true));
        assert!(!editor.insert_column(false));
        assert!(!editor.delete_row());
        assert!(!editor.delete_column());
        assert!(!editor.set_matrix_size(2, 2));
        assert!(!editor.set_row_line(0, LineStyle::Solid));
        assert!(!editor.set_col_line(0, LineStyle::Solid));
        assert!(!editor.set_cell_align(VerticalAlign::Top));

        let mut editor = letter_table();
        assert!(!editor.set_matrix_size(0, 2));
        assert!(!editor.set_matrix_size(2, 0));
    }

    /// Replace the table's per-column rules with `columns`.
    fn set_columns(editor: &mut Editor, columns: Vec<Side>) {
        let Some(Node::Row(row)) = editor.math.node_at(&Path::root()) else {
            unreachable!()
        };
        let Node::Matrix(matrix) = &row[0] else {
            unreachable!()
        };
        let mut matrix = matrix.as_ref().clone();
        matrix.columns = columns;
        editor.math.body = Node::row([Node::Matrix(Box::new(matrix))]);
    }

    #[test]
    fn per_column_rules_follow_the_columns() {
        let mut editor = letter_table();
        set_columns(&mut editor, vec![Side::Left, Side::Right]);
        assert!(editor.delete_column());
        assert_eq!(table_of(&editor).columns, vec![Side::Right]);
        assert!(editor.undo());
        assert_eq!(table_of(&editor).columns, vec![Side::Left, Side::Right]);

        let mut editor = letter_table();
        set_columns(&mut editor, vec![Side::Left, Side::Right]);
        editor.cursor = Cursor {
            path: Path::root().child(0).child(1),
            index: 0,
        };
        assert!(editor.insert_column(false));
        assert_eq!(
            table_of(&editor).columns,
            vec![Side::Left, Side::Right, Side::Center]
        );
        assert!(editor.undo());
        assert_eq!(table_of(&editor).columns, vec![Side::Left, Side::Right]);

        let mut editor = letter_table();
        set_columns(&mut editor, vec![Side::Left, Side::Right]);
        assert!(editor.set_matrix_size(2, 1));
        assert_eq!(table_of(&editor).columns, vec![Side::Left]);
        assert!(editor.set_matrix_size(2, 3));
        assert_eq!(
            table_of(&editor).columns,
            vec![Side::Left, Side::Center, Side::Center]
        );
    }

    #[test]
    fn choosing_the_current_alignment_still_clears_the_per_column_rules() {
        let mut editor = letter_table();
        set_columns(&mut editor, vec![Side::Center, Side::Center]);
        assert_eq!(table_of(&editor).align, Side::Center);
        assert!(editor.set_align(Side::Center));
        assert!(table_of(&editor).columns.is_empty());
    }

    #[test]
    fn row_edits_move_the_per_row_line_spacings_with_their_rows() {
        let mut editor = letter_table();
        editor.cursor = Cursor {
            path: Path::root().child(0).child(2),
            index: 0,
        };
        assert!(editor.set_line_spacing(Some(24.0)));
        assert_eq!(table_of(&editor).line_spacings, vec![None, Some(24.0)]);
        assert!(editor.insert_row(true));
        assert_eq!(
            table_of(&editor).line_spacings,
            vec![None, None, Some(24.0)]
        );
        assert!(editor.delete_row());
        assert_eq!(table_of(&editor).line_spacings, vec![None, Some(24.0)]);
        assert!(editor.set_matrix_size(1, 2));
        assert_eq!(table_of(&editor).line_spacings, vec![None]);
        assert!(editor.undo());
        assert_eq!(table_of(&editor).line_spacings, vec![None, Some(24.0)]);
    }

    #[test]
    fn a_line_stack_has_no_cell_alignment() {
        let mut pile = Editor::new();
        pile.insert_template(Template::Matrix {
            rows: 2,
            cols: 1,
            kind: MatrixKind::Pile,
            delims: None,
        });
        assert!(
            !pile.set_cell_align(VerticalAlign::Top),
            "a stack holds one cell per line"
        );
        let mut aligned = Editor::new();
        aligned.insert_template(Template::Matrix {
            rows: 2,
            cols: 1,
            kind: MatrixKind::Aligned,
            delims: None,
        });
        assert!(!aligned.set_cell_align(VerticalAlign::Top));
        // A stack that gained a column is laid out as a table and takes the alignment.
        assert!(aligned.insert_column(false));
        assert!(aligned.set_cell_align(VerticalAlign::Top));
    }

    #[test]
    fn inserting_a_row_and_deleting_it_restores_its_partition_lines() {
        let mut editor = letter_table();
        assert!(editor.set_row_line(0, LineStyle::Solid));
        assert!(editor.set_row_line(1, LineStyle::Dashed));
        assert!(editor.set_row_line(2, LineStyle::Dotted));
        assert!(editor.insert_row(false));
        assert!(editor.delete_row());
        assert_eq!(
            table_of(&editor).row_lines,
            vec![LineStyle::Solid, LineStyle::Dashed, LineStyle::Dotted,]
        );
    }

    #[test]
    fn the_last_row_and_column_cannot_be_deleted() {
        let mut editor = letter_table();
        assert!(editor.delete_row());
        assert!(!editor.delete_row(), "one row is the minimum");
        let mut editor = letter_table();
        assert!(editor.delete_column());
        assert!(!editor.delete_column(), "one column is the minimum");
    }

    #[test]
    fn resizing_the_table_drops_the_cells_outside_the_new_shape() {
        let mut editor = letter_table();
        assert!(editor.set_matrix_size(1, 1));
        let table = table_of(&editor);
        assert_eq!(table.row_count(), 1);
        assert_eq!(table.col_count(), 1);
        assert_eq!(table.rows[0], vec![letter('a')]);
        assert!(editor.undo());
        let table = table_of(&editor);
        assert_eq!(table.row_count(), 2);
        assert_eq!(table.rows[1][1], letter('d'));

        assert!(editor.set_matrix_size(3, 3));
        let table = table_of(&editor);
        assert_eq!(table.row_count(), 3);
        assert_eq!(table.col_count(), 3);
        assert_eq!(table.rows[0][0], letter('a'));
        assert_eq!(table.rows[2][0], Node::empty());
        assert!(editor.undo());
        assert_eq!(table_of(&editor).row_count(), 2);
    }

    #[test]
    fn cell_alignment_and_partition_lines_are_settable_on_the_table() {
        let mut editor = letter_table();
        assert!(editor.set_cell_align(VerticalAlign::Bottom));
        assert_eq!(table_of(&editor).cell_align, VerticalAlign::Bottom);
        assert!(
            !editor.set_cell_align(VerticalAlign::Axis),
            "only the three cell alignments have a field"
        );
        assert!(editor.set_row_line(0, LineStyle::Dashed));
        assert!(editor.set_col_line(2, LineStyle::Dotted));
        let table = table_of(&editor);
        assert_eq!(table.row_lines[0], LineStyle::Dashed);
        assert_eq!(table.col_lines[2], LineStyle::Dotted);
        assert!(
            !editor.set_row_line(3, LineStyle::Solid),
            "past the last boundary"
        );
        assert!(!editor.set_col_line(3, LineStyle::Solid));
    }

    #[test]
    fn column_edits_keep_the_outer_partition_lines_on_the_outside() {
        let mut editor = letter_table();
        assert!(editor.set_col_line(0, LineStyle::Solid));
        assert!(editor.set_col_line(2, LineStyle::Dotted));
        assert!(editor.insert_column(true));
        assert_eq!(
            table_of(&editor).col_lines,
            vec![
                LineStyle::Solid,
                LineStyle::None,
                LineStyle::None,
                LineStyle::Dotted,
            ]
        );
        assert!(editor.delete_column());
        assert_eq!(
            table_of(&editor).col_lines,
            vec![LineStyle::Solid, LineStyle::None, LineStyle::Dotted]
        );
    }

    #[test]
    fn inserting_a_column_and_deleting_it_restores_its_partition_lines() {
        let mut editor = letter_table();
        assert!(editor.set_col_line(0, LineStyle::Solid));
        assert!(editor.set_col_line(1, LineStyle::Dashed));
        assert!(editor.set_col_line(2, LineStyle::Dotted));
        assert!(editor.insert_column(false));
        assert!(editor.delete_column());
        assert_eq!(
            table_of(&editor).col_lines,
            vec![LineStyle::Solid, LineStyle::Dashed, LineStyle::Dotted,]
        );
    }

    #[test]
    fn inserting_a_row_keeps_the_outer_partition_lines_on_the_outside() {
        let mut editor = letter_table();
        assert!(editor.set_row_line(0, LineStyle::Solid));
        assert!(editor.set_row_line(2, LineStyle::Dashed));
        assert!(editor.insert_row(true));
        assert_eq!(
            table_of(&editor).row_lines,
            vec![
                LineStyle::Solid,
                LineStyle::None,
                LineStyle::None,
                LineStyle::Dashed,
            ]
        );
        // Appending keeps the bottom edge at the bottom.
        editor.cursor = Cursor {
            path: Path::root().child(0).child(4),
            index: 0,
        };
        assert!(editor.insert_row(false));
        assert_eq!(
            table_of(&editor).row_lines,
            vec![
                LineStyle::Solid,
                LineStyle::None,
                LineStyle::None,
                LineStyle::None,
                LineStyle::Dashed,
            ]
        );
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn a_size_moved_on_unwrapped_material_records_no_class() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        editor.select_to(Cursor::start());
        editor.adjust_size(1.0);
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        let Some(Node::Styled(styled)) = row.first() else {
            panic!("expected a styled node, got {:?}", row);
        };
        assert_eq!(styled.style, None, "the offset measures from the position");
        assert_eq!(styled.size, Some(Size::delta(1.0)));
    }

    #[test]
    fn a_size_recorded_in_points_moves_in_points() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        editor.select_to(Cursor::start());
        editor.apply_size(14.0);
        editor.adjust_size(1.0);
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        let Some(Node::Styled(styled)) = row.first() else {
            panic!("expected a styled node, got {:?}", row);
        };
        assert_eq!(styled.size, Some(Size::points(15.0)));
    }
}

#[cfg(test)]
mod keyboard_tests {
    use super::*;

    fn place(editor: &mut Editor, index: usize) {
        editor.set_cursor(Cursor {
            path: Path::root(),
            index,
        });
    }

    #[test]
    fn shift_right_and_left_grow_and_shrink_the_selection() {
        let mut editor = Editor::new();
        for ch in "abc".chars() {
            editor.insert_char(ch);
        }
        place(&mut editor, 0);
        editor.extend_right();
        assert_eq!(editor.selection(), Some((0, 1)));
        editor.extend_right();
        assert_eq!(editor.selection(), Some((0, 2)));
        editor.extend_left();
        assert_eq!(editor.selection(), Some((0, 1)));
        editor.extend_left();
        assert_eq!(editor.selection(), None, "the selection collapses");
        editor.extend_left();
        assert_eq!(editor.selection(), None, "a collapsed selection stays put");
    }

    #[test]
    fn extending_onto_a_template_selects_it_whole() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_template(Template::Fraction);
        editor.insert_char('b');
        place(&mut editor, 2);
        editor.extend_left();
        assert_eq!(editor.cursor().path, Path::root());
        assert_eq!(editor.selection(), Some((1, 2)));
        assert!(matches!(
            editor.math().node_at(&Path::root().child(1)),
            Some(Node::Frac(_))
        ));
    }

    #[test]
    fn skipping_moves_over_a_word_and_the_items_before_it() {
        let mut editor = Editor::new();
        for ch in "sin+1".chars() {
            editor.insert_char(ch);
        }
        editor.move_word_left();
        assert_eq!(editor.cursor().index, 4, "back over the digit");
        editor.move_word_left();
        assert_eq!(editor.cursor().index, 0, "past the sign to the letters");
        editor.move_word_right();
        assert_eq!(editor.cursor().index, 3, "past the letters");
        editor.move_word_right();
        assert_eq!(editor.cursor().index, 5, "past the sign and the digit");
    }

    #[test]
    fn shift_skipping_extends_the_selection_by_a_word() {
        let mut editor = Editor::new();
        for ch in "sin+1".chars() {
            editor.insert_char(ch);
        }
        place(&mut editor, 0);
        editor.extend_word_right();
        assert_eq!(editor.selection(), Some((0, 3)));
        editor.extend_word_right();
        assert_eq!(editor.selection(), Some((0, 5)));
        editor.extend_word_left();
        assert_eq!(editor.selection(), Some((0, 4)));
    }

    #[test]
    fn word_extension_leaves_the_slot_at_its_edges() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        editor.insert_char('x');
        let numerator = Path::root().child(0).child(0);
        assert_eq!(editor.cursor().path, numerator);

        // 行尾越出槽位，落在分式右侧，选区覆盖整个分式。
        editor.extend_word_right();
        assert_eq!(editor.cursor().path, Path::root());
        assert_eq!(editor.cursor().index, 1);
        assert_eq!(editor.selection_target(), Some((Path::root(), 0, 1)));

        editor.clear_selection();
        editor.set_cursor(Cursor {
            path: numerator,
            index: 0,
        });
        editor.extend_word_left();
        assert_eq!(editor.cursor(), &Cursor::start());
        assert_eq!(editor.selection_target(), Some((Path::root(), 0, 1)));
    }

    #[test]
    fn home_and_end_stay_at_the_edges_of_the_slot() {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        editor.insert_char('x');
        let numerator = Path::root().child(0).child(0);
        assert_eq!(editor.cursor().path, numerator);
        editor.move_line_end();
        assert_eq!(editor.cursor().index, 1);
        assert_eq!(editor.cursor().path, numerator);
        editor.move_line_start();
        assert_eq!(editor.cursor().index, 0);
        assert_eq!(editor.cursor().path, numerator);
    }

    #[test]
    fn select_slot_covers_the_whole_row_and_an_empty_slot_has_nothing() {
        let mut editor = Editor::new();
        for ch in "ab".chars() {
            editor.insert_char(ch);
        }
        place(&mut editor, 1);
        assert!(editor.select_slot());
        assert_eq!(editor.selection(), Some((0, 2)));
        let mut empty = Editor::new();
        assert!(!empty.select_slot());
        assert_eq!(empty.selection(), None);
    }

    // ---- nudging -----------------------------------------------------------------------

    #[test]
    fn nudging_wraps_each_selected_item_and_accumulates() {
        let mut editor = Editor::new();
        for ch in "ab".chars() {
            editor.insert_char(ch);
        }
        editor.select_slot();
        assert!(editor.nudge_selection(8, -4));
        assert_eq!(nudges(&editor), vec![Some((8, -4)), Some((8, -4))]);
        assert!(editor.nudge_selection(8, 4));
        assert_eq!(nudges(&editor), vec![Some((16, 0)), Some((16, 0))]);
    }

    #[test]
    fn nudging_without_a_selection_does_nothing() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        assert!(!editor.nudge_selection(8, 0));
        assert_eq!(nudges(&editor), vec![None]);
    }

    #[test]
    fn reset_nudge_clears_the_offsets_and_unwraps_the_items() {
        let mut editor = Editor::new();
        for ch in "ab".chars() {
            editor.insert_char(ch);
        }
        editor.select_slot();
        editor.nudge_selection(8, -4);
        assert!(editor.reset_nudge());
        assert!(!editor.reset_nudge(), "nothing is left to reset");
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        assert_eq!(row, &vec![Node::variable('a'), Node::variable('b')]);
    }

    #[test]
    fn the_math_style_keeps_a_recorded_offset() {
        let mut editor = Editor::new();
        editor.insert_char('x');
        editor.select_slot();
        editor.nudge_selection(8, 0);
        editor.apply_math_style();
        let Node::Row(row) = &editor.math().body else {
            panic!("expected a row");
        };
        let Node::Styled(styled) = &row[0] else {
            panic!("the offset wrapper stays, got {:?}", row[0]);
        };
        assert_eq!(styled.nudge, Some(Nudge { dx: 8, dy: 0 }));
        assert_eq!(styled.body, Node::variable('x'));
    }

    #[test]
    fn reset_nudge_reaches_an_offset_under_a_size_wrapper() {
        let face = Node::Styled(Box::new(
            Styled::new(Node::variable('x')).with_font(Font::Bold),
        ));
        let mut editor = Editor::from_math(Math::new(Node::row([face])));
        editor.select_slot();
        assert!(editor.nudge_selection(8, 0));
        // A size class goes outside the face wrapper, leaving the offset inside it.
        editor.apply_style(MathStyle::Script);
        assert!(editor.reset_nudge(), "the offset is found under the size");
        let Node::Row(row) = &editor.math().body else {
            panic!("expected a row");
        };
        let Node::Styled(sized) = &row[0] else {
            panic!("the size wrapper stays, got {:?}", row[0]);
        };
        assert_eq!(sized.style, Some(MathStyle::Script));
        assert_eq!(sized.nudge, None);
        let Node::Styled(faced) = &sized.body else {
            panic!("the face wrapper stays, got {:?}", sized.body);
        };
        assert_eq!(faced.font, Some(Font::Bold));
        assert_eq!(faced.nudge, None);
        assert_eq!(faced.body, Node::variable('x'));
    }

    #[test]
    fn nudging_and_resetting_are_undoable() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.select_slot();
        editor.nudge_selection(8, 0);
        assert!(editor.undo());
        assert_eq!(nudges(&editor), vec![None]);
        assert!(editor.redo());
        assert_eq!(nudges(&editor), vec![Some((8, 0))]);
        assert!(editor.reset_nudge());
        assert_eq!(nudges(&editor), vec![None]);
        assert!(editor.undo());
        assert_eq!(nudges(&editor), vec![Some((8, 0))], "the reset undoes");
    }

    /// The offset of each item of the root row.
    fn nudges(editor: &Editor) -> Vec<Option<(i32, i32)>> {
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        row.iter()
            .map(|node| match node {
                Node::Styled(styled) => styled.nudge.map(|nudge| (nudge.dx, nudge.dy)),
                _ => None,
            })
            .collect()
    }

    // ---- one-shot styles ---------------------------------------------------------------

    #[test]
    fn the_greek_one_shot_maps_one_letter_only() {
        let mut editor = Editor::new();
        editor.set_one_shot(OneShot::GreekSymbol);
        editor.insert_char('a');
        editor.insert_char('b');
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        assert_eq!(row[0], Node::variable('α'));
        assert_eq!(row[1], Node::variable('b'));
    }

    #[test]
    fn the_greek_one_shot_maps_capitals_and_the_symbol_keys() {
        let greek = |editor: &mut Editor, ch: char| {
            editor.set_one_shot(OneShot::GreekSymbol);
            editor.insert_char(ch);
            let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
                panic!("expected a row");
            };
            row.last().cloned().expect("an item was inserted")
        };
        assert_eq!(greek(&mut Editor::new(), 'A'), Node::variable('Α'));
        assert_eq!(greek(&mut Editor::new(), 'J'), Node::variable('ϑ'));
        assert_eq!(
            greek(&mut Editor::new(), 'α'),
            Node::variable('α'),
            "a letter typed as itself keeps its face"
        );
        assert_eq!(
            greek(&mut Editor::new(), '='),
            Node::char_with('=', Class::Rel, Font::Symbol)
        );
    }

    #[test]
    fn the_greek_style_maps_every_letter_until_another_style_is_chosen() {
        let mut editor = Editor::new();
        editor.apply_greek_style();
        editor.insert_char('a');
        editor.insert_char('b');
        editor.apply_font(Font::Upright);
        editor.insert_char('c');
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        assert_eq!(row[0], Node::variable('α'));
        assert_eq!(row[1], Node::variable('β'));
        assert_eq!(row[2], Node::char_with('c', Class::Ord, Font::Upright));
    }

    #[test]
    fn the_vector_and_user_one_shots_leave_the_recorded_style_alone() {
        let mut editor = Editor::new();
        editor.apply_font(Font::Upright);
        editor.set_one_shot(OneShot::VectorMatrix);
        editor.insert_char('x');
        editor.insert_char('y');
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        assert_eq!(row[0], Node::char_with('x', Class::Ord, Font::Bold));
        assert_eq!(row[1], Node::char_with('y', Class::Ord, Font::Upright));

        let mut editor = Editor::new();
        editor.set_one_shot(OneShot::User1);
        editor.insert_char('x');
        editor.insert_char('y');
        let Some(Node::Row(row)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        assert!(matches!(
            &row[0],
            Node::Char(character) if character.style_ref == Some(StyleRef::User1)
        ));
        assert!(matches!(
            &row[1],
            Node::Char(character) if character.style_ref.is_none()
        ));
    }
}

#[cfg(test)]
mod cross_slot_tests {
    use super::*;

    fn type_str(editor: &mut Editor, text: &str) {
        for ch in text.chars() {
            editor.insert_char(ch);
        }
    }

    /// 根行里依次是 `x`、分式（分子 `ab`，分母 `cd`）、`y`，光标在分子行尾。
    fn fraction_between_letters() -> Editor {
        let mut editor = Editor::new();
        editor.insert_char('x');
        editor.insert_template(Template::Fraction);
        type_str(&mut editor, "ab");
        editor.move_vertical(false);
        type_str(&mut editor, "cd");
        editor.set_cursor(Cursor {
            path: Path::root(),
            index: 2,
        });
        editor.insert_char('y');
        editor.set_cursor(Cursor {
            path: Path::root().child(1).child(0),
            index: 2,
        });
        editor
    }

    fn root_len(editor: &Editor) -> usize {
        editor.row_len(&Path::root())
    }

    fn selected_nodes(editor: &Editor) -> Vec<Node> {
        match editor.selected_math().map(|math| math.body) {
            Some(Node::Row(row)) => row,
            _ => Vec::new(),
        }
    }

    #[test]
    fn shift_down_from_the_numerator_selects_the_whole_fraction() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        assert_eq!(editor.cursor().path, Path::root().child(1).child(1));
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        assert_eq!(editor.selection(), Some((1, 2)));
        let nodes = selected_nodes(&editor);
        assert_eq!(nodes.len(), 1);
        assert!(matches!(nodes[0], Node::Frac(_)));
    }

    #[test]
    fn shift_up_returns_to_the_anchor_and_shrinks_the_selection() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        assert!(editor.selection().is_some());
        editor.extend_vertical(true);
        assert_eq!(editor.cursor().path, Path::root().child(1).child(0));
        assert_eq!(editor.cursor().index, 2, "back at the anchor");
        assert_eq!(editor.selection(), None);
        assert_eq!(editor.selected_math(), None);
    }

    #[test]
    fn shift_up_from_the_denominator_selects_the_whole_fraction() {
        let mut editor = fraction_between_letters();
        editor.move_vertical(false);
        editor.extend_vertical(true);
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        editor.extend_vertical(false);
        assert_eq!(editor.selection(), None);
    }

    #[test]
    fn extending_vertically_without_a_neighbour_slot_changes_nothing() {
        let mut editor = Editor::new();
        type_str(&mut editor, "ab");
        editor.extend_vertical(false);
        editor.extend_vertical(true);
        assert_eq!(editor.selection(), None);
        assert_eq!(editor.cursor().index, 2);
    }

    #[test]
    fn extending_vertically_keeps_an_existing_in_row_anchor() {
        let mut editor = fraction_between_letters();
        editor.set_cursor(Cursor {
            path: Path::root().child(1).child(0),
            index: 0,
        });
        editor.extend_right();
        assert_eq!(editor.selection(), Some((0, 1)));
        editor.extend_vertical(false);
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        editor.extend_vertical(true);
        assert_eq!(
            editor.selection(),
            None,
            "the move back lands on the anchor"
        );
    }

    #[test]
    fn horizontal_extension_leaves_the_slot_and_selects_the_template() {
        let mut editor = fraction_between_letters();
        editor.extend_right();
        assert_eq!(
            editor.cursor(),
            &Cursor {
                path: Path::root(),
                index: 2
            }
        );
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        editor.extend_right();
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 3)));

        let mut editor = fraction_between_letters();
        editor.set_cursor(Cursor {
            path: Path::root().child(1).child(1),
            index: 0,
        });
        editor.extend_left();
        assert_eq!(
            editor.cursor(),
            &Cursor {
                path: Path::root(),
                index: 1
            }
        );
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        editor.extend_left();
        assert_eq!(editor.selection_target(), Some((Path::root(), 0, 2)));
    }

    #[test]
    fn the_root_row_has_no_slot_to_leave() {
        let mut editor = Editor::new();
        type_str(&mut editor, "ab");
        editor.set_cursor(Cursor::start());
        editor.extend_left();
        assert_eq!(editor.selection(), None);
        editor.set_cursor(Cursor {
            path: Path::root(),
            index: 2,
        });
        editor.extend_right();
        assert_eq!(editor.selection(), None);
    }

    #[test]
    fn dragging_across_slots_keeps_the_true_endpoints_and_follows_them_back() {
        let mut editor = fraction_between_letters();
        let numerator = Path::root().child(1).child(0);
        let denominator = Path::root().child(1).child(1);
        editor.set_cursor(Cursor {
            path: numerator.clone(),
            index: 1,
        });
        editor.extend_to(Cursor {
            path: denominator,
            index: 1,
        });
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        editor.extend_to(Cursor {
            path: numerator.clone(),
            index: 2,
        });
        assert_eq!(
            editor.selection(),
            Some((1, 2)),
            "inside the numerator again"
        );
        assert_eq!(editor.selection_target(), Some((numerator, 1, 2)));
        editor.extend_to(Cursor {
            path: Path::root(),
            index: 3,
        });
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 3)));
    }

    #[test]
    fn a_drag_between_two_cells_selects_the_whole_matrix() {
        let mut editor = Editor::new();
        editor.insert_char('p');
        editor.insert_template(Template::Matrix {
            rows: 2,
            cols: 2,
            kind: MatrixKind::Matrix,
            delims: None,
        });
        let cell = |index: usize| Path::root().child(1).child(index);
        editor.set_cursor(Cursor {
            path: cell(0),
            index: 0,
        });
        editor.extend_to(Cursor {
            path: cell(3),
            index: 0,
        });
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        let nodes = selected_nodes(&editor);
        assert!(matches!(nodes[..], [Node::Matrix(_)]));

        editor.set_cursor(Cursor {
            path: cell(1),
            index: 0,
        });
        editor.extend_to(Cursor {
            path: cell(2),
            index: 0,
        });
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));

        editor.set_cursor(Cursor {
            path: cell(0),
            index: 0,
        });
        editor.extend_vertical(false);
        assert_eq!(editor.cursor().path, cell(2));
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        editor.extend_vertical(true);
        assert_eq!(editor.selection(), None);
    }

    /// 根行里是一个外层分式，分子里有 `a` 和一个内层分式（分子 `b`，分母 `c`），分母是 `d`。
    fn nested_fractions() -> Editor {
        let mut editor = Editor::new();
        editor.insert_template(Template::Fraction);
        editor.insert_char('a');
        editor.insert_template(Template::Fraction);
        editor.insert_char('b');
        editor.move_vertical(false);
        editor.insert_char('c');
        editor.set_cursor(Cursor {
            path: Path::root().child(0).child(1),
            index: 0,
        });
        editor.insert_char('d');
        editor
    }

    #[test]
    fn a_drag_between_nested_slots_lifts_to_the_nearest_common_row() {
        let mut editor = nested_fractions();
        let outer_numerator = Path::root().child(0).child(0);
        let inner_numerator = outer_numerator.child(1).child(0);
        let inner_denominator = outer_numerator.child(1).child(1);
        let outer_denominator = Path::root().child(0).child(1);

        editor.set_cursor(Cursor {
            path: inner_numerator.clone(),
            index: 0,
        });
        editor.extend_to(Cursor {
            path: inner_denominator,
            index: 1,
        });
        assert_eq!(
            editor.selection_target(),
            Some((outer_numerator.clone(), 1, 2)),
            "the inner fraction, not half of it"
        );

        editor.extend_to(Cursor {
            path: outer_numerator.clone(),
            index: 0,
        });
        assert_eq!(
            editor.selection_target(),
            Some((outer_numerator, 0, 2)),
            "the endpoint inside the inner fraction counts the whole fraction"
        );

        editor.extend_to(Cursor {
            path: outer_denominator,
            index: 0,
        });
        assert_eq!(
            editor.selection_target(),
            Some((Path::root(), 0, 1)),
            "the outer fraction"
        );

        editor.extend_to(Cursor {
            path: inner_numerator,
            index: 0,
        });
        assert_eq!(editor.selection(), None, "back at the anchor");
    }

    #[test]
    fn a_stale_anchor_selects_nothing() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        editor.anchor = Some(Cursor {
            path: Path::root().child(7).child(0),
            index: 0,
        });
        assert_eq!(editor.selection(), None);
        assert!(!editor.delete_selection());
    }

    #[test]
    fn deleting_a_cross_slot_selection_removes_the_whole_template() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        assert!(editor.delete_selection());
        assert_eq!(root_len(&editor), 2);
        assert_eq!(
            editor.cursor(),
            &Cursor {
                path: Path::root(),
                index: 1
            }
        );
        assert_eq!(editor.selection(), None);
    }

    #[test]
    fn backspace_delete_and_typing_replace_a_cross_slot_selection() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        assert!(editor.backspace());
        assert_eq!(root_len(&editor), 2);

        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        assert!(editor.delete());
        assert_eq!(root_len(&editor), 2);

        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        editor.insert_char('z');
        assert_eq!(root_len(&editor), 3);
        assert_eq!(editor.cursor().index, 2);
        assert_eq!(editor.selection(), None);
    }

    #[test]
    fn pasting_over_a_cross_slot_selection_replaces_the_template() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        let clip = Math::new(Node::row([Node::variable('q'), Node::variable('r')]));
        assert!(editor.insert_math(&clip));
        assert_eq!(root_len(&editor), 4);
        assert_eq!(editor.cursor().index, 3);
    }

    #[test]
    fn wrapping_a_cross_slot_selection_puts_the_whole_template_into_the_new_one() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        editor.wrap_with(Template::SquareRoot);
        assert_eq!(root_len(&editor), 3);
        let Some(Node::Sqrt(sqrt)) = editor.math().node_at(&Path::root().child(1)) else {
            panic!("expected a radical");
        };
        let Node::Row(radicand) = &sqrt.radicand else {
            panic!("expected a row");
        };
        assert!(matches!(radicand[..], [Node::Frac(_)]));
    }

    #[test]
    fn replacing_the_template_of_a_cross_slot_selection_works() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        assert!(editor.replace_template(Template::SmallFraction));
    }

    #[test]
    fn restyling_a_cross_slot_selection_reaches_the_whole_template() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        editor.apply_font(Font::Bold);
        let Some(Node::Row(root)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        let mut faces = Vec::new();
        root[1].walk(&mut |node| {
            if let Node::Char(Char { font, .. }) = node {
                faces.push(*font);
            }
        });
        assert_eq!(faces, [Font::Bold; 4], "numerator and denominator both");
        assert_eq!(
            root[0],
            Node::variable('x').clone(),
            "the letters outside stay as typed"
        );
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
    }

    #[test]
    fn sizing_a_cross_slot_selection_keeps_it_selected() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        editor.adjust_size(2.0);
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        let Some(Node::Row(root)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        assert!(matches!(&root[1], Node::Styled(styled) if styled.size.is_some()));
        editor.apply_size(14.0);
        editor.reset_size();
        assert_eq!(editor.selection(), Some((1, 2)));
    }

    #[test]
    fn nudging_a_cross_slot_selection_moves_the_whole_template_and_resets() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        assert!(editor.nudge_selection(3, -2));
        let Some(Node::Row(root)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        assert!(
            matches!(&root[1], Node::Styled(styled) if styled.nudge == Some(Nudge { dx: 3, dy: -2 }))
        );
        assert!(!matches!(&root[0], Node::Styled(_)));
        assert!(!matches!(&root[2], Node::Styled(_)));
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        assert!(
            editor.nudge_selection(1, 0),
            "a second nudge adds to the first"
        );
        assert!(editor.reset_nudge());
        assert!(matches!(
            editor.math().node_at(&Path::root().child(1)),
            Some(Node::Frac(_))
        ));
        assert!(!editor.reset_nudge());
    }

    #[test]
    fn undo_and_redo_restore_a_cross_slot_selection_and_its_edit() {
        let mut editor = fraction_between_letters();
        editor.extend_vertical(false);
        let before = editor.math().clone();
        assert!(editor.delete_selection());
        assert!(editor.undo());
        assert_eq!(editor.math(), &before);
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        assert!(editor.redo());
        assert_eq!(root_len(&editor), 2);

        assert!(editor.undo());
        assert!(editor.nudge_selection(1, 1));
        assert!(editor.undo());
        assert_eq!(editor.math(), &before);
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
    }

    #[test]
    fn an_in_row_selection_behaves_as_before() {
        let mut editor = Editor::new();
        type_str(&mut editor, "abc");
        editor.set_cursor(Cursor {
            path: Path::root(),
            index: 1,
        });
        editor.extend_right();
        editor.extend_right();
        assert_eq!(editor.selection(), Some((1, 3)));
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 3)));
        assert_eq!(selected_nodes(&editor).len(), 2);
        assert!(editor.delete_selection());
        assert_eq!(root_len(&editor), 1);
        assert_eq!(editor.cursor().index, 1);
    }

    #[test]
    fn an_in_slot_selection_stays_inside_its_slot() {
        let mut editor = fraction_between_letters();
        let numerator = Path::root().child(1).child(0);
        editor.set_cursor(Cursor {
            path: numerator.clone(),
            index: 0,
        });
        editor.extend_right();
        assert_eq!(editor.selection_target(), Some((numerator.clone(), 0, 1)));
        assert!(editor.delete_selection());
        assert_eq!(
            editor.cursor(),
            &Cursor {
                path: numerator,
                index: 0
            }
        );
        assert_eq!(root_len(&editor), 3);
    }
}
