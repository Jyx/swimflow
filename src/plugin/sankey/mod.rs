//! The sankey diagram plugin.
//!
//! A sankey diagram shows how a quantity splits and merges as it moves from
//! left to right. Every flow is written as `source -> target: value`; the
//! thickness of the link follows the value, and the height of a node follows
//! the larger of what enters and what leaves it. It uses the same font
//! handling, palette and output formats as the other diagram types, all of
//! which come from the core.
//!
//! ```text
//! sankey "Energy" {
//!   Coal -> Power: 30;
//!   Gas -> Power: 20;
//!   Power -> Homes: 35;
//!   Power -> Industry: 15;
//! }
//! ```
//!
//! The whole diagram is drawn as one SVG. There is no runtime: a sankey
//! diagram is static.

pub mod ast;
pub mod layout;
pub mod model;
pub mod parser;
pub mod render;

use crate::core::Section;
use crate::core::svg;

use super::{DiagramPlugin, DumpKind, PluginError, RenderContext, RenderMode, Rendered};

/// The sankey diagram type.
pub struct SankeyPlugin;

impl SankeyPlugin {
    fn parse(source: &str) -> Result<ast::Document, PluginError> {
        parser::parse(source)
            .map_err(|e| PluginError::Message(format!("failed to parse the diagram: {e}")))
    }

    fn model(source: &str) -> Result<model::Document, PluginError> {
        model::build(&Self::parse(source)?).map_err(PluginError::Message)
    }
}

impl DiagramPlugin for SankeyPlugin {
    fn name(&self) -> &'static str {
        "sankey"
    }

    fn description(&self) -> &'static str {
        "sankey diagrams (flows whose thickness follows a value)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["skey", "sankey"]
    }

    /// A sankey diagram is recognized by a `sankey` block header: a line that
    /// starts with `sankey` and ends with `{` (or names the block in quotes).
    fn detect(&self, source: &str) -> bool {
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("sankey") else {
                return false;
            };
            let boundary = rest
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || matches!(c, '{' | '"' | '\''));
            boundary
                && (line.ends_with('{')
                    || rest.trim_start().starts_with('{')
                    || rest.contains(" {"))
        })
    }

    /// The sankey is listed after the euler diagram.
    fn priority(&self) -> u32 {
        47
    }

    /// A starter sankey diagram for the live preview.
    fn template(&self) -> &'static str {
        "sankey \"new\" {\n  \"Source\" -> \"Middle\": 30;\n  \"Other\" -> \"Middle\": 20;\n  \
         \"Middle\" -> \"First use\": 35;\n  \"Middle\" -> \"Second use\": 15;\n}\n"
    }

    fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError> {
        let document = Self::model(context.source)?;
        if document.diagrams.is_empty() {
            return Err(PluginError::Message(
                "the file does not contain a sankey diagram".to_string(),
            ));
        }

        let mut sections = Vec::new();
        for (index, diagram) in document.diagrams.iter().enumerate() {
            let id = diagram.id.clone().unwrap_or_else(|| {
                if index == 0 {
                    "default".to_string()
                } else {
                    format!("sankey{index}")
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
            let svg = render::render(diagram, &options).map_err(PluginError::Message)?;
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
                let mut text = crate::text::TextMeasurer::from_spec(&context.options.font);
                for diagram in &document.diagrams {
                    // The same measured gutters the SVG uses.
                    let layout = layout::layout_measured(diagram, &mut text)
                        .map_err(PluginError::Message)?;
                    out.push_str(&format!(
                        "sankey {}\n",
                        diagram.id.as_deref().unwrap_or("-")
                    ));
                    out.push_str(&format!("  size {}x{}\n", layout.width, layout.height));
                    for (index, node) in layout.nodes.iter().enumerate() {
                        out.push_str(&format!(
                            "  node n{} layer {} {:?} in {} out {} at {},{} {}x{}\n",
                            index,
                            node.layer,
                            node.label,
                            model::format_value(node.value_in),
                            model::format_value(node.value_out),
                            svg::fmt(node.x),
                            svg::fmt(node.y),
                            svg::fmt(node.width),
                            svg::fmt(node.height),
                        ));
                    }
                    for (index, flow) in layout.flows.iter().enumerate() {
                        out.push_str(&format!(
                            "  flow f{} n{} -> n{} value {} thickness {}\n",
                            index,
                            flow.source,
                            flow.target,
                            model::format_value(flow.value),
                            svg::fmt(flow.thickness),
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
            "sankey {}\n",
            diagram.id.as_deref().unwrap_or("-")
        ));
        for (index, node) in diagram.nodes.iter().enumerate() {
            out.push_str(&format!(
                "  node n{} {:?} in {} out {}\n",
                index, node.label, node.value_in, node.value_out
            ));
        }
        for flow in &diagram.flows {
            out.push_str(&format!(
                "  flow n{} -> n{} value {}\n",
                flow.source, flow.target, flow.value
            ));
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
        SankeyPlugin.render(&context).expect("render")
    }

    #[test]
    fn detection_needs_a_block_header() {
        let plugin = SankeyPlugin;
        assert!(plugin.detect("sankey \"x\" {\n}\n"));
        assert!(plugin.detect("// c\nsankey {\n}\n"));
        assert!(plugin.detect("sankey demo {\n}\n"));
        assert!(!plugin.detect("sankey: 1;\n"));
        assert!(!plugin.detect("sankeyish {\n}\n"));
        assert!(!plugin.detect("A -> B;\n"));
    }

    #[test]
    fn a_sankey_renders_without_a_runtime() {
        let rendered = render("sankey { A -> B: 2; }", RenderMode::Bundle);
        assert!(rendered.sections[0].svg.contains("swimflow-sankey"));
        assert!(rendered.sections[0].toolbar.is_empty());
        assert!(rendered.sections[0].scripts.is_empty());
    }

    #[test]
    fn several_sankeys_get_stable_keys() {
        let rendered = render(
            "sankey one { A -> B: 1; } sankey two { C -> D: 2; }",
            RenderMode::Standalone,
        );
        assert_eq!(rendered.sections.len(), 2);
        assert_eq!(rendered.sections[0].key, "one");
        assert_eq!(rendered.sections[1].key, "two-n1");
    }

    #[test]
    fn an_empty_sankey_is_an_error() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext {
            source: "sankey { A; }",
            path: None,
            options: &options,
            mode: RenderMode::Standalone,
            load: &load,
            pixels: false,
            overlay: &overlay,
        };
        let err = SankeyPlugin.render(&context).unwrap_err();
        assert!(err.to_string().contains("at least one flow"), "{err}");
    }

    #[test]
    fn a_cycle_is_reported() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new(
            "sankey { A -> B: 1; B -> A: 1; }",
            &options,
            &load,
            &overlay,
        );
        let err = SankeyPlugin.render(&context).unwrap_err();
        assert!(err.to_string().contains("cycle"), "{err}");
    }

    #[test]
    fn the_plugin_dumps_its_model_and_geometry() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new("sankey demo { A -> B: 2; }", &options, &load, &overlay);
        let model = SankeyPlugin.dump(DumpKind::Model, &context).expect("model");
        assert!(model.contains("node n0 \"A\""), "{model}");
        assert!(model.contains("flow n0 -> n1 value 2"), "{model}");
        let geometry = SankeyPlugin
            .dump(DumpKind::Geometry, &context)
            .expect("geometry");
        assert!(geometry.contains("node n1 layer 1"), "{geometry}");
        assert!(geometry.contains("flow f0 n0 -> n1"), "{geometry}");
    }
}
