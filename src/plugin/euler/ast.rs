//! The syntax tree of the euler diagram DSL.

/// An attribute of a set: `key = value` or a bare `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub key: String,
    pub value: Option<String>,
}

/// An `overlap A, B, ... { ... }` statement: sibling sets and the label for
/// their shared region.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlap {
    /// The sibling sets that share the region, in source order.
    pub members: Vec<String>,
    /// The label description for the shared region. It is not a separate
    /// set and does not create a closed curve.
    pub region: Set,
    /// The line the statement starts on (for diagnostics).
    pub line: usize,
}

/// A `disjoint A, B` statement: sibling sets whose intersection is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disjoint {
    /// The sibling sets that are explicitly disjoint, in source order.
    pub members: Vec<String>,
    /// The line the statement starts on (for diagnostics).
    pub line: usize,
}

/// A set: a circle with a name, an optional size in percent and optional
/// nested sets.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    pub name: String,
    /// The percentage after the name (`Mammals: 80%;`). For an ordinary set
    /// this is its radius relative to the scope's 100%-radius unit. In an
    /// overlap body it is the label scale, not another set's radius.
    /// `None` means the diagram default (or 100%).
    pub size: Option<f64>,
    pub attrs: Vec<Attr>,
    /// The sets contained in this one, in source order. They are drawn
    /// inside the parent circle and are kept apart unless an `overlap`
    /// statement says otherwise.
    pub children: Vec<Set>,
    /// The overlapping groups among the children, in source order.
    pub overlaps: Vec<Overlap>,
    /// The explicitly disjoint groups among the children, in source order.
    pub disjoints: Vec<Disjoint>,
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
    /// The overlapping groups among the outermost sets, in source order.
    pub overlaps: Vec<Overlap>,
    /// The explicitly disjoint groups among the outermost sets, in source
    /// order.
    pub disjoints: Vec<Disjoint>,
}

/// A parsed file: one or more euler diagrams.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub eulers: Vec<Euler>,
}
