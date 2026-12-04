//! Loss reporting shared by the conversion writers.
//!
//! A writer takes a [`Math`](crate::Math) tree and writes it in another format. Not every piece
//! of the tree has a spelling in every format: a style a format cannot express, a colour, a
//! record from a later format version. A writer returns its output together with a [`Report`]
//! that names what it could not carry, so a caller can warn the user instead of losing the
//! information silently.

/// One piece of information a conversion could not carry.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Loss {
    /// Where the information sat, e.g. the node path in the tree or the record position in a
    /// stream.
    pub path: String,
    /// Name of the field or construct that was dropped.
    pub field: &'static str,
    /// What was dropped and why, in enough detail to act on.
    pub detail: String,
}

impl Loss {
    /// A loss at `path` of `field` described by `detail`.
    pub fn new(path: impl Into<String>, field: &'static str, detail: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            field,
            detail: detail.into(),
        }
    }

    /// The field names of `losses`, each once, in the order first met.
    ///
    /// A caller that tells the user what a conversion dropped groups by these names rather than
    /// repeating one for every node.
    pub fn fields(losses: &[Self]) -> Vec<&'static str> {
        let mut fields = Vec::new();
        for loss in losses {
            if !fields.contains(&loss.field) {
                fields.push(loss.field);
            }
        }
        fields
    }
}

/// What a conversion write carried and what it dropped.
///
/// [`records`](Self::records) and [`skipped`](Self::skipped) count the format's own records, so a
/// caller can see how much of the input the writer looked at. [`losses`](Self::losses) names every
/// piece of information that did not reach the output.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Report {
    /// Records or items the writer handled.
    pub records: usize,
    /// Records the writer skipped.
    pub skipped: usize,
    /// Information the output does not carry, in the order it was met.
    pub losses: Vec<Loss>,
}

impl Report {
    /// An empty report.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record that the information at `path` could not be carried.
    pub fn lose(
        &mut self,
        path: impl Into<String>,
        field: &'static str,
        detail: impl Into<String>,
    ) {
        self.losses.push(Loss::new(path, field, detail));
    }

    /// How many losses the report lists.
    pub fn lost(&self) -> usize {
        self.losses.len()
    }

    /// Whether the output carries everything the writer was given.
    pub fn is_empty(&self) -> bool {
        self.losses.is_empty()
    }
}

/// A written value together with the report of what the write could not carry.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Written<T> {
    /// The writer's output.
    pub value: T,
    /// What the output does not carry.
    pub report: Report,
}

impl<T> Written<T> {
    /// `value` written with `report`.
    pub fn new(value: T, report: Report) -> Self {
        Self { value, report }
    }

    /// The written value.
    pub fn value(&self) -> &T {
        &self.value
    }

    /// Unwrap the written value, discarding the report.
    pub fn into_value(self) -> T {
        self.value
    }
}

/// A conversion error that names its kind and, when it has one, its position in the input.
///
/// The writers of the conversion crates implement this trait, so a caller that collects errors
/// from several formats can group them by [`kind`](Self::kind) and point at the input position
/// without knowing the concrete error type.
pub trait ConvertError: std::error::Error {
    /// A stable, machine-readable name of the error's class.
    fn kind(&self) -> &'static str;

    /// Byte position in the input the error refers to, when the format reports one.
    fn position(&self) -> Option<usize>;
}

#[cfg(test)]
mod tests {
    use super::{Loss, Report, Written};

    #[test]
    fn a_new_report_is_empty() {
        let report = Report::new();
        assert!(report.is_empty());
        assert_eq!(report.lost(), 0);
        assert_eq!(report.records, 0);
        assert_eq!(report.skipped, 0);
    }

    #[test]
    fn losing_an_item_names_its_path_and_field() {
        let mut report = Report::new();
        report.lose("1.0", "style", "the format has no user style");
        assert_eq!(report.lost(), 1);
        assert!(!report.is_empty());
        assert_eq!(
            report.losses,
            vec![Loss::new("1.0", "style", "the format has no user style")]
        );
    }

    #[test]
    fn loss_fields_name_each_field_once() {
        let losses = [
            Loss::new("1.0", "style", "no user style"),
            Loss::new("1.1", "size", "no explicit size"),
            Loss::new("2.0", "style", "no user style"),
        ];
        assert_eq!(Loss::fields(&losses), ["style", "size"]);
    }

    #[test]
    fn written_carries_the_value_and_the_report() {
        let mut report = Report::new();
        report.records = 3;
        let written = Written::new("output".to_owned(), report);
        assert_eq!(written.value(), "output");
        assert_eq!(written.report.records, 3);
        assert_eq!(written.into_value(), "output");
    }
}
