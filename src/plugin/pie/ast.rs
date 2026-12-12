//! The syntax tree of the pie chart DSL.

pub use crate::core::attr::{Attr, attr_value};

/// A slice of the pie: a name, an optional value and attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct Slice {
    pub name: String,
    /// The numbered parameter after the name (`Rent: 1200;`).
    pub value: Option<f64>,
    pub attrs: Vec<Attr>,
    /// The line the slice starts on (for diagnostics).
    pub line: usize,
}

impl Slice {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// The `root` statement of a pie: the label and look of the center used by a
/// donut.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RootDecl {
    pub name: Option<String>,
    pub attrs: Vec<Attr>,
    /// The line of the `root` statement (0 when there is none).
    pub line: usize,
}

/// One `legend [position = …, title = "…"];` statement.
///
/// The legend of a pie lists its slices, so the statement carries no entries;
/// it says which side of the circle the block sits on and how it is headed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LegendDecl {
    pub attrs: Vec<Attr>,
    /// The line of the `legend` statement (0 when there is none).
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

/// One `pie { ... }` block.
#[derive(Debug, Clone, PartialEq)]
pub struct Pie {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// The `root` statement (defaults when absent).
    pub root: RootDecl,
    /// The `legend` statement (defaults when absent).
    pub legend: LegendDecl,
    /// Diagram-level attributes (`width = 720;`, `donut = 0.5;`).
    pub attrs: Vec<Attr>,
    /// Reusable classes, in source order.
    pub classes: Vec<ClassDef>,
    /// The slices, in source order.
    pub slices: Vec<Slice>,
}

/// A parsed file: one or more pie charts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub pies: Vec<Pie>,
}
