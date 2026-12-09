//! The timing diagram plugin.
//!
//! A timing diagram shows the waveforms of digital signals over time: the
//! kind you see in a microcontroller datasheet for SPI, I2C or a bus. Each
//! signal is a row with its name on the left; a `clock` is a periodic square
//! wave and a `signal` is a hand-written waveform of levels (`0`, `1`, `X`,
//! `Z` or a quoted bus value) held for a duration. A `marker` annotates a
//! time with a dashed line.
//!
//! ```text
//! timing "SPI write" {
//!   unit = ns;
//!   clock SCLK [period = 2];
//!   signal CS {
//!     1 for 2;
//!     0 for 18;
//!     1 for 2;
//!   }
//!   signal MOSI {
//!     X for 2;
//!     1 for 2;
//!     0 for 2;
//!     X for 16;
//!   }
//! }
//! ```
//!
//! The whole diagram is drawn as one SVG. There is no runtime: a timing
//! diagram is static.

pub mod ast;
pub mod layout;
pub mod model;
pub mod parser;
pub mod render;

use crate::core::Section;
use crate::text::TextMeasurer;

use super::{DiagramPlugin, DumpKind, PluginError, RenderContext, RenderMode, Rendered};

/// The timing diagram type.
pub struct TimingPlugin;

impl TimingPlugin {
    fn parse(source: &str) -> Result<ast::Document, PluginError> {
        parser::parse(source)
            .map_err(|e| PluginError::Message(format!("failed to parse the diagram: {e}")))
    }

    fn model(source: &str) -> Result<model::Document, PluginError> {
        model::build(&Self::parse(source)?).map_err(PluginError::Message)
    }
}

impl DiagramPlugin for TimingPlugin {
    fn name(&self) -> &'static str {
        "timing"
    }

    fn description(&self) -> &'static str {
        "timing diagrams (signal waveforms over time, e.g. SPI and I2C)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["timing"]
    }

    /// A timing diagram is recognized by a `timing` block header.
    fn detect(&self, source: &str) -> bool {
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("timing") else {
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

    /// The timing diagram is listed after the gantt chart.
    fn priority(&self) -> u32 {
        56
    }

    /// A starter timing diagram for the live preview.
    fn template(&self) -> &'static str {
        "timing \"new\" {\n  unit = ns;\n  clock SCLK [period = 2];\n  \
         signal CS {\n    1 for 2;\n    0 for 8;\n    1 for 2;\n  }\n  \
         signal MOSI {\n    X for 2;\n    0 for 2;\n    1 for 2;\n    X for 6;\n  }\n}\n"
    }

    fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError> {
        let document = Self::model(context.source)?;
        if document.diagrams.is_empty() {
            return Err(PluginError::Message(
                "the file does not contain a timing diagram".to_string(),
            ));
        }

        let mut sections = Vec::new();
        for (index, diagram) in document.diagrams.iter().enumerate() {
            let id = diagram.id.clone().unwrap_or_else(|| {
                if index == 0 {
                    "default".to_string()
                } else {
                    format!("timing{index}")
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
                    // The same measured gutters the SVG uses.
                    let layout = layout::layout(diagram, &mut text);
                    out.push_str(&format!(
                        "timing {}\n",
                        diagram.id.as_deref().unwrap_or("-")
                    ));
                    out.push_str(&format!("  size {}x{}\n", layout.width, layout.height));
                    out.push_str(&format!(
                        "  plot x {} tick {} top {}\n",
                        layout.plot_x,
                        crate::core::svg::fmt(layout.tick),
                        layout.top
                    ));
                    for (index, row) in layout.rows.iter().enumerate() {
                        out.push_str(&format!(
                            "  signal s{} {:?} {} y {}\n",
                            index,
                            row.label,
                            match row.kind {
                                ast::Kind::Clock => "clock",
                                ast::Kind::Wave => "wave",
                            },
                            row.y
                        ));
                    }
                    for (index, marker) in layout.markers.iter().enumerate() {
                        out.push_str(&format!(
                            "  marker m{} {:?} x {}\n",
                            index, marker.label, marker.x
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
            "timing {} (span {})\n",
            diagram.id.as_deref().unwrap_or("-"),
            model::format_number(diagram.span)
        ));
        for (index, signal) in diagram.signals.iter().enumerate() {
            let kind = match signal.kind {
                ast::Kind::Clock => "clock",
                ast::Kind::Wave => "wave",
            };
            out.push_str(&format!("  signal s{} {:?} {kind}\n", index, signal.label));
            for segment in &signal.segments {
                out.push_str(&format!(
                    "    segment {}..{} {}\n",
                    model::format_number(segment.from),
                    model::format_number(segment.to),
                    describe_level(&segment.level)
                ));
            }
        }
        for (index, marker) in diagram.markers.iter().enumerate() {
            out.push_str(&format!(
                "  marker m{} {:?} at {}\n",
                index,
                marker.name,
                model::format_number(marker.at)
            ));
        }
    }
    out
}

/// A level the way the model dump prints it.
fn describe_level(level: &ast::Level) -> String {
    match level {
        ast::Level::Low => "low".to_string(),
        ast::Level::High => "high".to_string(),
        ast::Level::Unknown => "X".to_string(),
        ast::Level::HiZ => "Z".to_string(),
        ast::Level::Bus(value) => format!("{value:?}"),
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
        TimingPlugin.render(&context).expect("render")
    }

    #[test]
    fn detection_needs_a_block_header() {
        let plugin = TimingPlugin;
        assert!(plugin.detect("timing \"x\" {\n}\n"));
        assert!(plugin.detect("// c\ntiming {\n}\n"));
        assert!(plugin.detect("timing demo {\n}\n"));
        assert!(!plugin.detect("timing: 1;\n"));
        assert!(!plugin.detect("timingish {\n}\n"));
        assert!(!plugin.detect("A -> B;\n"));
    }

    #[test]
    fn a_timing_renders_without_a_runtime() {
        let rendered = render("timing { signal A { 0 for 2; } }", RenderMode::Bundle);
        assert!(rendered.sections[0].svg.contains("swimflow-timing"));
        assert!(rendered.sections[0].toolbar.is_empty());
        assert!(rendered.sections[0].scripts.is_empty());
    }

    #[test]
    fn several_timings_get_stable_keys() {
        let rendered = render(
            "timing one { signal A { 0; } } timing two { signal B { 1; } }",
            RenderMode::Standalone,
        );
        assert_eq!(rendered.sections.len(), 2);
        assert_eq!(rendered.sections[0].key, "one");
        assert_eq!(rendered.sections[1].key, "two-n1");
    }

    #[test]
    fn an_empty_timing_is_an_error() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext {
            source: "timing { clock C; }",
            path: None,
            options: &options,
            mode: RenderMode::Standalone,
            load: &load,
            pixels: false,
            overlay: &overlay,
        };
        let err = TimingPlugin.render(&context).unwrap_err();
        assert!(err.to_string().contains("waveform"), "{err}");
    }

    #[test]
    fn the_plugin_dumps_its_model_and_geometry() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new(
            "timing demo { clock C [period = 2]; signal A { 0 for 2; 1 for 2; } }",
            &options,
            &load,
            &overlay,
        );
        let model = TimingPlugin.dump(DumpKind::Model, &context).expect("model");
        assert!(model.contains("signal s0 \"C\" clock"), "{model}");
        assert!(model.contains("segment 0..2 low"), "{model}");
        let geometry = TimingPlugin
            .dump(DumpKind::Geometry, &context)
            .expect("geometry");
        assert!(geometry.contains("signal s1 \"A\" wave"), "{geometry}");
        assert!(geometry.contains("plot x"), "{geometry}");
    }
}
