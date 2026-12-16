//! The syntax tree of the state machine DSL.

pub use crate::core::attr::{Attr, attr_value};

/// `state NAME ["label"] [attrs];`: one state of the machine.
#[derive(Debug, Clone, PartialEq)]
pub struct StateDecl {
    pub name: String,
    /// The quoted string after the name; the label defaults to the name.
    pub label: Option<String>,
    pub attrs: Vec<Attr>,
    /// The line the declaration is on (for diagnostics).
    pub line: usize,
}

/// `start NAME;`: marks a state as an initial state.
#[derive(Debug, Clone, PartialEq)]
pub struct StartDecl {
    pub name: String,
    /// The line the statement is on (for diagnostics).
    pub line: usize,
}

/// `A -> B: "event" [attrs];`: one transition.
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub from: String,
    pub to: String,
    /// The quoted string after the colon; `None` for an unlabelled
    /// transition.
    pub label: Option<String>,
    pub attrs: Vec<Attr>,
    /// The line the transition is on (for diagnostics).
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

/// One `state { ... }` block: a state machine.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StateMachine {
    pub id: Option<String>,
    /// Diagram attributes (`direction = vertical;`).
    pub attrs: Vec<Attr>,
    pub classes: Vec<ClassDef>,
    /// The `state` declarations and `start` statements, in source order.
    pub body: Vec<Stmt>,
}

/// One statement of a state machine body.
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    State(StateDecl),
    Start(StartDecl),
    Transition(Transition),
}

/// A parsed file: one or more state machines.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub machines: Vec<StateMachine>,
}
