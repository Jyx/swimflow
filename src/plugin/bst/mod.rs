//! The binary search tree (BST) diagram plugin.
//!
//! A BST diagram draws a *binary search tree*: every node holds a key (a whole
//! number), the keys in its left subtree are smaller and the keys in its right
//! subtree larger. The grammar, the layout, the drawing and the folding are
//! those of the tree diagram (`src/plugin/tree/`), which this plugin reuses
//! as-is; what it adds is the block keyword `bst`, the rule that a node is a
//! key, and the check that the tree really is ordered (`check`).
//!
//! ```text
//! bst "Tree" {
//!   root 50;
//!
//!   30 { 20; 40; }
//!   70 { 60; 80; }
//! }
//! ```
//!
//! A node has at most two children, written left first; a source that is not
//! a search tree is an error that names the offending line.
//!
//! The whole diagram is drawn as one SVG. In an HTML bundle the tree runtime
//! (`src/plugin/tree/runtime.js`, shared) folds and unfolds the branches in
//! place, and a node with a `ref` opens another `bst` block of the file.

pub mod check;

use std::collections::BTreeMap;

use crate::core::Section;

use super::{DiagramPlugin, DumpKind, PluginError, RenderContext, RenderMode, Rendered};
use crate::plugin::tree;
use crate::plugin::tree::ast;

/// The tree runtime folds and unfolds the branches in a bundle; the BST
/// diagram draws with the same classes, so it reuses it.
const RUNTIME: &str = tree::RUNTIME;

/// The same buttons in the page bar as a tree diagram gets.
const FOLD_ALL: &str = tree::FOLD_ALL;

/// The binary search tree diagram type.
pub struct BstPlugin;

impl BstPlugin {
    /// Read a `bst` file with the tree grammar.
    fn parse(source: &str) -> Result<ast::Document, PluginError> {
        tree::parser::parse_with("bst", source)
            .map_err(|e| PluginError::Message(format!("failed to parse the diagram: {e}")))
    }
}

impl DiagramPlugin for BstPlugin {
    fn name(&self) -> &'static str {
        "bst"
    }

    fn description(&self) -> &'static str {
        "binary search trees (nodes hold keys, ordered by them)"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["bst", "bstdiag"]
    }

    /// A BST diagram is recognized by a `bst` block header: a line that
    /// starts with `bst` and ends with `{` (or names the block in quotes).
    fn detect(&self, source: &str) -> bool {
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("bst") else {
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

    /// The BST diagram is listed after the tree diagram.
    fn priority(&self) -> u32 {
        35
    }

    /// A starter BST diagram for the live preview.
    fn template(&self) -> &'static str {
        "bst \"new\" {\n  root 50;\n\n  30 {\n    20;\n    40;\n  }\n  70;\n}\n"
    }

    fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError> {
        let document = Self::parse(context.source)?;
        if document.trees.is_empty() {
            return Err(PluginError::Message(
                "the file does not contain a bst diagram".to_string(),
            ));
        }

        // The section key of every tree, so a `ref` can point at one.
        let mut ids = Vec::new();
        let mut links = tree::render::Links {
            navigable: context.mode == RenderMode::Bundle,
            keys: BTreeMap::new(),
        };
        for (index, bst) in document.trees.iter().enumerate() {
            let id = bst.id.clone().unwrap_or_else(|| {
                if index == 0 {
                    "default".to_string()
                } else {
                    format!("bst{index}")
                }
            });
            let key = if index == 0 {
                id.clone()
            } else {
                format!("{id}-n{index}")
            };
            links.keys.entry(id.clone()).or_insert_with(|| key.clone());
            ids.push((id, key));
        }

        let mut sections = Vec::new();
        let mut warnings = Vec::new();
        for (bst, (id, key)) in document.trees.iter().zip(ids) {
            // The BST rules: keys are numbers, at most two children per node,
            // and every subtree stays inside the range its position allows.
            check::check(bst).map_err(|e| PluginError::Message(format!("bst {id}: {e}")))?;
            tree::layout::resolve_links(bst)
                .map_err(|e| PluginError::Message(format!("bst {id}: {e}")))?;
            warn_about_refs(&id, bst, &links, &mut warnings);

            // In a bundle the font is embedded once, in the page CSS, and the
            // XML doctype does not belong in an HTML document.
            let mut options = context.options.clone();
            if context.mode == RenderMode::Bundle {
                options.embed_font = false;
                options.nodoctype = true;
            }
            // An export of the live preview carries the folds the user made.
            let folded = context.options.view.collapsed.get(&key);
            // A file of the live preview leaves out the circles the user hid.
            let hide_toggles = context.mode != RenderMode::Bundle
                && context
                    .options
                    .view
                    .hidden
                    .get(&key)
                    .is_some_and(|tokens| tokens.contains("folding"));
            let svg = tree::render::render_with_links(bst, &options, &links, folded, hide_toggles);
            let mut section = Section::new(key, id, svg).with_script(RUNTIME);
            // A tree whose nodes have no children has nothing to fold.
            if context.mode == RenderMode::Bundle && section.svg.contains("class=\"tree-toggle\"") {
                section = section.with_toolbar(FOLD_ALL);
            }
            sections.push(section);
        }

        Ok(Rendered {
            sections,
            warnings,
            root: None,
        })
    }

    fn dump(&self, kind: DumpKind, context: &RenderContext<'_>) -> Result<String, PluginError> {
        let document = Self::parse(context.source)?;
        match kind {
            DumpKind::Ast => Ok(format!("{document:#?}")),
            DumpKind::Model => {
                let mut out = String::new();
                for bst in &document.trees {
                    out.push_str(&format!("bst {}\n", bst.id.as_deref().unwrap_or("-")));
                    out.push_str(&format!(
                        "  root {}\n",
                        bst.root.name.as_deref().unwrap_or("-")
                    ));
                    dump_keys(&bst.children, 1, &mut out);
                    for link in &bst.links {
                        out.push_str(&format!("  link {} -> {}\n", link.from, link.to));
                    }
                }
                Ok(out)
            }
            DumpKind::Geometry => {
                let mut text = crate::text::TextMeasurer::from_spec(&context.options.font);
                let mut out = String::new();
                for bst in &document.trees {
                    let layout = tree::layout::layout(bst, &mut text);
                    out.push_str(&format!("bst {}\n", bst.id.as_deref().unwrap_or("-")));
                    out.push_str(&format!("  size {}x{}\n", layout.width, layout.height));
                    for node in &layout.nodes {
                        out.push_str(&format!(
                            "  node {:?} depth {} at {},{} {}x{}\n",
                            node.label,
                            node.depth,
                            node.box_.x1,
                            node.box_.y1,
                            node.box_.width(),
                            node.box_.height()
                        ));
                    }
                    for link in &layout.links {
                        out.push_str(&format!(
                            "  link n{} -> n{} line {:?}\n",
                            link.link.from, link.link.to, link.path.line
                        ));
                    }
                }
                Ok(out)
            }
        }
    }
}

/// The keys of a subtree, in layout order.
fn dump_keys(nodes: &[ast::Node], depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    for node in nodes {
        out.push_str(&format!("{indent}key {}\n", node.name));
        dump_keys(&node.children, depth + 1, out);
    }
}

/// Warn about the `ref` attributes that do not lead anywhere.
fn warn_about_refs(
    id: &str,
    bst: &ast::Tree,
    links: &tree::render::Links,
    warnings: &mut Vec<String>,
) {
    fn check(
        id: &str,
        name: &str,
        attrs: &[ast::Attr],
        links: &tree::render::Links,
        warnings: &mut Vec<String>,
    ) {
        let Some(value) = ast::attr_value(attrs, "ref") else {
            return;
        };
        match links.resolve(value) {
            tree::render::RefTarget::Section(_) => {}
            tree::render::RefTarget::Unknown(target) => warnings.push(format!(
                "bst {id}: `ref` on {name:?} points to the unknown bst {target:?}"
            )),
            tree::render::RefTarget::OtherFile => warnings.push(format!(
                "bst {id}: `ref` on {name:?} points to another file, which is not supported yet"
            )),
        }
    }
    fn walk(
        id: &str,
        nodes: &[ast::Node],
        links: &tree::render::Links,
        warnings: &mut Vec<String>,
    ) {
        for node in nodes {
            check(id, &node.name, &node.attrs, links, warnings);
            walk(id, &node.children, links, warnings);
        }
    }
    check(id, "root", &bst.root.attrs, links, warnings);
    walk(id, &bst.children, links, warnings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_needs_a_block_header() {
        let plugin = BstPlugin;
        assert!(plugin.detect("bst \"x\" {\n}\n"));
        assert!(plugin.detect("// c\nbst {\n}\n"));
        assert!(plugin.detect("bst demo {\n}\n"));
        assert!(!plugin.detect("bst -> B;\n"));
        assert!(!plugin.detect("bst [color = red];\n"));
        assert!(!plugin.detect("bstish {\n}\n"));
        assert!(!plugin.detect("tree demo {\n}\n"));
    }

    #[test]
    fn a_source_that_is_not_a_search_tree_is_reported() {
        let document = tree::parser::parse_with("bst", "bst { root 50; 70 { 30; 60; } }").unwrap();
        let err = check::check(&document.trees[0]).unwrap_err();
        assert!(
            err.contains("is not greater than") || err.contains("is not smaller"),
            "{err}"
        );
    }

    #[test]
    fn a_valid_tree_passes_the_check() {
        let document =
            tree::parser::parse_with("bst", "bst { root 50; 30 { 20; 40; } 70 { 60; 80; } }")
                .unwrap();
        assert!(check::check(&document.trees[0]).is_ok());
    }
}
