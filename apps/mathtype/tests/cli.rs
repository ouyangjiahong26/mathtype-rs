//! The command line's own surface: the name it reports, the version it prints, and the usage line.

mod common;

use common::editor;

#[test]
fn version_prints_the_binary_name_and_package_version() {
    let output = editor()
        .arg("--version")
        .output()
        .expect("run the command line");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("mathtype-rs {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_names_the_command_by_the_new_name() {
    let output = editor()
        .arg("--help")
        .output()
        .expect("run the command line");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let first = stdout.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("mathtype-rs [options]"),
        "usage line: {first}"
    );
}

/// The Greek sheet: one picture per letter the panels offer, plus the notes a reviewer reads it
/// with. The letter count is the panels' own: the lower-case and upper-case grids together.
#[test]
fn palette_sheet_writes_one_picture_per_greek_letter() {
    let dir = std::env::temp_dir().join(format!("mathtype-palette-sheet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the sheet directory");
    // Pictures a previous run wrote, with no panel entry behind them any more.
    let stale = dir.join("U+FFFF.png");
    std::fs::write(&stale, b"stale").expect("write the stale picture");
    let stale_template = dir.join("T-99-999.png");
    std::fs::write(&stale_template, b"stale").expect("write the stale template picture");
    let output = editor()
        .arg("palette-sheet")
        .arg(&dir)
        .output()
        .expect("run the command line");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let all: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("read the sheet directory")
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "png"))
        .collect();
    let mut pictures: Vec<std::path::PathBuf> = all
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("U+"))
        })
        .cloned()
        .collect();
    assert_eq!(pictures.len(), 52, "one picture per Greek letter");
    let templates: Vec<&std::path::PathBuf> = all
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("T-"))
        })
        .collect();
    // 34 fences, 9 fractions, 15 scripts, 5 sums, 26 integrals, 20 bars, 27 labeled arrows,
    // 20 products and set operators and 12 matrix entries.
    assert_eq!(templates.len(), 168, "one picture per template entry");
    pictures.sort();
    assert!(
        pictures[0].ends_with("U+0391.png"),
        "the sheet starts at capital alpha"
    );
    assert!(
        pictures.last().unwrap().ends_with("U+03D6.png"),
        "the sheet ends at the varpi"
    );
    for picture in &pictures {
        let bytes = std::fs::read(picture).expect("read a picture");
        assert_eq!(
            &bytes[..8],
            b"\x89PNG\r\n\x1a\n",
            "{} is not a PNG",
            picture.display()
        );
    }
    assert!(
        dir.join("README.txt").is_file(),
        "the sheet explains itself"
    );
    assert!(
        dir.join("font-report.txt").is_file(),
        "the sheet names the faces it drew with"
    );
    let listing = std::fs::read_to_string(dir.join("templates.txt")).expect("read the listing");
    assert_eq!(
        listing.lines().count(),
        169,
        "the listing has a row per template entry"
    );
    assert!(
        !stale.exists(),
        "a picture the panels no longer offer is gone"
    );
    assert!(
        !stale_template.exists(),
        "a template picture the panels no longer offer is gone"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn palette_sheet_without_a_directory_prints_its_usage() {
    let output = editor()
        .arg("palette-sheet")
        .output()
        .expect("run the command line");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("usage: mathtype-rs palette-sheet"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The spacing sheet: one picture per built-in preset and the table of values each one used.
#[test]
fn spacing_sheet_writes_the_four_presets_and_the_table() {
    let dir = std::env::temp_dir().join(format!("mathtype-spacing-sheet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the sheet directory");
    // A picture and a table a previous run wrote, with no preset behind them any more.
    let stale = dir.join("spacing-stale.png");
    std::fs::write(&stale, b"stale").expect("write the stale picture");
    let stale_table = dir.join("spacing-sheet.txt");
    std::fs::write(&stale_table, b"stale").expect("write the stale table");
    let output = editor()
        .arg("spacing-sheet")
        .arg(&dir)
        .output()
        .expect("run the command line");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut pictures: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("read the sheet directory")
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("spacing-") && name.ends_with(".png"))
        })
        .collect();
    assert_eq!(pictures.len(), 4, "one picture per built-in preset");
    pictures.sort();
    let names: Vec<&str> = pictures
        .iter()
        .map(|path| path.file_name().and_then(|name| name.to_str()).unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "spacing-classic.png",
            "spacing-compact.png",
            "spacing-default.png",
            "spacing-large-print.png",
        ]
    );
    for picture in &pictures {
        let bytes = std::fs::read(picture).expect("read a picture");
        assert_eq!(
            &bytes[..8],
            b"\x89PNG\r\n\x1a\n",
            "{} is not a PNG",
            picture.display()
        );
    }
    let table = std::fs::read_to_string(dir.join("spacing-sheet.txt")).expect("read the table");
    let rows: Vec<&str> = table
        .lines()
        .skip_while(|line| !line.starts_with("预设\t"))
        .collect();
    assert_eq!(rows.len(), 5, "a header and one row per preset");
    for row in &rows {
        assert_eq!(row.split('\t').count(), 37, "one column per spacing key");
    }
    for (row, preset) in rows
        .iter()
        .skip(1)
        .zip(["default", "classic", "compact", "large-print"])
    {
        assert_eq!(row.split('\t').next(), Some(preset));
    }
    assert!(
        dir.join("README.txt").is_file(),
        "the sheet explains itself"
    );
    assert!(
        dir.join("font-report.txt").is_file(),
        "the sheet names the faces it drew with"
    );
    assert!(!stale.exists(), "a picture no preset writes is gone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn spacing_sheet_without_a_directory_prints_its_usage() {
    let output = editor()
        .arg("spacing-sheet")
        .output()
        .expect("run the command line");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("usage: mathtype-rs spacing-sheet"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A container with one embedded object paragraph per part and, when `omath` is set, an Office
/// Math paragraph in front of them. Part names are full container names (`word/embeddings/...`).
fn objects_docx(parts: &[(&str, &[u8])], omath: bool) -> Vec<u8> {
    use std::io::Write as _;
    let mut document = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
         xmlns:o=\"urn:schemas-microsoft-com:office:office\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:body>",
    );
    if omath {
        let math = mt_tex::parse("x^2").expect("the fixture equation parses");
        document.push_str("<w:p>");
        document.push_str(&mt_omml::write(&math).value);
        document.push_str("</w:p>");
    }
    let mut rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (index, (part, _)) in parts.iter().enumerate() {
        let id = format!("rIdObj{}", index + 1);
        let target = part.strip_prefix("word/").expect("a word/ part");
        document.push_str(&format!(
            "<w:p><w:r><w:object><o:OLEObject Type=\"Embed\" ProgID=\"MathTypeRs.Equation.1\" \
             ShapeID=\"_s{id}\" DrawAspect=\"Content\" ObjectID=\"_o{id}\" r:id=\"{id}\"/>\
             </w:object></w:r></w:p>"
        ));
        rels.push_str(&format!(
            "<Relationship Id=\"{id}\" \
             Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject\" \
             Target=\"{target}\"/>"
        ));
    }
    document.push_str("</w:body></w:document>");
    rels.push_str("</Relationships>");
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    writer
        .start_file("word/document.xml", options)
        .expect("start part");
    writer.write_all(document.as_bytes()).expect("write part");
    writer
        .start_file("word/_rels/document.xml.rels", options)
        .expect("start part");
    writer.write_all(rels.as_bytes()).expect("write part");
    for (name, data) in parts {
        writer.start_file(*name, options).expect("start part");
        writer.write_all(data).expect("write part");
    }
    writer.finish().expect("close the container").into_inner()
}

/// A container with one embedded equation object, the shape `format-equations` rewrites.
fn equation_object_docx() -> Vec<u8> {
    let math = mt_tex::parse("\\sqrt{2}").expect("the fixture equation parses");
    let ole = mt_mtef::create_ole(&mt_mtef::write(&math).value).expect("the compound file");
    objects_docx(&[("word/embeddings/oleObject1.bin", ole.as_slice())], false)
}

#[test]
fn format_equations_rewrites_the_objects_and_writes_the_report() {
    let dir = std::env::temp_dir().join(format!("mathtype-format-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the test directory");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(&input, equation_object_docx()).expect("write the input");

    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--preset")
        .arg("compact")
        .arg("--out")
        .arg(&output)
        .arg("--json")
        .output()
        .expect("run the command line");
    assert!(
        run.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(output.is_file(), "the rewritten document was written");
    assert!(
        dir.join("report.txt").is_file(),
        "the text report was written"
    );
    assert!(
        dir.join("report.json").is_file(),
        "the JSON report was written"
    );
    let report = std::fs::read_to_string(dir.join("report.json")).expect("read the report");
    assert!(report.contains("\"total\":1"), "{report}");
    assert!(report.contains("\"succeeded\":1"), "{report}");

    let rewritten = mt_docx::Document::open(&std::fs::read(&output).expect("read the output"))
        .expect("the output opens");
    let part = rewritten
        .part("word/embeddings/oleObject1.bin")
        .expect("the object part")
        .expect("readable");
    let stream = mt_mtef::read_from_ole(&part)
        .expect("readable")
        .expect("a compound file");
    let parsed = mt_mtef::read(&stream).expect("a parseable stream");
    let preset = mt_style_preset::builtins()
        .iter()
        .find(|preset| preset.name == "紧凑")
        .expect("the compact preset");
    assert_eq!(
        parsed.header.preferences,
        mt_style_preset::to_preferences(preset)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_equations_only_rewrites_the_named_ordinal() {
    let first = mt_tex::parse("x^2").expect("the first equation parses");
    let second = mt_tex::parse("\\frac{a}{b}").expect("the second equation parses");
    let first =
        mt_mtef::create_ole(&mt_mtef::write(&first).value).expect("the first compound file");
    let second =
        mt_mtef::create_ole(&mt_mtef::write(&second).value).expect("the second compound file");
    let dir = std::env::temp_dir().join(format!("mathtype-format-cli-only-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the test directory");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(
        &input,
        objects_docx(
            &[
                ("word/embeddings/first.bin", first.as_slice()),
                ("word/embeddings/second.bin", second.as_slice()),
            ],
            false,
        ),
    )
    .expect("write the input");

    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--preset")
        .arg("compact")
        .arg("--only")
        .arg("2")
        .arg("--out")
        .arg(&output)
        .arg("--json")
        .output()
        .expect("run the command line");
    assert!(
        run.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report = std::fs::read_to_string(dir.join("report.json")).expect("read the report");
    assert!(report.contains("\"total\":1"), "{report}");
    assert!(report.contains("\"succeeded\":1"), "{report}");

    let rewritten =
        mt_docx::Document::open(&std::fs::read(&output).expect("read the output")).expect("opens");
    assert_eq!(
        rewritten
            .part("word/embeddings/first.bin")
            .expect("the first part")
            .expect("readable"),
        first,
        "the unselected object changed"
    );
    let stream = mt_mtef::read_from_ole(
        &rewritten
            .part("word/embeddings/second.bin")
            .expect("the second part")
            .expect("readable"),
    )
    .expect("readable")
    .expect("a compound file");
    let parsed = mt_mtef::read(&stream).expect("a parseable stream");
    let preset = mt_style_preset::builtins()
        .iter()
        .find(|preset| preset.name == "紧凑")
        .expect("the compact preset");
    assert_eq!(
        parsed.header.preferences,
        mt_style_preset::to_preferences(preset)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_equations_reads_the_new_equation_preferences() {
    let dir = std::env::temp_dir().join(format!("mathtype-format-cli-new-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("mathtype-rs")).expect("create the data directory");
    let preset_text = "[meta]\nname = 测试\n[sizes]\nfull = 10\n";
    std::fs::write(
        dir.join("mathtype-rs").join("new-equation.ini"),
        preset_text,
    )
    .expect("write the new-equation preferences");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(&input, equation_object_docx()).expect("write the input");

    let data_variable = if cfg!(windows) {
        "APPDATA"
    } else {
        "XDG_DATA_HOME"
    };
    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--from")
        .arg("new-equation")
        .arg("--out")
        .arg(&output)
        .env(data_variable, &dir)
        .output()
        .expect("run the command line");
    assert!(
        run.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let rewritten =
        mt_docx::Document::open(&std::fs::read(&output).expect("read the output")).expect("opens");
    let stream = mt_mtef::read_from_ole(
        &rewritten
            .part("word/embeddings/oleObject1.bin")
            .expect("the object part")
            .expect("readable"),
    )
    .expect("readable")
    .expect("a compound file");
    let parsed = mt_mtef::read(&stream).expect("a parseable stream");
    let expected = mt_style_preset::to_preferences(
        &mt_style_preset::parse(preset_text).expect("the new-equation file parses"),
    );
    assert_eq!(parsed.header.preferences, expected);
    let report = std::fs::read_to_string(dir.join("report.txt")).expect("read the report");
    assert!(report.contains("新公式偏好"), "{report}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_report_keeps_its_baseline_name_under_an_english_interface() {
    // The report file is data, not interface text: its baseline line stays Chinese while
    // the command line itself speaks English.
    let dir = std::env::temp_dir().join(format!("mathtype-format-cli-en-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the data directory");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(&input, equation_object_docx()).expect("write the input");

    let data_variable = if cfg!(windows) {
        "APPDATA"
    } else {
        "XDG_DATA_HOME"
    };
    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--from")
        .arg("new-equation")
        .arg("--out")
        .arg(&output)
        .arg("--json")
        .env("LC_ALL", "en_US.UTF-8")
        .env(data_variable, &dir)
        .output()
        .expect("run the command line");
    assert!(
        run.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("Formatting equations"), "{stdout}");
    let report = std::fs::read_to_string(dir.join("report.txt")).expect("read the report");
    assert!(report.contains("基准: 新公式偏好"), "{report}");
    let json = std::fs::read_to_string(dir.join("report.json")).expect("read the JSON report");
    assert!(json.contains("\"preset\":\"新公式偏好\""), "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_equations_uses_factory_preferences_when_new_equation_is_missing() {
    let dir = std::env::temp_dir().join(format!(
        "mathtype-format-cli-new-missing-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the data directory");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(&input, equation_object_docx()).expect("write the input");

    let data_variable = if cfg!(windows) {
        "APPDATA"
    } else {
        "XDG_DATA_HOME"
    };
    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--from")
        .arg("new-equation")
        .arg("--out")
        .arg(&output)
        .env(data_variable, &dir)
        .output()
        .expect("run the command line");
    assert!(
        run.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let rewritten =
        mt_docx::Document::open(&std::fs::read(&output).expect("read the output")).expect("opens");
    let stream = mt_mtef::read_from_ole(
        &rewritten
            .part("word/embeddings/oleObject1.bin")
            .expect("the object part")
            .expect("readable"),
    )
    .expect("readable")
    .expect("a compound file");
    let parsed = mt_mtef::read(&stream).expect("a parseable stream");
    let factory = mt_style_preset::StylePreset {
        name: "工厂设置".to_owned(),
        ..Default::default()
    };
    assert_eq!(
        parsed.header.preferences,
        mt_style_preset::to_preferences(&factory)
    );
    let report = std::fs::read_to_string(dir.join("report.txt")).expect("read the report");
    assert!(report.contains("新公式偏好"), "{report}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_equations_rejects_a_broken_new_equation_file() {
    let dir = std::env::temp_dir().join(format!(
        "mathtype-format-cli-new-broken-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("mathtype-rs")).expect("create the data directory");
    std::fs::write(
        dir.join("mathtype-rs").join("new-equation.ini"),
        "[sizes]\nfull = nope\n",
    )
    .expect("write the broken preferences");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(&input, equation_object_docx()).expect("write the input");

    let data_variable = if cfg!(windows) {
        "APPDATA"
    } else {
        "XDG_DATA_HOME"
    };
    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--from")
        .arg("new-equation")
        .arg("--out")
        .arg(&output)
        .env(data_variable, &dir)
        .output()
        .expect("run the command line");
    assert_eq!(run.status.code(), Some(2));
    assert!(!output.exists(), "no document is written");
    assert!(!dir.join("report.txt").exists(), "no report is written");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("new-equation.ini"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_equations_rejects_two_baselines_without_writing() {
    let dir = std::env::temp_dir().join(format!("mathtype-format-cli-both-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the test directory");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(&input, equation_object_docx()).expect("write the input");

    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--preset")
        .arg("compact")
        .arg("--from")
        .arg("new-equation")
        .arg("--out")
        .arg(&output)
        .output()
        .expect("run the command line");
    assert_eq!(run.status.code(), Some(2));
    assert!(!output.exists(), "no document is written");
    assert!(!dir.join("report.txt").exists(), "no report is written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_equations_rejects_an_unknown_preset_without_writing() {
    let dir = std::env::temp_dir().join(format!("mathtype-format-cli-bad-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the test directory");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(&input, equation_object_docx()).expect("write the input");

    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--preset")
        .arg("no-such-preset")
        .arg("--out")
        .arg(&output)
        .output()
        .expect("run the command line");
    assert_eq!(run.status.code(), Some(2));
    assert!(!output.exists(), "no document is written");
    assert!(!dir.join("report.txt").exists(), "no report is written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_equations_records_a_broken_object_and_keeps_going() {
    let broken = mt_mtef::create_ole(&[0xde, 0xad, 0xbe, 0xef]).expect("the compound file");
    let math = mt_tex::parse("x^2").expect("the fixture equation parses");
    let ole = mt_mtef::create_ole(&mt_mtef::write(&math).value).expect("the compound file");
    let dir =
        std::env::temp_dir().join(format!("mathtype-format-cli-mixed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the test directory");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(
        &input,
        objects_docx(
            &[
                ("word/embeddings/broken.bin", broken.as_slice()),
                ("word/embeddings/oleObject1.bin", ole.as_slice()),
            ],
            false,
        ),
    )
    .expect("write the input");

    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--preset")
        .arg("compact")
        .arg("--out")
        .arg(&output)
        .arg("--json")
        .output()
        .expect("run the command line");
    assert_eq!(run.status.code(), Some(1), "a failure makes the run fail");
    assert!(output.is_file(), "the readable object is still rewritten");
    let report = std::fs::read_to_string(dir.join("report.json")).expect("read the report");
    assert!(report.contains("\"total\":2"), "{report}");
    assert!(report.contains("\"succeeded\":1"), "{report}");
    assert!(report.contains("\"failures\":[{\"index\":1"), "{report}");

    let rewritten = mt_docx::Document::open(&std::fs::read(&output).expect("read the output"))
        .expect("the output opens");
    let part = rewritten
        .part("word/embeddings/oleObject1.bin")
        .expect("the object part")
        .expect("readable");
    let stream = mt_mtef::read_from_ole(&part)
        .expect("readable")
        .expect("a compound file");
    let parsed = mt_mtef::read(&stream).expect("a parseable stream");
    let preset = mt_style_preset::builtins()
        .iter()
        .find(|preset| preset.name == "紧凑")
        .expect("the compact preset");
    assert_eq!(
        parsed.header.preferences,
        mt_style_preset::to_preferences(preset)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mathrm_keeps_its_letters_upright_through_omml() {
    for (latex, letters, expected) in [
        (r"\mathrm{x}", &['x'][..], r"\mathrm {x}"),
        (
            r"\mathrm{x}+\mathrm{ab}",
            &['x', 'a', 'b'][..],
            r"\mathrm {x}+\mathrm {a}\mathrm {b}",
        ),
        (
            r"\mathrm{\frac{a}{b}}",
            &['a', 'b'][..],
            r"\frac{\mathrm {a}}{\mathrm {b}}",
        ),
    ] {
        let written = editor()
            .arg(latex)
            .args(["--to", "omml"])
            .output()
            .expect("run the command line");
        assert!(
            written.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&written.stderr)
        );
        let omml = String::from_utf8_lossy(&written.stdout);
        for letter in letters {
            let run = format!("<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>{letter}</m:t></m:r>");
            assert!(omml.contains(&run), "{letter} is not upright in {omml}");
        }
        let read = editor()
            .args(["--from", "omml", "--to", "latex", omml.trim()])
            .output()
            .expect("run the command line");
        assert!(
            read.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&read.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&read.stdout).trim(), expected);
    }
}

#[test]
fn format_equations_without_objects_writes_no_document() {
    let dir = std::env::temp_dir().join(format!("mathtype-format-cli-none-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the test directory");
    let input = dir.join("doc.docx");
    let output = dir.join("out.docx");
    std::fs::write(&input, objects_docx(&[], true)).expect("write the input");

    let run = editor()
        .arg("format-equations")
        .arg(&input)
        .arg("--preset")
        .arg("compact")
        .arg("--out")
        .arg(&output)
        .output()
        .expect("run the command line");
    assert!(
        run.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(!output.exists(), "no document is written");
    let report = std::fs::read_to_string(dir.join("report.txt")).expect("read the report");
    assert!(report.contains("公式总数: 0"), "{report}");
    let _ = std::fs::remove_dir_all(&dir);
}
