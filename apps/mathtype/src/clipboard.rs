//! 剪贴板多格式互通（#12）。
//!
//! 复制一条公式时可以写四种格式：自有 MTEF 字节、HTML（MathML 与 OMML 并存，浏览器
//! 与 Word 各取所需）、LaTeX 纯文本、PNG 位图回退。编辑器按设置只写一种，命令行与桥端点
//! 写四种。粘贴时按优先级降级取用：
//! MTEF、纯文本表格、HTML、纯文本，位图不进入公式树。纯文本是制表符分隔的多行表格时，
//! 粘贴成矩阵而不是一条公式。
//!
//! X11 的剪贴板需要一个存活的属主进程来服务多个 target，`clipboard_owner.py` 就是这个
//! 属主（公式负载只有几 KB，不需要 INCR）。Wayland 应用经合成器桥接读取 X 属主的内容。

#[cfg(not(windows))]
use std::path::PathBuf;
#[cfg(not(windows))]
use std::process::{Command, Stdio};

use mt_core::{Math, Matrix, MatrixKind, Node, Side};

#[cfg(windows)]
mod windows;

/// 一条公式的剪贴板负载，只构造选中的格式。
#[derive(Default)]
pub struct Payload {
    pub latex: Option<String>,
    pub html: Option<String>,
    pub mtef: Option<Vec<u8>>,
    pub png: Option<Vec<u8>>,
}

/// 构造一条公式在 `formats` 里选中的格式。首选项随 MTEF 与位图写出，两侧同一张字号表。
pub fn payload(
    math: &mt_core::Math,
    preferences: &mt_mtef::Preferences,
    formats: super::settings::ClipboardTargets,
) -> Result<Payload, String> {
    let latex = formats.latex.then(|| mt_tex::to_latex(math).into_value());
    let html = formats.html.then(|| {
        let mathml = mt_mathml::write(math).into_value();
        let omml = mt_omml::write(math).into_value();
        html_fragment(&mathml, &omml)
    });
    let mtef = formats
        .mtef
        .then(|| mt_mtef::write_with_preferences(math, preferences).into_value());
    let png = if formats.png {
        let style = mt_style_preset::layout_style_from_sizes(preferences);
        Some(super::write_math_with_style(
            math,
            super::Format::Png,
            &style,
            3.0,
            [0, 0, 0, 255],
        )?)
    } else {
        None
    };
    Ok(Payload {
        latex,
        html,
        mtef,
        png,
    })
}

/// 把 MathML 与 OMML 装进一份 HTML：浏览器渲染 MathML、忽略未知标签，Word 认
/// OMML、忽略 MathML，两边都能取到可用的形态。写出器给的 MathML 带 `m:` 前缀
/// （XML 合法），但浏览器按 HTML 解析剪贴板内容，只认无前缀的 `math` 标签，这里
/// 转成默认命名空间形态。
fn html_fragment(mathml: &str, omml: &str) -> String {
    const MATHML_NS: &str = "http://www.w3.org/1998/Math/MathML";
    let mathml = mathml.replace(
        &format!("xmlns:m=\"{MATHML_NS}\""),
        &format!("xmlns=\"{MATHML_NS}\""),
    );
    let mathml = mathml.replace("<m:", "<").replace("</m:", "</");
    format!("<html><body><!--StartFragment-->{mathml}{omml}<!--EndFragment--></body></html>")
}

/// 取剪贴板属主脚本（随二进制部署）并写到临时目录，返回其路径。
#[cfg(not(windows))]
fn stage_owner_script() -> Result<PathBuf, String> {
    let path = std::env::temp_dir().join(format!(
        "mathtype-clipboard-owner-{}.py",
        std::process::id()
    ));
    std::fs::write(&path, include_str!("clipboard_owner.py"))
        .map_err(|error| format!("写入剪贴板属主脚本失败：{error}"))?;
    Ok(path)
}

/// 把一条公式按选中的格式写入系统剪贴板。
#[cfg(windows)]
pub fn copy(
    math: &mt_core::Math,
    preferences: &mt_mtef::Preferences,
    formats: super::settings::ClipboardTargets,
) -> Result<(), String> {
    let payload = payload(math, preferences, formats)?;
    windows::copy(&payload)
}

/// 把一条公式按选中的格式写入系统剪贴板。属主进程接管剪贴板直到有程序替换它。
#[cfg(not(windows))]
pub fn copy(
    math: &mt_core::Math,
    preferences: &mt_mtef::Preferences,
    formats: super::settings::ClipboardTargets,
) -> Result<(), String> {
    let payload = payload(math, preferences, formats)?;
    let script = stage_owner_script()?;
    let mut files = Vec::new();
    for (name, bytes) in [
        ("application/x-mathtype-mtef", payload.mtef.as_deref()),
        ("text/html", payload.html.as_deref().map(str::as_bytes)),
        ("text/plain", payload.latex.as_deref().map(str::as_bytes)),
        ("image/png", payload.png.as_deref()),
    ] {
        let Some(bytes) = bytes else {
            continue;
        };
        let safe_name = name.replace('/', "_");
        let path = std::env::temp_dir().join(format!(
            "mathtype-clip-{safe_name}-{}.bin",
            std::process::id()
        ));
        std::fs::write(&path, bytes).map_err(|error| format!("写入负载失败：{error}"))?;
        files.push((name.to_owned(), path));
    }
    if files.is_empty() {
        return Err("没有选中的剪贴板格式".to_owned());
    }
    let mut arguments = vec![script.into_os_string()];
    for (name, path) in &files {
        arguments.push("--target".into());
        arguments.push(name.into());
        arguments.push("--file".into());
        arguments.push(path.into());
    }
    run_owner("python3", &arguments)
}

/// Start the clipboard owner and report a run that died before it could serve anything.
///
/// The owner has to stay alive serving the formats until another program takes the clipboard, so
/// a process that has already exited never put the payload anywhere. Saying the copy succeeded
/// would leave the caller pasting an empty clipboard, and a cut would delete the selection with
/// nothing to put back.
#[cfg(not(windows))]
fn run_owner(program: &str, arguments: &[std::ffi::OsString]) -> Result<(), String> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some(display) = std::env::var_os("DISPLAY") {
        command.env("DISPLAY", display);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("启动剪贴板属主失败：{error}"))?;
    // Watch the interpreter for a moment after it starts. One that exits here never carried the
    // payload anywhere, and the caller has to hear that rather than be told the copy succeeded.
    // The wait is short because copying happens on the interface thread.
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(100);
    loop {
        match child.try_wait() {
            Ok(None) if std::time::Instant::now() >= deadline => return Ok(()),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(5)),
            Ok(Some(status)) => {
                let mut detail = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut stderr, &mut detail);
                }
                let detail = detail.trim();
                let mut message = if detail.is_empty() {
                    format!("剪贴板属主启动后退出（{status}）")
                } else {
                    format!("剪贴板属主启动后退出（{status}）：{detail}")
                };
                if detail.contains("No module named") {
                    message.push_str("\n复制与粘贴要用到 python3 的 xlib 模块与 xclip 命令");
                }
                return Err(message);
            }
            Err(error) => return Err(format!("读取剪贴板属主状态失败：{error}")),
        }
    }
}

/// 粘贴得到的内容：整条公式，或要在光标处插入的表格。
pub enum Paste {
    Equation(Math),
    Table(Vec<Vec<Node>>),
}

impl Paste {
    /// 全部内容作为一条公式，供替换整条公式的调用方使用。
    pub fn into_math(self) -> Math {
        match self {
            Paste::Equation(math) => math,
            Paste::Table(rows) => {
                let row_count = rows.len();
                let column_count = rows.iter().map(Vec::len).max().unwrap_or(0);
                Math::new(Node::Matrix(Box::new(Matrix {
                    line_spacings: vec![None; row_count],
                    row_lines: vec![mt_core::LineStyle::None; row_count + 1],
                    col_lines: vec![mt_core::LineStyle::None; column_count + 1],
                    rows,
                    delims: None,
                    kind: MatrixKind::Matrix,
                    align: Side::Center,
                    columns: Vec::new(),
                    stack_align: mt_core::VerticalAlign::Center,
                    cell_align: mt_core::VerticalAlign::Center,
                })))
            }
        }
    }
}

/// 读取系统剪贴板并解析，按 MTEF、纯文本表格、HTML、纯文本的顺序降级。
/// `image/png` 等位图格式无法还原成树，返回带说明的错误。
#[cfg(not(windows))]
pub fn paste() -> Result<Paste, String> {
    let targets = clipboard_targets()?;
    let offers = |name: &str| targets.iter().any(|offered| offered == name);
    if offers("application/x-mathtype-mtef") {
        let data = clipboard_read("application/x-mathtype-mtef")?;
        if let Some(paste) = parse_clipboard("application/x-mathtype-mtef", &data) {
            return Ok(paste);
        }
    }
    // 表格文本先于 HTML 尝试：Word 与 Excel 的 HTML 剪贴板把单元格拼成一串文本，丢掉行列。
    let plain = offers("text/plain")
        .then(|| clipboard_read("text/plain").ok())
        .flatten();
    if let Some(data) = &plain {
        if let Some(rows) = parse_table(&String::from_utf8_lossy(data)) {
            return Ok(Paste::Table(rows));
        }
    }
    if offers("text/html") {
        let data = clipboard_read("text/html")?;
        if let Some(paste) = parse_clipboard("text/html", &data) {
            return Ok(paste);
        }
    }
    if let Some(data) = &plain {
        if let Some(paste) = parse_clipboard("text/plain", data) {
            return Ok(paste);
        }
    }
    if targets.iter().any(|offered| offered.starts_with("image/")) {
        return Err("剪贴板里是图片，无法还原成可编辑公式".to_owned());
    }
    Err("剪贴板里没有可识别的公式格式".to_owned())
}

/// 把一种 target 的字节解析成粘贴内容，解析不了返回 None。
fn parse_clipboard(target: &str, data: &[u8]) -> Option<Paste> {
    match target {
        "application/x-mathtype-mtef" => mt_mtef::read(data)
            .ok()
            .map(|parsed| Paste::Equation(parsed.math)),
        "text/html" => parse_text(&strip_html(&String::from_utf8_lossy(data))).map(Paste::Equation),
        "text/plain" => parse_plain(&String::from_utf8_lossy(data)),
        _ => None,
    }
}

/// 纯文本的粘贴内容：先看是否为表格，再按公式解析。
fn parse_plain(text: &str) -> Option<Paste> {
    if let Some(rows) = parse_table(text) {
        return Some(Paste::Table(rows));
    }
    parse_text(&strip_html(text)).map(Paste::Equation)
}

/// 把纯文本解析成一条公式，解析不了返回 None。
fn parse_text(text: &str) -> Option<Math> {
    if text.trim().is_empty() {
        return None;
    }
    let format = super::detect_format(text);
    super::read_math(text.as_bytes(), format).ok()
}

/// 把制表符分隔的多行文本切成二维矩阵，不是表格时返回 None。
///
/// 判定门槛：至少两行，每行至少两格，各行列数一致。首尾的整行空白不参与判断。
fn parse_table(text: &str) -> Option<Vec<Vec<Node>>> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = normalized.split('\n').collect();
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    if lines.len() < 2 {
        return None;
    }
    let rows: Vec<Vec<&str>> = lines
        .iter()
        .map(|line| line.split('\t').collect())
        .collect();
    let columns = rows[0].len();
    if columns < 2 || rows.iter().any(|row| row.len() != columns) {
        return None;
    }
    Some(
        rows.iter()
            .map(|row| row.iter().map(|cell| parse_cell(cell)).collect())
            .collect(),
    )
}

/// 单元格文本先按公式解析，解析不了时按字面字符键入。
fn parse_cell(cell: &str) -> Node {
    let text = cell.trim();
    if text.is_empty() {
        return Node::empty();
    }
    let format = super::detect_format(text);
    match super::read_math(text.as_bytes(), format) {
        Ok(math) if math.body.is_row() => math.body,
        Ok(math) => Node::row([math.body]),
        Err(_) => Node::row(
            text.chars()
                .filter_map(|ch| mt_edit::classify(ch, mt_core::Font::Italic)),
        ),
    }
}

/// 读取系统剪贴板并解析，按 MTEF、纯文本表格、HTML、纯文本的顺序降级。
#[cfg(windows)]
pub fn paste() -> Result<Paste, String> {
    windows::paste()
}

/// The preferences the formula on the clipboard declares, for a formatting run to use as its
/// baseline.
///
/// Only the MTEF format carries a preference table. HTML, LaTeX and pictures have no sizes or
/// styles to take, and a stream that declares no preferences is refused rather than guessed.
pub fn preferences() -> Result<mt_mtef::Preferences, String> {
    #[cfg(windows)]
    {
        windows::preferences()
    }
    #[cfg(not(windows))]
    {
        x11_preferences()
    }
}

/// The preferences one MTEF stream declares.
fn declared_preferences(data: &[u8]) -> Result<mt_mtef::Preferences, String> {
    let parsed = mt_mtef::read(data).map_err(|error| format!("剪贴板公式读取失败：{error}"))?;
    crate::declared_preferences(parsed)
        .ok_or_else(|| "剪贴板公式没有声明字号、样式、间距".to_owned())
}

/// The preferences from the MTEF target on the X11 clipboard.
#[cfg(not(windows))]
fn x11_preferences() -> Result<mt_mtef::Preferences, String> {
    let targets = clipboard_targets()?;
    if !targets
        .iter()
        .any(|target| target == "application/x-mathtype-mtef")
    {
        return Err("剪贴板里没有带公式偏好的 MTEF 公式".to_owned());
    }
    let data = clipboard_read("application/x-mathtype-mtef")?;
    declared_preferences(&data)
}

/// 取出 HTML 中的 MathML 部分（detect 只认纯文本形态，HTML 里先剥离标签外的说明）。
fn strip_html(html: &str) -> String {
    if !html.contains('<') {
        return html.to_owned();
    }
    // MathML 文档形态是可解析输入；HTML 包装里直接找 <math 起始的片段。
    if let Some(at) = html.find("<math") {
        let end = html[at..]
            .find("</math>")
            .map(|index| at + index + "</math>".len())
            .unwrap_or(html.len());
        return html[at..end].to_owned();
    }
    // 没有 MathML：取纯文本内容交给 detect_format（LaTeX 等）。
    let mut text = String::new();
    let mut inside = false;
    for ch in html.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => text.push(ch),
            _ => {}
        }
    }
    text
}

/// 列出剪贴板当前提供的 target。
#[cfg(not(windows))]
fn clipboard_targets() -> Result<Vec<String>, String> {
    let output = Command::new("xclip")
        .args(["-selection", "clipboard", "-t", "TARGETS", "-o"])
        .output()
        .map_err(|error| format!("读取剪贴板清单失败：{error}"))?;
    if !output.status.success() {
        return Err("剪贴板不可用（xclip 读取失败）".to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && *line != "TARGETS")
        .map(str::to_owned)
        .collect())
}

/// 读取剪贴板中一个 target 的字节。
#[cfg(not(windows))]
fn clipboard_read(target: &str) -> Result<Vec<u8>, String> {
    let output = Command::new("xclip")
        .args(["-selection", "clipboard", "-t", target, "-o"])
        .output()
        .map_err(|error| format!("读取剪贴板 {target} 失败：{error}"))?;
    if !output.status.success() || output.stdout.is_empty() {
        return Err(format!("剪贴板 {target} 没有内容"));
    }
    Ok(output.stdout)
}

/// Wrap an HTML fragment in the `HTML Format` header Windows applications expect.
#[cfg(any(windows, test))]
fn cf_html(fragment: &str) -> String {
    let blank = header(0, 0, 0, 0);
    let start_html = blank.len();
    let end_html = start_html + fragment.len();
    let start_fragment = start_html
        + fragment
            .find("<!--StartFragment-->")
            .map_or(0, |at| at + 20);
    let end_fragment = start_html
        + fragment
            .find("<!--EndFragment-->")
            .unwrap_or(fragment.len());
    format!(
        "{}{fragment}",
        header(start_html, end_html, start_fragment, end_fragment)
    )
}

/// The `HTML Format` header, with the offsets written as ten decimal digits.
#[cfg(any(windows, test))]
fn header(
    start_html: usize,
    end_html: usize,
    start_fragment: usize,
    end_fragment: usize,
) -> String {
    format!(
        "Version:1.0\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\n\
         StartFragment:{start_fragment:010}\r\nEndFragment:{end_fragment:010}\r\n"
    )
}

/// The fragment inside a `HTML Format` block, falling back to the first tag.
#[cfg(any(windows, test))]
fn cf_html_fragment(bytes: &[u8]) -> &[u8] {
    let text = std::str::from_utf8(bytes).ok();
    if let Some(text) = text {
        if let (Some(start), Some(end)) = (
            header_offset(text, "StartFragment:"),
            header_offset(text, "EndFragment:"),
        ) {
            if start < end && end <= bytes.len() {
                return &bytes[start..end];
            }
        }
    }
    match bytes.iter().position(|byte| *byte == b'<') {
        Some(at) => &bytes[at..],
        None => bytes,
    }
}

/// One decimal offset from an `HTML Format` header.
#[cfg(any(windows, test))]
fn header_offset(text: &str, key: &str) -> Option<usize> {
    let at = text.find(key)? + key.len();
    let digits = text[at..].trim_start();
    let end = digits.find(|ch: char| !ch.is_ascii_digit())?;
    digits[..end].parse().ok()
}

/// UTF-16 text with its terminating NUL, as `CF_UNICODETEXT` expects.
#[cfg(any(windows, test))]
fn utf16_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// The text of a `CF_UNICODETEXT` block.
#[cfg(any(windows, test))]
fn utf16_text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell_latex(cell: &mt_core::Node) -> String {
        mt_tex::to_latex(&mt_core::Math::new(cell.clone())).into_value()
    }

    #[cfg(not(windows))]
    #[test]
    fn an_owner_that_exits_reports_the_copy_as_failed() {
        // `false` starts and exits at once, the way the owner does when the interpreter is
        // missing a module.
        let error = run_owner("false", &[]).expect_err("an owner that exited carried nothing");
        assert!(error.contains("启动后退出"), "{error}");
        assert!(
            error.contains("退出码") || error.contains("exit status"),
            "{error}"
        );
    }

    #[test]
    fn a_two_by_two_tab_separated_text_is_a_table() {
        let rows = parse_table("a\tb\nc\td").expect("a 2x2 table");
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows.iter().map(Vec::len).collect::<Vec<_>>(),
            [2, 2],
            "every row keeps both columns"
        );
        assert_eq!(cell_latex(&rows[0][0]), "a");
        assert_eq!(cell_latex(&rows[0][1]), "b");
        assert_eq!(cell_latex(&rows[1][0]), "c");
        assert_eq!(cell_latex(&rows[1][1]), "d");
    }

    #[test]
    fn a_trailing_newline_and_trailing_tab_are_ignored() {
        let rows = parse_table("a\tb\t\r\nc\td\t\r\n").expect("a 2x3 table");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].len(), 3);
        assert!(rows[0][2].is_empty_slot(), "the empty trailing cell stays");
    }

    #[test]
    fn an_empty_cell_is_an_empty_slot() {
        let rows = parse_table("a\t\nc\td").expect("a 2x2 table");
        assert!(rows[0][1].is_empty_slot());
        assert_eq!(cell_latex(&rows[1][1]), "d");
    }

    #[test]
    fn a_single_row_is_not_a_table() {
        assert!(parse_table("a\tb").is_none());
    }

    #[test]
    fn a_single_column_is_not_a_table() {
        assert!(parse_table("a\nb").is_none());
    }

    #[test]
    fn ragged_rows_are_not_a_table() {
        assert!(parse_table("a\tb\nc").is_none());
        assert!(parse_table("a\tb\nc\td\te").is_none());
    }

    #[test]
    fn cell_text_that_is_not_latex_falls_back_to_literal_characters() {
        let rows = parse_table("a{b\tc\nx\ty").expect("a 2x2 table");
        let mt_core::Node::Row(chars) = &rows[0][0] else {
            panic!("expected a row, got {:?}", rows[0][0])
        };
        let text: String = chars
            .iter()
            .map(|node| match node {
                mt_core::Node::Char(ch) => ch.ch,
                other => panic!("expected characters, got {other:?}"),
            })
            .collect();
        assert_eq!(text, "a{b");
    }

    #[test]
    fn plain_text_that_is_a_table_becomes_a_table() {
        let rows = match parse_plain("1\t2\n3\t4") {
            Some(Paste::Table(rows)) => rows,
            _ => panic!("expected a table"),
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].len(), 2);
    }

    #[test]
    fn plain_text_that_is_not_a_table_parses_as_an_equation() {
        match parse_plain("\\frac{1}{2}") {
            Some(Paste::Equation(math)) => {
                assert!(mt_tex::to_latex(&math).value.contains("\\frac"));
            }
            _ => panic!("expected an equation"),
        }
    }

    #[test]
    fn a_table_pasted_as_one_equation_has_a_matrix_body() {
        let math = Paste::Table(parse_table("a\tb\nc\td").expect("a 2x2 table")).into_math();
        let latex = mt_tex::to_latex(&math).value;
        assert!(
            latex.contains("\\begin{matrix}"),
            "the command line prints a matrix: {latex}"
        );
        let mt_core::Node::Matrix(matrix) = math.body else {
            panic!("expected a matrix body, got {:?}", math.body)
        };
        assert_eq!(matrix.row_count(), 2);
        assert_eq!(matrix.col_count(), 2);
    }

    #[test]
    fn unicode_text_round_trips_without_its_terminator() {
        let bytes = utf16_bytes("x^2");
        assert_eq!(utf16_text(&bytes), "x^2");
        assert_eq!(utf16_text(&bytes[..2]), "x");
    }

    #[test]
    fn an_html_format_block_yields_the_fragment_between_its_offsets() {
        let fragment = "<!--StartFragment--><math></math><!--EndFragment-->";
        let block = cf_html(fragment);
        assert!(block.starts_with("Version:1.0\r\n"));
        assert_eq!(cf_html_fragment(block.as_bytes()), b"<math></math>");
    }

    #[test]
    fn a_degenerate_html_range_falls_back_to_the_first_tag() {
        let block = b"StartFragment:0000000005\r\nEndFragment:0000000005\r\n<html></html>";
        assert_eq!(cf_html_fragment(block), b"<html></html>");
    }

    #[test]
    fn an_html_format_block_without_offsets_falls_back_to_the_first_tag() {
        let block = b"Version:1.0\r\nStartHTML:0000000000\r\n\r\n<html></html>";
        assert_eq!(cf_html_fragment(block), b"<html></html>");
    }

    #[test]
    fn declared_preferences_rejects_an_empty_stream() {
        assert!(declared_preferences(&[]).is_err());
    }

    #[test]
    fn declared_preferences_reads_the_table_from_an_mtef_stream() {
        let math = mt_tex::parse("x^2").expect("the test equation parses");
        let preset = mt_style_preset::builtins()
            .iter()
            .find(|preset| preset.name == "紧凑")
            .expect("the compact preset");
        let preferences = mt_style_preset::to_preferences(preset);
        let stream = mt_mtef::write_with_preferences(&math, &preferences).value;
        assert_eq!(declared_preferences(&stream), Ok(preferences));
    }
}
