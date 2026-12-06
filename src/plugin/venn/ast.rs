//! The syntax tree of the venn diagram DSL.

/// An attribute of a circle: `key = value` or a bare `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub key: String,
    pub value: Option<String>,
    /// The line the attribute is written on (for diagnostics).
    pub line: usize,
}

/// An outer circle: a named set with an optional size in percent.
#[derive(Debug, Clone, PartialEq)]
pub struct Circle {
    pub name: String,
    /// The percentage after the name (`Rust: 80%;`). `None` means the
    /// diagram default (or 100%).
    pub size: Option<f64>,
    pub attrs: Vec<Attr>,
    /// The line the circle starts on (for diagnostics).
    pub line: usize,
}

impl Circle {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// The value of the attribute `key` in `attrs`, if it has one.
pub fn attr_value<'a>(attrs: &'a [Attr], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .rev()
        .find(|attr| attr.key == key)
        .and_then(|attr| attr.value.as_deref())
}

/// The `center` statement: the label and look of the inner circle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CenterDecl {
    pub name: Option<String>,
    pub attrs: Vec<Attr>,
    /// The line of the `center` statement, or 0 when there is none.
    pub line: usize,
}

/// A reusable `class NAME [attrs];` definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDef {
    pub name: String,
    pub attrs: Vec<Attr>,
    /// The line the class starts on (for diagnostics).
    pub line: usize,
}

/// One `venn { ... }` block.
#[derive(Debug, Clone, PartialEq)]
pub struct Venn {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// The `center` statement (defaults when absent).
    pub center: CenterDecl,
    /// Diagram-level attributes (`size = 80;`, `width = 800;`).
    pub attrs: Vec<Attr>,
    /// Reusable classes, in source order.
    pub classes: Vec<ClassDef>,
    /// The outer circles, in source order.
    pub circles: Vec<Circle>,
}

/// A parsed file: one or more venn diagrams.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub venns: Vec<Venn>,
}
