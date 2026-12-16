//! The resolved state machine model: states and transitions by index.
//!
//! The model decides what the source means:
//!
//! * a state is declared with `state NAME ["label"] [attrs];`, or it appears
//!   for the first time in a `start` or a transition and is then created
//!   with its id as the label; a later declaration updates the label and
//!   adds its attributes;
//! * `start NAME;` marks a state as initial (a machine may have more than
//!   one);
//! * a transition `A -> B: "event"` connects two states, which do not have
//!   to be declared;
//! * `final` (bare, or `= true`) marks a state as a final state.
//!
//! It also resolves the classes: `class = NAME` expands into the attributes
//! of the class definition, and the explicit ones win.

use std::collections::BTreeMap;

use super::ast::{self, Attr, attr_value};
use crate::core::flag;

/// Which way the layers of the machine flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    /// The layers are columns, left to right (the default).
    #[default]
    Horizontal,
    /// The layers are rows, top to bottom.
    Vertical,
}

/// One resolved state.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub name: String,
    pub label: String,
    /// The resolved attributes: the declaration's, in source order.
    pub attrs: Vec<Attr>,
    /// Whether a `start` statement names this state.
    pub is_start: bool,
    /// The line the state first appears on (for diagnostics).
    pub line: usize,
}

impl State {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// Whether the state is a final state (`final`).
    pub fn is_final(&self) -> bool {
        self.attrs
            .iter()
            .rev()
            .find(|attr| attr.key == "final")
            .is_some_and(|attr| flag(attr.value.as_deref()))
    }
}

/// One resolved transition.
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    /// The index of the source state.
    pub from: usize,
    /// The index of the target state.
    pub to: usize,
    pub label: Option<String>,
    /// The resolved attributes of the transition.
    pub attrs: Vec<Attr>,
    /// The line the transition is on (for diagnostics).
    pub line: usize,
}

impl Transition {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// One resolved state machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    pub id: Option<String>,
    pub attrs: Vec<Attr>,
    /// The states, in order of first appearance.
    pub states: Vec<State>,
    /// The transitions, in source order.
    pub transitions: Vec<Transition>,
    pub direction: Direction,
}

impl Diagram {
    /// The value of the diagram attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The name of state `index`.
    pub fn name(&self, index: usize) -> &str {
        &self.states[index].name
    }
}

/// A parsed file with every machine resolved.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub diagrams: Vec<Diagram>,
}

/// Build the resolved model of a parsed document.
pub fn build(document: &ast::Document) -> Result<Document, String> {
    let mut diagrams = Vec::new();
    for machine in &document.machines {
        diagrams.push(build_one(machine)?);
    }
    Ok(Document { diagrams })
}

fn build_one(machine: &ast::StateMachine) -> Result<Diagram, String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut classes: BTreeMap<&str, &[Attr]> = BTreeMap::new();
    for class in &machine.classes {
        if !seen.insert(class.name.as_str()) {
            return Err(format!(
                "line {}: class {:?} is defined twice",
                class.line, class.name
            ));
        }
        classes.insert(&class.name, &class.attrs);
    }

    let direction = match attr_value(&machine.attrs, "direction") {
        None | Some("horizontal") => Direction::Horizontal,
        Some("vertical") => Direction::Vertical,
        Some(value) => {
            return Err(format!(
                "unknown direction {value:?}; use \"horizontal\" or \"vertical\""
            ));
        }
    };

    let mut states: Vec<State> = Vec::new();
    let mut index: BTreeMap<&str, usize> = BTreeMap::new();
    let mut transitions: Vec<Transition> = Vec::new();

    for stmt in &machine.body {
        match stmt {
            ast::Stmt::State(decl) => {
                let attrs = resolve_attrs(&decl.attrs, &classes, decl.line)?;
                let at = ensure(&decl.name, decl.line, &mut states, &mut index);
                if let Some(label) = &decl.label {
                    states[at].label = label.clone();
                }
                states[at].attrs.extend(attrs);
            }
            ast::Stmt::Start(decl) => {
                let at = ensure(&decl.name, decl.line, &mut states, &mut index);
                states[at].is_start = true;
            }
            ast::Stmt::Transition(tr) => {
                let attrs = resolve_attrs(&tr.attrs, &classes, tr.line)?;
                let from = ensure(&tr.from, tr.line, &mut states, &mut index);
                let to = ensure(&tr.to, tr.line, &mut states, &mut index);
                transitions.push(Transition {
                    from,
                    to,
                    label: tr.label.clone(),
                    attrs,
                    line: tr.line,
                });
            }
        }
    }

    if states.is_empty() {
        return Err("a state machine needs at least one state".to_string());
    }

    Ok(Diagram {
        id: machine.id.clone(),
        attrs: machine.attrs.clone(),
        states,
        transitions,
        direction,
    })
}

/// The state `name`, created with its id as the label when it appears for
/// the first time.
fn ensure<'a>(
    name: &'a str,
    line: usize,
    states: &mut Vec<State>,
    index: &mut BTreeMap<&'a str, usize>,
) -> usize {
    if let Some(&at) = index.get(name) {
        return at;
    }
    let at = states.len();
    states.push(State {
        name: name.to_string(),
        label: name.to_string(),
        attrs: Vec::new(),
        is_start: false,
        line,
    });
    index.insert(name, at);
    at
}

/// Expand `class = NAME` into the class attributes (the explicit ones win).
fn resolve_attrs(
    attrs: &[Attr],
    classes: &BTreeMap<&str, &[Attr]>,
    line: usize,
) -> Result<Vec<Attr>, String> {
    let mut out = Vec::new();
    for attr in attrs {
        if attr.key == "class" {
            let name = attr.value.as_deref().unwrap_or_default();
            let class = classes
                .get(name)
                .ok_or_else(|| format!("line {line}: unknown class {name:?}"))?;
            out.splice(0..0, class.iter().cloned());
        }
        out.push(attr.clone());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::parser::parse;
    use super::*;

    fn built(source: &str) -> Diagram {
        let ast = parse(source).unwrap();
        build(&ast).unwrap().diagrams.remove(0)
    }

    fn build_err(source: &str) -> String {
        let ast = parse(source).unwrap();
        build(&ast).unwrap_err()
    }

    #[test]
    fn states_are_resolved_in_order_of_first_appearance() {
        let d = built(
            "state { start idle; idle -> paid: \"pay\"; \
             state paid \"Payment received\"; }",
        );
        assert_eq!(d.states.len(), 2);
        assert_eq!(d.states[0].name, "idle");
        assert_eq!(d.states[0].label, "idle");
        assert!(d.states[0].is_start);
        assert_eq!(d.states[1].name, "paid");
        // The later declaration updates the label.
        assert_eq!(d.states[1].label, "Payment received");
        assert_eq!(d.transitions.len(), 1);
        assert_eq!((d.transitions[0].from, d.transitions[0].to), (0, 1));
        assert_eq!(d.transitions[0].label.as_deref(), Some("pay"));
    }

    #[test]
    fn a_declaration_may_come_first_and_be_updated() {
        let d = built("state { state a \"A\"; a -> b; state a \"Apple\" [final]; }");
        assert_eq!(d.states.len(), 2);
        assert_eq!(d.states[0].label, "Apple");
        assert!(d.states[0].is_final());
    }

    #[test]
    fn self_transitions_are_allowed() {
        let d = built("state { a -> a: \"retry\"; }");
        assert_eq!(d.transitions.len(), 1);
        assert_eq!((d.transitions[0].from, d.transitions[0].to), (0, 0));
    }

    #[test]
    fn the_direction_is_read_and_checked() {
        assert_eq!(built("state { a -> b; }").direction, Direction::Horizontal);
        assert_eq!(
            built("state { direction = vertical; a -> b; }").direction,
            Direction::Vertical
        );
        let err = build_err("state { direction = sideways; a -> b; }");
        assert!(err.contains("direction"), "{err}");
        assert!(err.contains("horizontal"), "{err}");
    }

    #[test]
    fn classes_are_expanded_and_the_explicit_ones_win() {
        let d = built(
            "state { class done [color = \"#d9ead3\"]; \
             state done \"Done\" [class = done, color = red]; }",
        );
        let attrs = &d.states[0].attrs;
        assert_eq!(attrs.len(), 3);
        assert_eq!(attrs.last().unwrap().value.as_deref(), Some("red"));
    }

    #[test]
    fn problems_are_reported_with_the_line() {
        let err = build_err("state {\n  state a [class = nope];\n}");
        assert!(err.contains("line 2"), "{err}");
        assert!(err.contains("unknown class"), "{err}");

        let err = build_err("state { class A; class A; a -> b; }");
        assert!(err.contains("twice"), "{err}");

        let err = build_err("state { }");
        assert!(err.contains("at least one state"), "{err}");
    }
}
