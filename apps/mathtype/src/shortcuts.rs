//! 快捷键表：每个命令、符号、模板条目的键位，按键位查表分派，以及设置页里的增删改。
//!
//! 表里的条目有手写的固定 ID，写进 settings.txt 的 `[shortcuts]` 节时只记录与工厂键位不同的
//! 条目：
//!
//! ```ini
//! [shortcuts]
//! zoom.200 = Ctrl+K
//! file.print = none
//! symbol:U+2264:upright = Ctrl+Alt+L
//! ```
//!
//! 值是键位（修饰键 `Ctrl`、`Shift`、`Alt` 加一个键，用 `+` 连接）或 `none`（该条目没有键位）。
//! 缺节、空节或没有列出的条目都用工厂键位。
//!
//! 匹配规则：修饰键必须完全一致，所以 Ctrl+S 不吞 Ctrl+Shift+S。光标移动、选区扩展、删除这
//! 几个基本键例外（表里标为宽松），带着多余的修饰键按下时仍按未带修饰键的那个条目处理，
//! 精确匹配的条目优先。

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::OnceLock;

use eframe::egui::{self, Key};
use mt_core::Side;
use mt_edit::{Editor, OneShot, PaletteItem, category_palettes, palettes};

use crate::i18n::{Text, t};
use crate::{App, MATH_FAMILY, MT_FAILURE, Pending, ZOOM_PRESETS, palette_text};

/// 一个键位：一个键加上 Ctrl、Shift、Alt 三个修饰键的组合。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub key: egui::Key,
    /// Ctrl（macOS 上是 Command），与 egui 的 `command` 一致。
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Chord {
    const fn new(key: egui::Key, command: bool, shift: bool, alt: bool) -> Self {
        Self {
            key,
            command,
            shift,
            alt,
        }
    }

    const fn plain(key: egui::Key) -> Self {
        Self::new(key, false, false, false)
    }

    const fn shift(key: egui::Key) -> Self {
        Self::new(key, false, true, false)
    }

    const fn ctrl(key: egui::Key) -> Self {
        Self::new(key, true, false, false)
    }

    const fn ctrl_shift(key: egui::Key) -> Self {
        Self::new(key, true, true, false)
    }

    const fn ctrl_alt(key: egui::Key) -> Self {
        Self::new(key, true, false, true)
    }

    /// 键位对应的 egui 修饰键。
    pub fn modifiers(self) -> egui::Modifiers {
        egui::Modifiers {
            command: self.command,
            shift: self.shift,
            alt: self.alt,
            ..Default::default()
        }
    }

    /// 键盘事件对应的键位，键不能做快捷键时是 `None`。
    pub fn from_event(key: egui::Key, modifiers: egui::Modifiers) -> Option<Self> {
        usable_key(key).then_some(Self::new(
            key,
            modifiers.command,
            modifiers.shift,
            modifiers.alt,
        ))
    }

    /// 读一个键位，如 `Ctrl+Shift+S`。修饰键与键名不分大小写，顺序不限。
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut command = false;
        let mut shift = false;
        let mut alt = false;
        let mut tokens: Vec<&str> = text.split('+').map(str::trim).collect();
        let key_name = tokens.pop().unwrap_or_default();
        for token in tokens {
            let flag = match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmd" | "command" => &mut command,
                "shift" => &mut shift,
                "alt" => &mut alt,
                _ => return Err(t!(Text::ShortcutUnknownModifier, token = token)),
            };
            if *flag {
                return Err(t!(Text::ShortcutModifierTwice, token = token));
            }
            *flag = true;
        }
        let key = egui::Key::ALL
            .iter()
            .copied()
            .find(|key| usable_key(*key) && key.name().eq_ignore_ascii_case(key_name))
            .ok_or_else(|| t!(Text::ShortcutUnknownKey, key_name = key_name))?;
        let chord = Self::new(key, command, shift, alt);
        chord.validate()?;
        Ok(chord)
    }

    /// 检查键位能不能分配：字符键要配合 Ctrl 或 Alt，否则会吞掉键入的字符。
    pub fn validate(self) -> Result<(), String> {
        if !usable_key(self.key) {
            return Err(t!(Text::ShortcutKeyUnusable, key = self.key.name()));
        }
        let modified = self.command || self.alt || self.shift;
        if matches!(self.key, egui::Key::Escape | egui::Key::Enter) && !modified {
            return Err(t!(Text::ShortcutKeyConfirms, key = self.key.name()));
        }
        if produces_text(self.key) && !self.command && !self.alt {
            return Err(t!(Text::ShortcutKeyTypes, key = self.key.name()));
        }
        Ok(())
    }

    /// 修饰键的个数，宽松匹配时更具体的键位优先。
    fn weight(self) -> usize {
        usize::from(self.command) + usize::from(self.shift) + usize::from(self.alt)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.command {
            f.write_str("Ctrl+")?;
        }
        if self.shift {
            f.write_str("Shift+")?;
        }
        if self.alt {
            f.write_str("Alt+")?;
        }
        f.write_str(self.key.name())
    }
}

/// 能做快捷键的键：不含修饰键本身、媒体键、国际键。
fn usable_key(key: egui::Key) -> bool {
    !matches!(
        key,
        egui::Key::Copy
            | egui::Key::Cut
            | egui::Key::Paste
            | egui::Key::BrowserBack
            | egui::Key::ShiftLeft
            | egui::Key::ShiftRight
            | egui::Key::ControlLeft
            | egui::Key::ControlRight
            | egui::Key::AltLeft
            | egui::Key::AltRight
            | egui::Key::SuperLeft
            | egui::Key::SuperRight
            | egui::Key::IntlBackslash
    )
}

/// 单独按下会键入字符的键：字母、数字、标点、空格。
fn produces_text(key: egui::Key) -> bool {
    let name = key.name();
    let function_key =
        name.len() >= 2 && name.starts_with('F') && name[1..].chars().all(|ch| ch.is_ascii_digit());
    !function_key
        && !matches!(
            key,
            egui::Key::ArrowDown
                | egui::Key::ArrowLeft
                | egui::Key::ArrowRight
                | egui::Key::ArrowUp
                | egui::Key::Escape
                | egui::Key::Tab
                | egui::Key::Backspace
                | egui::Key::Enter
                | egui::Key::Insert
                | egui::Key::Delete
                | egui::Key::Home
                | egui::Key::End
                | egui::Key::PageUp
                | egui::Key::PageDown
        )
}

/// 条目的分类，设置页按它筛选。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    File,
    Edit,
    Selection,
    Cursor,
    View,
    Zoom,
    Format,
    Nudge,
    OneShot,
    Toolbar,
    Symbol,
    Template,
}

impl Category {
    pub const ALL: [Category; 12] = [
        Category::File,
        Category::Edit,
        Category::Selection,
        Category::Cursor,
        Category::View,
        Category::Zoom,
        Category::Format,
        Category::Nudge,
        Category::OneShot,
        Category::Toolbar,
        Category::Symbol,
        Category::Template,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Category::File => t!(Text::MenuFile),
            Category::Edit => t!(Text::MenuEdit),
            Category::Selection => t!(Text::CategorySelection),
            Category::Cursor => t!(Text::CategoryCursor),
            Category::View => t!(Text::MenuView),
            Category::Zoom => t!(Text::MenuZoom),
            Category::Format => t!(Text::CategoryFormat),
            Category::Nudge => t!(Text::CategoryNudge),
            Category::OneShot => t!(Text::CategoryOneShot),
            Category::Toolbar => t!(Text::CategoryToolbar),
            Category::Symbol => t!(Text::LabelSymbol),
            Category::Template => t!(Text::LabelTemplate),
        }
    }
}

/// 命令由谁在什么时候执行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// 保存：文本框占着键盘时也生效。
    App,
    /// 窗口级命令：新建、打开、视图开关等，没有文本框编辑时生效。
    Window,
    /// 工具栏的焦点快捷键。
    Toolbar,
    /// 剪切、复制、粘贴：平台常把组合键折成剪贴板事件，所以键位固定。
    Clipboard,
    /// 作用在整个公式上、由窗口执行的命令：全选、清空、清除微调。
    Canvas,
    /// 由编辑器直接执行的命令：移动、扩选、删除、对齐、微调、一次性样式等。
    Editor,
}

/// 现有的全部命令。声明顺序与 [`COMMANDS`] 一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    Print,
    Undo,
    Redo,
    RedoAlt,
    Cut,
    Copy,
    Paste,
    Clear,
    Backspace,
    Delete,
    InsertSymbols,
    SelectAll,
    SelectSlot,
    ExtendLeft,
    ExtendRight,
    ExtendWordLeft,
    ExtendWordRight,
    ExtendUp,
    ExtendDown,
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    NextSlot,
    PrevSlot,
    LineStart,
    LineEnd,
    ToggleShowAll,
    ToggleNesting,
    ToggleRuler,
    Zoom100,
    Zoom200,
    Zoom400,
    Zoom800,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignAtRelation,
    AlignAtDecimal,
    RotateFence,
    NudgeLeft,
    NudgeRight,
    NudgeUp,
    NudgeDown,
    ResetNudge,
    OneShotGreek,
    OneShotVector,
    OneShotUser1,
    OneShotUser2,
    FocusSymbols,
    FocusSymbolsAlt,
    FocusTemplates,
    FocusSmallBar,
    FocusCategoryBar,
    FocusCategoryTabs,
}

/// 命令的定义：ID、分类、名称、说明、工厂键位。
struct CommandDef {
    command: Command,
    id: &'static str,
    category: Category,
    scope: Scope,
    name: Text,
    description: Text,
    factory: Option<Chord>,
    /// 带多余修饰键时仍按它处理。
    loose: bool,
    /// 键位不能改：平台把组合键折成事件，改了也拦不住。
    fixed: bool,
}

const fn def(
    command: Command,
    id: &'static str,
    category: Category,
    scope: Scope,
    name: Text,
    description: Text,
    factory: Option<Chord>,
) -> CommandDef {
    CommandDef {
        command,
        id,
        category,
        scope,
        name,
        description,
        factory,
        loose: false,
        fixed: false,
    }
}

impl CommandDef {
    const fn loose(mut self) -> Self {
        self.loose = true;
        self
    }

    const fn fixed(mut self) -> Self {
        self.fixed = true;
        self
    }
}

static COMMANDS: [CommandDef; 59] = [
    def(
        Command::New,
        "file.new",
        Category::File,
        Scope::Window,
        Text::CmdNew,
        Text::CmdNewTip,
        Some(Chord::ctrl(Key::N)),
    ),
    def(
        Command::Open,
        "file.open",
        Category::File,
        Scope::Window,
        Text::CmdOpen,
        Text::CmdOpenTip,
        Some(Chord::ctrl(Key::O)),
    ),
    def(
        Command::Save,
        "file.save",
        Category::File,
        Scope::App,
        Text::CmdSave,
        Text::CmdSaveTip,
        Some(Chord::ctrl(Key::S)),
    ),
    def(
        Command::SaveAs,
        "file.save-as",
        Category::File,
        Scope::Window,
        Text::CmdSaveAs,
        Text::CmdSaveAsTip,
        None,
    ),
    def(
        Command::Print,
        "file.print",
        Category::File,
        Scope::Window,
        Text::CmdPrint,
        Text::CmdPrintTip,
        Some(Chord::ctrl(Key::P)),
    ),
    def(
        Command::Undo,
        "edit.undo",
        Category::Edit,
        Scope::Editor,
        Text::CmdUndo,
        Text::CmdUndoTip,
        Some(Chord::ctrl(Key::Z)),
    ),
    def(
        Command::Redo,
        "edit.redo",
        Category::Edit,
        Scope::Editor,
        Text::CmdRedo,
        Text::CmdRedoTip,
        Some(Chord::ctrl(Key::Y)),
    ),
    def(
        Command::RedoAlt,
        "edit.redo-alt",
        Category::Edit,
        Scope::Editor,
        Text::CmdRedoAlt,
        Text::CmdRedoAltTip,
        Some(Chord::ctrl_shift(Key::Z)),
    ),
    def(
        Command::Cut,
        "edit.cut",
        Category::Edit,
        Scope::Clipboard,
        Text::CmdCut,
        Text::CmdCutTip,
        Some(Chord::ctrl(Key::X)),
    )
    .fixed(),
    def(
        Command::Copy,
        "edit.copy",
        Category::Edit,
        Scope::Clipboard,
        Text::CmdCopy,
        Text::CmdCopyTip,
        Some(Chord::ctrl(Key::C)),
    )
    .fixed(),
    def(
        Command::Paste,
        "edit.paste",
        Category::Edit,
        Scope::Clipboard,
        Text::CmdPaste,
        Text::CmdPasteTip,
        Some(Chord::ctrl(Key::V)),
    )
    .fixed(),
    def(
        Command::Clear,
        "edit.clear",
        Category::Edit,
        Scope::Canvas,
        Text::CmdClear,
        Text::CmdClearTip,
        None,
    ),
    def(
        Command::Backspace,
        "edit.backspace",
        Category::Edit,
        Scope::Editor,
        Text::CmdBackspace,
        Text::CmdBackspaceTip,
        Some(Chord::plain(Key::Backspace)),
    )
    .loose(),
    def(
        Command::Delete,
        "edit.delete",
        Category::Edit,
        Scope::Editor,
        Text::CmdDelete,
        Text::CmdDeleteTip,
        Some(Chord::plain(Key::Delete)),
    )
    .loose(),
    def(
        Command::InsertSymbols,
        "edit.insert-symbols",
        Category::Edit,
        Scope::Window,
        Text::CmdInsertSymbols,
        Text::CmdInsertSymbolsTip,
        None,
    ),
    def(
        Command::SelectAll,
        "select.all",
        Category::Selection,
        Scope::Canvas,
        Text::CmdSelectAll,
        Text::CmdSelectAllTip,
        Some(Chord::ctrl(Key::A)),
    ),
    def(
        Command::SelectSlot,
        "select.slot",
        Category::Selection,
        Scope::Editor,
        Text::CmdSelectSlot,
        Text::CmdSelectSlotTip,
        Some(Chord::ctrl_shift(Key::S)),
    ),
    def(
        Command::ExtendLeft,
        "select.extend-left",
        Category::Selection,
        Scope::Editor,
        Text::CmdExtendLeft,
        Text::CmdExtendLeftTip,
        Some(Chord::shift(Key::ArrowLeft)),
    )
    .loose(),
    def(
        Command::ExtendRight,
        "select.extend-right",
        Category::Selection,
        Scope::Editor,
        Text::CmdExtendRight,
        Text::CmdExtendRightTip,
        Some(Chord::shift(Key::ArrowRight)),
    )
    .loose(),
    def(
        Command::ExtendWordLeft,
        "select.extend-word-left",
        Category::Selection,
        Scope::Editor,
        Text::CmdExtendWordLeft,
        Text::CmdExtendWordLeftTip,
        Some(Chord::ctrl_shift(Key::ArrowLeft)),
    ),
    def(
        Command::ExtendWordRight,
        "select.extend-word-right",
        Category::Selection,
        Scope::Editor,
        Text::CmdExtendWordRight,
        Text::CmdExtendWordRightTip,
        Some(Chord::ctrl_shift(Key::ArrowRight)),
    ),
    def(
        Command::ExtendUp,
        "select.extend-up",
        Category::Selection,
        Scope::Editor,
        Text::CmdExtendUp,
        Text::CmdExtendUpTip,
        Some(Chord::shift(Key::ArrowUp)),
    )
    .loose(),
    def(
        Command::ExtendDown,
        "select.extend-down",
        Category::Selection,
        Scope::Editor,
        Text::CmdExtendDown,
        Text::CmdExtendDownTip,
        Some(Chord::shift(Key::ArrowDown)),
    )
    .loose(),
    def(
        Command::MoveLeft,
        "cursor.left",
        Category::Cursor,
        Scope::Editor,
        Text::CmdMoveLeft,
        Text::CmdMoveLeftTip,
        Some(Chord::plain(Key::ArrowLeft)),
    )
    .loose(),
    def(
        Command::MoveRight,
        "cursor.right",
        Category::Cursor,
        Scope::Editor,
        Text::CmdMoveRight,
        Text::CmdMoveRightTip,
        Some(Chord::plain(Key::ArrowRight)),
    )
    .loose(),
    def(
        Command::MoveUp,
        "cursor.up",
        Category::Cursor,
        Scope::Editor,
        Text::CmdMoveUp,
        Text::CmdMoveUpTip,
        Some(Chord::plain(Key::ArrowUp)),
    )
    .loose(),
    def(
        Command::MoveDown,
        "cursor.down",
        Category::Cursor,
        Scope::Editor,
        Text::CmdMoveDown,
        Text::CmdMoveDownTip,
        Some(Chord::plain(Key::ArrowDown)),
    )
    .loose(),
    def(
        Command::NextSlot,
        "cursor.next-slot",
        Category::Cursor,
        Scope::Editor,
        Text::CmdNextSlot,
        Text::CmdNextSlotTip,
        Some(Chord::plain(Key::Tab)),
    )
    .loose(),
    def(
        Command::PrevSlot,
        "cursor.prev-slot",
        Category::Cursor,
        Scope::Editor,
        Text::CmdPrevSlot,
        Text::CmdPrevSlotTip,
        Some(Chord::shift(Key::Tab)),
    )
    .loose(),
    def(
        Command::LineStart,
        "cursor.line-start",
        Category::Cursor,
        Scope::Editor,
        Text::CmdLineStart,
        Text::CmdLineStartTip,
        Some(Chord::plain(Key::Home)),
    )
    .loose(),
    def(
        Command::LineEnd,
        "cursor.line-end",
        Category::Cursor,
        Scope::Editor,
        Text::CmdLineEnd,
        Text::CmdLineEndTip,
        Some(Chord::plain(Key::End)),
    )
    .loose(),
    def(
        Command::ToggleShowAll,
        "view.show-all",
        Category::View,
        Scope::Window,
        Text::CmdShowAll,
        Text::CmdShowAllTip,
        Some(Chord::ctrl_shift(Key::Y)),
    ),
    def(
        Command::ToggleNesting,
        "view.nesting",
        Category::View,
        Scope::Window,
        Text::CmdShowNesting,
        Text::CmdShowNestingTip,
        Some(Chord::ctrl_shift(Key::N)),
    ),
    def(
        Command::ToggleRuler,
        "view.ruler",
        Category::View,
        Scope::Window,
        Text::CmdRuler,
        Text::CmdRulerTip,
        Some(Chord::ctrl_alt(Key::R)),
    ),
    def(
        Command::Zoom100,
        "zoom.100",
        Category::Zoom,
        Scope::Window,
        Text::CmdZoom100,
        Text::CmdZoom100Tip,
        Some(Chord::ctrl(Key::Num1)),
    ),
    def(
        Command::Zoom200,
        "zoom.200",
        Category::Zoom,
        Scope::Window,
        Text::CmdZoom200,
        Text::CmdZoom200Tip,
        Some(Chord::ctrl(Key::Num2)),
    ),
    def(
        Command::Zoom400,
        "zoom.400",
        Category::Zoom,
        Scope::Window,
        Text::CmdZoom400,
        Text::CmdZoom400Tip,
        Some(Chord::ctrl(Key::Num4)),
    ),
    def(
        Command::Zoom800,
        "zoom.800",
        Category::Zoom,
        Scope::Window,
        Text::CmdZoom800,
        Text::CmdZoom800Tip,
        Some(Chord::ctrl(Key::Num8)),
    ),
    def(
        Command::AlignLeft,
        "format.align-left",
        Category::Format,
        Scope::Editor,
        Text::AlignLeft,
        Text::CmdAlignLeftTip,
        Some(Chord::ctrl_shift(Key::L)),
    ),
    def(
        Command::AlignCenter,
        "format.align-center",
        Category::Format,
        Scope::Editor,
        Text::AlignCenter,
        Text::CmdAlignCenterTip,
        Some(Chord::ctrl_shift(Key::J)),
    ),
    def(
        Command::AlignRight,
        "format.align-right",
        Category::Format,
        Scope::Editor,
        Text::AlignRight,
        Text::CmdAlignRightTip,
        Some(Chord::ctrl_shift(Key::R)),
    ),
    def(
        Command::AlignAtRelation,
        "format.align-at-relation",
        Category::Format,
        Scope::Editor,
        Text::AlignAtRelation,
        Text::CmdAlignAtRelationTip,
        None,
    ),
    def(
        Command::AlignAtDecimal,
        "format.align-at-decimal",
        Category::Format,
        Scope::Editor,
        Text::AlignAtDecimal,
        Text::CmdAlignAtDecimalTip,
        None,
    ),
    def(
        Command::RotateFence,
        "format.rotate-fence",
        Category::Format,
        Scope::Editor,
        Text::CmdRotateFence,
        Text::CmdRotateFenceTip,
        Some(Chord::ctrl_shift(Key::A)),
    ),
    def(
        Command::NudgeLeft,
        "nudge.left",
        Category::Nudge,
        Scope::Editor,
        Text::CmdNudgeLeft,
        Text::CmdNudgeLeftTip,
        Some(Chord::ctrl(Key::ArrowLeft)),
    ),
    def(
        Command::NudgeRight,
        "nudge.right",
        Category::Nudge,
        Scope::Editor,
        Text::CmdNudgeRight,
        Text::CmdNudgeRightTip,
        Some(Chord::ctrl(Key::ArrowRight)),
    ),
    def(
        Command::NudgeUp,
        "nudge.up",
        Category::Nudge,
        Scope::Editor,
        Text::CmdNudgeUp,
        Text::CmdNudgeUpTip,
        Some(Chord::ctrl(Key::ArrowUp)),
    ),
    def(
        Command::NudgeDown,
        "nudge.down",
        Category::Nudge,
        Scope::Editor,
        Text::CmdNudgeDown,
        Text::CmdNudgeDownTip,
        Some(Chord::ctrl(Key::ArrowDown)),
    ),
    def(
        Command::ResetNudge,
        "nudge.reset",
        Category::Nudge,
        Scope::Canvas,
        Text::CmdResetNudge,
        Text::CmdResetNudgeTip,
        None,
    ),
    def(
        Command::OneShotGreek,
        "one-shot.greek",
        Category::OneShot,
        Scope::Editor,
        Text::CmdOneShotGreek,
        Text::CmdOneShotTip,
        Some(Chord::ctrl(Key::G)),
    ),
    def(
        Command::OneShotVector,
        "one-shot.vector",
        Category::OneShot,
        Scope::Editor,
        Text::CmdOneShotVector,
        Text::CmdOneShotTip,
        Some(Chord::ctrl(Key::B)),
    ),
    def(
        Command::OneShotUser1,
        "one-shot.user1",
        Category::OneShot,
        Scope::Editor,
        Text::CmdOneShotUser1,
        Text::CmdOneShotTip,
        Some(Chord::ctrl(Key::U)),
    ),
    def(
        Command::OneShotUser2,
        "one-shot.user2",
        Category::OneShot,
        Scope::Editor,
        Text::CmdOneShotUser2,
        Text::CmdOneShotTip,
        Some(Chord::ctrl_alt(Key::U)),
    ),
    def(
        Command::FocusSymbols,
        "toolbar.symbols",
        Category::Toolbar,
        Scope::Toolbar,
        Text::CmdFocusSymbols,
        Text::CmdFocusSymbolsTip,
        Some(Chord::plain(Key::F2)),
    ),
    def(
        Command::FocusSymbolsAlt,
        "toolbar.symbols-alt",
        Category::Toolbar,
        Scope::Toolbar,
        Text::CmdFocusSymbolsAlt,
        Text::CmdFocusSymbolsAltTip,
        Some(Chord::plain(Key::F5)),
    ),
    def(
        Command::FocusTemplates,
        "toolbar.templates",
        Category::Toolbar,
        Scope::Toolbar,
        Text::CmdFocusTemplates,
        Text::CmdFocusTemplatesTip,
        Some(Chord::plain(Key::F6)),
    ),
    def(
        Command::FocusSmallBar,
        "toolbar.small-bar",
        Category::Toolbar,
        Scope::Toolbar,
        Text::CmdFocusSmallBar,
        Text::CmdFocusSmallBarTip,
        Some(Chord::plain(Key::F7)),
    ),
    def(
        Command::FocusCategoryBar,
        "toolbar.category-bar",
        Category::Toolbar,
        Scope::Toolbar,
        Text::CmdFocusCategoryBar,
        Text::CmdFocusCategoryBarTip,
        Some(Chord::plain(Key::F8)),
    ),
    def(
        Command::FocusCategoryTabs,
        "toolbar.category-tabs",
        Category::Toolbar,
        Scope::Toolbar,
        Text::CmdFocusCategoryTabs,
        Text::CmdFocusCategoryTabsTip,
        Some(Chord::ctrl(Key::F10)),
    ),
];

impl Command {
    fn def(self) -> &'static CommandDef {
        &COMMANDS[self as usize]
    }

    pub fn scope(self) -> Scope {
        self.def().scope
    }
}

/// 条目触发时做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Command(Command),
    Item(PaletteItem),
}

/// 键位表里的一项。
#[derive(Clone, Debug)]
pub struct Entry {
    /// 写进 settings.txt 的固定标识。
    pub id: String,
    pub category: Category,
    pub name: String,
    pub description: String,
    pub factory: Option<Chord>,
    pub action: Action,
    scope: Scope,
    loose: bool,
    fixed: bool,
}

struct Table {
    entries: Vec<Entry>,
    by_id: HashMap<String, usize>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(build_table)
}

/// 全部条目：先是命令，再是面板里的符号与模板，顺序固定。
pub fn entries() -> &'static [Entry] {
    &table().entries
}

fn build_table() -> Table {
    let mut entries: Vec<Entry> = COMMANDS
        .iter()
        .map(|def| Entry {
            id: def.id.to_owned(),
            category: def.category,
            name: t!(def.name).to_owned(),
            description: t!(def.description).to_owned(),
            factory: def.factory,
            action: Action::Command(def.command),
            scope: def.scope,
            loose: def.loose,
            fixed: def.fixed,
        })
        .collect();
    let mut seen: HashSet<String> = entries.iter().map(|entry| entry.id.clone()).collect();
    for palette in palettes().iter().chain(category_palettes()) {
        for item in palette.columns.iter().flat_map(|column| column.iter()) {
            let id = item.id();
            if !seen.insert(id.clone()) {
                continue;
            }
            let category = match item {
                PaletteItem::Template(_) => Category::Template,
                PaletteItem::Symbol { .. } | PaletteItem::Space(_) | PaletteItem::Align => {
                    Category::Symbol
                }
                _ => Category::Symbol,
            };
            entries.push(Entry {
                id,
                category,
                name: palette_text::item_name(*item),
                description: palette_text::item_description(*item),
                factory: None,
                action: Action::Item(*item),
                scope: Scope::Editor,
                loose: false,
                fixed: false,
            });
        }
    }
    let by_id = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| (entry.id.clone(), index))
        .collect();
    Table { entries, by_id }
}

/// 分配键位时可能遇到的问题。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetError {
    /// 键位不合法，附原因。
    Invalid(String),
    /// 这个条目的键位固定，或占着键位的条目固定。附固定的条目。
    Fixed(usize),
    /// 键位已被另一个条目占用，附占用者。
    Conflict(usize),
}

/// 每个条目当前的键位。条目本身（名称、说明、工厂键位）在 [`entries`] 里。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap {
    current: Vec<Option<Chord>>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::factory()
    }
}

impl Keymap {
    /// 工厂键位。
    pub fn factory() -> Self {
        Self {
            current: entries().iter().map(|entry| entry.factory).collect(),
        }
    }

    /// 条目 `index` 当前的键位。
    pub fn chord(&self, index: usize) -> Option<Chord> {
        self.current[index]
    }

    /// 命令当前的键位。
    pub fn command_chord(&self, command: Command) -> Option<Chord> {
        self.current[command as usize]
    }

    /// 条目当前的键位与工厂键位不同。
    pub fn is_modified(&self, index: usize) -> bool {
        self.current[index] != entries()[index].factory
    }

    /// 菜单里名称后的键位提示，如“新建 (Ctrl+N)”，命令没有键位时只有名称。
    pub fn labelled(&self, name: &str, command: Command) -> String {
        match self.command_chord(command) {
            Some(chord) => format!("{name} ({chord})"),
            None => name.to_owned(),
        }
    }

    /// 悬停说明里的键位提示，如“撤销上一步（Ctrl+Z）”。
    pub fn noted(&self, text: &str, command: Command) -> String {
        match self.command_chord(command) {
            Some(chord) => t!(Text::ShortcutNoted, text = text, chord = chord),
            None => text.to_owned(),
        }
    }

    /// 占着 `chord` 的条目，`except` 指明的条目不算。
    pub fn owner(&self, chord: Chord, except: Option<usize>) -> Option<usize> {
        self.current
            .iter()
            .enumerate()
            .find(|(index, current)| **current == Some(chord) && Some(*index) != except)
            .map(|(index, _)| index)
    }

    /// 给条目分配键位，`None` 是移除。键位被占用时，`overwrite` 为真就从占用者手里拿走。
    pub fn set(
        &mut self,
        index: usize,
        chord: Option<Chord>,
        overwrite: bool,
    ) -> Result<(), SetError> {
        if entries()[index].fixed {
            return Err(SetError::Fixed(index));
        }
        if let Some(chord) = chord {
            chord.validate().map_err(SetError::Invalid)?;
            if let Some(owner) = self.owner(chord, Some(index)) {
                if entries()[owner].fixed {
                    return Err(SetError::Fixed(owner));
                }
                if !overwrite {
                    return Err(SetError::Conflict(owner));
                }
                self.current[owner] = None;
            }
        }
        self.current[index] = chord;
        Ok(())
    }

    /// 按下 `key` 与 `modifiers` 时该触发的条目。精确匹配优先，其次是标为宽松的条目里最具体的。
    pub fn resolve(&self, key: egui::Key, modifiers: egui::Modifiers) -> Option<usize> {
        let mut loose: Option<(usize, usize)> = None;
        for (index, chord) in self.current.iter().enumerate() {
            let Some(chord) = chord else { continue };
            if chord.key != key {
                continue;
            }
            if modifiers.matches_exact(chord.modifiers()) {
                return Some(index);
            }
            let covered = (!chord.command || modifiers.command)
                && (!chord.shift || modifiers.shift)
                && (!chord.alt || modifiers.alt);
            if entries()[index].loose
                && covered
                && loose.is_none_or(|(_, weight)| chord.weight() > weight)
            {
                loose = Some((index, chord.weight()));
            }
        }
        loose.map(|(index, _)| index)
    }

    /// 按下 `key` 与 `modifiers` 时该执行的命令。
    pub fn command_at(&self, key: egui::Key, modifiers: egui::Modifiers) -> Option<Command> {
        match entries()[self.resolve(key, modifiers)?].action {
            Action::Command(command) => Some(command),
            Action::Item(_) => None,
        }
    }

    /// 写进 `[shortcuts]` 节的行：只有与工厂键位不同的条目。
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (index, entry) in entries().iter().enumerate() {
            if !self.is_modified(index) {
                continue;
            }
            let value = self.current[index].map_or("none".to_owned(), |chord| chord.to_string());
            out.push_str(&format!("{} = {value}\n", entry.id));
        }
        out
    }

    /// 从 `[shortcuts]` 节读出的 `(行号, ID, 值)` 建键位表。
    ///
    /// 错误带出问题所在的一基行号。
    pub fn from_overrides(pairs: &[(usize, &str, &str)]) -> Result<Self, (usize, String)> {
        let mut keymap = Self::factory();
        let mut seen: HashMap<usize, usize> = HashMap::new();
        let mut assigned: Vec<(usize, usize)> = Vec::new();
        for &(line, id, value) in pairs {
            let Some(&index) = table().by_id.get(id) else {
                return Err((line, t!(Text::ShortcutUnknownId, id = id)));
            };
            if let Some(first) = seen.insert(index, line) {
                return Err((line, t!(Text::ShortcutDuplicateId, id = id, first = first)));
            }
            let chord = if value == "none" {
                None
            } else {
                Some(Chord::parse(value).map_err(|message| {
                    (
                        line,
                        t!(Text::ShortcutIdMessage, id = id, message = message),
                    )
                })?)
            };
            if entries()[index].fixed && chord != entries()[index].factory {
                return Err((line, t!(Text::ShortcutFixedId, id = id)));
            }
            keymap.current[index] = chord;
            assigned.push((line, index));
        }
        for &(line, index) in &assigned {
            let Some(chord) = keymap.current[index] else {
                continue;
            };
            if let Some(owner) = keymap.owner(chord, Some(index)) {
                let owner_line = assigned
                    .iter()
                    .find(|(_, candidate)| *candidate == owner)
                    .map_or(line, |(owner_line, _)| (*owner_line).max(line));
                return Err((
                    owner_line,
                    t!(
                        Text::ShortcutDoubleAssign,
                        chord = chord,
                        first = entries()[index].id,
                        second = entries()[owner].id
                    ),
                ));
            }
        }
        Ok(keymap)
    }
}

/// 从输入里取走 `command` 的键位事件，取到了就是真。
pub fn take_command(ctx: &egui::Context, keymap: &Keymap, command: Command) -> bool {
    !take_matching(ctx, keymap, |candidate| candidate == command).is_empty()
}

/// 从输入里取走 `scope` 里全部命令的键位事件，按出现顺序返回，同一个命令只返回一次。
pub fn take_commands(ctx: &egui::Context, keymap: &Keymap, scope: Scope) -> Vec<Command> {
    take_matching(ctx, keymap, |command| command.scope() == scope)
}

fn take_matching(
    ctx: &egui::Context,
    keymap: &Keymap,
    wanted: impl Fn(Command) -> bool,
) -> Vec<Command> {
    let mut taken = Vec::new();
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            match keymap.command_at(*key, *modifiers) {
                Some(command) if wanted(command) => {
                    if !taken.contains(&command) {
                        taken.push(command);
                    }
                    false
                }
                _ => true,
            }
        });
    });
    taken
}

/// 把面板条目插入光标处：选中模板时替换它，其余照常插入。
pub fn apply_item(editor: &mut Editor, item: PaletteItem) {
    match item {
        PaletteItem::Symbol { ch, class, font } => editor.insert_symbol(ch, class, font),
        PaletteItem::Template(template) => crate::apply_palette_template(editor, template),
        PaletteItem::Space(space) => editor.insert_space(space),
        PaletteItem::Align => editor.insert_align(),
        _ => {}
    }
}

/// 执行由编辑器直接完成的命令，返回公式有没有变。
fn run_editor_command(editor: &mut Editor, command: Command, nudge_step: i32) -> bool {
    match command {
        Command::Undo => return editor.undo(),
        Command::Redo | Command::RedoAlt => return editor.redo(),
        Command::Backspace => return editor.backspace(),
        Command::Delete => return editor.delete(),
        Command::ExtendLeft => editor.extend_left(),
        Command::ExtendRight => editor.extend_right(),
        Command::ExtendWordLeft => editor.extend_word_left(),
        Command::ExtendWordRight => editor.extend_word_right(),
        Command::ExtendUp => editor.extend_vertical(true),
        Command::ExtendDown => editor.extend_vertical(false),
        Command::MoveLeft => editor.move_left(),
        Command::MoveRight => editor.move_right(),
        Command::MoveUp => editor.move_vertical(true),
        Command::MoveDown => editor.move_vertical(false),
        Command::NextSlot => editor.tab(true),
        Command::PrevSlot => editor.tab(false),
        Command::LineStart => editor.move_line_start(),
        Command::LineEnd => editor.move_line_end(),
        Command::SelectSlot => {
            editor.select_slot();
        }
        Command::AlignLeft => return editor.set_align(Side::Left),
        Command::AlignCenter => return editor.set_align(Side::Center),
        Command::AlignRight => return editor.set_align(Side::Right),
        Command::AlignAtRelation => return editor.set_align(Side::AtRelation),
        Command::AlignAtDecimal => return editor.set_align(Side::AtDecimal),
        Command::RotateFence => return editor.rotate_fence_align(),
        Command::NudgeLeft => return editor.nudge_selection(-nudge_step, 0),
        Command::NudgeRight => return editor.nudge_selection(nudge_step, 0),
        Command::NudgeUp => return editor.nudge_selection(0, nudge_step),
        Command::NudgeDown => return editor.nudge_selection(0, -nudge_step),
        Command::OneShotGreek => editor.set_one_shot(OneShot::GreekSymbol),
        Command::OneShotVector => editor.set_one_shot(OneShot::VectorMatrix),
        Command::OneShotUser1 => editor.set_one_shot(OneShot::User1),
        Command::OneShotUser2 => editor.set_one_shot(OneShot::User2),
        _ => {}
    }
    false
}

/// 把事件按键位表施加到公式上，返回公式有没有变。
///
/// `nudge_step` 是一次微调的距离，单位 1/32 pt，调用方按画布倍率取成一个屏幕像素。
pub fn apply_events(
    editor: &mut Editor,
    keymap: &Keymap,
    events: &[egui::Event],
    nudge_step: i32,
) -> bool {
    let mut changed = false;
    for event in events {
        match event {
            egui::Event::Text(text) => {
                for ch in text.chars() {
                    changed |= editor.insert_char(ch);
                }
            }
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let Some(index) = keymap.resolve(*key, *modifiers) else {
                    continue;
                };
                let entry = &entries()[index];
                if entry.scope != Scope::Editor {
                    continue;
                }
                match entry.action {
                    Action::Item(item) => {
                        apply_item(editor, item);
                        changed = true;
                    }
                    Action::Command(command) => {
                        changed |= run_editor_command(editor, command, nudge_step);
                    }
                }
            }
            _ => {}
        }
    }
    changed
}

impl App {
    /// 执行窗口级命令。
    pub(crate) fn run_window_command(&mut self, command: Command) {
        match command {
            Command::New => self.new_window(),
            Command::Open => self.guard(Pending::OpenDialog),
            Command::SaveAs => self.ask_for_save_path(),
            Command::Print => self.print(),
            Command::InsertSymbols => self.open_symbol_dialog(),
            Command::ToggleShowAll => self.show_all = !self.show_all,
            Command::ToggleNesting => self.show_nesting = !self.show_nesting,
            Command::ToggleRuler => self.show_ruler = !self.show_ruler,
            Command::Zoom100 | Command::Zoom200 | Command::Zoom400 | Command::Zoom800 => {
                // 预设带着自己的命令，菜单与分派读同一张表。
                if let Some((zoom, _, _)) = ZOOM_PRESETS
                    .iter()
                    .find(|(_, _, preset)| *preset == command)
                {
                    self.set_zoom(*zoom);
                }
            }
            _ => {}
        }
    }

    /// 执行作用在整个公式上的命令。
    pub(crate) fn run_canvas_command(&mut self, command: Command) {
        match command {
            Command::SelectAll => self.select_all(),
            Command::Clear => self.clear(),
            Command::ResetNudge => self.reset_nudge_selection(),
            _ => {}
        }
    }

    /// 设置页里的“自定义快捷键”。
    pub(crate) fn settings_shortcuts_page(&mut self, ui: &mut egui::Ui) {
        let changed = show_page(ui, &mut self.shortcut_page, &mut self.settings.shortcuts);
        if changed {
            self.store_settings();
        }
    }
}

/// 设置页的状态：筛选、选中的条目、录入、冲突。
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub query: String,
    pub category: Option<Category>,
    pub selected: Option<usize>,
    pub capturing: bool,
    pub conflict: Option<Conflict>,
    pub message: Option<String>,
}

/// 等用户决定取消还是覆盖的冲突。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// 要分配的条目。
    pub index: usize,
    pub chord: Chord,
    /// 占着这个键位的条目。
    pub owner: usize,
}

impl Page {
    /// 符合当前分类与搜索词的条目。搜索词按名称、说明、ID、键位匹配，不分大小写。
    pub fn visible(&self, keymap: &Keymap) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        entries()
            .iter()
            .enumerate()
            .filter(|(index, entry)| {
                if self
                    .category
                    .is_some_and(|category| category != entry.category)
                {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                let chord = keymap.chord(*index).map(|chord| chord.to_string());
                let glyph = match entry.action {
                    Action::Item(PaletteItem::Symbol { ch, .. }) => Some(ch.to_string()),
                    _ => None,
                };
                [
                    Some(entry.name.clone()),
                    Some(entry.description.clone()),
                    Some(entry.id.clone()),
                    chord,
                    glyph,
                ]
                .into_iter()
                .flatten()
                .any(|text| text.to_lowercase().contains(&query))
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn select(&mut self, index: usize) {
        self.selected = Some(index);
        self.capturing = false;
        self.conflict = None;
        self.message = None;
    }

    pub fn start_capture(&mut self) {
        if self.selected.is_some() {
            self.capturing = true;
            self.conflict = None;
            self.message = None;
        }
    }

    /// 放弃录入或放弃覆盖。
    pub fn cancel(&mut self) {
        self.capturing = false;
        self.conflict = None;
    }

    /// 把录入的键位分配给选中的条目，键位变了就返回真。冲突时记下冲突，等用户取消或覆盖。
    pub fn assign(&mut self, keymap: &mut Keymap, chord: Chord) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        self.capturing = false;
        self.try_set(keymap, index, Some(chord))
    }

    /// 覆盖：从占用者手里拿走冲突的键位。
    pub fn overwrite(&mut self, keymap: &mut Keymap) -> bool {
        let Some(conflict) = self.conflict.take() else {
            return false;
        };
        match keymap.set(conflict.index, Some(conflict.chord), true) {
            Ok(()) => {
                self.message = Some(t!(
                    Text::ShortcutReassigned,
                    chord = conflict.chord,
                    from = entries()[conflict.owner].name,
                    to = entries()[conflict.index].name
                ));
                true
            }
            Err(error) => {
                self.message = Some(describe(&error, conflict.index, Some(conflict.chord)));
                false
            }
        }
    }

    /// 移除选中条目的键位。
    pub fn remove(&mut self, keymap: &mut Keymap) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        self.capturing = false;
        self.conflict = None;
        if keymap.chord(index).is_none() {
            self.message = Some(t!(Text::ShortcutNoKey, name = entries()[index].name));
            return false;
        }
        self.try_set(keymap, index, None)
    }

    /// 把选中的条目恢复成工厂键位。工厂键位被别的条目占着时，按冲突处理。
    pub fn restore_selected(&mut self, keymap: &mut Keymap) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        self.capturing = false;
        self.conflict = None;
        if !keymap.is_modified(index) {
            self.message = Some(t!(
                Text::ShortcutAlreadyFactory,
                name = entries()[index].name
            ));
            return false;
        }
        self.try_set(keymap, index, entries()[index].factory)
    }

    /// 全部条目恢复成工厂键位。
    pub fn restore_all(&mut self, keymap: &mut Keymap) -> bool {
        self.capturing = false;
        self.conflict = None;
        let factory = Keymap::factory();
        if *keymap == factory {
            self.message = Some(t!(Text::ShortcutAllFactoryAlready).to_owned());
            return false;
        }
        *keymap = factory;
        self.message = Some(t!(Text::ShortcutAllRestored).to_owned());
        true
    }

    fn try_set(&mut self, keymap: &mut Keymap, index: usize, chord: Option<Chord>) -> bool {
        match keymap.set(index, chord, false) {
            Ok(()) => {
                let name = &entries()[index].name;
                self.message = Some(match chord {
                    Some(chord) => t!(Text::ShortcutAssigned, chord = chord, name = name),
                    None => t!(Text::ShortcutRemoved, name = name),
                });
                true
            }
            Err(SetError::Conflict(owner)) => {
                // 占用者由 show_selected 画成一行，带覆盖与取消按钮，这里不再重复文案。
                self.message = None;
                if let Some(chord) = chord {
                    self.conflict = Some(Conflict {
                        index,
                        chord,
                        owner,
                    });
                }
                false
            }
            Err(error) => {
                self.capturing = matches!(error, SetError::Invalid(_));
                self.message = Some(describe(&error, index, chord));
                false
            }
        }
    }
}

/// 把分配失败的原因说成一句话。
fn describe(error: &SetError, index: usize, chord: Option<Chord>) -> String {
    let entry = &entries()[index];
    match error {
        SetError::Invalid(reason) => reason.clone(),
        SetError::Fixed(fixed) if *fixed == index => {
            t!(Text::ShortcutFixedOwn, name = entry.name)
        }
        SetError::Fixed(fixed) => t!(
            Text::ShortcutHeldByFixed,
            chord = chord.map_or(t!(Text::ShortcutThisKey).to_owned(), |chord| chord
                .to_string()),
            owner = entries()[*fixed].name
        ),
        SetError::Conflict(_) => String::new(),
    }
}

/// 录入时这一帧的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
enum Capture {
    Nothing,
    Cancelled,
    Chord(Chord),
}

/// 取走这一帧里第一个可录入的按键，同时吞掉随它来的文本事件，免得字符落进公式。
fn take_capture(ctx: &egui::Context) -> Capture {
    ctx.input_mut(|input| {
        let found = input.events.iter().position(
            |event| matches!(event, egui::Event::Key { key, pressed: true, .. } if usable_key(*key)),
        );
        let Some(position) = found else {
            return Capture::Nothing;
        };
        let egui::Event::Key { key, modifiers, .. } = input.events.remove(position) else {
            return Capture::Nothing;
        };
        input
            .events
            .retain(|event| !matches!(event, egui::Event::Text(_)));
        if key == Key::Escape && !modifiers.any() {
            return Capture::Cancelled;
        }
        Chord::from_event(key, modifiers).map_or(Capture::Nothing, Capture::Chord)
    })
}

/// 画设置页，返回键位表有没有变。
pub fn show_page(ui: &mut egui::Ui, page: &mut Page, keymap: &mut Keymap) -> bool {
    let mut changed = false;
    ui.label(t!(Text::ShortcutIntro));
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("shortcut-category")
            .selected_text(
                page.category
                    .map_or(t!(Text::ShortcutAllCategories), Category::name),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut page.category, None, t!(Text::ShortcutAllCategories));
                for category in Category::ALL {
                    ui.selectable_value(&mut page.category, Some(category), category.name());
                }
            });
        ui.label(t!(Text::LabelSearch));
        ui.add(
            egui::TextEdit::singleline(&mut page.query)
                .desired_width(180.0)
                .hint_text(t!(Text::ShortcutSearchHint)),
        );
    });
    let visible = page.visible(keymap);
    let row_height = ui.spacing().interact_size.y;
    egui::ScrollArea::vertical()
        .id_salt("shortcut-list")
        .max_height(240.0)
        .auto_shrink([false, true])
        .show_rows(ui, row_height, visible.len(), |ui, range| {
            for &index in &visible[range] {
                let entry = &entries()[index];
                ui.horizontal(|ui| {
                    if let Action::Item(PaletteItem::Symbol { ch, font, .. }) = entry.action {
                        ui.label(
                            egui::RichText::new(crate::palette_glyph(ch, font).to_string())
                                .family(egui::FontFamily::Name(MATH_FAMILY.into())),
                        );
                    }
                    let selected = page.selected == Some(index);
                    if ui.selectable_label(selected, &entry.name).clicked() {
                        page.select(index);
                    }
                    let chord = keymap
                        .chord(index)
                        .map_or(t!(Text::ShortcutUnassigned).to_owned(), |chord| {
                            chord.to_string()
                        });
                    ui.weak(if keymap.is_modified(index) {
                        t!(Text::ShortcutModified, chord = chord)
                    } else {
                        chord
                    });
                });
            }
        });
    if visible.is_empty() {
        ui.weak(t!(Text::ShortcutNoMatches));
    }
    ui.separator();
    if let Some(index) = page.selected {
        changed |= show_selected(ui, page, keymap, index);
    } else {
        ui.weak(t!(Text::ShortcutSelectRow));
    }
    if let Some(message) = &page.message {
        let failed = page.conflict.is_some() || page.capturing;
        if failed {
            ui.colored_label(MT_FAILURE, message);
        } else {
            ui.label(message);
        }
    }
    ui.separator();
    if ui
        .button(t!(Text::ShortcutRestoreAll))
        .on_hover_text(t!(Text::ShortcutRestoreAllTip))
        .clicked()
    {
        changed |= page.restore_all(keymap);
    }
    changed
}

/// 选中条目的详情与操作。
fn show_selected(ui: &mut egui::Ui, page: &mut Page, keymap: &mut Keymap, index: usize) -> bool {
    let mut changed = false;
    let entry = &entries()[index];
    ui.horizontal(|ui| {
        if let Action::Item(PaletteItem::Symbol { ch, font, .. }) = entry.action {
            ui.label(
                egui::RichText::new(crate::palette_glyph(ch, font).to_string())
                    .size(22.0)
                    .family(egui::FontFamily::Name(MATH_FAMILY.into())),
            );
        }
        ui.strong(&entry.name);
    });
    ui.label(&entry.description);
    let chord_text = |chord: Option<Chord>| {
        chord.map_or(t!(Text::ShortcutUnassigned).to_owned(), |chord| {
            chord.to_string()
        })
    };
    ui.label(t!(
        Text::ShortcutCurrentAndFactory,
        current = chord_text(keymap.chord(index)),
        factory = chord_text(entry.factory)
    ));
    if page.capturing {
        match take_capture(ui.ctx()) {
            Capture::Nothing => {}
            Capture::Cancelled => page.cancel(),
            Capture::Chord(chord) => changed |= page.assign(keymap, chord),
        }
    }
    if let Some(conflict) = page.conflict {
        ui.horizontal(|ui| {
            ui.colored_label(
                MT_FAILURE,
                t!(
                    Text::ShortcutTakenBy,
                    chord = conflict.chord,
                    owner = entries()[conflict.owner].name
                ),
            );
            if ui.button(t!(Text::ButtonOverwrite)).clicked() {
                changed |= page.overwrite(keymap);
            }
            if ui.button(t!(Text::ButtonCancel)).clicked() {
                page.cancel();
            }
        });
    }
    ui.horizontal(|ui| {
        ui.add_enabled_ui(!entry.fixed, |ui| {
            let label = if page.capturing {
                t!(Text::ShortcutPressKey)
            } else if keymap.chord(index).is_some() {
                t!(Text::ShortcutReplaceKey)
            } else {
                t!(Text::ShortcutRecordKey)
            };
            if ui.button(label).clicked() {
                if page.capturing {
                    page.cancel();
                } else {
                    page.start_capture();
                }
            }
            if ui
                .add_enabled(
                    keymap.chord(index).is_some(),
                    egui::Button::new(t!(Text::ButtonRemove)),
                )
                .clicked()
            {
                changed |= page.remove(keymap);
            }
            if ui
                .add_enabled(
                    keymap.is_modified(index),
                    egui::Button::new(t!(Text::ShortcutRestoreSelected)),
                )
                .on_hover_text(t!(Text::ShortcutRestoreSelectedTip))
                .clicked()
            {
                changed |= page.restore_selected(keymap);
            }
        });
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_edit::{BigOperator, Template};

    fn ctrl() -> egui::Modifiers {
        egui::Modifiers::COMMAND
    }

    fn ctrl_shift() -> egui::Modifiers {
        egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT)
    }

    fn index_of(id: &str) -> usize {
        table().by_id[id]
    }

    fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn latex(editor: &Editor) -> String {
        mt_tex::to_latex(editor.math()).value
    }

    #[test]
    fn the_command_table_follows_the_enum_order() {
        for (position, def) in COMMANDS.iter().enumerate() {
            assert_eq!(def.command as usize, position, "{}", def.id);
        }
        assert_eq!(COMMANDS.len(), Command::FocusCategoryTabs as usize + 1);
    }

    #[test]
    fn every_entry_has_a_unique_id_a_name_and_a_description() {
        let mut ids = HashSet::new();
        for entry in entries() {
            assert!(ids.insert(&entry.id), "重复的 ID {}", entry.id);
            assert!(!entry.name.is_empty() && !entry.description.is_empty());
            assert!(!entry.id.contains(['=', '#', ' ']), "{}", entry.id);
        }
    }

    #[test]
    fn the_factory_keys_are_valid_and_do_not_collide() {
        let mut taken: HashMap<Chord, &str> = HashMap::new();
        for entry in entries() {
            let Some(chord) = entry.factory else { continue };
            chord
                .validate()
                .unwrap_or_else(|reason| panic!("{}：{reason}", entry.id));
            if let Some(other) = taken.insert(chord, &entry.id) {
                panic!("{chord} 同时是 {other} 与 {} 的工厂键位", entry.id);
            }
        }
    }

    #[test]
    fn the_table_covers_every_command_and_every_palette_entry() {
        assert_eq!(
            entries()
                .iter()
                .filter(|entry| matches!(entry.action, Action::Command(_)))
                .count(),
            COMMANDS.len()
        );
        for palette in palettes().iter().chain(category_palettes()) {
            for item in palette.columns.iter().flat_map(|column| column.iter()) {
                let found = entries()
                    .iter()
                    .any(|entry| entry.action == Action::Item(*item));
                assert!(found, "面板“{}”的条目 {item:?} 不在表里", palette.id);
            }
        }
        for category in Category::ALL {
            assert!(
                entries().iter().any(|entry| entry.category == category),
                "{}没有条目",
                category.name()
            );
        }
    }

    #[test]
    fn a_chord_round_trips_through_its_text() {
        for key in egui::Key::ALL
            .iter()
            .copied()
            .filter(|key| usable_key(*key))
        {
            for (command, shift, alt) in [
                (true, false, false),
                (true, true, false),
                (false, false, true),
                (true, true, true),
            ] {
                let chord = Chord::new(key, command, shift, alt);
                let text = chord.to_string();
                assert_eq!(Chord::parse(&text), Ok(chord), "{text}");
            }
        }
        assert_eq!(
            Chord::parse("shift+ctrl+s"),
            Ok(Chord::ctrl_shift(egui::Key::S))
        );
    }

    #[test]
    fn bad_chords_are_refused_with_a_reason() {
        for (text, expected) in [
            ("", "不认识的键"),
            ("Ctrl+", "不认识的键"),
            ("Ctrl+Ctrl+S", "写了两次"),
            ("Hyper+S", "不认识的修饰键"),
            ("Ctrl+Banana", "不认识的键"),
            ("S", "需要配合 Ctrl 或 Alt"),
            ("Shift+S", "需要配合 Ctrl 或 Alt"),
            ("Escape", "确认和取消"),
        ] {
            let error = Chord::parse(text).expect_err(text);
            assert!(error.contains(expected), "{text}：{error}");
        }
        assert!(Chord::parse("F9").is_ok());
        assert!(Chord::parse("Shift+Left").is_ok());
    }

    #[test]
    fn the_factory_keymap_resolves_to_the_commands_it_always_did() {
        let keymap = Keymap::factory();
        let at = |key, modifiers| keymap.command_at(key, modifiers);
        assert_eq!(at(egui::Key::S, ctrl()), Some(Command::Save));
        assert_eq!(at(egui::Key::S, ctrl_shift()), Some(Command::SelectSlot));
        assert_eq!(at(egui::Key::A, ctrl()), Some(Command::SelectAll));
        assert_eq!(at(egui::Key::A, ctrl_shift()), Some(Command::RotateFence));
        assert_eq!(at(egui::Key::Z, ctrl()), Some(Command::Undo));
        assert_eq!(at(egui::Key::Z, ctrl_shift()), Some(Command::RedoAlt));
        assert_eq!(at(egui::Key::Y, ctrl()), Some(Command::Redo));
        assert_eq!(at(egui::Key::Y, ctrl_shift()), Some(Command::ToggleShowAll));
        assert_eq!(at(egui::Key::N, ctrl()), Some(Command::New));
        assert_eq!(at(egui::Key::N, ctrl_shift()), Some(Command::ToggleNesting));
        assert_eq!(
            at(
                egui::Key::R,
                egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT)
            ),
            Some(Command::ToggleRuler)
        );
        assert_eq!(at(egui::Key::R, ctrl_shift()), Some(Command::AlignRight));
        assert_eq!(at(egui::Key::R, ctrl()), None);
        assert_eq!(at(egui::Key::F10, ctrl()), Some(Command::FocusCategoryTabs));
        assert_eq!(
            at(egui::Key::F2, egui::Modifiers::NONE),
            Some(Command::FocusSymbols)
        );
        assert_eq!(
            at(egui::Key::F5, egui::Modifiers::NONE),
            Some(Command::FocusSymbolsAlt)
        );
        assert_eq!(at(egui::Key::Num8, ctrl()), Some(Command::Zoom800));
    }

    #[test]
    fn a_modifier_must_match_exactly_except_for_the_basic_keys() {
        let keymap = Keymap::factory();
        let alt = egui::Modifiers::ALT;
        // Ctrl+Alt+S 不是保存，Alt+Z 不是撤销。
        assert_eq!(keymap.command_at(egui::Key::S, ctrl().plus(alt)), None);
        assert_eq!(keymap.command_at(egui::Key::Z, alt), None);
        // 基本键带着多余的修饰键仍然生效，更具体的键位优先。
        assert_eq!(
            keymap.command_at(egui::Key::ArrowLeft, alt),
            Some(Command::MoveLeft)
        );
        assert_eq!(
            keymap.command_at(egui::Key::ArrowLeft, egui::Modifiers::SHIFT.plus(alt)),
            Some(Command::ExtendLeft)
        );
        assert_eq!(
            keymap.command_at(egui::Key::ArrowLeft, ctrl().plus(alt)),
            Some(Command::MoveLeft)
        );
        assert_eq!(
            keymap.command_at(egui::Key::ArrowUp, ctrl_shift()),
            Some(Command::ExtendUp)
        );
        assert_eq!(
            keymap.command_at(egui::Key::Backspace, ctrl()),
            Some(Command::Backspace)
        );
        assert_eq!(
            keymap.command_at(egui::Key::Tab, egui::Modifiers::SHIFT),
            Some(Command::PrevSlot)
        );
        // 其余宽松基本键：删除、槽位跳转、行首、行尾。
        assert_eq!(
            keymap.command_at(egui::Key::Delete, ctrl()),
            Some(Command::Delete)
        );
        assert_eq!(
            keymap.command_at(egui::Key::Tab, ctrl()),
            Some(Command::NextSlot)
        );
        assert_eq!(
            keymap.command_at(egui::Key::Tab, egui::Modifiers::SHIFT.plus(alt)),
            Some(Command::PrevSlot),
            "更具体的 Shift+Tab 优先"
        );
        assert_eq!(
            keymap.command_at(egui::Key::Home, alt),
            Some(Command::LineStart)
        );
        assert_eq!(
            keymap.command_at(egui::Key::End, ctrl_shift()),
            Some(Command::LineEnd)
        );
    }

    #[test]
    fn shift_up_and_down_extend_the_selection_and_the_other_arrows_keep_their_meaning() {
        let keymap = Keymap::factory();
        let shift = egui::Modifiers::SHIFT;
        assert_eq!(
            keymap.command_at(egui::Key::ArrowUp, shift),
            Some(Command::ExtendUp)
        );
        assert_eq!(
            keymap.command_at(egui::Key::ArrowDown, shift),
            Some(Command::ExtendDown)
        );
        assert_eq!(
            keymap.command_at(egui::Key::ArrowUp, egui::Modifiers::NONE),
            Some(Command::MoveUp)
        );
        assert_eq!(
            keymap.command_at(egui::Key::ArrowDown, ctrl()),
            Some(Command::NudgeDown)
        );
        // 扩选与左右方向键的同族命令一样宽松：多带 Alt 或 Ctrl 时，更具体的扩选优先于光标上移。
        assert_eq!(
            keymap.command_at(egui::Key::ArrowUp, shift.plus(egui::Modifiers::ALT)),
            Some(Command::ExtendUp)
        );
        assert_eq!(
            keymap.command_at(egui::Key::ArrowDown, ctrl_shift()),
            Some(Command::ExtendDown)
        );
    }

    #[test]
    fn assigning_a_free_chord_replaces_the_old_one() {
        let mut keymap = Keymap::factory();
        let zoom = index_of("zoom.200");
        let chord = Chord::ctrl(egui::Key::K);
        assert_eq!(keymap.set(zoom, Some(chord), false), Ok(()));
        assert_eq!(keymap.chord(zoom), Some(chord));
        assert_eq!(
            keymap.command_at(egui::Key::K, ctrl()),
            Some(Command::Zoom200)
        );
        assert_eq!(
            keymap.command_at(egui::Key::Num2, ctrl()),
            None,
            "旧键位随之失效"
        );
        assert!(keymap.is_modified(zoom));
    }

    #[test]
    fn a_taken_chord_names_its_owner_and_can_be_overwritten() {
        let mut keymap = Keymap::factory();
        let zoom = index_of("zoom.200");
        let print = index_of("file.print");
        let taken = Chord::ctrl(egui::Key::P);
        assert_eq!(
            keymap.set(zoom, Some(taken), false),
            Err(SetError::Conflict(print))
        );
        assert_eq!(keymap.chord(print), Some(taken), "取消时什么都不变");
        assert_eq!(keymap.chord(zoom), Some(Chord::ctrl(egui::Key::Num2)));
        assert_eq!(keymap.set(zoom, Some(taken), true), Ok(()));
        assert_eq!(keymap.chord(zoom), Some(taken));
        assert_eq!(keymap.chord(print), None, "占用者失去键位");
    }

    #[test]
    fn a_chord_can_be_removed_and_assigned_to_an_item_without_one() {
        let mut keymap = Keymap::factory();
        let print = index_of("file.print");
        assert_eq!(keymap.set(print, None, false), Ok(()));
        assert_eq!(keymap.command_at(egui::Key::P, ctrl()), None);
        let clear = index_of("edit.clear");
        assert_eq!(
            keymap.set(clear, Some(Chord::ctrl(egui::Key::P)), false),
            Ok(())
        );
        assert_eq!(
            keymap.command_at(egui::Key::P, ctrl()),
            Some(Command::Clear)
        );
    }

    #[test]
    fn an_invalid_chord_is_refused_and_changes_nothing() {
        let mut keymap = Keymap::factory();
        let clear = index_of("edit.clear");
        let error = keymap
            .set(clear, Some(Chord::plain(egui::Key::A)), false)
            .expect_err("a bare letter would swallow typing");
        assert!(matches!(error, SetError::Invalid(_)));
        assert_eq!(keymap, Keymap::factory());
    }

    #[test]
    fn the_clipboard_keys_are_fixed() {
        let mut keymap = Keymap::factory();
        let copy = index_of("edit.copy");
        let clear = index_of("edit.clear");
        assert_eq!(keymap.set(copy, None, false), Err(SetError::Fixed(copy)));
        assert_eq!(
            keymap.set(clear, Some(Chord::ctrl(egui::Key::C)), true),
            Err(SetError::Fixed(copy)),
            "覆盖也拿不走固定的键位"
        );
        assert_eq!(keymap, Keymap::factory());
    }

    #[test]
    fn a_symbol_and_a_template_dispatch_to_the_editor() {
        let mut keymap = Keymap::factory();
        let le = index_of(&PaletteItem::symbol('\u{2264}').id());
        let fraction = index_of(&PaletteItem::Template(Template::Fraction).id());
        keymap
            .set(le, Some(Chord::ctrl_alt(egui::Key::L)), false)
            .expect("free");
        keymap
            .set(fraction, Some(Chord::ctrl(egui::Key::F)), false)
            .expect("free");
        let mut editor = Editor::new();
        let changed = apply_events(
            &mut editor,
            &keymap,
            &[key_event(
                egui::Key::L,
                egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT),
            )],
            32,
        );
        assert!(changed);
        assert_eq!(latex(&editor), "\\leq ");
        let mut editor = Editor::new();
        apply_events(&mut editor, &keymap, &[key_event(egui::Key::F, ctrl())], 32);
        assert_eq!(latex(&editor), "\\frac{}{}");
        let mut untouched = Editor::new();
        let changed = apply_events(
            &mut untouched,
            &Keymap::factory(),
            &[key_event(egui::Key::F, ctrl())],
            32,
        );
        assert!(!changed, "工厂键位里 Ctrl+F 没有条目");
    }

    #[test]
    fn a_rebound_command_follows_its_new_chord() {
        let mut keymap = Keymap::factory();
        let undo = index_of("edit.undo");
        keymap
            .set(undo, Some(Chord::ctrl(egui::Key::K)), false)
            .expect("free");
        let mut editor = Editor::new();
        editor.insert_char('a');
        apply_events(&mut editor, &keymap, &[key_event(egui::Key::Z, ctrl())], 32);
        assert_eq!(latex(&editor), "a", "旧键位不再撤销");
        apply_events(&mut editor, &keymap, &[key_event(egui::Key::K, ctrl())], 32);
        assert_eq!(latex(&editor), "");
    }

    #[test]
    fn the_factory_keys_keep_the_editing_behaviour() {
        let keymap = Keymap::factory();
        let mut editor = Editor::new();
        apply_events(
            &mut editor,
            &keymap,
            &[egui::Event::Text("ab".to_owned())],
            32,
        );
        assert_eq!(latex(&editor), "ab");
        apply_events(
            &mut editor,
            &keymap,
            &[key_event(egui::Key::ArrowLeft, egui::Modifiers::SHIFT)],
            32,
        );
        assert!(editor.selection().is_some(), "Shift+Left 扩选");
        apply_events(
            &mut editor,
            &keymap,
            &[key_event(egui::Key::Backspace, egui::Modifiers::NONE)],
            32,
        );
        assert_eq!(latex(&editor), "a");
        assert!(apply_events(
            &mut editor,
            &keymap,
            &[key_event(egui::Key::Z, ctrl())],
            32
        ));
        assert_eq!(latex(&editor), "ab");
        assert!(apply_events(
            &mut editor,
            &keymap,
            &[key_event(egui::Key::Z, ctrl_shift())],
            32
        ));
        assert_eq!(latex(&editor), "a");
    }

    #[test]
    fn the_text_lists_only_what_differs_from_the_factory() {
        let mut keymap = Keymap::factory();
        assert_eq!(keymap.to_text(), "");
        keymap
            .set(index_of("zoom.200"), Some(Chord::ctrl(egui::Key::K)), false)
            .expect("free");
        keymap
            .set(index_of("file.print"), None, false)
            .expect("free");
        assert_eq!(keymap.to_text(), "file.print = none\nzoom.200 = Ctrl+K\n");
    }

    #[test]
    fn the_text_round_trips_commands_symbols_and_templates() {
        let mut keymap = Keymap::factory();
        let le = index_of(&PaletteItem::symbol('\u{2264}').id());
        let sum = index_of(
            &PaletteItem::Template(Template::BigOp {
                operator: BigOperator::Sum,
                limits: true,
                sub: true,
                sup: true,
            })
            .id(),
        );
        keymap
            .set(le, Some(Chord::ctrl_alt(egui::Key::L)), false)
            .expect("free");
        keymap
            .set(sum, Some(Chord::ctrl_shift(egui::Key::K)), false)
            .expect("free");
        keymap
            .set(index_of("file.print"), None, false)
            .expect("free");
        keymap
            .set(index_of("zoom.200"), Some(Chord::ctrl(egui::Key::K)), false)
            .expect("free");
        let text = keymap.to_text();
        let lines: Vec<(usize, &str, &str)> = text
            .lines()
            .enumerate()
            .map(|(number, line)| {
                let (id, value) = line.split_once(" = ").expect("key = value");
                (number + 1, id, value)
            })
            .collect();
        assert_eq!(Keymap::from_overrides(&lines), Ok(keymap));
    }

    #[test]
    fn a_bad_line_is_reported_with_its_number() {
        for (pairs, line, expected) in [
            (vec![(3, "no.such", "Ctrl+K")], 3, "未知的条目 ID"),
            (vec![(2, "zoom.200", "Ctrl+Banana")], 2, "不认识的键"),
            (vec![(5, "zoom.200", "K")], 5, "需要配合 Ctrl 或 Alt"),
            (
                vec![(2, "zoom.200", "Ctrl+K"), (4, "zoom.200", "Ctrl+L")],
                4,
                "第 2 行已经写过",
            ),
            (vec![(7, "edit.copy", "Ctrl+K")], 7, "由平台固定"),
            (vec![(6, "zoom.200", "Ctrl+P")], 6, "同时分配给"),
        ] {
            let (found, message) = Keymap::from_overrides(&pairs).expect_err("rejected");
            assert_eq!(found, line, "{message}");
            assert!(message.contains(expected), "{message}");
        }
    }

    #[test]
    fn a_swap_between_two_entries_is_not_a_conflict() {
        let pairs = [(1, "file.print", "Ctrl+O"), (2, "file.open", "Ctrl+P")];
        let keymap = Keymap::from_overrides(&pairs).expect("a swap is consistent");
        assert_eq!(
            keymap.command_at(egui::Key::O, ctrl()),
            Some(Command::Print)
        );
        assert_eq!(keymap.command_at(egui::Key::P, ctrl()), Some(Command::Open));
    }

    #[test]
    fn an_empty_list_is_the_factory_keymap() {
        assert_eq!(Keymap::from_overrides(&[]), Ok(Keymap::factory()));
    }

    #[test]
    fn menu_hints_come_from_the_current_keys() {
        let mut keymap = Keymap::factory();
        assert_eq!(keymap.labelled("新建", Command::New), "新建 (Ctrl+N)");
        assert_eq!(
            keymap.noted("撤销上一步", Command::Undo),
            "撤销上一步（Ctrl+Z）"
        );
        keymap
            .set(
                index_of("file.new"),
                Some(Chord::ctrl_alt(egui::Key::T)),
                false,
            )
            .expect("free");
        assert_eq!(keymap.labelled("新建", Command::New), "新建 (Ctrl+Alt+T)");
        keymap.set(index_of("file.new"), None, false).expect("free");
        assert_eq!(keymap.labelled("新建", Command::New), "新建");
        assert_eq!(keymap.labelled("另存为", Command::SaveAs), "另存为");
    }

    #[test]
    fn taking_commands_leaves_other_scopes_in_the_input() {
        let ctx = egui::Context::default();
        let keymap = Keymap::factory();
        let events = vec![
            key_event(egui::Key::N, ctrl()),
            key_event(egui::Key::Z, ctrl()),
            key_event(egui::Key::S, ctrl_shift()),
        ];
        let mut window = Vec::new();
        let mut left = 0;
        let output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                window = take_commands(ui.ctx(), &keymap, Scope::Window);
                left = ui.ctx().input(|input| input.events.len());
            },
        );
        output.drop_without_applying_deltas();
        assert_eq!(window, vec![Command::New]);
        assert_eq!(left, 2);
    }

    #[test]
    fn the_page_filters_by_category_and_search() {
        let keymap = Keymap::factory();
        let mut page = Page::default();
        assert_eq!(page.visible(&keymap).len(), entries().len());
        page.category = Some(Category::Zoom);
        assert_eq!(page.visible(&keymap).len(), 4);
        page.category = None;
        page.query = "ctrl+shift+s".to_owned();
        assert_eq!(
            page.visible(&keymap),
            vec![index_of("select.slot")],
            "按键位搜索"
        );
        page.query = "打印".to_owned();
        assert!(page.visible(&keymap).contains(&index_of("file.print")));
        page.query = "≤".to_owned();
        assert!(!page.visible(&keymap).is_empty(), "按字符搜索符号");
        page.query = "没有这个词".to_owned();
        assert!(page.visible(&keymap).is_empty());
    }

    #[test]
    fn the_page_assigns_replaces_and_removes() {
        let mut keymap = Keymap::factory();
        let mut page = Page::default();
        let zoom = index_of("zoom.200");
        page.select(zoom);
        assert!(page.assign(&mut keymap, Chord::ctrl(egui::Key::K)));
        assert_eq!(keymap.chord(zoom), Some(Chord::ctrl(egui::Key::K)));
        assert!(page.assign(&mut keymap, Chord::ctrl(egui::Key::J)), "替换");
        assert_eq!(keymap.chord(zoom), Some(Chord::ctrl(egui::Key::J)));
        assert!(page.remove(&mut keymap));
        assert_eq!(keymap.chord(zoom), None);
        assert!(!page.remove(&mut keymap), "没有键位可移除");
    }

    #[test]
    fn the_page_reports_the_owner_and_lets_the_user_cancel_or_overwrite() {
        let mut keymap = Keymap::factory();
        let mut page = Page::default();
        let zoom = index_of("zoom.200");
        let print = index_of("file.print");
        page.select(zoom);
        assert!(!page.assign(&mut keymap, Chord::ctrl(egui::Key::P)));
        assert_eq!(
            page.conflict,
            Some(Conflict {
                index: zoom,
                chord: Chord::ctrl(egui::Key::P),
                owner: print
            })
        );
        assert!(
            page.message.is_none(),
            "冲突只由冲突行说明，不再重复一条消息"
        );
        page.cancel();
        assert_eq!(page.conflict, None);
        assert_eq!(keymap, Keymap::factory());
        assert!(!page.overwrite(&mut keymap), "取消后没有可覆盖的冲突");
        page.assign(&mut keymap, Chord::ctrl(egui::Key::P));
        assert!(page.overwrite(&mut keymap));
        assert_eq!(keymap.chord(zoom), Some(Chord::ctrl(egui::Key::P)));
        assert_eq!(keymap.chord(print), None);
    }

    #[test]
    fn the_page_restores_one_entry_or_all() {
        let mut keymap = Keymap::factory();
        let mut page = Page::default();
        let zoom = index_of("zoom.200");
        let print = index_of("file.print");
        page.select(zoom);
        assert!(!page.restore_selected(&mut keymap), "没改过就没有可恢复的");
        page.assign(&mut keymap, Chord::ctrl(egui::Key::K));
        keymap.set(print, None, false).expect("free");
        assert!(page.restore_selected(&mut keymap));
        assert_eq!(keymap.chord(zoom), Some(Chord::ctrl(egui::Key::Num2)));
        assert_eq!(keymap.chord(print), None, "只恢复选中的一项");
        assert!(page.restore_all(&mut keymap));
        assert_eq!(keymap, Keymap::factory());
        assert!(!page.restore_all(&mut keymap));
    }

    #[test]
    fn restoring_an_entry_whose_factory_chord_is_taken_asks_before_overwriting() {
        let mut keymap = Keymap::factory();
        let mut page = Page::default();
        let zoom = index_of("zoom.200");
        let clear = index_of("edit.clear");
        keymap.set(zoom, None, false).expect("free");
        keymap
            .set(clear, Some(Chord::ctrl(egui::Key::Num2)), false)
            .expect("free");
        page.select(zoom);
        assert!(!page.restore_selected(&mut keymap));
        assert_eq!(page.conflict.map(|conflict| conflict.owner), Some(clear));
        assert!(page.overwrite(&mut keymap));
        assert_eq!(keymap.chord(zoom), Some(Chord::ctrl(egui::Key::Num2)));
        assert_eq!(keymap.chord(clear), None);
    }

    #[test]
    fn the_page_refuses_to_touch_a_fixed_entry_or_take_its_chord() {
        let mut keymap = Keymap::factory();
        let mut page = Page::default();
        page.select(index_of("edit.copy"));
        assert!(!page.remove(&mut keymap));
        assert!(page.message.as_deref().unwrap().contains("固定"));
        page.select(index_of("edit.clear"));
        assert!(!page.assign(&mut keymap, Chord::ctrl(egui::Key::C)));
        assert!(page.message.as_deref().unwrap().contains("固定"));
        assert_eq!(page.conflict, None);
        assert_eq!(keymap, Keymap::factory());
    }

    #[test]
    fn a_rejected_chord_keeps_the_page_listening() {
        let mut keymap = Keymap::factory();
        let mut page = Page::default();
        page.select(index_of("edit.clear"));
        page.start_capture();
        assert!(!page.assign(&mut keymap, Chord::plain(egui::Key::A)));
        assert!(page.capturing, "键位不合法时继续等下一次按键");
        assert!(page.message.as_deref().unwrap().contains("需要配合"));
    }

    fn press(ctx: &egui::Context, app: &mut App, key: egui::Key, modifiers: egui::Modifiers) {
        crate::test_support::app_frame(ctx, app, vec![key_event(key, modifiers)]);
    }

    #[test]
    fn a_rebound_view_command_answers_the_new_chord_only() {
        let ctx = crate::test_support::headless_context();
        let mut app = crate::test_support::headless_app();
        let zoom = index_of("zoom.200");
        app.settings
            .shortcuts
            .set(zoom, Some(Chord::ctrl(egui::Key::K)), false)
            .expect("free");
        // The editor opens at 200%, the level the new chord jumps to, so start from another
        // level or neither press could show a change.
        app.set_zoom(1.0);
        press(&ctx, &mut app, egui::Key::Num2, ctrl());
        assert_eq!(app.zoom, 1.0, "旧键位不再缩放");
        press(&ctx, &mut app, egui::Key::K, ctrl());
        assert_eq!(app.zoom, 2.0);
    }

    #[test]
    fn a_removed_chord_does_nothing() {
        let ctx = crate::test_support::headless_context();
        let mut app = crate::test_support::headless_app();
        app.settings
            .shortcuts
            .set(index_of("view.ruler"), None, false)
            .expect("free");
        let ruler = egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT);
        press(&ctx, &mut app, egui::Key::R, ruler);
        assert!(app.show_ruler, "移除键位后 Ctrl+Alt+R 不再切换标尺");
    }

    #[test]
    fn a_symbol_and_a_template_chord_insert_into_the_open_equation() {
        let ctx = crate::test_support::headless_context();
        let mut app = crate::test_support::headless_app();
        let le = index_of(&PaletteItem::symbol('\u{2264}').id());
        let fraction = index_of(&PaletteItem::Template(Template::Fraction).id());
        app.settings
            .shortcuts
            .set(le, Some(Chord::ctrl_alt(egui::Key::L)), false)
            .expect("free");
        app.settings
            .shortcuts
            .set(fraction, Some(Chord::ctrl(egui::Key::F)), false)
            .expect("free");
        press(
            &ctx,
            &mut app,
            egui::Key::L,
            egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT),
        );
        assert_eq!(latex(&app.editor), "\\leq ");
        assert!(app.dirty);
        press(&ctx, &mut app, egui::Key::F, ctrl());
        assert!(
            latex(&app.editor).contains("\\frac"),
            "{}",
            latex(&app.editor)
        );
    }

    #[test]
    fn the_equation_keeps_the_keys_while_a_text_field_has_the_keyboard() {
        let ctx = crate::test_support::headless_context();
        let mut app = crate::test_support::headless_app();
        let fraction = index_of(&PaletteItem::Template(Template::Fraction).id());
        app.settings
            .shortcuts
            .set(fraction, Some(Chord::ctrl(egui::Key::F)), false)
            .expect("free");
        ctx.memory_mut(|memory| memory.request_focus(egui::Id::new("probe")));
        press(&ctx, &mut app, egui::Key::F, ctrl());
        assert_eq!(latex(&app.editor), "", "焦点在输入控件上时快捷键不生效");
    }

    #[test]
    fn the_menus_show_the_current_chord() {
        let mut app = crate::test_support::headless_app();
        app.settings
            .shortcuts
            .set(
                index_of("file.new"),
                Some(Chord::ctrl_alt(egui::Key::T)),
                false,
            )
            .expect("free");
        assert_eq!(
            app.settings.shortcuts.labelled("新建", Command::New),
            "新建 (Ctrl+Alt+T)"
        );
    }

    #[test]
    fn a_change_on_the_page_is_saved_and_survives_a_restart() {
        let path = std::env::temp_dir()
            .join("mathtype-rs-shortcut-tests")
            .join("settings.txt");
        let mut app = crate::test_support::headless_app();
        app.settings_path = path.clone();
        let zoom = index_of("zoom.200");
        app.shortcut_page.select(zoom);
        assert!(
            app.shortcut_page
                .assign(&mut app.settings.shortcuts, Chord::ctrl(egui::Key::K))
        );
        app.store_settings();
        let reloaded = crate::settings::Settings::load(&path).expect("the file reads back");
        assert_eq!(reloaded.shortcuts, app.settings.shortcuts);
        assert_eq!(
            reloaded.shortcuts.chord(zoom),
            Some(Chord::ctrl(egui::Key::K))
        );
    }

    #[test]
    fn the_settings_page_draws_with_a_selection_and_a_conflict() {
        let ctx = crate::test_support::headless_context();
        let mut app = crate::test_support::headless_app();
        app.settings_page = Some(crate::SettingsPage::Shortcuts);
        crate::test_support::app_frame(&ctx, &mut app, Vec::new());
        app.shortcut_page.select(index_of("zoom.200"));
        app.shortcut_page
            .assign(&mut app.settings.shortcuts, Chord::ctrl(egui::Key::P));
        assert!(app.shortcut_page.conflict.is_some());
        crate::test_support::app_frame(&ctx, &mut app, Vec::new());
        app.shortcut_page.start_capture();
        crate::test_support::app_frame(&ctx, &mut app, Vec::new());
        assert!(app.shortcut_page.capturing);
    }

    #[test]
    fn capture_takes_the_key_and_the_text_that_came_with_it() {
        let ctx = egui::Context::default();
        let mut found = Capture::Nothing;
        let mut left = 0;
        let output = ctx.run_ui(
            egui::RawInput {
                events: vec![
                    key_event(egui::Key::K, ctrl()),
                    egui::Event::Text("k".to_owned()),
                ],
                ..Default::default()
            },
            |ui| {
                found = take_capture(ui.ctx());
                left = ui.ctx().input(|input| input.events.len());
            },
        );
        output.drop_without_applying_deltas();
        assert_eq!(found, Capture::Chord(Chord::ctrl(egui::Key::K)));
        assert_eq!(left, 0);
    }

    #[test]
    fn escape_cancels_the_capture() {
        let ctx = egui::Context::default();
        let mut found = Capture::Nothing;
        let output = ctx.run_ui(
            egui::RawInput {
                events: vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)],
                ..Default::default()
            },
            |ui| found = take_capture(ui.ctx()),
        );
        output.drop_without_applying_deltas();
        assert_eq!(found, Capture::Cancelled);
    }
}
