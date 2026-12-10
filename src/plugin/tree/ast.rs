//! The syntax tree of the tree diagram DSL.

pub use crate::core::attr::{Attr, attr_value};

/// A node of the tree: a leaf or a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub name: String,
    pub attrs: Vec<Attr>,
    pub children: Vec<Node>,
    /// The line the node starts on (for diagnostics).
    pub line: usize,
}

impl Node {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// The `root` statement of a tree: the label and look of the root node.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RootDecl {
    pub name: Option<String>,
    pub attrs: Vec<Attr>,
}

/// One `tree { ... }` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// The `root` statement (defaults when absent).
    pub root: RootDecl,
    /// Diagram-level attributes (`orientation = landscape;`).
    pub attrs: Vec<Attr>,
    /// The children of the root.
    pub children: Vec<Node>,
    /// The `A -> B;` statements: extra arrows between any two nodes.
    pub links: Vec<Link>,
}

/// An `A -> B [attrs];` statement: a line drawn on top of the tree between
/// two nodes that need not be connected. The ends name a node by its `id`
/// attribute or, when no node has that id, by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub attrs: Vec<Attr>,
    /// The line the statement starts on (for diagnostics).
    pub line: usize,
}

/// A parsed file: one or more trees.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    pub trees: Vec<Tree>,
}
