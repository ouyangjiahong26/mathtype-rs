//! End to end: a small LaTeX draft through `mathtype docx` becomes a docx whose formulas are
//! MathType objects with visible previews. pandoc is a runtime dependency, so the tests that
//! need it skip when it is not on PATH.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

use mt_docx::{Document, EquationKind};

/// Whether pandoc can be run from the test process.
fn pandoc_available() -> bool {
    Command::new("pandoc")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

/// A temporary thesis source: a main file, one included section, and a bibliography.
struct Fixture {
    directory: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("mathtype-docx-e2e-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(directory.join("sections")).expect("a temporary project");
        std::fs::write(
            directory.join("main.tex"),
            "\\documentclass{article}\n\
             \\begin{document}\n\
             \\begin{titlepage}封面\\end{titlepage}\n\
             \\tableofcontents\n\
             \\section{引言}\n\
             行内公式 $a^2+b^2=c^2$，引用 \\cite{doe2020}。\n\
             \\[\n\\int_0^1 x^2\\,dx = \\frac{1}{3}\n\\]\n\
             \\input{sections/body}\n\
             \\end{document}\n",
        )
        .expect("a main file");
        std::fs::write(
            directory.join("sections/body.tex"),
            "\\subsection{方法}\n\\diffmark{新}段落，公式 $\\alpha+\\beta$。\n",
        )
        .expect("an included section");
        std::fs::write(
            directory.join("refs.bib"),
            "@article{doe2020, author={Doe, Jane}, title={A title}, year={2020}, \
             journal={A journal}}\n",
        )
        .expect("a bibliography");
        Self { directory }
    }

    fn main(&self) -> PathBuf {
        self.directory.join("main.tex")
    }

    fn output(&self) -> PathBuf {
        self.directory.join("out.docx")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// The attributes of every `v:shape`: whether it is an OLE shape, its point size, and the
/// relationship of the picture inside it.
struct PreviewShape {
    ole: bool,
    width_pt: f64,
    height_pt: f64,
    image_rel: String,
}

/// The preview shapes of the main part, in document order.
fn preview_shapes(xml: &str) -> Vec<PreviewShape> {
    let mut shapes = Vec::new();
    let mut from = 0;
    while let Some(relative) = xml[from..].find("<v:shape ") {
        let start = from + relative;
        let end = xml[start..]
            .find("</v:shape>")
            .map(|close| start + close)
            .expect("a closed preview shape");
        let shape = &xml[start..end];
        let style = attribute(shape, "style").expect("a style");
        let (width_pt, height_pt) = point_size(&style).expect("a point size");
        shapes.push(PreviewShape {
            ole: shape.contains("o:ole=\"\""),
            width_pt,
            height_pt,
            image_rel: attribute(shape, "r:id").expect("an image relationship"),
        });
        from = end;
    }
    shapes
}

/// The value of `name="..."` in the first tag of `markup`.
fn attribute(markup: &str, name: &str) -> Option<String> {
    let opener = format!("{name}=\"");
    let at = markup.find(&opener)? + opener.len();
    let rest = &markup[at..];
    Some(rest[..rest.find('"')?].to_owned())
}

/// The width and height a VML style spells as `width:33.4pt;height:18.0pt`.
fn point_size(style: &str) -> Option<(f64, f64)> {
    let width = style.strip_prefix("width:")?;
    let (width, rest) = width.split_once("pt;height:")?;
    let height = rest.strip_suffix("pt")?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

/// The pixel size of a PNG, from its IHDR.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.get(..8)? != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    Some((width, height))
}

/// The equation stream of an embedded object, its size word checking out.
fn equation_stream(ole: &[u8]) -> Vec<u8> {
    let mut compound = cfb::CompoundFile::open(Cursor::new(ole.to_vec())).expect("a compound file");
    let mut names: Vec<String> = compound
        .walk()
        .filter(|entry| entry.is_stream())
        .map(|entry| entry.name().to_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "\u{1}CompObj",
            "\u{1}Ole",
            "\u{3}ObjInfo",
            "Equation Native"
        ],
        "MathType writes the bookkeeping streams beside the equation"
    );
    assert_eq!(
        compound
            .entry("/")
            .expect("a root storage")
            .clsid()
            .to_string()
            .to_uppercase(),
        "0002CE03-0000-0000-C000-000000000046",
        "the root storage carries MathType's class"
    );
    let mut comp_obj = Vec::new();
    std::io::Read::read_to_end(
        &mut compound
            .open_stream(Path::new("\u{1}CompObj"))
            .expect("a CompObj stream"),
        &mut comp_obj,
    )
    .expect("readable");
    assert!(
        comp_obj
            .windows(b"Equation.DSMT4".len())
            .any(|window| window == b"Equation.DSMT4"),
        "the ProgID names MathType's server"
    );
    let stream = mt_mtef::read_from_ole(ole)
        .expect("a readable object")
        .expect("an equation stream");
    let declared = u32::from_le_bytes(stream[8..12].try_into().expect("a length word"));
    assert_eq!(
        declared as usize,
        stream.len() - 28,
        "cbObject is the equation data length"
    );
    stream
}

#[test]
fn a_latex_source_becomes_a_docx_of_mathtype_objects() {
    if !pandoc_available() {
        eprintln!("未安装 pandoc，跳过端到端测试");
        return;
    }
    let fixture = Fixture::new("objects");
    let result = Command::new(env!("CARGO_BIN_EXE_mathtype"))
        .arg("docx")
        .arg(fixture.main())
        .arg("-o")
        .arg(fixture.output())
        .arg("--bibliography")
        .arg(fixture.directory.join("refs.bib"))
        .output()
        .expect("the command runs");
    assert!(
        result.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );

    let bytes = std::fs::read(fixture.output()).expect("the written document");
    let document = Document::open(&bytes).expect("a readable document");
    let xml = document.document_xml().to_owned();
    assert!(!xml.contains("m:oMath"), "no Office Math is left: {xml}");

    let equations = document.equations();
    assert!(
        equations.len() >= 3,
        "the inline, display and included formulas all become objects: {}",
        equations.len()
    );
    assert_eq!(
        xml.matches("<w:object").count(),
        equations.len(),
        "one object per formula"
    );
    assert_eq!(
        xml.matches("<v:shapetype").count(),
        1,
        "the shape type is defined once"
    );

    for equation in &equations {
        let EquationKind::Ole { prog_id, part } = &equation.kind else {
            panic!("a formula stayed Office Math");
        };
        assert_eq!(prog_id.as_deref(), Some("Equation.DSMT4"));
        let part = part.as_deref().expect("the object's data part");
        let ole = document
            .part(part)
            .expect("the object part")
            .expect("readable");
        equation_stream(&ole);
    }

    let shapes = preview_shapes(&xml);
    assert_eq!(shapes.len(), equations.len(), "every object has a preview");
    for shape in shapes {
        assert!(shape.ole, "the preview is an OLE shape");
        let part = document
            .relationship_part(&shape.image_rel)
            .expect("the preview relationship resolves");
        let png = document
            .part(&part)
            .expect("the media part")
            .expect("readable");
        let (width_px, height_px) = png_size(&png).expect("a PNG preview");
        assert!(
            (shape.width_pt - width_px as f64 * 72.0 / 600.0).abs() < 0.1,
            "the shape width is the picture's at 600 dpi: {} pt for {width_px} px",
            shape.width_pt
        );
        assert!(
            (shape.height_pt - height_px as f64 * 72.0 / 600.0).abs() < 0.1,
            "the shape height is the picture's at 600 dpi: {} pt for {height_px} px",
            shape.height_pt
        );
    }

    let text: String = document
        .blocks()
        .iter()
        .filter_map(|block| match block {
            mt_docx::Block::Paragraph(paragraph) => Some(paragraph.text()),
            mt_docx::Block::Table(_) => None,
        })
        .collect();
    assert!(text.contains("引言"), "the main body survives: {text}");
    assert!(
        text.contains("方法"),
        "the included section survives: {text}"
    );
    assert!(text.contains("Doe"), "the citation is resolved: {text}");
    assert!(!text.contains("封面"), "the cover is dropped: {text}");
}

#[test]
fn a_draft_without_formulas_still_gets_a_docx() {
    if !pandoc_available() {
        eprintln!("未安装 pandoc，跳过端到端测试");
        return;
    }
    let directory =
        std::env::temp_dir().join(format!("mathtype-docx-e2e-plain-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a temporary project");
    std::fs::write(
        directory.join("main.tex"),
        "\\begin{document}\n只有文字。\n\\end{document}\n",
    )
    .expect("a main file");
    let output = directory.join("out.docx");
    let result = Command::new(env!("CARGO_BIN_EXE_mathtype"))
        .arg("docx")
        .arg(directory.join("main.tex"))
        .arg("-o")
        .arg(&output)
        .output()
        .expect("the command runs");
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        String::from_utf8_lossy(&result.stdout).contains("没有公式"),
        "the run says the formula stage was skipped"
    );
    let bytes = std::fs::read(&output).expect("the written document");
    let document = Document::open(&bytes).expect("a readable document");
    assert!(!document.document_xml().contains("<w:object"));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_missing_pandoc_fails_and_names_it() {
    let fixture = Fixture::new("missing-pandoc");
    let result = Command::new(env!("CARGO_BIN_EXE_mathtype"))
        .arg("docx")
        .arg(fixture.main())
        .arg("-o")
        .arg(fixture.output())
        .arg("--pandoc")
        .arg(fixture.directory.join("no-such-pandoc"))
        .output()
        .expect("the command runs");
    assert!(!result.status.success(), "the run fails");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("pandoc"),
        "the message names pandoc: {stderr}"
    );
    assert!(
        !fixture.output().exists(),
        "no document is written on failure"
    );
}
