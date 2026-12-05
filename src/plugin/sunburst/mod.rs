//! The sunburst diagram plugin.
//!
//! A sunburst draws a hierarchy as rings: the root is the center circle and
//! every deeper level is an annular ring. A node's angular span is its share
//! of its parent, so the areas follow the same numbers as a treemap. It uses
//! the same font handling, palette and output formats as the other diagram
//! types, all of which come from the core.
//!
//! ```text
//! sunburst "Budget" {
//!   root "Monthly budget";
//!
//!   Housing: 1500 {
//!     Rent: 1000;
//!     Utilities: 500;
//!   }
//!   Food: 600;
//!   Savings: 400;
//! }
//! ```
//!
//! The whole sunburst is drawn as one SVG. In an HTML bundle a small script
//! (`runtime.js`) lets the user click a segment to make it the center, with
//! the children around it; a **Reset view** button and a click on the center
//! go back.

pub mod ast;
pub mod layout;
pub mod model;
pub mod parser;
pub mod render;

use crate::core::Section;

use super::{DiagramPlugin, DumpKind, PluginError, RenderContext, RenderMode, Rendered};

/// The script that drills into a segment in an HTML bundle.
const RUNTIME: &str = include_str!("runtime.js");

/// The button in the page bar of an HTML bundle that returns to the root.
const RESET: &str = "<div class=\"swimflow-toolbar\">\
<button type=\"button\" class=\"sunburst-reset\" disabled>Reset view</button></div>\n";

/// The sunburst diagram type.
pub struct SunburstPlugin;

impl SunburstPlugin {
    fn parse(source: &str) -> Result<ast::Document, PluginError> {
        parser::parse(source)
            .map_err(|e| PluginError::Message(format!("failed to parse the diagram: {e}")))
    }

    fn model(source: &str) -> Result<model::Document, PluginError> {
        model::build(&Self::parse(source)?).map_err(PluginError::Message)
    }
}

impl DiagramPlugin for SunburstPlugin {
    fn name(&self) -> &'static str {
        "sunburst"
    }

    fn description(&self) -> &'static str {
        "sunburst diagrams (nested rings sized by a number)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["sbrst", "sunburst"]
    }

    /// A sunburst is recognized by a `sunburst` block header: a line that
    /// starts with `sunburst` and ends with `{` (or names the block in
    /// quotes).
    fn detect(&self, source: &str) -> bool {
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("sunburst") else {
                return false;
            };
            let boundary = rest
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || matches!(c, '{' | '"' | '\''));
            boundary
                && !line.contains("->")
                && (line.ends_with('{')
                    || rest.trim_start().starts_with('{')
                    || rest.contains(" {"))
        })
    }

    /// The sunburst is listed after the sankey.
    fn priority(&self) -> u32 {
        48
    }

    /// A starter sunburst for the live preview.
    fn template(&self) -> &'static str {
        "sunburst \"new\" {\n  root \"Root\";\n\n  \"First\": 60;\n  \
         \"Second\": 30 {\n    \"Part A\": 20;\n    \"Part B\": 10;\n  }\n  \
         \"Third\": 10;\n}\n"
    }

    fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError> {
        let document = Self::model(context.source)?;
        if document.diagrams.is_empty() {
            return Err(PluginError::Message(
                "the file does not contain a sunburst diagram".to_string(),
            ));
        }

        let mut sections = Vec::new();
        for (index, diagram) in document.diagrams.iter().enumerate() {
            let id = diagram.id.clone().unwrap_or_else(|| {
                if index == 0 {
                    "default".to_string()
                } else {
                    format!("sunburst{index}")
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
            let focus = context
                .options
                .view
                .focus
                .get(&key)
                .copied()
                .filter(|index| *index == 0 || layout::node_at(diagram, *index).is_some());
            let svg = if context.mode == RenderMode::Bundle {
                // The bundle keeps every node so the runtime can drill into
                // any of them; `data-focus` opens it at the previewed node.
                render::render_bundle(diagram, &options, focus)
            } else {
                match focus {
                    Some(index) if index > 0 => render::render_focused(diagram, &options, index),
                    _ => render::render(diagram, &options),
                }
            };
            let mut section = Section::new(key, id, svg);
            if context.mode == RenderMode::Bundle && section.svg.contains("sunburst-depth-1") {
                section = section.with_script(RUNTIME).with_toolbar(RESET);
            }
            sections.push(section);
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
                for diagram in &document.diagrams {
                    let layout = layout::layout(diagram);
                    out.push_str(&format!(
                        "sunburst {}\n",
                        diagram.id.as_deref().unwrap_or("-")
                    ));
                    out.push_str(&format!(
                        "  size {}x{} center {},{} radius {}\n",
                        layout.width, layout.height, layout.cx, layout.cy, layout.radius
                    ));
                    for (index, node) in layout.nodes.iter().enumerate() {
                        out.push_str(&format!(
                            "  node n{} depth {} {:?} value {} angle {:.4}..{:.4} r{}..{}\n",
                            index,
                            node.depth,
                            node.label,
                            node.value,
                            node.angle_start,
                            node.angle_end,
                            node.r0,
                            node.r1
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
            "sunburst {}\n  root {:?} value {}\n",
            diagram.id.as_deref().unwrap_or("-"),
            diagram.label,
            diagram.weight
        ));
        dump_nodes(&diagram.children, 1, &mut out);
    }
    out
}

fn dump_nodes(nodes: &[model::Node], depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    for node in nodes {
        out.push_str(&format!(
            "{indent}node {:?} value {}\n",
            node.label, node.weight
        ));
        dump_nodes(&node.children, depth + 1, out);
    }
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
        SunburstPlugin.render(&context).expect("render")
    }

    #[test]
    fn detection_needs_a_block_header() {
        let plugin = SunburstPlugin;
        assert!(plugin.detect("sunburst \"x\" {\n}\n"));
        assert!(plugin.detect("// c\nsunburst {\n}\n"));
        assert!(plugin.detect("sunburst demo {\n}\n"));
        assert!(!plugin.detect("sunburst: 1;\n"));
        assert!(!plugin.detect("sunburstish {\n}\n"));
        assert!(!plugin.detect("A -> B;\n"));
    }

    #[test]
    fn a_bundle_gets_the_drilldown_runtime_and_a_file_does_not() {
        let bundle = render("sunburst { A: 1; }", RenderMode::Bundle);
        assert!(bundle.sections[0].svg.contains("swimflow-sunburst"));
        assert!(bundle.sections[0].toolbar.contains("sunburst-reset"));
        assert!(
            bundle.sections[0]
                .scripts
                .iter()
                .any(|script| script.contains("swimflowSunburst"))
        );

        let file = render("sunburst { A: 1; }", RenderMode::Standalone);
        assert!(file.sections[0].toolbar.is_empty());
        assert!(file.sections[0].scripts.is_empty());
    }

    #[test]
    fn several_sunbursts_get_stable_keys() {
        let rendered = render(
            "sunburst one { A: 1; } sunburst two { B: 2; }",
            RenderMode::Standalone,
        );
        assert_eq!(rendered.sections.len(), 2);
        assert_eq!(rendered.sections[0].key, "one");
        assert_eq!(rendered.sections[1].key, "two-n1");
    }

    #[test]
    fn the_plugin_dumps_its_model_and_geometry() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new(
            "sunburst demo { root \"All\"; A: 2 { A1: 1; A2: 1; } B: 1; }",
            &options,
            &load,
            &overlay,
        );
        let model = SunburstPlugin
            .dump(DumpKind::Model, &context)
            .expect("model");
        assert!(model.contains("root \"All\" value 3"), "{model}");
        assert!(model.contains("node \"A\" value 2"), "{model}");
        let geometry = SunburstPlugin
            .dump(DumpKind::Geometry, &context)
            .expect("geometry");
        assert!(geometry.contains("node n1 depth 1 \"A\""), "{geometry}");
        assert!(geometry.contains("angle"), "{geometry}");
    }
}
