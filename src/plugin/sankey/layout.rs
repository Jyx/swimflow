//! Layout: the sankey diagram -> pixel geometry.
//!
//! Nodes are assigned to layers by the longest path through the flows. Each
//! layer is a column; within a column the nodes are ordered by the average
//! position of their neighbours, which keeps most links from crossing. Node
//! heights and link thicknesses share one scale, so a flow that carries twice
//! the value is twice as thick.
//!
//! The graph must be acyclic: a cycle is reported instead of being broken
//! silently. The result is deterministic. [`layout`] does not depend on the
//! font; [`layout_measured`] sizes the label gutters from the measured labels
//! with the pinned font, so it is deterministic too.

use std::collections::VecDeque;

use super::ast::{Attr, attr_value};
use super::model::{Diagram, Node};
use crate::text::TextMeasurer;

/// Space around the whole drawing.
pub const MARGIN: i32 = 24;
/// Default canvas size.
pub const DEFAULT_WIDTH: i32 = 900;
pub const DEFAULT_HEIGHT: i32 = 520;
/// Width of a node bar.
pub const NODE_WIDTH: f32 = 18.0;
/// Space above and below the columns.
pub const TOP: i32 = 32;
pub const BOTTOM: i32 = 32;
/// The smallest label gutter on the left and right, and the largest one when
/// the gutter does not come from measured labels.
pub const MIN_LABEL_SPACE: f32 = 36.0;
const MAX_LABEL_SPACE: f32 = 110.0;
/// The largest share of the canvas width a measured gutter may take.
pub const MAX_GUTTER_SHARE: f32 = 0.3;
/// The room around an end label: the gap to the bar and to the canvas edge
/// (see the renderer's label boxes).
pub const LABEL_PADDING: f32 = 12.0;

/// How the node columns line up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// The longest path from a source decides the column (the default).
    Left,
    /// Like [`Align::Left`], but every node without outgoing flows moves to
    /// the rightmost column, so all sinks share one final column.
    Justify,
}

impl Align {
    fn of(diagram: &Diagram) -> Result<Self, String> {
        match diagram.attr("align") {
            None => Ok(Self::Left),
            Some(value) if value.eq_ignore_ascii_case("left") => Ok(Self::Left),
            Some(value) if value.eq_ignore_ascii_case("justify") => Ok(Self::Justify),
            Some(value) => Err(format!(
                "unknown align value {value:?}; use \"left\" or \"justify\""
            )),
        }
    }
}

/// The complete geometry of a sankey diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The x position of every layer's node column.
    pub layer_x: Vec<f32>,
    /// The horizontal distance between two layers.
    pub layer_step: f32,
    /// The gutter reserved for the first column's labels, on the left.
    pub label_left: f32,
    /// The gutter reserved for the last column's labels, on the right.
    pub label_right: f32,
    /// The placed nodes, in source order.
    pub nodes: Vec<NodeLayout>,
    /// The placed flows, in source order.
    pub flows: Vec<FlowLayout>,
}

/// A placed node.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeLayout {
    /// The text drawn next to the bar.
    pub label: String,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The layer (column) the node belongs to.
    pub layer: usize,
    /// The total value flowing in.
    pub value_in: f64,
    /// The total value flowing out.
    pub value_out: f64,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// The line the node was first seen on (for diagnostics).
    pub line: usize,
}

impl NodeLayout {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The value that decides the node's height: the larger side.
    pub fn value(&self) -> f64 {
        self.value_in.max(self.value_out)
    }
}

/// A placed flow.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowLayout {
    /// The index of the source node in [`Layout::nodes`].
    pub source: usize,
    /// The index of the target node in [`Layout::nodes`].
    pub target: usize,
    pub value: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The thickness of the link.
    pub thickness: f32,
    /// The start and end of the link's center line.
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    /// The line the flow starts on (for diagnostics).
    pub line: usize,
}

impl FlowLayout {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// Compute the geometry of a sankey diagram with the default label gutters,
/// which do not depend on the font.
pub fn layout(diagram: &Diagram) -> Result<Layout, String> {
    layout_with_gutters(diagram, None)
}

/// Compute the geometry with label gutters sized from the measured labels.
///
/// The first and last columns' labels sit outside the bars, so each gutter
/// grows to the widest label it holds (plus the padding the renderer uses),
/// at least [`MIN_LABEL_SPACE`] and at most [`MAX_GUTTER_SHARE`] of the
/// canvas width. A label that is still too wide is shortened by the renderer.
pub fn layout_measured(diagram: &Diagram, text: &mut TextMeasurer) -> Result<Layout, String> {
    let first = layout(diagram)?;
    let last_layer = first.layer_x.len().saturating_sub(1);
    let mut left = 0.0f32;
    let mut right = 0.0f32;
    for node in &first.nodes {
        if node.label.is_empty() {
            continue;
        }
        let width = text.measure(&node.label, None).width + LABEL_PADDING;
        if node.layer == 0 {
            left = left.max(width);
        } else if node.layer == last_layer {
            right = right.max(width);
        }
    }
    let cap = (first.width as f32 * MAX_GUTTER_SHARE).max(MIN_LABEL_SPACE);
    let gutter = |needed: f32| needed.clamp(MIN_LABEL_SPACE, cap).ceil();
    layout_with_gutters(diagram, Some((gutter(left), gutter(right))))
}

fn layout_with_gutters(diagram: &Diagram, gutters: Option<(f32, f32)>) -> Result<Layout, String> {
    let width = dimension(diagram, "width", DEFAULT_WIDTH);
    let height = dimension(diagram, "height", DEFAULT_HEIGHT);

    // Only nodes with a positive value take room.
    let active: Vec<bool> = diagram
        .nodes
        .iter()
        .map(|node| node.value() > 0.0)
        .collect();

    // (source, target, value, line) of every flow that takes room.
    let mut edges: Vec<(usize, usize, f64, usize)> = Vec::new();
    for flow in &diagram.flows {
        if flow.value <= 0.0 {
            continue;
        }
        if flow.source == flow.target {
            return Err(format!(
                "line {}: a sankey flow cannot go from {:?} to itself",
                flow.line, diagram.nodes[flow.source].name
            ));
        }
        if active[flow.source] && active[flow.target] {
            edges.push((flow.source, flow.target, flow.value, flow.line));
        }
    }
    if edges.is_empty() {
        return Err("a sankey diagram needs at least one flow with a positive value".to_string());
    }

    let mut indegree = vec![0usize; diagram.nodes.len()];
    let mut outgoing: Vec<Vec<usize>> = vec![Vec::new(); diagram.nodes.len()];
    for &(source, target, _, _) in &edges {
        indegree[target] += 1;
        outgoing[source].push(target);
    }

    // Kahn's algorithm, in source order, so the result is deterministic.
    let mut queue: VecDeque<usize> = VecDeque::new();
    for (index, &is_active) in active.iter().enumerate() {
        if is_active && indegree[index] == 0 {
            queue.push_back(index);
        }
    }
    let mut order = Vec::new();
    while let Some(node) = queue.pop_front() {
        order.push(node);
        for &target in &outgoing[node] {
            indegree[target] -= 1;
            if indegree[target] == 0 {
                queue.push_back(target);
            }
        }
    }
    let active_count = active.iter().filter(|active| **active).count();
    if order.len() != active_count {
        return Err(describe_cycle(diagram, &edges, &indegree));
    }

    // The longest path gives every node a layer.
    let mut layer_of = vec![0usize; diagram.nodes.len()];
    for &node in &order {
        for &target in &outgoing[node] {
            layer_of[target] = layer_of[target].max(layer_of[node] + 1);
        }
    }
    let layer_count = layer_of.iter().copied().max().unwrap_or(0) + 1;
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); layer_count];
    for (index, &is_active) in active.iter().enumerate() {
        if is_active {
            layers[layer_of[index]].push(index);
        }
    }

    // Justified alignment: a node without outgoing flows moves to the
    // rightmost layer, so the sinks share one final column. No layer is
    // emptied by this: a node in layer i + 1 always has a predecessor in
    // layer i, and that predecessor has an outgoing flow.
    if Align::of(diagram)? == Align::Justify {
        let last = layer_count - 1;
        let sinks: Vec<usize> = (0..diagram.nodes.len())
            .filter(|&node| active[node] && outgoing[node].is_empty() && layer_of[node] != last)
            .collect();
        for node in sinks {
            layers[layer_of[node]].retain(|&kept| kept != node);
            layers[last].push(node);
            layer_of[node] = last;
        }
    }

    // Barycenter sweeps over a graph where every long link is split into a
    // chain of dummy nodes give a few candidate orderings; the one that draws
    // the fewest crossings wins, the earliest on a tie. Only the source order
    // and the flows decide the result.
    let mut best: Option<((usize, f64), Layout)> = None;
    for ordering in order_layers(&layers, &edges, &layer_of, diagram.nodes.len()) {
        let placed = place(diagram, &ordering, width, height, gutters)?;
        let score = (crossing_count(&placed), crossing_cost(&placed));
        if best.as_ref().is_none_or(|(kept, _)| fewer(score, *kept)) {
            best = Some((score, placed));
        }
    }
    Ok(best.expect("at least one ordering").1)
}

/// Place the nodes and links of an ordered set of layers.
fn place(
    diagram: &Diagram,
    layers: &[Vec<usize>],
    width: i32,
    height: i32,
    gutters: Option<(f32, f32)>,
) -> Result<Layout, String> {
    let layer_count = layers.len();
    let available_height = (height - TOP - BOTTOM).max(1) as f32;
    let max_count = layers.iter().map(Vec::len).max().unwrap_or(1).max(1);
    // A middle column's labels sit in the gap above their bars, so with a
    // middle column the gap is larger: it holds a label line and some air.
    let (share, widest) = if layer_count > 2 {
        (0.30, 30.0)
    } else {
        (0.18, 14.0)
    };
    let gap = if max_count > 1 {
        (available_height * share / (max_count - 1) as f32).clamp(1.0, widest)
    } else {
        0.0
    };
    let max_layer_value = layers
        .iter()
        .map(|layer| {
            layer
                .iter()
                .map(|&node| diagram.nodes[node].value())
                .sum::<f64>()
        })
        .fold(0.0f64, f64::max);
    if max_layer_value <= 0.0 {
        return Err("a sankey diagram needs at least one flow with a positive value".to_string());
    }
    let height_room = (available_height - gap * (max_count - 1) as f32).max(1.0);
    let scale = height_room as f64 / max_layer_value;

    let default_space = ((width as f32) * 0.12).clamp(MIN_LABEL_SPACE, MAX_LABEL_SPACE);
    let (label_left, label_right) = gutters.unwrap_or((default_space, default_space));
    let mut left = MARGIN as f32 + label_left;
    let mut right = width as f32 - MARGIN as f32 - label_right - NODE_WIDTH;
    if right <= left {
        left = (width as f32 - NODE_WIDTH) / 2.0;
        right = left;
    }
    let layer_step = if layer_count > 1 {
        (right - left) / (layer_count - 1) as f32
    } else {
        0.0
    };
    let layer_x: Vec<f32> = (0..layer_count)
        .map(|index| left + layer_step * index as f32)
        .collect();

    // Place every active node; inactive nodes are simply absent.
    let mut geometry: Vec<Option<(usize, f32, f32, f32)>> = vec![None; diagram.nodes.len()];
    for (layer_index, layer) in layers.iter().enumerate() {
        let heights: Vec<f32> = layer
            .iter()
            .map(|&node| (diagram.nodes[node].value() * scale) as f32)
            .collect();
        let total: f32 = heights.iter().sum::<f32>() + gap * layer.len().saturating_sub(1) as f32;
        let mut cursor = TOP as f32 + (available_height - total) / 2.0;
        for (&node, &node_height) in layer.iter().zip(&heights) {
            geometry[node] = Some((layer_index, layer_x[layer_index], cursor, node_height));
            cursor += node_height + gap;
        }
    }

    let mut nodes = Vec::new();
    let mut layout_index = vec![None; diagram.nodes.len()];
    for (index, node) in diagram.nodes.iter().enumerate() {
        let Some((layer, x, y, node_height)) = geometry[index] else {
            continue;
        };
        layout_index[index] = Some(nodes.len());
        nodes.push(node_layout(node, layer, x, y, node_height));
    }

    let mut flows = Vec::new();
    for flow in &diagram.flows {
        if flow.value <= 0.0 {
            continue;
        }
        let (Some(source), Some(target)) = (layout_index[flow.source], layout_index[flow.target])
        else {
            continue;
        };
        flows.push(FlowLayout {
            source,
            target,
            value: flow.value,
            attrs: flow.attrs.clone(),
            thickness: (flow.value * scale) as f32,
            x1: nodes[source].x + NODE_WIDTH,
            y1: 0.0,
            x2: nodes[target].x,
            y2: 0.0,
            line: flow.line,
        });
    }

    place_flow_ends(&mut nodes, &mut flows);
    Ok(Layout {
        width,
        height,
        layer_x,
        layer_step,
        label_left,
        label_right,
        nodes,
        flows,
    })
}

/// The number of pairs of drawn links that cross each other.
///
/// Two links cross when their vertical order changes between the start and
/// the end of the part of the canvas they share. The ribbons are monotone
/// curves, so comparing their center lines at both ends of the shared
/// horizontal span is enough. Links that touch the same node end are not
/// counted at that end.
pub fn crossing_count(layout: &Layout) -> usize {
    let center = |flow: &FlowLayout, x: f32| {
        if flow.x2 <= flow.x1 {
            return flow.y1;
        }
        let t = ((x - flow.x1) / (flow.x2 - flow.x1)).clamp(0.0, 1.0);
        // The ribbon's center is a cubic with both control points halfway,
        // which is the smoothstep of t.
        let s = t * t * (3.0 - 2.0 * t);
        flow.y1 + (flow.y2 - flow.y1) * s
    };
    let mut count = 0;
    for (index, a) in layout.flows.iter().enumerate() {
        for b in &layout.flows[index + 1..] {
            let start = a.x1.max(b.x1);
            let end = a.x2.min(b.x2);
            if end <= start {
                continue;
            }
            let before = center(a, start) - center(b, start);
            let after = center(a, end) - center(b, end);
            if before * after < -0.01 {
                count += 1;
            }
        }
    }
    count
}

/// The drawn crossings weighted by the product of the two ribbons'
/// thicknesses, so thick ribbons crossing cost more than thin ones.
fn crossing_cost(layout: &Layout) -> f64 {
    let center = |flow: &FlowLayout, x: f32| {
        if flow.x2 <= flow.x1 {
            return flow.y1;
        }
        let t = ((x - flow.x1) / (flow.x2 - flow.x1)).clamp(0.0, 1.0);
        let s = t * t * (3.0 - 2.0 * t);
        flow.y1 + (flow.y2 - flow.y1) * s
    };
    let mut cost = 0.0;
    for (index, a) in layout.flows.iter().enumerate() {
        for b in &layout.flows[index + 1..] {
            let start = a.x1.max(b.x1);
            let end = a.x2.min(b.x2);
            if end <= start {
                continue;
            }
            let before = center(a, start) - center(b, start);
            let after = center(a, end) - center(b, end);
            if before * after < -0.01 {
                cost += f64::from(a.thickness) * f64::from(b.thickness);
            }
        }
    }
    cost
}

/// The most down-and-up sweep pairs the ordering may take.
const MAX_SWEEPS: usize = 32;
/// Stop after this many sweep pairs without fewer crossings.
const PATIENCE: usize = 4;

/// Order the nodes inside every layer to reduce link crossings.
///
/// A link that skips layers gets one dummy node in every layer it passes, so
/// it takes part in the ordering like a chain of short links instead of
/// pulling its ends across the columns in between. Down and up barycenter
/// sweeps repeat until the crossing count has not improved for a few rounds,
/// and a neighbour-swap pass follows each round. Ties keep the current order,
/// which starts as the source order, so the result is deterministic.
///
/// The dummy nodes take no room when the nodes are placed, so the count on
/// the layered graph is only an estimate of the drawn crossings. The
/// function returns candidate orderings of the real nodes instead of one:
/// the plain weighted sweeps first, then the best dummy-node ordering, then
/// every other ordering the rounds produced. The caller places each and
/// keeps the one that draws the fewest crossings.
fn order_layers(
    layers: &[Vec<usize>],
    edges: &[(usize, usize, f64, usize)],
    layer_of: &[usize],
    node_count: usize,
) -> Vec<Vec<Vec<usize>>> {
    let mut candidates = vec![plain_sweeps(layers, edges, node_count)];
    let mut seen: Vec<Vec<Vec<usize>>> = Vec::new();
    let mut virtual_layers = layers.to_vec();
    // Neighbour lists with the flow value, for the weighted barycenters; a
    // dummy chain carries the value of its link.
    let mut up: Vec<Vec<(usize, f64)>> = vec![Vec::new(); node_count];
    let mut down: Vec<Vec<(usize, f64)>> = vec![Vec::new(); node_count];
    for &(source, target, value, _) in edges {
        let mut previous = source;
        let passed = layer_of[source] + 1..layer_of[target];
        for layer in &mut virtual_layers[passed] {
            let dummy = up.len();
            up.push(Vec::new());
            down.push(Vec::new());
            layer.push(dummy);
            down[previous].push((dummy, value));
            up[dummy].push((previous, value));
            previous = dummy;
        }
        down[previous].push((target, value));
        up[target].push((previous, value));
    }

    let mut position = vec![0.0f64; up.len()];
    update_positions(&virtual_layers, &mut position);
    let mut best = virtual_layers.clone();
    let mut best_count = crossings(&virtual_layers, &down, &position);
    let mut stale = 0;
    for _ in 0..MAX_SWEEPS {
        if best_count.0 == 0 {
            break;
        }
        for layer in 1..virtual_layers.len() {
            sort_layer(&mut virtual_layers[layer], &up, &position);
            update_positions(&virtual_layers, &mut position);
        }
        for layer in (0..virtual_layers.len().saturating_sub(1)).rev() {
            sort_layer(&mut virtual_layers[layer], &down, &position);
            update_positions(&virtual_layers, &mut position);
        }
        let count = transpose(&mut virtual_layers, &down, &mut position);
        seen.push(virtual_layers.clone());
        if fewer(count, best_count) {
            best_count = count;
            best = virtual_layers.clone();
            stale = 0;
        } else {
            stale += 1;
            if stale >= PATIENCE {
                break;
            }
        }
    }

    let real = |ordering: &[Vec<usize>]| -> Vec<Vec<usize>> {
        ordering
            .iter()
            .map(|layer| {
                layer
                    .iter()
                    .copied()
                    .filter(|&node| node < node_count)
                    .collect()
            })
            .collect()
    };
    let best = real(&best);
    if !candidates.contains(&best) {
        candidates.push(best);
    }
    for ordering in seen {
        let ordering = real(&ordering);
        if !candidates.contains(&ordering) {
            candidates.push(ordering);
        }
    }
    candidates
}

/// Four value-weighted barycenter sweeps over the real nodes only: the
/// ordering swimflow used before long links got dummy nodes. It stays a
/// candidate, so the dummy-node ordering is only used where it draws fewer
/// crossings.
fn plain_sweeps(
    layers: &[Vec<usize>],
    edges: &[(usize, usize, f64, usize)],
    node_count: usize,
) -> Vec<Vec<usize>> {
    let mut layers = layers.to_vec();
    let mut weighted_out: Vec<Vec<(usize, f64)>> = vec![Vec::new(); node_count];
    let mut weighted_in: Vec<Vec<(usize, f64)>> = vec![Vec::new(); node_count];
    for &(source, target, value, _) in edges {
        weighted_out[source].push((target, value));
        weighted_in[target].push((source, value));
    }
    let mut position = vec![0.0f64; node_count];
    for _ in 0..4 {
        update_positions(&layers, &mut position);
        for layer in 1..layers.len() {
            sort_layer(&mut layers[layer], &weighted_in, &position);
            update_positions(&layers, &mut position);
        }
        for layer in (0..layers.len().saturating_sub(1)).rev() {
            sort_layer(&mut layers[layer], &weighted_out, &position);
            update_positions(&layers, &mut position);
        }
    }
    layers
}

/// Whether crossing score `a` beats `b`: fewer crossings first, then the
/// smaller value-weighted cost.
fn fewer(a: (usize, f64), b: (usize, f64)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
}

/// The most passes of [`transpose`] after one sweep pair.
const TRANSPOSE_PASSES: usize = 8;

/// Swap neighbouring nodes of a layer while that lowers the crossing score,
/// in a fixed order (layer by layer, top to bottom). Barycenter sweeps often
/// stop one swap short of a better ordering; this finishes the job. Returns
/// the score of the final ordering.
fn transpose(
    layers: &mut [Vec<usize>],
    down: &[Vec<(usize, f64)>],
    position: &mut [f64],
) -> (usize, f64) {
    let mut score = crossings(layers, down, position);
    for _ in 0..TRANSPOSE_PASSES {
        let mut improved = false;
        for layer in 0..layers.len() {
            for index in 1..layers[layer].len() {
                layers[layer].swap(index - 1, index);
                update_positions(layers, position);
                let swapped = crossings(layers, down, position);
                if fewer(swapped, score) {
                    score = swapped;
                    improved = true;
                } else {
                    layers[layer].swap(index - 1, index);
                    update_positions(layers, position);
                }
            }
        }
        if !improved || score.0 == 0 {
            break;
        }
    }
    score
}

/// The crossings between neighbouring layers of the layered graph (dummy
/// nodes included), each crossing pair weighted by the product of the two
/// flow values, so two thick ribbons crossing cost more than two thin ones.
fn crossings(layers: &[Vec<usize>], down: &[Vec<(usize, f64)>], position: &[f64]) -> (usize, f64) {
    let mut count = 0;
    let mut cost = 0.0;
    for layer in layers {
        let mut links: Vec<(f64, f64, f64)> = Vec::new();
        for &node in layer {
            for &(next, value) in &down[node] {
                links.push((position[node], position[next], value));
            }
        }
        for (index, a) in links.iter().enumerate() {
            for b in &links[index + 1..] {
                if (a.0 - b.0) * (a.1 - b.1) < 0.0 {
                    count += 1;
                    cost += a.2 * b.2;
                }
            }
        }
    }
    (count, cost)
}

fn update_positions(layers: &[Vec<usize>], position: &mut [f64]) {
    for layer in layers {
        for (index, &node) in layer.iter().enumerate() {
            position[node] = index as f64;
        }
    }
}

/// Sort a layer by the value-weighted mean position of each node's
/// neighbours, so a thick link pulls its ends closer together than a thin
/// one and the heavy ribbons cross less.
fn sort_layer(layer: &mut [usize], neighbours: &[Vec<(usize, f64)>], position: &[f64]) {
    layer.sort_by(|&a, &b| {
        let barycenter = |node: usize| {
            let list = &neighbours[node];
            let weight: f64 = list.iter().map(|&(_, value)| value).sum();
            if weight <= 0.0 {
                position[node]
            } else {
                list.iter()
                    .map(|&(other, value)| position[other] * value)
                    .sum::<f64>()
                    / weight
            }
        };
        barycenter(a)
            .partial_cmp(&barycenter(b))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(position[a].total_cmp(&position[b]))
    });
}

/// Name one cycle among the nodes Kahn's algorithm could not order, with
/// the source lines of its flows. Every such node still has a predecessor
/// among them, so walking backwards always closes a loop.
fn describe_cycle(
    diagram: &Diagram,
    edges: &[(usize, usize, f64, usize)],
    indegree: &[usize],
) -> String {
    let stuck = |node: usize| indegree[node] > 0;
    let Some(start) = (0..indegree.len()).find(|&node| stuck(node)) else {
        return "the sankey graph has a cycle".to_string();
    };
    // Walk backwards along the first flow (in source order) into a stuck node.
    let mut seen = vec![None; indegree.len()];
    let mut path: Vec<(usize, usize)> = Vec::new(); // (node, line of flow into it)
    let mut node = start;
    while seen[node].is_none() {
        seen[node] = Some(path.len());
        let Some(&(source, _, _, line)) = edges
            .iter()
            .find(|&&(source, target, _, _)| target == node && stuck(source))
        else {
            return "the sankey graph has a cycle".to_string();
        };
        path.push((node, line));
        node = source;
    }
    // `node` closes the loop; keep the part of the walk from it onwards and
    // turn it the right way round.
    let mut cycle: Vec<(usize, usize)> = path[seen[node].unwrap_or(0)..].to_vec();
    cycle.reverse();
    let mut names = vec![format!("{:?}", diagram.nodes[node].name)];
    let mut lines = Vec::new();
    for &(member, line) in &cycle {
        names.push(format!("{:?}", diagram.nodes[member].name));
        lines.push(line.to_string());
    }
    format!(
        "the sankey graph has a cycle: {} (flows on lines {})",
        names.join(" -> "),
        lines.join(", ")
    )
}

fn node_layout(node: &Node, layer: usize, x: f32, y: f32, height: f32) -> NodeLayout {
    NodeLayout {
        label: node.label.clone(),
        attrs: node.attrs.clone(),
        layer,
        value_in: node.value_in,
        value_out: node.value_out,
        x,
        y,
        width: NODE_WIDTH,
        height,
        line: node.line,
    }
}

/// Distribute the link ends along the sides of the bars.
fn place_flow_ends(nodes: &mut [NodeLayout], flows: &mut [FlowLayout]) {
    let mut outgoing: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut incoming: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (index, flow) in flows.iter().enumerate() {
        outgoing[flow.source].push(index);
        incoming[flow.target].push(index);
    }

    for (node_index, node) in nodes.iter().enumerate() {
        outgoing[node_index].sort_by(|&a, &b| {
            let center = |flow: &FlowLayout| nodes[flow.target].y + nodes[flow.target].height / 2.0;
            center(&flows[a])
                .partial_cmp(&center(&flows[b]))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        let total: f32 = outgoing[node_index]
            .iter()
            .map(|&flow| flows[flow].thickness)
            .sum();
        let mut cursor = node.y + (node.height - total) / 2.0;
        for &flow in &outgoing[node_index] {
            flows[flow].y1 = cursor + flows[flow].thickness / 2.0;
            cursor += flows[flow].thickness;
        }

        incoming[node_index].sort_by(|&a, &b| {
            let center = |flow: &FlowLayout| nodes[flow.source].y + nodes[flow.source].height / 2.0;
            center(&flows[a])
                .partial_cmp(&center(&flows[b]))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        let total: f32 = incoming[node_index]
            .iter()
            .map(|&flow| flows[flow].thickness)
            .sum();
        let mut cursor = node.y + (node.height - total) / 2.0;
        for &flow in &incoming[node_index] {
            flows[flow].y2 = cursor + flows[flow].thickness / 2.0;
            cursor += flows[flow].thickness;
        }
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
        layout(&document.diagrams[0]).unwrap()
    }

    #[test]
    fn sources_sit_left_of_targets() {
        let layout = laid_out("sankey { A -> B: 2; B -> C: 2; }");
        assert_eq!(layout.nodes.len(), 3);
        let a = &layout.nodes[0];
        let b = &layout.nodes[1];
        let c = &layout.nodes[2];
        assert!(a.x < b.x && b.x < c.x, "{a:?} {b:?} {c:?}");
        assert_eq!((a.layer, b.layer, c.layer), (0, 1, 2));
    }

    #[test]
    fn a_flow_twice_as_large_is_twice_as_thick() {
        let layout = laid_out("sankey { A -> B: 2; C -> D: 4; }");
        let small = &layout.flows[0];
        let large = &layout.flows[1];
        let ratio = large.thickness / small.thickness;
        assert!((ratio - 2.0).abs() < 0.01, "ratio was {ratio}");
    }

    #[test]
    fn links_stay_inside_their_nodes() {
        let layout = laid_out("sankey { A -> B: 2; A -> C: 3; B -> D: 2; C -> D: 3; }");
        for flow in &layout.flows {
            let source = &layout.nodes[flow.source];
            let target = &layout.nodes[flow.target];
            assert!(flow.y1 >= source.y - 0.01, "{flow:?} {source:?}");
            assert!(flow.y1 <= source.y + source.height + 0.01, "{flow:?}");
            assert!(flow.y2 >= target.y - 0.01, "{flow:?} {target:?}");
            assert!(flow.y2 <= target.y + target.height + 0.01, "{flow:?}");
            assert!((flow.x1 - (source.x + NODE_WIDTH)).abs() < 0.01);
            assert!((flow.x2 - target.x).abs() < 0.01);
        }
    }

    #[test]
    fn nodes_stay_inside_the_canvas() {
        let layout = laid_out("sankey { width = 700; height = 400; A -> B: 2; B -> C: 3; }");
        for node in &layout.nodes {
            assert!(node.x >= 0.0 && node.x + node.width <= layout.width as f32);
            assert!(node.y >= 0.0 && node.y + node.height <= layout.height as f32);
        }
    }

    #[test]
    fn a_cycle_is_an_error() {
        let ast = parse("sankey { A -> B: 1; B -> A: 1; }").unwrap();
        let document = model::build(&ast).unwrap();
        let err = layout(&document.diagrams[0]).unwrap_err();
        assert!(err.contains("cycle"), "{err}");
    }

    #[test]
    fn a_cycle_names_its_path_and_lines() {
        let ast =
            parse("sankey {\n  S -> A: 1;\n  A -> B: 1;\n  B -> C: 1;\n  C -> A: 1;\n}\n").unwrap();
        let document = model::build(&ast).unwrap();
        let err = layout(&document.diagrams[0]).unwrap_err();
        assert!(
            err.contains("\"C\" -> \"A\" -> \"B\" -> \"C\"")
                || err.contains("\"A\" -> \"B\" -> \"C\" -> \"A\""),
            "{err}"
        );
        assert!(err.contains("lines"), "{err}");
        for line in ["3", "4", "5"] {
            assert!(err.contains(line), "{err}");
        }
        assert!(!err.contains("\"S\""), "{err}");
    }

    #[test]
    fn the_heavy_link_pulls_its_target_up() {
        // B gets most of A's value, D most of C's; A sits above C, so the
        // heavy targets should keep the same order and not cross.
        let layout = laid_out("sankey { A -> D: 1; A -> B: 9; C -> B: 1; C -> D: 9; }");
        let y = |label: &str| layout.nodes.iter().find(|n| n.label == label).unwrap().y;
        assert!(y("A") < y("C"));
        assert!(y("B") < y("D"), "B {} D {}", y("B"), y("D"));
    }

    #[test]
    fn a_middle_column_leaves_room_for_labels_between_its_nodes() {
        // The labels of a middle column sit above their bars, so the gap
        // between two nodes must hold a line of text.
        let layout = laid_out(
            "sankey { A -> B: 1; A -> C: 1; A -> D: 1; B -> E: 1; C -> E: 1; D -> E: 1; }",
        );
        let mut middle: Vec<_> = layout.nodes.iter().filter(|n| n.layer == 1).collect();
        middle.sort_by(|a, b| a.y.total_cmp(&b.y));
        assert_eq!(middle.len(), 3);
        for pair in middle.windows(2) {
            let gap = pair[1].y - (pair[0].y + pair[0].height);
            assert!(gap >= 24.0, "gap {gap}");
        }
    }

    #[test]
    fn a_self_flow_is_an_error() {
        let ast = parse("sankey { A -> A: 1; }").unwrap();
        let document = model::build(&ast).unwrap();
        let err = layout(&document.diagrams[0]).unwrap_err();
        assert!(err.contains("itself"), "{err}");
        assert!(err.contains("line 1"), "{err}");
    }

    #[test]
    fn zero_flows_take_no_room() {
        let layout = laid_out("sankey { A -> B: 0; C -> D: 2; }");
        assert_eq!(layout.nodes.len(), 2);
        assert_eq!(layout.flows.len(), 1);
        assert_eq!(layout.nodes[0].label, "C");
    }

    #[test]
    fn the_layout_is_deterministic() {
        let source = "sankey { A -> C: 1; B -> C: 2; C -> D: 3; B -> D: 1; }";
        assert_eq!(laid_out(source), laid_out(source));
    }

    #[test]
    fn justify_moves_sinks_to_the_rightmost_layer() {
        let layout = laid_out("sankey { align = justify; A -> B: 1; A -> C: 1; C -> D: 1; }");
        let layer = |label: &str| {
            layout
                .nodes
                .iter()
                .find(|node| node.label == label)
                .map(|node| node.layer)
                .unwrap()
        };
        // Without justify B would stay in layer 1, next to C.
        assert_eq!((layer("A"), layer("C")), (0, 1));
        assert_eq!(layer("B"), layer("D"), "B and D share the last column");
        let last = layout.layer_x.len() - 1;
        let x = |label: &str| {
            layout
                .nodes
                .iter()
                .find(|node| node.label == label)
                .map(|node| node.x)
                .unwrap()
        };
        assert_eq!(layer("B"), last);
        let xb = x("B");
        let xd = x("D");
        assert!((xb - xd).abs() < 0.01, "{xb} {xd}");
    }

    #[test]
    fn left_keeps_the_longest_path_layers() {
        let layout = laid_out("sankey { align = left; A -> B: 1; A -> C: 1; C -> D: 1; }");
        let layer = |label: &str| {
            layout
                .nodes
                .iter()
                .find(|node| node.label == label)
                .map(|node| node.layer)
                .unwrap()
        };
        assert_eq!(
            (layer("A"), layer("B"), layer("C"), layer("D")),
            (0, 1, 1, 2)
        );
    }

    #[test]
    fn an_unknown_align_is_an_error() {
        let ast = parse("sankey { align = middle; A -> B: 1; }").unwrap();
        let document = model::build(&ast).unwrap();
        let err = layout(&document.diagrams[0]).unwrap_err();
        assert!(err.contains("align"), "{err}");
    }

    #[test]
    fn long_links_get_dummy_nodes_in_the_ordering() {
        // X -> D skips two layers. Without the dummy chain the old (weighted) four
        // sweeps left three crossings here; the chain lets X sit next to the
        // nodes it actually runs beside.
        let source = "sankey { A -> B: 2; B -> C: 2; C -> D: 2; X -> Y: 2; Y -> Z: 2; \
                      X -> D: 4; A -> W: 1; W -> V: 1; V -> Z: 1; }";
        let layout = laid_out(source);
        assert!(crossing_count(&layout) <= 1, "{layout:?}");
    }

    #[test]
    fn the_crossing_count_of_the_layered_graph() {
        // Two links that swap order cross once; parallel links do not.
        let down = vec![vec![(3, 1.0)], vec![(2, 1.0)], vec![], vec![]];
        let layers = vec![vec![0, 1], vec![2, 3]];
        let mut position = vec![0.0; 4];
        update_positions(&layers, &mut position);
        assert_eq!(crossings(&layers, &down, &position), (1, 1.0));
        let layers = vec![vec![0, 1], vec![3, 2]];
        update_positions(&layers, &mut position);
        assert_eq!(crossings(&layers, &down, &position), (0, 0.0));
    }

    #[test]
    fn justify_keeps_links_inside_their_nodes() {
        let layout =
            laid_out("sankey { align = justify; A -> B: 2; B -> C: 1; A -> C: 1; C -> D: 2; }");
        for flow in &layout.flows {
            let source = &layout.nodes[flow.source];
            let target = &layout.nodes[flow.target];
            assert!(flow.y1 >= source.y - 0.01 && flow.y1 <= source.y + source.height + 0.01);
            assert!(flow.y2 >= target.y - 0.01 && flow.y2 <= target.y + target.height + 0.01);
        }
    }
}
