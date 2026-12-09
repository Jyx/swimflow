//! The syntax tree of the gantt diagram DSL.

pub use crate::core::attr::{Attr, attr_value};

/// A time as written: a number, or a date in the calendar form
/// `YYYY-MM-DD`. The text is kept; the model decides what it means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Time {
    pub text: String,
}

/// Where an item starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// `at T` or `from T`.
    At(Time),
    /// `after A, B [lag N]`: the latest end of the named items, plus the lag.
    After {
        names: Vec<String>,
        lag: Option<Time>,
    },
}

/// Where a task ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// `for D`: a duration.
    For(Time),
    /// `to T` (or `until T`): an end time.
    To(Time),
}

/// Whether an item is a bar or a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Task,
    Milestone,
}

/// `task ID ["label"] start end [attrs];` or `milestone ID ["label"] start
/// [attrs];`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
    pub label: Option<String>,
    pub start: Start,
    /// Always `None` for a milestone.
    pub end: Option<End>,
    pub attrs: Vec<Attr>,
    pub line: usize,
}

/// `A -> B [attrs];`: an arrow drawn between two items. It does not move
/// anything; `after` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub attrs: Vec<Attr>,
    pub line: usize,
}

/// `lane NAME [attrs] { ... }`: a group of items and lanes that can be
/// folded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lane {
    pub name: String,
    pub attrs: Vec<Attr>,
    pub body: Vec<Member>,
    pub line: usize,
}

/// What a lane or the diagram contains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    Item(Item),
    Lane(Lane),
}

/// A reusable `class NAME [attrs];` definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDef {
    pub name: String,
    pub attrs: Vec<Attr>,
    pub line: usize,
}

/// One `gantt { ... }` block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gantt {
    pub id: Option<String>,
    /// Diagram attributes (`title = "..."; unit = ms;`).
    pub attrs: Vec<Attr>,
    pub classes: Vec<ClassDef>,
    pub body: Vec<Member>,
    pub links: Vec<Link>,
}

/// A parsed file: one or more gantt diagrams.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    pub gantts: Vec<Gantt>,
}
