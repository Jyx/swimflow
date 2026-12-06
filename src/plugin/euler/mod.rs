//! The euler diagram plugin.
//!
//! An euler diagram draws **sets as circles**: a set's children are drawn
//! inside its circle, siblings stay separate unless an `overlap` statement
//! gives them a shared region, and the outermost sets sit next to each
//! other. Unlike a venn diagram it does not show every possible intersection;
//! it shows the relationships the source actually declares (containment,
//! shared regions and separation). It uses the same font handling, palette
//! and output formats as the other diagram types, all of which come from the
//! core.
//!
//! ```text
//! euler "Animal classes" {
//!   Animals {
//!     Vertebrates {
//!       Mammals { Dogs; Cats; }
//!       Birds;
//!     }
//!     Invertebrates { Insects; }
//!   }
//!
//!   "Cat owners": 70%;
//!   "Dog owners": 70%;
//!   overlap "Cat owners", "Dog owners" {
//!     Both;
//!   }
//! }
//! ```
//!
//! The whole diagram is drawn as one SVG. There is no runtime: an euler
//! diagram is static.

pub mod ast;
pub mod layout;
pub mod model;
pub mod parser;
pub mod render;

use crate::core::Section;

use super::{DiagramPlugin, DumpKind, PluginError, RenderContext, RenderMode, Rendered};

/// The euler diagram type.
pub struct EulerPlugin;

impl EulerPlugin {
    fn parse(source: &str) -> Result<ast::Document, PluginError> {
        parser::parse(source)
            .map_err(|e| PluginError::Message(format!("failed to parse the diagram: {e}")))
    }

    fn model(source: &str) -> Result<model::Document, PluginError> {
        model::build(&Self::parse(source)?).map_err(PluginError::Message)
    }
}

impl DiagramPlugin for EulerPlugin {
    fn name(&self) -> &'static str {
        "euler"
    }

    fn description(&self) -> &'static str {
        "euler diagrams (nested sets with disjoint branches)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["elr"]
    }

    /// An euler diagram is recognized by an `euler` block header: a line that
    /// starts with `euler` and ends with `{` (or names the block in quotes).
    fn detect(&self, source: &str) -> bool {
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("euler") else {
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

    /// The euler diagram is listed after the venn.
    fn priority(&self) -> u32 {
        46
    }

    /// A starter euler diagram for the live preview.
    fn template(&self) -> &'static str {
        "euler \"new\" {\n  \"First\": 70%;\n  \"Second\": 70%;\n  overlap \"First\", \"Second\" {\n    Both;\n  }\n  \"Third\": 45%;\n}\n"
    }

    fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError> {
        let document = Self::model(context.source)?;
        if document.diagrams.is_empty() {
            return Err(PluginError::Message(
                "the file does not contain an euler diagram".to_string(),
            ));
        }

        let mut sections = Vec::new();
        for (index, diagram) in document.diagrams.iter().enumerate() {
            if diagram.sets.is_empty() {
                return Err(PluginError::Message(
                    "an euler diagram needs at least one set".to_string(),
                ));
            }
            let id = diagram.id.clone().unwrap_or_else(|| {
                if index == 0 {
                    "default".to_string()
                } else {
                    format!("euler{index}")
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
                for diagram in &document.diagrams {
                    let layout = layout::layout(diagram);
                    out.push_str(&format!("euler {}\n", diagram.id.as_deref().unwrap_or("-")));
                    out.push_str(&format!("  size {}x{}\n", layout.width, layout.height));
                    for (index, set) in layout.sets.iter().enumerate() {
                        out.push_str(&format!(
                            "  set n{} depth {} {:?} size {} at {},{} r{}\n",
                            index + 1,
                            set.depth,
                            set.label,
                            set.size,
                            set.cx,
                            set.cy,
                            set.radius
                        ));
                    }
                    for overlap in &diagram.overlaps {
                        out.push_str(&format!(
                            "  overlap {}\n",
                            overlap
                                .members
                                .iter()
                                .map(|&index| format!("{:?}", diagram.sets[index].label))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    for disjoint in &diagram.disjoints {
                        out.push_str(&format!(
                            "  disjoint {}\n",
                            disjoint
                                .members
                                .iter()
                                .map(|&index| format!("{:?}", diagram.sets[index].label))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                }
                Ok(out)
            }
        }
    }
}

fn dump_model(document: &model::Document) -> String {
    fn dump_set(out: &mut String, set: &model::Set, depth: usize) {
        out.push_str(&format!(
            "{}set {:?} size {}\n",
            "  ".repeat(depth),
            set.label,
            set.size
        ));
        for child in &set.children {
            dump_set(out, child, depth + 1);
        }
        for overlap in &set.overlaps {
            out.push_str(&format!(
                "{}overlap {}\n",
                "  ".repeat(depth + 1),
                overlap
                    .members
                    .iter()
                    .map(|&index| format!("{:?}", set.children[index].label))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        for disjoint in &set.disjoints {
            out.push_str(&format!(
                "{}disjoint {}\n",
                "  ".repeat(depth + 1),
                disjoint
                    .members
                    .iter()
                    .map(|&index| format!("{:?}", set.children[index].label))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }

    let mut out = String::new();
    for diagram in &document.diagrams {
        out.push_str(&format!("euler {}\n", diagram.id.as_deref().unwrap_or("-")));
        for set in &diagram.sets {
            dump_set(&mut out, set, 1);
        }
        for overlap in &diagram.overlaps {
            out.push_str(&format!(
                "  overlap {}\n",
                overlap
                    .members
                    .iter()
                    .map(|&index| format!("{:?}", diagram.sets[index].label))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        for disjoint in &diagram.disjoints {
            out.push_str(&format!(
                "  disjoint {}\n",
                disjoint
                    .members
                    .iter()
                    .map(|&index| format!("{:?}", diagram.sets[index].label))
                    .collect::<Vec<_>>()
                    .join(", ")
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
        EulerPlugin.render(&context).expect("render")
    }

    #[test]
    fn detection_needs_a_block_header() {
        let plugin = EulerPlugin;
        assert!(plugin.detect("euler \"x\" {\n}\n"));
        assert!(plugin.detect("// c\neuler {\n}\n"));
        assert!(plugin.detect("euler demo {\n}\n"));
        assert!(!plugin.detect("euler: 1%;\n"));
        assert!(!plugin.detect("eulerish {\n}\n"));
        assert!(!plugin.detect("A -> B;\n"));
    }

    #[test]
    fn an_euler_renders_without_a_runtime() {
        let rendered = render("euler { Root { A; B; } }", RenderMode::Bundle);
        assert!(rendered.sections[0].svg.contains("swimflow-euler"));
        assert!(rendered.sections[0].toolbar.is_empty());
        assert!(rendered.sections[0].scripts.is_empty());
    }

    #[test]
    fn several_eulers_get_stable_keys() {
        let rendered = render("euler one { A; } euler two { B; }", RenderMode::Standalone);
        assert_eq!(rendered.sections.len(), 2);
        assert_eq!(rendered.sections[0].key, "one");
        assert_eq!(rendered.sections[1].key, "two-n1");
    }

    #[test]
    fn an_empty_euler_is_an_error() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext {
            source: "euler { }",
            path: None,
            options: &options,
            mode: RenderMode::Standalone,
            load: &load,
            pixels: false,
            overlay: &overlay,
        };
        let err = EulerPlugin.render(&context).unwrap_err();
        assert!(err.to_string().contains("at least one set"), "{err}");
    }

    #[test]
    fn the_plugin_dumps_its_model_and_geometry() {
        let options = RenderOptions::default();
        let load = LoadOptions::default();
        let overlay = Overlay::new();
        let context = RenderContext::new(
            "euler demo { Root { A: 80%; B; overlap A, B { Both; } } }",
            &options,
            &load,
            &overlay,
        );
        let model = EulerPlugin.dump(DumpKind::Model, &context).expect("model");
        assert!(model.contains("set \"Root\" size 100"), "{model}");
        assert!(model.contains("    set \"A\" size 80"), "{model}");
        assert!(model.contains("overlap \"A\", \"B\""), "{model}");
        let geometry = EulerPlugin
            .dump(DumpKind::Geometry, &context)
            .expect("geometry");
        assert!(
            geometry.contains("set n2 depth 1 \"A\" size 80"),
            "{geometry}"
        );
    }
}
