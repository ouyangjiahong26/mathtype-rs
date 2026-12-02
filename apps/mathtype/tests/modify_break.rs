//! `mathtype-rs modify-break`: rewriting or deleting an existing chapter/section break (#199).

use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

use mt_docx::Document;
use mt_numbering::{BreakKind, break_paragraph};

/// The binary under test, named by Cargo after the `[[bin]]` target.
const BIN: &str = env!("CARGO_BIN_EXE_mathtype-rs");

fn text_paragraph(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// A document holding `body`, written next to the copy the command produces by default.
fn fixture(name: &str, body: &str) -> (PathBuf, PathBuf) {
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;
    let directory = std::env::temp_dir().join(format!(
        "mathtype-rs-modify-break-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("create the scratch directory");
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:body>{body}</w:body></w:document>"
    );
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    writer
        .start_file("word/document.xml", SimpleFileOptions::default())
        .expect("start the main part");
    writer
        .write_all(xml.as_bytes())
        .expect("write the main part");
    let bytes = writer.finish().expect("finish the container").into_inner();
    let input = directory.join("doc.docx");
    std::fs::write(&input, bytes).expect("write the input");
    let output = directory.join("doc-breaks.docx");
    (input, output)
}

/// Three chapter breaks with values 1, 2, 3, and text between them.
fn chapter_breaks() -> String {
    format!(
        "{}{}{}{}{}{}",
        break_paragraph(BreakKind::Chapter, 1),
        text_paragraph("a"),
        break_paragraph(BreakKind::Chapter, 2),
        text_paragraph("b"),
        break_paragraph(BreakKind::Chapter, 3),
        text_paragraph("c"),
    )
}

/// The chapter values of every break in a written document.
fn chapter_values(path: &PathBuf) -> Vec<Option<usize>> {
    let bytes = std::fs::read(path).expect("read the document");
    let document = Document::open(&bytes).expect("a readable document");
    mt_numbering::breaks(&document)
        .into_iter()
        .map(|found| found.chapter)
        .collect()
}

/// Runs the command and hands back its exit code and stderr.
fn run(args: &[&str]) -> (i32, String) {
    let output = Command::new(BIN)
        .arg("modify-break")
        .args(args)
        .output()
        .expect("run the command");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn modifying_a_break_writes_the_default_copy() {
    let (input, output) = fixture("modify", &chapter_breaks());
    let result = Command::new(BIN)
        .arg("modify-break")
        .arg(&input)
        .args(["--at", "2", "--chapter", "5"])
        .output()
        .expect("run the command");
    assert!(
        result.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output.is_file(), "the <名>-breaks.docx copy is written");
    assert_eq!(
        chapter_values(&output),
        [Some(1), Some(5), Some(3)],
        "only the named break changed"
    );
    assert_eq!(
        chapter_values(&input),
        [Some(1), Some(2), Some(3)],
        "the input is never touched"
    );
}

#[test]
fn deleting_a_break_removes_it_from_the_copy() {
    let (input, _) = fixture("delete", &chapter_breaks());
    let deleted = input.with_file_name("deleted.docx");
    let result = Command::new(BIN)
        .arg("modify-break")
        .arg(&input)
        .args(["--at", "2", "--delete", "--out"])
        .arg(&deleted)
        .output()
        .expect("run the command");
    assert!(
        result.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(chapter_values(&deleted), [Some(1), Some(3)]);
}

#[test]
fn usage_errors_exit_two() {
    let (input, _) = fixture("errors", &chapter_breaks());
    let input = input.to_string_lossy().into_owned();
    let cases: [(&[&str], &str); 6] = [
        (&[&input, "--at", "9", "--chapter", "5"], "break 9"),
        (
            &[&input, "--at", "2", "--chapter", "5", "--delete"],
            "--delete",
        ),
        (&[&input, "--at", "2"], "--delete"),
        (&[&input, "--at", "0", "--chapter", "5"], "--at"),
        (&[&input, "--chapter", "5"], "--at"),
        (&[&input, "--at", "1", "--section", "3"], "section"),
    ];
    for (args, expected) in cases {
        let (code, stderr) = run(args);
        assert_eq!(code, 2, "args {args:?}: {stderr}");
        assert!(stderr.contains(expected), "args {args:?}: {stderr}");
    }
}
