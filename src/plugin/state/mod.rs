//! The state machine plugin.
//!
//! A state machine diagram shows the states of a system and the events that
//! move it from one state to another: the kind of diagram UML calls a state
//! chart. A `state` declaration names a state (with an optional label),
//! `start` marks the initial state, `final` marks a final state, and a
//! transition `A -> B: "event"` draws the arrow between two states. States
//! that only appear in a transition are created by it, with their id as the
//! label.
//!
//! ```text
//! state "Order handling" {
//!   class done [fill = "#d9ead3"];
//!
//!   state idle "Awaiting payment";
//!   state paid "Payment received";
//!   state done "Completed" [final];
//!
//!   start idle;
//!   idle -> paid: "pay";
//!   paid -> done: "ship";
//!   paid -> idle: "cancel";
//! }
//! ```
//!
//! The states are laid out in layers along the transitions; a transition
//! back to an earlier state (a cycle) is drawn as a return path. The whole
//! diagram is drawn as one SVG. There is no runtime: a state machine is
//! static.

pub mod ast;
pub mod layout;
pub mod model;
pub mod parser;
pub mod render;

use crate::core::Section;
use crate::text::TextMeasurer;

use super::{DiagramPlugin, DumpKind, PluginError, RenderContext, RenderMode, Rendered};

/// The state machine diagram type.
pub struct StatePlugin;

impl StatePlugin {
    fn parse(source: &str) -> Result<ast::Document, PluginError> {
        parser::parse(source)
            .map_err(|e| PluginError::Message(format!("failed to parse the diagram: {e}")))
    }

    fn model(source: &str) -> Result<model::Document, PluginError> {
        model::build(&Self::parse(source)?).map_err(PluginError::Message)
    }
}

impl DiagramPlugin for StatePlugin {
    fn name(&self) -> &'static str {
        "state"
    }

    fn description(&self) -> &'static str {
        "state machine diagrams (states, events and transitions)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["sm", "state"]
    }

    /// A state machine is recognized by a `state` block header.
    fn detect(&self, source: &str) -> bool {
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("state") else {
                return false;
            };
            let boundary = rest
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || matches!(c, '{' | '"' | '\''));
            boundary
                && !line.contains("->")
                && (line.ends_with('{') || rest.trim_start().starts_with(['"', '\'', '{']))
        })
    }

    /// The state machine is listed after the timing diagram.
    fn priority(&self) -> u32 {
        57
    }

    /// A starter state machine for the live preview.
    fn template(&self) -> &'static str {
        "state \"new\" {\n  state idle \"Idle\";\n  state running \"Running\";\n  \
         state done \"Done\" [final];\n\n  start idle;\n  \
         idle -> running: \"start\";\n  running -> idle: \"pause\";\n  \
         running -> done: \"stop\";\n}\n"
    }

    fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError> {
        let document = Self::model(context.source)?;
        if document.diagrams.is_empty() {
            return Err(PluginError::Message(
                "the file does not contain a state machine".to_string(),
            ));
        }

        let mut sections = Vec::new();
        for (index, diagram) in document.diagrams.iter().enumerate() {
            let id = diagram.id.clone().unwrap_or_else(|| {
                if index == 0 {
                    "default".to_string()
                } else {
                    format!("state{index}")
                }
            });
            let key = if index == 0 {
                id.clone()
            } else {
                format!("{id}-n{index}")
            };

            // In a bundle the font is embedded once, in the page CSS, and the
            // XML doctype does not belong in an HTML document.
            let mut options = context.options.clone();
            if context.mode == RenderMode::Bundle {
                options.embed_font = false;
                options.nodoctype = true;
            }
            let svg = render::render(diagram, &options);
            sections.push(Section::new(key, id, svg));
        }

        Ok(Rendered {
            sections,
            warnings: Vec::new(),
            root: None,
        })
    }

    fn dump(&self, kind: DumpKind, context: &RenderContext<'_>) -> Result<String, PluginError> {
        let document = Self::model(context.source)?;
        match kind {
            DumpKind::Ast => {
                let ast = Self::parse(context.source)?;
                Ok(format!("{ast:#?}"))
            }
            DumpKind::Model => Ok(dump_model(&document)),
            DumpKind::Geometry => {
                let mut out = String::new();
                let mut text = TextMeasurer::from_spec(&context.options.font);
                for diagram in &document.diagrams {
                    let layout = layout::layout(diagram, &mut text);
                    out.push_str(&format!("state {}\n", diagram.id.as_deref().unwrap_or("-")));
                    out.push_str(&format!(
                        "  size {}x{} direction {}\n",
                        layout.width,
                        layout.height,
                        match diagram.direction {
                            model::Direction::Horizontal => "horizontal",
                            model::Direction::Vertical => "vertical",
                        }
                    ));
                    for (index, node) in layout.nodes.iter().enumerate() {
                        out.push_str(&format!(
                            "  state st{} {:?} {:?} layer {} x {} y {} {}x{}\n",
                            index,
                            node.label,
                            if node.is_final {
                                "final"
                            } else if node.is_start {
                                "initial"
                            } else {
                                "-"
                            },
                            node.layer,
                            node.x,
                            node.y,
                            node.width,
                            node.height
                        ));
                    }
                    for (index, edge) in layout.edges.iter().enumerate() {
                        out.push_str(&format!(
                            "  edge e{} st{} -> st{} {:?}\n",
                            index,
                            edge.from,
                            edge.to,
                            match edge.kind {
                                layout::EdgeKind::Forward => "forward",
                                layout::EdgeKind::Same => "same",
                                layout::EdgeKind::Back => "back",
                                layout::EdgeKind::SelfLoop => "self",
                            }
                        ));
                    }
                    for start in &layout.starts {
                        out.push_str(&format!(
                            "  start st{} dot {} {}\n",
                            start.state, start.dot.0, start.dot.1
                        ));
                    }
                }
                Ok(out)
            }
        }
    }
}

fn dump_model(document: &model::Document) -> String {
    let mut out = String::new();
    for diagram in &document.diagrams {
        out.push_str(&format!(
            "state {} ({} states, {} transitions)\n",
            diagram.id.as_deref().unwrap_or("-"),
            diagram.states.len(),
            diagram.transitions.len()
        ));
        for (index, state) in diagram.states.iter().enumerate() {
            let mut notes = Vec::new();
            if state.is_start {
                notes.push("initial");
            }
            if state.is_final() {
                notes.push("final");
            }
            let notes = if notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", notes.join(", "))
            };
            out.push_str(&format!(
                "  state st{} {:?} {:?}{notes}\n",
                index, state.name, state.label
            ));
        }
        for (index, tr) in diagram.transitions.iter().enumerate() {
            match &tr.label {
                Some(label) => out.push_str(&format!(
                    "  transition e{} st{} -> st{} {label:?}\n",
                    index, tr.from, tr.to
                )),
                None => out.push_str(&format!(
                    "  transition e{} st{} -> st{}\n",
                    index, tr.from, tr.to
                )),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::LoadOptions;
    use crate::core::overlay::Overlay;
    use crate::render::RenderOptions;

    fn render(source: &str, mode: RenderMode) -> Rendered {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext {
            source,
            path: None,
            options: &options,
            mode,
            load: &load,
            pixels: false,
            overlay: &overlay,
        };
        StatePlugin.render(&context).expect("render")
    }

    #[test]
    fn detection_needs_a_block_header() {
        let plugin = StatePlugin;
        assert!(plugin.detect("state \"x\" {\n}\n"));
        assert!(plugin.detect("// c\nstate {\n}\n"));
        assert!(plugin.detect("state demo {\n}\n"));
        assert!(!plugin.detect("state idle \"x\";\n"));
        assert!(!plugin.detect("stateful {\n}\n"));
        assert!(!plugin.detect("A -> B;\n"));
    }

    #[test]
    fn a_state_machine_renders_without_a_runtime() {
        let rendered = render("state { a -> b; }", RenderMode::Bundle);
        assert!(rendered.sections[0].svg.contains("swimflow-state"));
        assert!(rendered.sections[0].toolbar.is_empty());
        assert!(rendered.sections[0].scripts.is_empty());
    }

    #[test]
    fn several_machines_get_stable_keys() {
        let rendered = render(
            "state one { a -> b; } state two { c -> d; }",
            RenderMode::Standalone,
        );
        assert_eq!(rendered.sections.len(), 2);
        assert_eq!(rendered.sections[0].key, "one");
        assert_eq!(rendered.sections[1].key, "two-n1");
    }

    #[test]
    fn an_empty_machine_is_an_error() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext {
            source: "state { class x [color = red]; }",
            path: None,
            options: &options,
            mode: RenderMode::Standalone,
            load: &load,
            pixels: false,
            overlay: &overlay,
        };
        let err = StatePlugin.render(&context).unwrap_err();
        assert!(err.to_string().contains("state"), "{err}");
    }

    #[test]
    fn the_plugin_dumps_its_model_and_geometry() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new(
            "state demo { start idle; idle -> busy: \"go\"; state busy [final]; }",
            &options,
            &load,
            &overlay,
        );
        let model = StatePlugin.dump(DumpKind::Model, &context).expect("model");
        assert!(model.contains("state st0 \"idle\""), "{model}");
        assert!(model.contains("initial"), "{model}");
        assert!(model.contains("transition e0 st0 -> st1 \"go\""), "{model}");
        let geometry = StatePlugin
            .dump(DumpKind::Geometry, &context)
            .expect("geometry");
        assert!(geometry.contains("state st1 \"busy\""), "{geometry}");
        assert!(geometry.contains("edge e0 st0 -> st1"), "{geometry}");
        assert!(geometry.contains("start st0"), "{geometry}");
    }
}
