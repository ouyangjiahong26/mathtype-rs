//! Thesis layout presets for the `.docx` a LaTeX draft becomes.
//!
//! A preset is a plain INI-style text, the same shape `mt-style-preset` uses for equations. It
//! names the page, the body text, five heading levels, the chapter table, captions, the
//! bibliography and the pandoc invocation. [`preset::builtin`] carries `school-thesis`;
//! [`apply`] rewrites a document opened with `mt-docx`.

#![forbid(unsafe_code)]

pub mod apply;
pub mod preset;
pub mod xml;

pub use apply::{
    EquationSpec, LayoutError, apply, apply_with_equations, number_style, reference_marker,
};
pub use preset::DocumentPreset;
