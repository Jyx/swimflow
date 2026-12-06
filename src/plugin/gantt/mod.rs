//! The gantt diagram plugin.
//!
//! A gantt chart puts items on a time axis: a *task* is a bar from a start to
//! an end, a *milestone* a point, and a *lane* groups what belongs together
//! and can be folded. The axis is generic. It is a plain number with an
//! optional unit (`unit = ms;` for a boot sequence), or a calendar
//! (`start = 2026-01-05;`) for a project plan. An item starts `at` a time or
//! `after` other items, so a schedule can be written as the dependencies it
//! has.
//!
//! ```text
//! gantt "Boot" {
//!   unit = ms;
//!   lane "Boot ROM" {
//!     task bl1 "Load BL1" at 0 for 12;
//!     task bl2 "Verify BL2" after bl1 for 20;
//!   }
//!   milestone handoff after bl2;
//! }
//! ```
//!
//! In an HTML bundle lanes fold, items hide and the time axis zooms; the
//! critical path (the dependencies that decide the end) can be highlighted.

pub mod ast;
pub mod layout;
pub mod model;
pub mod parser;
pub mod render;

use crate::core::Section;
use crate::text::TextMeasurer;

use super::{DiagramPlugin, DumpKind, PluginError, RenderContext, RenderMode, Rendered};

/// The script that folds, hides and zooms a gantt chart in an HTML bundle.
const RUNTIME: &str = include_str!("runtime.js");

/// The styles of the controls and the critical path. The fold, hide and zoom
/// state is handled by the runtime, not by CSS.
const STYLE: &str = "<style>\
.gantt-fold, .gantt-hide { cursor: pointer; }\
.gantt-hide { opacity: 0; }\
.gantt-row:hover .gantt-hide { opacity: 1; }\
.gantt-bar { cursor: default; }\
.swimflow-diagram[data-gantt-critical] .gantt-bar[data-critical] > .gantt-rect { stroke: #cc0000; stroke-width: 2; }\
.swimflow-diagram[data-gantt-critical] .gantt-link[data-critical] path { stroke: #cc0000; stroke-width: 2; }\
.swimflow-diagram[data-gantt-critical] .gantt-link[data-critical] polygon { fill: #cc0000; stroke: #cc0000; }\
.gantt-toolbar button[data-on] { background: #ffe066; }\
</style>";

/// The gantt diagram type.
pub struct GanttPlugin;

impl GanttPlugin {
    fn parse(source: &str) -> Result<ast::Document, PluginError> {
        parser::parse(source)
            .map_err(|e| PluginError::Message(format!("failed to parse the diagram: {e}")))
    }

    fn model(source: &str) -> Result<model::Document, PluginError> {
        model::build(&Self::parse(source)?).map_err(PluginError::Message)
    }

    fn toolbar(diagram: &model::Diagram) -> String {
        let mut bar = String::from(STYLE);
        bar.push_str(
            "<div class=\"swimflow-toolbar gantt-toolbar\">\
             <button type=\"button\" class=\"gantt-collapse-all\">Collapse all</button>\
             <button type=\"button\" class=\"gantt-expand-all\">Expand all</button>\
             <button type=\"button\" class=\"gantt-show-all\">Show all</button>\
             <button type=\"button\" class=\"gantt-time-out\" title=\"Zoom the time axis out\">Time &minus;</button>\
             <button type=\"button\" class=\"gantt-time-in\" title=\"Zoom the time axis in (Shift + wheel)\">Time +</button>\
             <button type=\"button\" class=\"gantt-time-reset\" title=\"Show the whole time range\">Time 1&times;</button>",
        );
        if diagram.links.iter().any(|link| link.critical) {
            bar.push_str(
                "<button type=\"button\" class=\"gantt-critical\" title=\"Highlight the critical path\">Critical path</button>",
            );
        }
        bar.push_str("</div>\n");
        bar
    }
}

impl DiagramPlugin for GanttPlugin {
    fn name(&self) -> &'static str {
        "gantt"
    }

    fn description(&self) -> &'static str {
        "gantt charts (tasks and milestones on a time axis, in foldable lanes)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["gantt"]
    }

    /// A gantt chart is recognized by a `gantt` block header.
    fn detect(&self, source: &str) -> bool {
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("gantt") else {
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

    /// The gantt chart is listed after the manifest.
    fn priority(&self) -> u32 {
        55
    }

    fn template(&self) -> &'static str {
        "gantt \"new\" {\n  unit = ms;\n  lane \"Boot ROM\" {\n    task load \"Load\" at 0 for 12;\n    \
         task verify \"Verify\" after load for 20;\n  }\n  lane \"Kernel\" {\n    \
         task init \"Init\" after verify lag 5 for 60;\n  }\n  milestone ready after init;\n}\n"
    }

    fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError> {
        let document = Self::model(context.source)?;
        if document.diagrams.is_empty() {
            return Err(PluginError::Message(
                "the file does not contain a gantt diagram".to_string(),
            ));
        }

        let mut sections = Vec::new();
        for (index, diagram) in document.diagrams.iter().enumerate() {
            let id = diagram.id.clone().unwrap_or_else(|| {
                if index == 0 {
                    "default".to_string()
                } else {
                    format!("gantt{index}")
                }
            });
            let key = if index == 0 {
                id.clone()
            } else {
                format!("{id}-n{index}")
            };
            let mut options = context.options.clone();
            if context.mode == RenderMode::Bundle {
                options.embed_font = false;
                options.nodoctype = true;
            }
            // A bundle draws everything and starts from the source; an export
            // of the live preview applies what the user did on screen.
            let interactive = context.mode == RenderMode::Bundle;
            let mut diagram = diagram.clone();
            let initial = if interactive {
                diagram.initial_tokens()
            } else {
                if let Some(tokens) = context.options.view.hidden.get(&key) {
                    diagram.apply_view(tokens.iter().map(String::as_str));
                }
                if let Some(collapsed) = context.options.view.collapsed.get(&key) {
                    diagram.apply_collapsed(collapsed);
                }
                Vec::new()
            };
            let svg = render::render(&diagram, &options, interactive, &initial);
            let mut section = Section::new(key, id, svg);
            if interactive && !diagram.rows.is_empty() {
                section = section
                    .with_script(RUNTIME)
                    .with_toolbar(&Self::toolbar(&diagram));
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
        let mut out = String::new();
        match kind {
            DumpKind::Ast => out = format!("{:#?}", Self::parse(context.source)?),
            DumpKind::Model => {
                for diagram in &document.diagrams {
                    out.push_str(&format!("gantt {}\n", diagram.id.as_deref().unwrap_or("-")));
                    for (n, lane) in diagram.lanes.iter().enumerate() {
                        out.push_str(&format!(
                            "  lane l{n} {:?} depth {}{}\n",
                            lane.name,
                            lane.depth,
                            if lane.collapsed { " collapsed" } else { "" }
                        ));
                    }
                    for (n, item) in diagram.items.iter().enumerate() {
                        out.push_str(&format!(
                            "  item t{n} {:?} {}..{}{}\n",
                            item.label,
                            model::format_number(item.start),
                            model::format_number(item.end),
                            if item.critical { " critical" } else { "" }
                        ));
                    }
                    for link in &diagram.links {
                        out.push_str(&format!(
                            "  link t{} -> t{}{}{}\n",
                            link.from,
                            link.to,
                            if link.implicit { " after" } else { "" },
                            if link.critical { " critical" } else { "" }
                        ));
                    }
                }
            }
            DumpKind::Geometry => {
                let mut text = TextMeasurer::from_spec(&context.options.font);
                for diagram in &document.diagrams {
                    let layout = layout::layout(diagram, &mut text, false);
                    out.push_str(&format!(
                        "gantt {}\n  size {}x{}\n  axis {}..{} plot x {} width {}\n",
                        diagram.id.as_deref().unwrap_or("-"),
                        layout.width,
                        layout.height,
                        model::format_number(layout.t0),
                        model::format_number(layout.t1),
                        layout.plot_x,
                        layout.plot_w
                    ));
                    for row in &layout.rows {
                        out.push_str(&format!("  row {:?} y {}\n", row.label, row.y));
                    }
                }
            }
        }
        Ok(out)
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
        GanttPlugin.render(&context).expect("render")
    }

    #[test]
    fn detection_needs_a_block_header() {
        let plugin = GanttPlugin;
        assert!(plugin.detect("gantt \"x\" {\n}\n"));
        assert!(plugin.detect("// c\ngantt {\n}\n"));
        assert!(plugin.detect("gantt boot {\n}\n"));
        assert!(!plugin.detect("gantt: 1;\n"));
        assert!(!plugin.detect("ganttish {\n}\n"));
        assert!(!plugin.detect("A -> B;\n"));
    }

    #[test]
    fn a_bundle_gets_the_runtime_and_the_toolbar() {
        let rendered = render(
            "gantt { task a at 0 for 2; task b after a for 1; }",
            RenderMode::Bundle,
        );
        let section = &rendered.sections[0];
        assert_eq!(section.scripts.len(), 1);
        assert!(section.toolbar.contains("gantt-collapse-all"));
        assert!(section.toolbar.contains("class=\"gantt-critical\""));
        let plain = render("gantt { task a at 0 for 2; }", RenderMode::Bundle);
        assert!(
            !plain.sections[0]
                .toolbar
                .contains("class=\"gantt-critical\"")
        );
        let standalone = render("gantt { task a at 0 for 2; }", RenderMode::Standalone);
        assert!(standalone.sections[0].scripts.is_empty());
    }

    #[test]
    fn the_plugin_dumps_its_model_and_geometry() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new(
            "gantt demo { lane L { task a at 0 for 2; } }",
            &options,
            &load,
            &overlay,
        );
        let model = GanttPlugin.dump(DumpKind::Model, &context).unwrap();
        assert!(model.contains("item t0 \"a\" 0..2"), "{model}");
        let geometry = GanttPlugin.dump(DumpKind::Geometry, &context).unwrap();
        assert!(geometry.contains("row \"L\""), "{geometry}");
    }
}
