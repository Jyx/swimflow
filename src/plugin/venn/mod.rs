//! The venn diagram plugin.
//!
//! A venn diagram draws overlapping circles around an inner circle. Each
//! outer circle has a name and an optional **size in percent**; the size
//! decides whether it reaches only the inner circle or also its neighbours.
//! It uses the same font handling, palette and output formats as the other
//! diagram types, all of which come from the core.
//!
//! ```text
//! venn "Skills" {
//!   center "Product team";
//!
//!   Frontend: 100%;
//!   Backend: 80% [color = "#d9f2d9"];
//!   Data: 55%;
//! }
//! ```
//!
//! The whole diagram is drawn as one SVG. There is no runtime: a venn diagram
//! is static.

pub mod ast;
pub mod layout;
pub mod model;
pub mod parser;
pub mod render;

use crate::core::Section;

use super::{DiagramPlugin, DumpKind, PluginError, RenderContext, RenderMode, Rendered};

/// The venn diagram type.
pub struct VennPlugin;

impl VennPlugin {
    fn parse(source: &str) -> Result<ast::Document, PluginError> {
        parser::parse(source)
            .map_err(|e| PluginError::Message(format!("failed to parse the diagram: {e}")))
    }

    fn model(source: &str) -> Result<model::Document, PluginError> {
        model::build(&Self::parse(source)?).map_err(PluginError::Message)
    }
}

impl DiagramPlugin for VennPlugin {
    fn name(&self) -> &'static str {
        "venn"
    }

    fn description(&self) -> &'static str {
        "venn diagrams (overlapping circles sized by a percentage)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["venn"]
    }

    /// A venn diagram is recognized by a `venn` block header: a line that
    /// starts with `venn` and ends with `{` (or names the block in quotes).
    fn detect(&self, source: &str) -> bool {
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("venn") else {
                return false;
            };
            let boundary = rest
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || matches!(c, '{' | '"' | '\''));
            boundary
                && !line.contains("->")
                && (line.ends_with('{') || rest.trim_start().starts_with(['"', '\'']))
        })
    }

    /// The venn diagram is listed after the treemap.
    fn priority(&self) -> u32 {
        45
    }

    /// A starter venn diagram for the live preview.
    fn template(&self) -> &'static str {
        "venn \"new\" {\n  center \"Shared\";\n\n  \"First\": 100%;\n  \
         \"Second\": 80%;\n  \"Third\": 60%;\n}\n"
    }

    fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError> {
        let document = Self::model(context.source)?;
        if document.diagrams.is_empty() {
            return Err(PluginError::Message(
                "the file does not contain a venn diagram".to_string(),
            ));
        }

        let mut sections = Vec::new();
        for (index, diagram) in document.diagrams.iter().enumerate() {
            if diagram.circles.is_empty() {
                return Err(PluginError::Message(
                    "a venn diagram needs at least one circle".to_string(),
                ));
            }
            let id = diagram.id.clone().unwrap_or_else(|| {
                if index == 0 {
                    "default".to_string()
                } else {
                    format!("venn{index}")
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
                for diagram in &document.diagrams {
                    let layout = layout::layout(diagram);
                    out.push_str(&format!("venn {}\n", diagram.id.as_deref().unwrap_or("-")));
                    out.push_str(&format!("  size {}x{}\n", layout.width, layout.height));
                    out.push_str(&format!(
                        "  center {:?} size {} at {},{} r{}\n",
                        layout.center.label,
                        layout.center.size,
                        layout.center.cx,
                        layout.center.cy,
                        layout.center.radius
                    ));
                    for (index, circle) in layout.circles.iter().enumerate() {
                        out.push_str(&format!(
                            "  circle n{} {:?} size {} at {},{} r{}\n",
                            index + 1,
                            circle.label,
                            circle.size,
                            circle.cx,
                            circle.cy,
                            circle.radius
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
            "venn {}\n  center {:?} size {}\n",
            diagram.id.as_deref().unwrap_or("-"),
            diagram.center_label,
            diagram.center_size
        ));
        for circle in &diagram.circles {
            out.push_str(&format!(
                "  circle {:?} size {}\n",
                circle.label, circle.size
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
        VennPlugin.render(&context).expect("render")
    }

    #[test]
    fn detection_needs_a_block_header() {
        let plugin = VennPlugin;
        assert!(plugin.detect("venn \"x\" {\n}\n"));
        assert!(plugin.detect("// c\nvenn {\n}\n"));
        assert!(plugin.detect("venn demo {\n}\n"));
        assert!(!plugin.detect("venn: 1%;\n"));
        assert!(!plugin.detect("vennish {\n}\n"));
        assert!(!plugin.detect("A -> B;\n"));
    }

    #[test]
    fn a_venn_renders_without_a_runtime() {
        let rendered = render(
            "venn { center \"All\"; A: 100%; B: 50%; }",
            RenderMode::Bundle,
        );
        assert!(rendered.sections[0].svg.contains("swimflow-venn"));
        assert!(rendered.sections[0].toolbar.is_empty());
        assert!(rendered.sections[0].scripts.is_empty());
    }

    #[test]
    fn several_venns_get_stable_keys() {
        let rendered = render(
            "venn one { A: 100%; } venn two { B: 100%; }",
            RenderMode::Standalone,
        );
        assert_eq!(rendered.sections.len(), 2);
        assert_eq!(rendered.sections[0].key, "one");
        assert_eq!(rendered.sections[1].key, "two-n1");
    }

    #[test]
    fn an_empty_venn_is_an_error() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext {
            source: "venn { center \"All\"; }",
            path: None,
            options: &options,
            mode: RenderMode::Standalone,
            load: &load,
            pixels: false,
            overlay: &overlay,
        };
        let err = VennPlugin.render(&context).unwrap_err();
        assert!(err.to_string().contains("at least one circle"), "{err}");
    }

    #[test]
    fn the_plugin_dumps_its_model_and_geometry() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new(
            "venn demo { center \"All\"; A: 80%; B; }",
            &options,
            &load,
            &overlay,
        );
        let model = VennPlugin.dump(DumpKind::Model, &context).expect("model");
        assert!(model.contains("center \"All\" size 100"), "{model}");
        assert!(model.contains("circle \"A\" size 80"), "{model}");
        let geometry = VennPlugin
            .dump(DumpKind::Geometry, &context)
            .expect("geometry");
        assert!(geometry.contains("circle n1 \"A\" size 80"), "{geometry}");
    }
}
