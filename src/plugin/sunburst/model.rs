//! The resolved sunburst model: names and values with the weights computed.
//!
//! The parser keeps the explicit values as written. The model fills in the
//! defaults: a leaf without a value has weight 1, a container without a value
//! has the sum of its children, and an explicit container value is kept as
//! written (it decides the container's own share among its siblings).

use std::collections::BTreeMap;

use super::ast::{self, Attr, attr_value};

/// A resolved node of a sunburst.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// The source name.
    pub name: String,
    /// The text drawn instead of the name (`label` attribute).
    pub label: String,
    /// The resolved weight used by the layout.
    pub weight: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The children, in source order.
    pub children: Vec<Node>,
    /// The line the node starts on (for diagnostics).
    pub line: usize,
}

impl Node {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// One resolved sunburst.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// The label of the root rectangle.
    pub label: String,
    /// The attributes of the root rectangle.
    pub root_attrs: Vec<Attr>,
    /// Diagram-level attributes (`width`, `height`, `showvalue`).
    pub attrs: Vec<Attr>,
    /// The children of the root, in source order.
    pub children: Vec<Node>,
    /// The sum of the children (shown as the root's value).
    pub weight: f64,
}

impl Diagram {
    /// The value of the diagram attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// A resolved file: one or more sunbursts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub diagrams: Vec<Diagram>,
}

/// Build the resolved document from the syntax tree.
///
/// Class definitions are collected first, so `class` may be written before or
/// after the nodes that use it. A class contributes its attributes as
/// defaults; the attributes written on the node win. An unknown class is an
/// error, as in the activity diagram.
pub fn build(ast: &ast::Document) -> Result<Document, String> {
    let mut diagrams = Vec::new();
    for sunburst in &ast.sunbursts {
        let classes: BTreeMap<&str, &[Attr]> = sunburst
            .classes
            .iter()
            .map(|class| (class.name.as_str(), class.attrs.as_slice()))
            .collect();
        let root_attrs = resolve_attrs(&sunburst.root.attrs, &classes, sunburst.root.line)?;
        let label = sunburst
            .root
            .name
            .clone()
            .or_else(|| sunburst.id.clone())
            .unwrap_or_else(|| "root".to_string());
        let label = attr_value(&root_attrs, "label")
            .map(str::to_string)
            .unwrap_or(label);
        let children: Vec<Node> = sunburst
            .children
            .iter()
            .map(|node| build_node(node, &classes))
            .collect::<Result<_, _>>()?;
        let weight = children.iter().map(|node| node.weight).sum();
        diagrams.push(Diagram {
            id: sunburst.id.clone(),
            label,
            root_attrs,
            attrs: sunburst.attrs.clone(),
            children,
            weight,
        });
    }
    Ok(Document { diagrams })
}

fn build_node(node: &ast::Node, classes: &BTreeMap<&str, &[Attr]>) -> Result<Node, String> {
    let attrs = resolve_attrs(&node.attrs, classes, node.line)?;
    let children: Vec<Node> = node
        .children
        .iter()
        .map(|child| build_node(child, classes))
        .collect::<Result<_, _>>()?;
    let weight = match node.value {
        Some(value) => value,
        None if children.is_empty() => 1.0,
        None => {
            let sum: f64 = children.iter().map(|child| child.weight).sum();
            // A container without a value takes its children's sum. When they
            // all weigh 0 it would take no room and vanish with its whole
            // branch, which is never what the file meant: say so.
            if sum <= 0.0 {
                return Err(format!(
                    "line {}: container `{}` has no value and all of its children \
                     weigh 0, so it would not be drawn; give it a value or a child \
                     with a weight",
                    node.line, node.name
                ));
            }
            sum
        }
    };
    let label = attr_value(&attrs, "label")
        .map(str::to_string)
        .unwrap_or_else(|| node.name.clone());
    Ok(Node {
        name: node.name.clone(),
        label,
        weight,
        attrs,
        children,
        line: node.line,
    })
}

/// Apply the class named by the `class` attribute, then the node's own
/// attributes. The node wins because [`attr_value`] reads the list backwards.
/// An unknown class is reported with the `line` of the node that uses it.
fn resolve_attrs(
    attrs: &[Attr],
    classes: &BTreeMap<&str, &[Attr]>,
    line: usize,
) -> Result<Vec<Attr>, String> {
    let mut merged = Vec::new();
    if let Some(class_name) = attr_value(attrs, "class") {
        let class_attrs = classes
            .get(class_name)
            .ok_or_else(|| format!("line {line}: unknown class: {class_name}"))?;
        merged.extend(class_attrs.iter().cloned());
    }
    merged.extend(attrs.iter().cloned());
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::super::parser::parse;
    use super::*;

    fn model(source: &str) -> Document {
        build(&parse(source).unwrap()).unwrap()
    }

    #[test]
    fn leaves_default_to_one() {
        let document = model("sunburst { A; B: 2; }");
        assert_eq!(document.diagrams[0].children[0].weight, 1.0);
        assert_eq!(document.diagrams[0].children[1].weight, 2.0);
        assert_eq!(document.diagrams[0].weight, 3.0);
    }

    #[test]
    fn a_container_defaults_to_the_sum_of_its_children() {
        let document = model("sunburst { A { B: 2; C: 3; } D: 5; }");
        let a = &document.diagrams[0].children[0];
        assert_eq!(a.weight, 5.0);
        assert_eq!(document.diagrams[0].weight, 10.0);
    }

    #[test]
    fn an_explicit_container_value_wins() {
        let document = model("sunburst { A: 20 { B: 2; C: 3; } D: 5; }");
        assert_eq!(document.diagrams[0].children[0].weight, 20.0);
        assert_eq!(document.diagrams[0].weight, 25.0);
    }

    #[test]
    fn a_class_provides_defaults_and_the_node_overrides_them() {
        let document = model(
            "sunburst { class warm [color = \"#fff3bf\", textcolor = red];              A: 1 [class = warm, textcolor = blue]; }",
        );
        let a = &document.diagrams[0].children[0];
        assert_eq!(a.attr("color"), Some("#fff3bf"));
        assert_eq!(a.attr("textcolor"), Some("blue"));
        assert_eq!(a.attr("class"), Some("warm"));
    }

    #[test]
    fn classes_may_be_defined_after_use_and_on_the_root() {
        let document = model(
            "sunburst { root \"R\" [class = later]; A: 1 [class = later];              class later [color = green]; }",
        );
        assert_eq!(document.diagrams[0].root_attrs[0].key, "color");
        assert_eq!(
            document.diagrams[0].children[0].attr("color"),
            Some("green")
        );
    }

    #[test]
    fn an_unknown_class_is_an_error() {
        let ast = parse("sunburst { A [class = nope]; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("unknown class"), "{err}");
        assert!(err.contains("nope"), "{err}");

        let ast = parse("sunburst {\n  A {\n    B [class = nope];\n  }\n}\n").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.starts_with("line 3: "), "{err}");

        let ast = parse("sunburst {\n\n  root \"R\" [class = nope];\n}\n").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.starts_with("line 3: "), "{err}");
    }

    #[test]
    fn a_container_whose_children_all_weigh_zero_is_an_error() {
        let ast = parse("sunburst {\n  A: 1;\n  B {\n    B1: 0;\n    B2: 0;\n  }\n}").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("line 3"), "{err}");
        assert!(err.contains("`B`"), "{err}");
        // An explicit value, even 0, is what the file asked for.
        model("sunburst { A: 1; B: 0 { B1: 0; } C: 2 { C1: 0; } }");
    }

    #[test]
    fn labels_and_root_defaults_are_resolved() {
        let document = model("sunburst Budget { root \"Monthly\" { A [label = Alpha]; } }");
        assert_eq!(document.diagrams[0].label, "Monthly");
        assert_eq!(document.diagrams[0].children[0].label, "Alpha");
        let unnamed = model("sunburst { A; }");
        assert_eq!(unnamed.diagrams[0].label, "root");
    }
}
