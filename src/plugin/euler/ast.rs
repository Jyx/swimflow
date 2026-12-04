//! The syntax tree of the euler diagram DSL.

/// An attribute of a set: `key = value` or a bare `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub key: String,
    pub value: Option<String>,
}

/// An `overlap A, B { ... }` statement: two sibling sets and the set that
/// fills their shared region.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlap {
    pub a: String,
    pub b: String,
    /// The set drawn in the lens. It is what makes the intersection a real
    /// relation rather than an empty region.
    pub region: Set,
    /// The line the statement starts on (for diagnostics).
    pub line: usize,
}

/// A set: a circle with a name, an optional size in percent and optional
/// nested sets.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    pub name: String,
    /// The percentage after the name (`Mammals: 80%;`). `None` means the
    /// diagram default (or 100%).
    pub size: Option<f64>,
    pub attrs: Vec<Attr>,
    /// The sets contained in this one, in source order. They are drawn
    /// inside the parent circle and are disjoint unless an `overlap`
    /// statement says otherwise.
    pub children: Vec<Set>,
    /// The overlapping pairs among the children, in source order.
    pub overlaps: Vec<Overlap>,
    /// The line the set starts on (for diagnostics).
    pub line: usize,
}

impl Set {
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

/// A reusable `class NAME [attrs];` definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDef {
    pub name: String,
    pub attrs: Vec<Attr>,
    /// The line the class starts on (for diagnostics).
    pub line: usize,
}

/// One `euler { ... }` block.
#[derive(Debug, Clone, PartialEq)]
pub struct Euler {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// Diagram-level attributes (`size = 80;`, `width = 800;`).
    pub attrs: Vec<Attr>,
    /// Reusable classes, in source order.
    pub classes: Vec<ClassDef>,
    /// The outermost sets, in source order. They are drawn next to each
    /// other and do not overlap unless an `overlap` statement says so.
    pub sets: Vec<Set>,
    /// The overlapping pairs among the outermost sets, in source order.
    pub overlaps: Vec<Overlap>,
}

/// A parsed file: one or more euler diagrams.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub eulers: Vec<Euler>,
}
