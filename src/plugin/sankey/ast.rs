//! The syntax tree of the sankey diagram DSL.

/// An attribute of a node or a flow: `key = value` or a bare `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub key: String,
    pub value: Option<String>,
}

/// A node declaration: a named bar with optional attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeDecl {
    pub name: String,
    pub attrs: Vec<Attr>,
    /// The line the node starts on (for diagnostics).
    pub line: usize,
}

/// A flow from one node to another.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    pub source: String,
    pub target: String,
    /// The value after the target (`Coal -> Power: 30;`). `None` means 1.
    pub value: Option<f64>,
    pub attrs: Vec<Attr>,
    /// The line the flow starts on (for diagnostics).
    pub line: usize,
}

impl Flow {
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

/// One `sankey { ... }` block.
#[derive(Debug, Clone, PartialEq)]
pub struct Sankey {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// Diagram-level attributes (`width = 900;`, `height = 500;`).
    pub attrs: Vec<Attr>,
    /// Reusable classes, in source order.
    pub classes: Vec<ClassDef>,
    /// Explicit node declarations, in source order.
    pub nodes: Vec<NodeDecl>,
    /// The flows, in source order.
    pub flows: Vec<Flow>,
}

/// A parsed file: one or more sankey diagrams.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub sankeys: Vec<Sankey>,
}
