//! The pie chart plugin.
//!
//! A pie divides a circle into one slice per item, each spanning its share of
//! the total (`Rent: 1200;`). `donut = true;` punches a hole and draws the
//! label and the total in the center. A legend block repeats the colour,
//! value and percent of every slice on the side of the circle its `legend
//! [position = …]` statement chooses (below by default), so a slice too thin
//! for text is still readable. It uses the same font handling, palette and
//! output formats as the other diagram types, all of which come from the core.
//!
//! ```text
//! pie "Budget" {
//!   Rent: 1200;
//!   Food: 600;
//!   Savings: 400;
//! }
//! ```
//!
//! Static like the venn and the sankey: no runtime and no toolbar.

pub mod ast;
pub mod layout;
pub mod model;
pub mod parser;
pub mod render;

use crate::core::Section;

use super::{DiagramPlugin, DumpKind, PluginError, RenderContext, RenderMode, Rendered};

/// The pie chart type.
pub struct PiePlugin;

impl PiePlugin {
    fn parse(source: &str) -> Result<ast::Document, PluginError> {
        parser::parse(source)
            .map_err(|e| PluginError::Message(format!("failed to parse the diagram: {e}")))
    }

    fn model(source: &str) -> Result<model::Document, PluginError> {
        model::build(&Self::parse(source)?).map_err(PluginError::Message)
    }
}

impl DiagramPlugin for PiePlugin {
    fn name(&self) -> &'static str {
        "pie"
    }

    fn description(&self) -> &'static str {
        "pie charts (slices sized by a number)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["pie", "piechart"]
    }

    /// A pie is recognized by a `pie` block header: a line that starts with
    /// `pie` and ends with `{` (or names the block in quotes).
    fn detect(&self, source: &str) -> bool {
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("pie") else {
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

    /// The pie is listed after the sunburst.
    fn priority(&self) -> u32 {
        49
    }

    /// A starter pie for the live preview.
    fn template(&self) -> &'static str {
        "pie \"new\" {\n  \"First\": 40;\n  \"Second\": 30;\n  \"Third\": 30;\n}\n"
    }

    fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError> {
        let document = Self::model(context.source)?;
        if document.diagrams.is_empty() {
            return Err(PluginError::Message(
                "the file does not contain a pie diagram".to_string(),
            ));
        }

        let mut sections = Vec::new();
        for (index, diagram) in document.diagrams.iter().enumerate() {
            let id = diagram.id.clone().unwrap_or_else(|| {
                if index == 0 {
                    "default".to_string()
                } else {
                    format!("pie{index}")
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
                    out.push_str(&format!("pie {}\n", diagram.id.as_deref().unwrap_or("-")));
                    out.push_str(&format!(
                        "  size {}x{} center {},{} radius {} hole {}\n",
                        layout.width,
                        layout.height,
                        layout.cx,
                        layout.cy,
                        layout.radius,
                        layout.hole
                    ));
                    for (index, slice) in layout.slices.iter().enumerate() {
                        out.push_str(&format!(
                            "  slice n{} {:?} value {} percent {:.4} angle {:.4}..{:.4}\n",
                            index,
                            slice.label,
                            slice.value,
                            slice.percent,
                            slice.angle_start,
                            slice.angle_end
                        ));
                    }
                    if let Some(legend) = &layout.legend {
                        out.push_str(&format!(
                            "  legend at {},{} rows {} text {} wide {} title {}\n",
                            legend.x,
                            legend.y,
                            layout.slices.len(),
                            legend.text_x,
                            legend.text_width,
                            legend.title.as_deref().unwrap_or("-")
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
            "pie {}\n  center {:?} total {}\n",
            diagram.id.as_deref().unwrap_or("-"),
            diagram.label,
            diagram.total
        ));
        for slice in &diagram.slices {
            out.push_str(&format!(
                "  slice {:?} value {}\n",
                slice.label, slice.weight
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
        PiePlugin.render(&context).expect("render")
    }

    #[test]
    fn detection_needs_a_block_header() {
        let plugin = PiePlugin;
        assert!(plugin.detect("pie \"x\" {\n}\n"));
        assert!(plugin.detect("// c\npie {\n}\n"));
        assert!(plugin.detect("pie demo {\n}\n"));
        assert!(!plugin.detect("pie: 1;\n"));
        assert!(!plugin.detect("pier {\n}\n"));
        assert!(!plugin.detect("A -> B;\n"));
    }

    #[test]
    fn a_static_diagram_gets_no_runtime_or_toolbar() {
        let bundle = render("pie { A: 1; }", RenderMode::Bundle);
        assert!(bundle.sections[0].svg.contains("swimflow-pie"));
        assert!(bundle.sections[0].toolbar.is_empty());
        assert!(bundle.sections[0].scripts.is_empty());

        let file = render("pie { A: 1; }", RenderMode::Standalone);
        assert!(file.sections[0].toolbar.is_empty());
        assert!(file.sections[0].scripts.is_empty());
    }

    #[test]
    fn several_pies_get_stable_keys() {
        let rendered = render(
            "pie one { A: 1; } pie two { B: 2; }",
            RenderMode::Standalone,
        );
        assert_eq!(rendered.sections.len(), 2);
        assert_eq!(rendered.sections[0].key, "one");
        assert_eq!(rendered.sections[1].key, "two-n1");
    }

    #[test]
    fn a_pie_without_a_positive_slice_reports_it() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new("pie empty { A: 0; }", &options, &load, &overlay);
        let err = PiePlugin.render(&context).expect_err("rejected");
        assert!(err.to_string().contains("no slice"), "{err}");
    }

    #[test]
    fn the_plugin_dumps_its_model_and_geometry() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new(
            "pie demo { root \"All\"; A: 2; B: 2; }",
            &options,
            &load,
            &overlay,
        );
        let model = PiePlugin.dump(DumpKind::Model, &context).expect("model");
        assert!(model.contains("center \"All\" total 4"), "{model}");
        assert!(model.contains("slice \"A\" value 2"), "{model}");
        let geometry = PiePlugin
            .dump(DumpKind::Geometry, &context)
            .expect("geometry");
        assert!(geometry.contains("slice n0 \"A\""), "{geometry}");
        assert!(geometry.contains("percent 50"), "{geometry}");
        assert!(geometry.contains("legend"), "{geometry}");
    }
}
