use mt_docx_layout::preset::{DocumentPreset, Length, Numbering, Unit, builtin};

#[test]
fn school_thesis_round_trips_through_its_text_form() {
    let preset = builtin("school-thesis").expect("the built-in exists");
    let text = preset.to_text();
    let back = DocumentPreset::parse(&text).unwrap_or_else(|error| panic!("{error}\n{text}"));
    assert_eq!(&back, preset);
}

#[test]
fn a_partial_preset_keeps_the_school_defaults() {
    let preset = DocumentPreset::parse("[meta]\nname = 另一所学校\n\n[text]\nsize = 10.5pt\n")
        .expect("a partial preset parses");
    assert_eq!(preset.name, "另一所学校");
    assert_eq!(preset.text.size, Length::new(10.5, Unit::Pt));
    assert_eq!(preset.page.width, Length::new(21.0, Unit::Cm));
    assert_eq!(preset.headings[0].numbering, Numbering::Chinese);
}

#[test]
fn unknown_sections_and_keys_name_their_line() {
    let error = DocumentPreset::parse("[text]\nunknown = 1\n").unwrap_err();
    assert!(error.to_string().contains("unknown"), "{error}");
    assert!(error.to_string().contains("[text]"), "{error}");
    assert!(error.to_string().contains("line 2"), "{error}");

    let error = DocumentPreset::parse("[nope]\n").unwrap_err();
    assert!(error.to_string().contains("[nope]"), "{error}");
}

#[test]
fn lengths_convert_to_twips() {
    assert_eq!(Length::new(2.54, Unit::Cm).twips(), 1440);
    assert_eq!(Length::new(3.17, Unit::Cm).twips(), 1797);
    assert_eq!(Length::new(1.5, Unit::Pt).twips(), 30);
    assert_eq!(Length::new(12019.0, Unit::Twips).twips(), 12019);
    assert_eq!(
        "2.54cm".parse::<Length>().unwrap(),
        Length::new(2.54, Unit::Cm)
    );
    assert_eq!(
        "12pt".parse::<Length>().unwrap(),
        Length::new(12.0, Unit::Pt)
    );
}

#[test]
fn pandoc_arguments_keep_quoted_words_together() {
    let preset = DocumentPreset::parse(
        "[pandoc]\nbinary = /opt/pandoc 3/bin/pandoc\nargs = --from=latex --to=docx --lua-filter=\"a b.lua\"\n",
    )
    .expect("a preset with quoted arguments parses");
    assert_eq!(preset.pandoc.binary, "/opt/pandoc 3/bin/pandoc");
    assert_eq!(
        preset.pandoc.args,
        ["--from=latex", "--to=docx", "--lua-filter=a b.lua"]
    );
    let text = preset.to_text();
    assert!(text.contains("--lua-filter=\"a b.lua\""), "{text}");
    assert_eq!(DocumentPreset::parse(&text).unwrap(), preset);
}

#[test]
fn macro_rules_are_ordered_and_rewrite_the_source() {
    let preset = DocumentPreset::parse("[macros]\ndiffmark = \\hl\nnote = \\textcolor{red}\n")
        .expect("macro rules parse");
    let rules: Vec<_> = preset.macros.iter().collect();
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].0, "diffmark");
    assert_eq!(rules[0].1, "\\hl");
}

#[test]
fn equation_numbering_is_configured_by_the_preset() {
    let preset = DocumentPreset::parse("[equation]\nnumbering = chapter\nstart = 4\n")
        .expect("an equation section parses");
    assert_eq!(
        preset.equation.numbering,
        mt_docx_layout::preset::EquationNumbering::Chapter
    );
    assert_eq!(preset.equation.start, 4);
    let text = preset.to_text();
    assert!(text.contains("[equation]"), "{text}");
    assert!(text.contains("numbering = chapter"), "{text}");
    assert!(text.contains("start = 4"), "{text}");
    assert_eq!(DocumentPreset::parse(&text).unwrap(), preset);

    let error = DocumentPreset::parse("[equation]\nnumbering = roman\n").unwrap_err();
    assert!(error.to_string().contains("numbering"), "{error}");
    assert!(error.to_string().contains("roman"), "{error}");
}

#[test]
fn every_builtin_parses_its_own_text() {
    for name in mt_docx_layout::preset::builtin_names() {
        let preset = builtin(name).expect("a named builtin");
        let text = preset.to_text();
        assert_eq!(&DocumentPreset::parse(&text).unwrap(), preset, "{name}");
    }
}
