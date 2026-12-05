//! Layout: the sunburst -> pixel geometry.
//!
//! The root is the center circle; every deeper level is an annular ring. A
//! node's angular span is its share of its parent's span. A parent's value is
//! the total its children divide up: when the children add up to less, the
//! rest of the parent's wedge stays empty; when they add up to more, they are
//! scaled down to fill it. The layout is deterministic and independent of the
//! font.

use std::f64::consts::TAU;

use super::ast::{Attr, attr_value};
use super::model::{Diagram, Node};

/// Space around the whole drawing.
pub const MARGIN: i32 = 24;
/// Default canvas size.
pub const DEFAULT_WIDTH: i32 = 720;
pub const DEFAULT_HEIGHT: i32 = 720;
/// The center circle's share of the radius when the diagram has children.
const CENTER_FRACTION: f32 = 0.18;
/// The smallest center radius.
const MIN_CENTER_RADIUS: f32 = 24.0;
/// The radius of a root without children, as a share of the canvas radius.
const ROOT_ONLY_FRACTION: f32 = 0.45;

/// The complete geometry of a sunburst diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The center of every ring.
    pub cx: i32,
    pub cy: i32,
    /// The radius of the outermost ring.
    pub radius: i32,
    /// The radius of the root's center circle.
    pub inner_radius: i32,
    /// The thickness of one ring.
    pub ring_width: i32,
    /// The placed nodes, in depth-first source order.
    pub nodes: Vec<NodeLayout>,
}

/// A placed ring segment.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeLayout {
    /// The text drawn in the segment.
    pub label: String,
    /// The resolved weight.
    pub value: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The distance from the root.
    pub depth: usize,
    /// Index of the parent (`None` for the root).
    pub parent: Option<usize>,
    /// Whether the node has children at all.
    pub has_children: bool,
    /// The start and end angle in radians, clockwise from the top.
    pub angle_start: f64,
    pub angle_end: f64,
    /// The inner and outer radius of the segment.
    pub r0: i32,
    pub r1: i32,
    /// The line the node starts on (for diagnostics).
    pub line: usize,
}

impl NodeLayout {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The angular width of the segment.
    pub fn span(&self) -> f64 {
        self.angle_end - self.angle_start
    }

    /// The middle angle of the segment.
    pub fn middle_angle(&self) -> f64 {
        (self.angle_start + self.angle_end) / 2.0
    }
}

/// Compute the geometry of a sunburst.
pub fn layout(diagram: &Diagram) -> Layout {
    let width = dimension(diagram, "width", DEFAULT_WIDTH);
    let height = dimension(diagram, "height", DEFAULT_HEIGHT);
    build_layout(
        width,
        height,
        diagram.label.clone(),
        diagram.weight,
        diagram.root_attrs.clone(),
        0,
        &diagram.children,
    )
}

/// Compute the geometry with `focus` as the center. `focus` is the depth-first
/// node id used by the SVG (`n0` is the root). An unknown id keeps the root.
pub fn layout_focused(diagram: &Diagram, focus: usize) -> Layout {
    if focus == 0 {
        return layout(diagram);
    }
    let Some(node) = node_at(diagram, focus) else {
        return layout(diagram);
    };
    let width = dimension(diagram, "width", DEFAULT_WIDTH);
    let height = dimension(diagram, "height", DEFAULT_HEIGHT);
    build_layout(
        width,
        height,
        node.label.clone(),
        node.weight,
        node.attrs.clone(),
        node.line,
        &node.children,
    )
}

/// The model node with the depth-first id `index` (`n0` is the root, which is
/// not a [`Node`]).
pub fn node_at(diagram: &Diagram, index: usize) -> Option<&Node> {
    if index == 0 {
        return None;
    }
    let mut target = index - 1;
    find_node(&diagram.children, &mut target)
}

fn find_node<'a>(nodes: &'a [Node], target: &mut usize) -> Option<&'a Node> {
    for node in nodes {
        if node.weight <= 0.0 {
            continue;
        }
        if *target == 0 {
            return Some(node);
        }
        *target -= 1;
        if let Some(found) = find_node(&node.children, target) {
            return Some(found);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn build_layout(
    width: i32,
    height: i32,
    label: String,
    value: f64,
    attrs: Vec<Attr>,
    line: usize,
    children: &[Node],
) -> Layout {
    let cx = width / 2;
    let cy = height / 2;
    let max_radius = ((width.min(height) as f32) / 2.0 - MARGIN as f32).max(1.0);

    let max_depth = children
        .iter()
        .filter(|node| node.weight > 0.0)
        .map(|node| max_depth(node, 1))
        .max()
        .unwrap_or(0);

    let (inner_radius, ring_width) = if max_depth == 0 {
        (max_radius * ROOT_ONLY_FRACTION, 0.0)
    } else {
        let inner = (max_radius * CENTER_FRACTION)
            .max(MIN_CENTER_RADIUS)
            .min(max_radius * 0.45);
        (inner, (max_radius - inner) / max_depth as f32)
    };
    let inner_radius_px = inner_radius.round().max(1.0) as i32;
    let ring_width_px = if max_depth == 0 {
        0
    } else {
        ring_width.round().max(1.0) as i32
    };

    let mut nodes = Vec::new();
    nodes.push(NodeLayout {
        label,
        value,
        attrs,
        depth: 0,
        parent: None,
        has_children: max_depth > 0,
        angle_start: 0.0,
        angle_end: TAU,
        r0: 0,
        r1: inner_radius_px,
        line,
    });

    if max_depth > 0 {
        add_children(
            children,
            Some(0),
            1,
            0.0,
            TAU,
            value,
            inner_radius,
            ring_width,
            &mut nodes,
        );
    }

    Layout {
        width,
        height,
        cx,
        cy,
        radius: max_radius.round() as i32,
        inner_radius: inner_radius_px,
        ring_width: ring_width_px,
        nodes,
    }
}

fn max_depth(node: &Node, depth: usize) -> usize {
    node.children
        .iter()
        .filter(|child| child.weight > 0.0)
        .map(|child| max_depth(child, depth + 1))
        .max()
        .unwrap_or(depth)
}

#[allow(clippy::too_many_arguments)]
fn add_children(
    children: &[Node],
    parent: Option<usize>,
    depth: usize,
    start: f64,
    span: f64,
    parent_value: f64,
    inner_radius: f32,
    ring_width: f32,
    nodes: &mut Vec<NodeLayout>,
) {
    let included: Vec<&Node> = children.iter().filter(|child| child.weight > 0.0).collect();
    let total: f64 = included.iter().map(|child| child.weight).sum();
    // The parent's own value is the total the children divide up. If they add
    // up to less, the rest of the wedge stays empty; if they add up to more,
    // they fill the wedge rather than overflowing into their siblings.
    let denominator = parent_value.max(total);
    if denominator <= 0.0 {
        return;
    }

    let r0 = (inner_radius + (depth - 1) as f32 * ring_width).round() as i32;
    let r1 = (inner_radius + depth as f32 * ring_width).round() as i32;
    let mut cursor = start;
    for child in included {
        let child_span = span * child.weight / denominator;
        let index = nodes.len();
        let has_children = child
            .children
            .iter()
            .any(|grandchild| grandchild.weight > 0.0);
        nodes.push(NodeLayout {
            label: child.label.clone(),
            value: child.weight,
            attrs: child.attrs.clone(),
            depth,
            parent,
            has_children,
            angle_start: cursor,
            angle_end: cursor + child_span,
            r0,
            r1,
            line: child.line,
        });
        if has_children {
            add_children(
                &child.children,
                Some(index),
                depth + 1,
                cursor,
                child_span,
                child.weight,
                inner_radius,
                ring_width,
                nodes,
            );
        }
        cursor += child_span;
    }
}

fn dimension(diagram: &Diagram, key: &str, default: i32) -> i32 {
    diagram
        .attr(key)
        .and_then(|value| value.trim().parse::<i32>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::super::model;
    use super::super::parser::parse;
    use super::*;

    fn laid_out(source: &str) -> Layout {
        let ast = parse(source).unwrap();
        let document = model::build(&ast).unwrap();
        layout(&document.diagrams[0])
    }

    #[test]
    fn a_sunburst_has_a_root_and_one_segment_per_node() {
        let layout = laid_out("sunburst { A: 1 { A1: 1; A2: 1; } B: 2; }");
        assert_eq!(layout.nodes.len(), 5);
        assert_eq!(layout.nodes[0].depth, 0);
        assert_eq!(layout.nodes[1].depth, 1);
        assert_eq!(layout.nodes[3].depth, 2);
        assert!(layout.radius > layout.inner_radius);
    }

    #[test]
    fn children_fill_their_parent_and_keep_source_order() {
        let layout = laid_out("sunburst { A: 1 { A1: 1; A2: 1; } B: 2; }");
        let a = &layout.nodes[1];
        let a1 = &layout.nodes[2];
        let a2 = &layout.nodes[3];
        assert!((a1.angle_start - a.angle_start).abs() < 1e-9);
        assert!((a2.angle_end - a.angle_end).abs() < 1e-9);
        assert!(a1.angle_end <= a2.angle_start + 1e-9);
        assert!((a1.span() - a.span() / 2.0).abs() < 1e-9);
        assert!((a2.span() - a.span() / 2.0).abs() < 1e-9);
    }

    #[test]
    fn larger_values_get_larger_wedges() {
        let layout = laid_out("sunburst { A: 1; B: 3; }");
        let a = &layout.nodes[1];
        let b = &layout.nodes[2];
        let ratio = b.span() / a.span();
        assert!((ratio - 3.0).abs() < 1e-9, "ratio was {ratio}");
    }

    #[test]
    fn an_explicit_parent_value_leaves_the_unused_part_empty() {
        let layout = laid_out("sunburst { A: 8 { A1: 1; } B: 2; }");
        let a = &layout.nodes[1];
        let a1 = &layout.nodes[2];
        assert!((a1.span() - a.span() / 8.0).abs() < 1e-9);
        assert!(a1.angle_end < a.angle_end - 1e-9);
    }

    #[test]
    fn children_that_add_up_to_more_than_the_parent_fill_its_wedge() {
        let layout = laid_out("sunburst { A: 1 { A1: 1; A2: 1; } B: 1; }");
        let a = &layout.nodes[1];
        let a2 = &layout.nodes[3];
        assert!((a2.angle_end - a.angle_end).abs() < 1e-9);
    }

    #[test]
    fn a_container_without_a_value_uses_the_sum_of_its_children() {
        let layout = laid_out("sunburst { A { A1: 2; A2: 3; } B: 5; }");
        assert_eq!(layout.nodes[1].value, 5.0);
        assert!((layout.nodes[1].span() - std::f64::consts::PI).abs() < 1e-9);
    }

    #[test]
    fn zero_weight_nodes_take_no_room() {
        let layout = laid_out("sunburst { A: 0; B: 2; }");
        assert_eq!(layout.nodes.len(), 2);
        assert_eq!(layout.nodes[1].label, "B");
    }

    #[test]
    fn a_focused_layout_starts_at_the_selected_node() {
        let ast = parse("sunburst { root \"All\"; A: 20 { A1: 5; A2: 5; } B: 10; }").unwrap();
        let document = model::build(&ast).unwrap();
        let diagram = &document.diagrams[0];
        let full = layout(diagram);
        let images = full
            .nodes
            .iter()
            .position(|node| node.label == "A")
            .expect("A");
        let focused = layout_focused(diagram, images);
        assert_eq!(focused.nodes[0].label, "A");
        assert_eq!(focused.nodes[0].depth, 0);
        assert_eq!(focused.nodes[0].value, 20.0);
        assert_eq!(focused.nodes[1].label, "A1");
        assert_eq!(focused.nodes[2].label, "A2");
        assert!((focused.nodes[1].span() - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        assert!(node_at(diagram, images).is_some());
    }

    #[test]
    fn a_root_without_children_is_one_circle() {
        let layout = laid_out("sunburst { root \"Only\"; }");
        assert_eq!(layout.nodes.len(), 1);
        assert_eq!(layout.nodes[0].r1, layout.inner_radius);
        assert!(layout.nodes[0].r1 > 0);
    }

    #[test]
    fn dimensions_come_from_the_diagram_attributes() {
        let layout = laid_out("sunburst { width = 400; height = 300; A: 1; }");
        assert_eq!((layout.width, layout.height), (400, 300));
        assert!(layout.radius <= 150);
    }

    #[test]
    fn the_layout_is_deterministic() {
        let source = "sunburst { A: 2 { A1: 1; A2: 1; } B: 3; C: 4; }";
        assert_eq!(laid_out(source), laid_out(source));
    }
}
