//! The resolved sankey model: nodes, flows and their totals.
//!
//! A flow without a value counts 1. A node that only appears in a flow is
//! created implicitly, so a compact source can list just the flows. Class
//! attributes are resolved here; the node or flow's own attributes win.

use std::collections::BTreeMap;

use super::ast::{self, Attr, attr_value};

/// A resolved node.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// The source name.
    pub name: String,
    /// The text drawn instead of the name (`label` attribute).
    pub label: String,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The total value flowing into the node.
    pub value_in: f64,
    /// The total value flowing out of the node.
    pub value_out: f64,
    /// The line the node was first seen on (for diagnostics).
    pub line: usize,
}

impl Node {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The value that decides the node's height: the larger side.
    pub fn value(&self) -> f64 {
        self.value_in.max(self.value_out)
    }
}

/// A resolved flow.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    /// The index of the source node.
    pub source: usize,
    /// The index of the target node.
    pub target: usize,
    /// The flow's value (1 when the source did not give one).
    pub value: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The line the flow starts on (for diagnostics).
    pub line: usize,
}

impl Flow {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// One resolved sankey diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// Diagram-level attributes (`width`, `height`).
    pub attrs: Vec<Attr>,
    /// The nodes, in source order.
    pub nodes: Vec<Node>,
    /// The flows, in source order.
    pub flows: Vec<Flow>,
    /// The sum of every flow value.
    pub total: f64,
}

impl Diagram {
    /// The value of the diagram attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// A resolved file: one or more sankey diagrams.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub diagrams: Vec<Diagram>,
}

/// Build the resolved document from the syntax tree.
pub fn build(ast: &ast::Document) -> Result<Document, String> {
    let mut diagrams = Vec::new();
    for sankey in &ast.sankeys {
        let classes: BTreeMap<&str, &[Attr]> = sankey
            .classes
            .iter()
            .map(|class| (class.name.as_str(), class.attrs.as_slice()))
            .collect();

        let mut nodes: Vec<Node> = Vec::new();
        let mut by_name: BTreeMap<String, usize> = BTreeMap::new();

        // Explicit declarations first, so their source order is the node
        // order even when the flows are written above them.
        for declaration in &sankey.nodes {
            let attrs = resolve_attrs(&declaration.attrs, &classes, declaration.line)?;
            if let Some(&index) = by_name.get(&declaration.name) {
                nodes[index].attrs.extend(attrs);
                nodes[index].label = label_of(&declaration.name, &nodes[index].attrs);
                continue;
            }
            let index = nodes.len();
            by_name.insert(declaration.name.clone(), index);
            nodes.push(Node {
                name: declaration.name.clone(),
                label: label_of(&declaration.name, &attrs),
                attrs,
                value_in: 0.0,
                value_out: 0.0,
                line: declaration.line,
            });
        }

        let mut flows = Vec::with_capacity(sankey.flows.len());
        for flow in &sankey.flows {
            let source = node_index(&mut nodes, &mut by_name, &flow.source, flow.line);
            let target = node_index(&mut nodes, &mut by_name, &flow.target, flow.line);
            let attrs = resolve_attrs(&flow.attrs, &classes, flow.line)?;
            let value = flow.value.unwrap_or(1.0);
            nodes[source].value_out += value;
            nodes[target].value_in += value;
            flows.push(Flow {
                source,
                target,
                value,
                attrs,
                line: flow.line,
            });
        }

        let total: f64 = flows.iter().map(|flow| flow.value).sum();
        // Values that are each finite can still add up to infinity, and
        // then no scale fits the canvas.
        if !total.is_finite() {
            return Err(
                "the flow values of a sankey diagram add up to more than can be drawn; \
                 scale them down"
                    .to_string(),
            );
        }
        diagrams.push(Diagram {
            id: sankey.id.clone(),
            attrs: sankey.attrs.clone(),
            nodes,
            flows,
            total,
        });
    }
    Ok(Document { diagrams })
}

fn node_index(
    nodes: &mut Vec<Node>,
    by_name: &mut BTreeMap<String, usize>,
    name: &str,
    line: usize,
) -> usize {
    if let Some(&index) = by_name.get(name) {
        return index;
    }
    let index = nodes.len();
    by_name.insert(name.to_string(), index);
    nodes.push(Node {
        name: name.to_string(),
        label: name.to_string(),
        attrs: Vec::new(),
        value_in: 0.0,
        value_out: 0.0,
        line,
    });
    index
}

fn label_of(name: &str, attrs: &[Attr]) -> String {
    attr_value(attrs, "label")
        .map(str::to_string)
        .unwrap_or_else(|| name.to_string())
}

/// Apply the class named by the `class` attribute, then the own attributes.
/// The own attributes win because [`attr_value`] reads the list backwards.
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

/// Format a flow or node value for the SVG data attributes, titles and
/// dumps. The value is kept as `f64`, so large values keep every digit; up to
/// six decimals are written and trailing zeros are dropped. The result never
/// uses an exponent and is the same on every platform.
pub fn format_value(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let mut text = format!("{value:.6}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" {
        text = "0".to_string();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::super::parser::parse;
    use super::*;

    fn model(source: &str) -> Document {
        build(&parse(source).unwrap()).unwrap()
    }

    #[test]
    fn flows_create_nodes_and_sum_their_values() {
        let document = model("sankey { Coal -> Power: 30; Gas -> Power: 20; Power -> Homes: 10; }");
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.nodes.len(), 4);
        let power = diagram
            .nodes
            .iter()
            .find(|node| node.name == "Power")
            .unwrap();
        assert_eq!(power.value_in, 50.0);
        assert_eq!(power.value_out, 10.0);
        assert_eq!(power.value(), 50.0);
        assert_eq!(diagram.total, 60.0);
    }

    #[test]
    fn a_flow_without_a_value_counts_one() {
        let document = model("sankey { A -> B; }");
        assert_eq!(document.diagrams[0].flows[0].value, 1.0);
    }

    #[test]
    fn explicit_nodes_keep_their_source_order_and_attributes() {
        let document = model("sankey { A [color = red]; B -> A: 2; A [label = Alpha]; }");
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.nodes[0].name, "A");
        assert_eq!(diagram.nodes[0].label, "Alpha");
        assert_eq!(diagram.nodes[0].attr("color"), Some("red"));
        assert_eq!(diagram.nodes[1].name, "B");
    }

    #[test]
    fn a_class_provides_defaults_and_the_node_overrides_them() {
        let document = model(
            "sankey { class warm [color = \"#fff3bf\", textcolor = red]; A [class = warm, textcolor = blue]; }",
        );
        let a = &document.diagrams[0].nodes[0];
        assert_eq!(a.attr("color"), Some("#fff3bf"));
        assert_eq!(a.attr("textcolor"), Some("blue"));
    }

    #[test]
    fn an_unknown_class_is_an_error() {
        let ast = parse("sankey { A [class = nope]; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("unknown class"), "{err}");
        assert!(err.contains("nope"), "{err}");
        assert!(err.contains("line 1"), "{err}");
    }

    #[test]
    fn values_that_overflow_are_an_error() {
        let ast = parse("sankey { A -> B: 1e308; A -> C: 1e308; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("scale them down"), "{err}");
    }

    #[test]
    fn values_keep_their_precision() {
        assert_eq!(format_value(2.0), "2");
        assert_eq!(format_value(0.5), "0.5");
        assert_eq!(format_value(123_456_789.0), "123456789");
        assert_eq!(format_value(9_007_199_254_740_993.0), "9007199254740992");
        assert_eq!(format_value(1_234_567.125), "1234567.125");
        assert_eq!(format_value(0.0000001), "0");
    }
}
