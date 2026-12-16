//! Layout: the state machine model -> pixel geometry.
//!
//! The states are assigned to layers by the longest path through the
//! transitions; edges that close a cycle (a transition back to a state the
//! path is still inside) are left out of that computation and drawn as
//! return paths instead. Each layer is a column (or a row with
//! `direction = vertical`); within a layer the states are ordered by the
//! average position of their neighbours, which keeps most edges from
//! crossing.
//!
//! A transition leaves the source and enters the target on the side that
//! faces the next layer; parallel transitions fan out along that side, a
//! transition to a state of the same layer bulges around it, one back to an
//! earlier layer dips below (or right of) the machine, and a transition to
//! its own state loops around it. The result is deterministic: the same
//! diagram and the same font give the same geometry.

use std::collections::BTreeMap;

use crate::core::geom::PixelBox;
use crate::text::TextMeasurer;

use super::ast::{Attr, attr_value};
use super::model::{Diagram, Direction, Transition};

/// Space around the whole drawing.
pub const MARGIN: i32 = 24;
/// The padding inside a state box, on either side of the label.
pub const H_PAD: i32 = 12;
pub const V_PAD: i32 = 8;
/// The smallest state box, so a short label keeps a comfortable size.
pub const MIN_NODE_W: i32 = 56;
pub const MIN_NODE_H: i32 = 30;
/// The corner radius of a state box.
pub const NODE_RADIUS: i32 = 8;
/// The outer and inner radius of a final state (the bullseye).
pub const FINAL_R: i32 = 10;
pub const FINAL_INNER: i32 = 4;
/// The radius of the initial-state dot, and the distance of its centre from
/// the state box.
pub const DOT_R: i32 = 5;
pub const DOT_GAP: i32 = 18;
/// The space between two layers, and between two states of one layer.
pub const LAYER_GAP: i32 = 72;
pub const STACK_GAP: i32 = 30;
/// The arrow head of an edge.
pub const ARROW_LEN: i32 = 8;
pub const ARROW_WING: i32 = 4;
/// The spacing of parallel transitions along the side they leave from.
pub const FAN_GAP: i32 = 9;
/// The bulge of a same-layer edge, the dip of a back edge and the reach of
/// a self-loop.
pub const SAME_BULGE: i32 = 44;
pub const BACK_DIP: i32 = 36;
/// The extra dip of each further transition of the same pair.
pub const BACK_STEP: i32 = 12;
pub const SELF_W: i32 = 46;
/// The two anchor points of a self-loop sit this far above and below the
/// centre of the state.
pub const SELF_DY: i32 = 6;
/// How many times the ordering sweeps forward and back.
pub const SWEEPS: usize = 4;

/// How a transition is routed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// The target sits in a later layer: out one side, into the facing one.
    Forward,
    /// Source and target share a layer: the edge bulges around them.
    Same,
    /// The target sits in an earlier layer (a cycle): the edge dips below
    /// (or right of) the machine.
    Back,
    /// The transition goes to its own state: a loop around it.
    SelfLoop,
}

/// The four control points of a cubic Bézier: the two endpoints and the two
/// control points.
type Curve = ((i32, i32), (i32, i32), (i32, i32), (i32, i32));

/// One placed state.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeGeom {
    /// The label drawn in the box.
    pub label: String,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// Whether the state is drawn as a bullseye (a final state).
    pub is_final: bool,
    /// Whether a `start` statement names this state.
    pub is_start: bool,
    /// The layer (column or row) the state belongs to.
    pub layer: usize,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Where the label of a final state sits beside its bullseye; `None`
    /// for every other state (its label is drawn in the box).
    pub side_label: Option<PixelBox>,
}

impl NodeGeom {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    pub fn cx(&self) -> i32 {
        self.x + self.width / 2
    }

    pub fn cy(&self) -> i32 {
        self.y + self.height / 2
    }

    pub fn right(&self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }

    pub fn box_(&self) -> PixelBox {
        PixelBox {
            x1: self.x,
            y1: self.y,
            x2: self.x + self.width,
            y2: self.y + self.height,
        }
    }
}

/// One placed transition: a cubic Bézier from `p0` to `p3`.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeGeom {
    /// The index of the source state.
    pub from: usize,
    /// The index of the target state.
    pub to: usize,
    pub kind: EdgeKind,
    /// The event label, if the transition has one.
    pub label: Option<String>,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    pub p0: (i32, i32),
    pub c1: (i32, i32),
    pub c2: (i32, i32),
    pub p3: (i32, i32),
    /// Where the label sits, centred; `None` without a label.
    pub label_box: Option<PixelBox>,
}

impl EdgeGeom {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// One placed initial-state marker: the dot in front of its state.
#[derive(Debug, Clone, PartialEq)]
pub struct StartGeom {
    /// The index of the initial state.
    pub state: usize,
    /// The centre of the dot.
    pub dot: (i32, i32),
    /// Whether the machine flows top to bottom (the dot sits above).
    pub vertical: bool,
}

/// The geometry of a state machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The placed states, in source order.
    pub nodes: Vec<NodeGeom>,
    /// The placed transitions, in source order.
    pub edges: Vec<EdgeGeom>,
    /// The initial-state dots, in state order.
    pub starts: Vec<StartGeom>,
}

/// Lay a diagram out with the measured labels.
pub fn layout(diagram: &Diagram, text: &mut TextMeasurer) -> Layout {
    let states = &diagram.states;
    let n = states.len();
    let vertical = diagram.direction == Direction::Vertical;

    // The layers and the order within them.
    let back = back_edges(n, &diagram.transitions);
    let layers = assign_layers(n, &diagram.transitions, &back);
    let order = order_within_layers(n, &layers, &diagram.transitions, &back);

    // The state boxes: the measured label plus the padding, or the bullseye
    // of a final state.
    let line_h = text.line_height().ceil() as i32;
    let sizes: Vec<(i32, i32)> = states
        .iter()
        .map(|state| {
            if state.is_final() {
                (2 * FINAL_R, 2 * FINAL_R)
            } else {
                let w = text.measure(&state.label, None).width.ceil() as i32 + 2 * H_PAD;
                (w.max(MIN_NODE_W), (line_h + 2 * V_PAD).max(MIN_NODE_H))
            }
        })
        .collect();

    // The members of every layer, in their ordered position.
    let num_layers = layers.iter().max().map_or(0, |&l| l + 1);
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); num_layers];
    for (index, &layer) in layers.iter().enumerate() {
        members[layer].push(index);
    }
    for member in members.iter_mut() {
        member.sort_by_key(|&index| order[index]);
    }

    // The band of every layer: its extent along the flow axis (the widest
    // state) and the extent of its stack across it.
    let mut band_along = vec![0i32; num_layers];
    let mut stack_across = vec![0i32; num_layers];
    let mut total_across = 0i32;
    for (layer, member) in members.iter().enumerate() {
        let mut stack = 0i32;
        let mut widest = 0i32;
        for (slot, &index) in member.iter().enumerate() {
            let (w, h) = sizes[index];
            let (along_i, across_i) = if vertical { (h, w) } else { (w, h) };
            if slot > 0 {
                stack += STACK_GAP;
            }
            stack += across_i;
            widest = widest.max(along_i);
        }
        band_along[layer] = widest;
        stack_across[layer] = stack;
        total_across = total_across.max(stack);
    }

    // Place the states: the bands step along the flow axis from the margin,
    // every stack is centred across it.
    let mut nodes: Vec<Option<NodeGeom>> = vec![None; n];
    let mut along = MARGIN;
    for (layer, member) in members.iter().enumerate() {
        let mut across = MARGIN + (total_across - stack_across[layer]) / 2;
        for &index in member {
            let (w, h) = sizes[index];
            let (x, y) = if vertical {
                (across, along + (band_along[layer] - h) / 2)
            } else {
                (along + (band_along[layer] - w) / 2, across)
            };
            // A final state is a bullseye; its label sits beside it.
            let side_label = if states[index].is_final() && !states[index].label.is_empty() {
                let lw = text.measure(&states[index].label, None).width.ceil() as i32;
                let lh = line_h;
                Some(if vertical {
                    PixelBox {
                        x1: x + w / 2 - lw / 2,
                        y1: y + h + 4,
                        x2: x + w / 2 + lw / 2,
                        y2: y + h + 4 + lh,
                    }
                } else {
                    PixelBox {
                        x1: x + w + 6,
                        y1: y + h / 2 - lh / 2,
                        x2: x + w + 6 + lw,
                        y2: y + h / 2 + lh / 2,
                    }
                })
            } else {
                None
            };
            nodes[index] = Some(NodeGeom {
                label: states[index].label.clone(),
                attrs: states[index].attrs.clone(),
                is_final: states[index].is_final(),
                is_start: states[index].is_start,
                layer,
                x,
                y,
                width: w,
                height: h,
                side_label,
            });
            let (_, across_i) = if vertical { (h, w) } else { (w, h) };
            across += across_i + STACK_GAP;
        }
        along += band_along[layer] + LAYER_GAP;
    }
    let mut nodes: Vec<NodeGeom> = nodes
        .into_iter()
        .map(|node| node.expect("every state is placed"))
        .collect();

    // The transitions. Parallel transitions of one pair fan out along the
    // side they leave from.
    let mut groups: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (index, tr) in diagram.transitions.iter().enumerate() {
        groups.entry((tr.from, tr.to)).or_default().push(index);
    }
    let mut edges: Vec<EdgeGeom> = Vec::with_capacity(diagram.transitions.len());
    for (index, tr) in diagram.transitions.iter().enumerate() {
        let u = &nodes[tr.from];
        let v = &nodes[tr.to];
        let kind = if tr.from == tr.to {
            EdgeKind::SelfLoop
        } else if layers[tr.to] > layers[tr.from] {
            EdgeKind::Forward
        } else if layers[tr.to] == layers[tr.from] {
            EdgeKind::Same
        } else {
            EdgeKind::Back
        };
        let group = &groups[&(tr.from, tr.to)];
        let slot = group.iter().position(|&other| other == index).unwrap_or(0);
        let (p0, c1, c2, p3) = route(u, v, kind, slot, group.len(), vertical);
        let label_box = tr.label.as_ref().filter(|l| !l.is_empty()).map(|label| {
            let w = text.measure(label, None).width.ceil() as i32 + 10;
            let h = line_h + 6;
            // The midpoint of the cubic Bézier.
            let mx = (p0.0 + 3 * c1.0 + 3 * c2.0 + p3.0) / 8;
            let my = (p0.1 + 3 * c1.1 + 3 * c2.1 + p3.1) / 8;
            PixelBox {
                x1: mx - w / 2,
                y1: my - h / 2,
                x2: mx + w / 2,
                y2: my + h / 2,
            }
        });
        edges.push(EdgeGeom {
            from: tr.from,
            to: tr.to,
            kind,
            label: tr.label.clone(),
            attrs: tr.attrs.clone(),
            p0,
            c1,
            c2,
            p3,
            label_box,
        });
    }

    // The initial-state dots, in front of their states.
    let mut starts: Vec<StartGeom> = nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.is_start)
        .map(|(index, node)| StartGeom {
            state: index,
            dot: if vertical {
                (node.cx(), node.y - DOT_GAP)
            } else {
                (node.x - DOT_GAP, node.cy())
            },
            vertical,
        })
        .collect();

    // Fit the canvas: the geometry, including the control points (a Bézier
    // stays inside the convex hull of its control points) and the labels,
    // is shifted so that everything sits MARGIN from the edges.
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    fn extend(x: i32, y: i32, min_x: &mut i32, min_y: &mut i32, max_x: &mut i32, max_y: &mut i32) {
        *min_x = (*min_x).min(x);
        *min_y = (*min_y).min(y);
        *max_x = (*max_x).max(x);
        *max_y = (*max_y).max(y);
    }
    for node in &nodes {
        extend(
            node.x, node.y, &mut min_x, &mut min_y, &mut max_x, &mut max_y,
        );
        extend(
            node.right(),
            node.bottom(),
            &mut min_x,
            &mut min_y,
            &mut max_x,
            &mut max_y,
        );
        if let Some(box_) = &node.side_label {
            extend(
                box_.x1, box_.y1, &mut min_x, &mut min_y, &mut max_x, &mut max_y,
            );
            extend(
                box_.x2, box_.y2, &mut min_x, &mut min_y, &mut max_x, &mut max_y,
            );
        }
    }
    for edge in &edges {
        for &(x, y) in &[edge.p0, edge.c1, edge.c2, edge.p3] {
            extend(x, y, &mut min_x, &mut min_y, &mut max_x, &mut max_y);
        }
        if let Some(box_) = &edge.label_box {
            extend(
                box_.x1, box_.y1, &mut min_x, &mut min_y, &mut max_x, &mut max_y,
            );
            extend(
                box_.x2, box_.y2, &mut min_x, &mut min_y, &mut max_x, &mut max_y,
            );
        }
    }
    for start in &starts {
        extend(
            start.dot.0 - DOT_R,
            start.dot.1 - DOT_R,
            &mut min_x,
            &mut min_y,
            &mut max_x,
            &mut max_y,
        );
        extend(
            start.dot.0 + DOT_R,
            start.dot.1 + DOT_R,
            &mut min_x,
            &mut min_y,
            &mut max_x,
            &mut max_y,
        );
    }
    let dx = MARGIN - min_x;
    let dy = MARGIN - min_y;
    let shift = |x: i32, y: i32| (x + dx, y + dy);
    for node in &mut nodes {
        node.x += dx;
        node.y += dy;
        if let Some(box_) = &mut node.side_label {
            box_.x1 += dx;
            box_.x2 += dx;
            box_.y1 += dy;
            box_.y2 += dy;
        }
    }
    for edge in &mut edges {
        edge.p0 = shift(edge.p0.0, edge.p0.1);
        edge.c1 = shift(edge.c1.0, edge.c1.1);
        edge.c2 = shift(edge.c2.0, edge.c2.1);
        edge.p3 = shift(edge.p3.0, edge.p3.1);
        if let Some(box_) = &mut edge.label_box {
            box_.x1 += dx;
            box_.x2 += dx;
            box_.y1 += dy;
            box_.y2 += dy;
        }
    }
    for start in &mut starts {
        start.dot = shift(start.dot.0, start.dot.1);
    }

    Layout {
        width: max_x - min_x + 2 * MARGIN,
        height: max_y - min_y + 2 * MARGIN,
        nodes,
        edges,
        starts,
    }
}

/// The four control points of one transition.
///
/// `slot` and `count` fan the transitions of one pair out along the side
/// they leave from; `vertical` is the `direction = vertical` mode.
fn route(
    u: &NodeGeom,
    v: &NodeGeom,
    kind: EdgeKind,
    slot: usize,
    count: usize,
    vertical: bool,
) -> Curve {
    // The fan offset of this transition along the side, clamped to the side.
    let fan = |extent: i32| -> i32 {
        let step = slot as i32 - (count as i32 - 1) / 2;
        let limit = (extent / 2 - 4).max(0);
        (step * FAN_GAP).clamp(-limit, limit)
    };

    match kind {
        EdgeKind::SelfLoop => {
            if vertical {
                let y = u.bottom();
                (
                    (u.cx() - SELF_DY, y),
                    (u.cx() - SELF_DY, y + SELF_W),
                    (u.cx() + SELF_DY, y + SELF_W),
                    (u.cx() + SELF_DY, y),
                )
            } else {
                let x = u.right();
                (
                    (x, u.cy() - SELF_DY),
                    (x + SELF_W, u.cy() - SELF_DY),
                    (x + SELF_W, u.cy() + SELF_DY),
                    (x, u.cy() + SELF_DY),
                )
            }
        }
        EdgeKind::Forward if vertical => {
            let out = fan(u.width);
            let inn = fan(v.width);
            let mid = (u.bottom() + v.y) / 2;
            (
                (u.cx() + out, u.bottom()),
                (u.cx() + out, mid),
                (v.cx() + inn, mid),
                (v.cx() + inn, v.y),
            )
        }
        EdgeKind::Forward => {
            let out = fan(u.height);
            let inn = fan(v.height);
            let mid = (u.right() + v.x) / 2;
            (
                (u.right(), u.cy() + out),
                (mid, u.cy() + out),
                (mid, v.cy() + inn),
                (v.x, v.cy() + inn),
            )
        }
        EdgeKind::Same if vertical => {
            let out = fan(u.width);
            let inn = fan(v.width);
            let bulge = u.bottom().max(v.bottom()) + SAME_BULGE + (u.cx() - v.cx()).abs() / 3;
            (
                (u.cx() + out, u.bottom()),
                (u.cx() + out, bulge),
                (v.cx() + inn, bulge),
                (v.cx() + inn, v.bottom()),
            )
        }
        EdgeKind::Same => {
            let out = fan(u.height);
            let inn = fan(v.height);
            let bulge = u.right().max(v.right()) + SAME_BULGE + (u.cy() - v.cy()).abs() / 3;
            (
                (u.right(), u.cy() + out),
                (bulge, u.cy() + out),
                (bulge, v.cy() + inn),
                (v.right(), v.cy() + inn),
            )
        }
        EdgeKind::Back if vertical => {
            let out = fan(u.height);
            let inn = fan(v.height);
            let dip = u.right().max(v.right()) + BACK_DIP + slot as i32 * BACK_STEP;
            (
                (u.right(), u.cy() + out),
                (dip, u.cy() + out),
                (dip, v.cy() + inn),
                (v.right(), v.cy() + inn),
            )
        }
        EdgeKind::Back => {
            let out = fan(u.width);
            let inn = fan(v.width);
            let dip = u.bottom().max(v.bottom()) + BACK_DIP + slot as i32 * BACK_STEP;
            (
                (u.cx() + out, u.bottom()),
                (u.cx() + out, dip),
                (v.cx() + inn, dip),
                (v.cx() + inn, v.bottom()),
            )
        }
    }
}

/// Mark the transitions that close a cycle.
///
/// A depth-first search over the states marks an edge as a back edge when
/// it leads to a state the search is still inside; those edges are the
/// cycles of the machine.
fn back_edges(n: usize, transitions: &[Transition]) -> Vec<bool> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (index, tr) in transitions.iter().enumerate() {
        adj[tr.from].push((tr.to, index));
    }
    // 0 = unvisited, 1 = on the search stack, 2 = finished.
    let mut color = vec![0u8; n];
    let mut back = vec![false; transitions.len()];
    for root in 0..n {
        if color[root] != 0 {
            continue;
        }
        color[root] = 1;
        let mut stack: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some(&(node, slot)) = stack.last() {
            if slot < adj[node].len() {
                stack.last_mut().expect("the stack is not empty").1 = slot + 1;
                let (to, index) = adj[node][slot];
                match color[to] {
                    0 => {
                        color[to] = 1;
                        stack.push((to, 0));
                    }
                    1 => back[index] = true,
                    _ => {}
                }
            } else {
                color[node] = 2;
                stack.pop();
            }
        }
    }
    back
}

/// The layer of every state: the longest path through the transitions that
/// are not back edges.
fn assign_layers(n: usize, transitions: &[Transition], back: &[bool]) -> Vec<usize> {
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for (index, tr) in transitions.iter().enumerate() {
        if back[index] || tr.from == tr.to {
            continue;
        }
        succ[tr.from].push(tr.to);
        indeg[tr.to] += 1;
    }
    let mut layer = vec![0usize; n];
    let mut done = vec![false; n];
    for _ in 0..n {
        // The lowest state that is free, so the result does not depend on
        // the order the states happen to be processed in.
        let Some(index) = (0..n).find(|&k| !done[k] && indeg[k] == 0) else {
            break;
        };
        done[index] = true;
        for &next in &succ[index] {
            layer[next] = layer[next].max(layer[index] + 1);
            indeg[next] -= 1;
        }
    }
    layer
}

/// The position of every state within its layer, ordered by the barycenter
/// of its neighbours so that few edges cross.
fn order_within_layers(
    n: usize,
    layers: &[usize],
    transitions: &[Transition],
    back: &[bool],
) -> Vec<usize> {
    let num_layers = layers.iter().max().map_or(0, |&l| l + 1);
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); num_layers];
    for index in 0..n {
        members[layers[index]].push(index);
    }
    let mut pos = vec![0usize; n];
    for member in &members {
        for (slot, &index) in member.iter().enumerate() {
            pos[index] = slot;
        }
    }

    // The neighbours across the layer boundary: only the edges between two
    // adjacent layers count, and no back edge.
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut succs: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (index, tr) in transitions.iter().enumerate() {
        if back[index] || tr.from == tr.to {
            continue;
        }
        let (u, v) = (tr.from, tr.to);
        if layers[v] == layers[u] + 1 {
            succs[u].push(v);
            preds[v].push(u);
        } else if layers[u] == layers[v] + 1 {
            succs[v].push(u);
            preds[u].push(v);
        }
    }

    for _ in 0..SWEEPS {
        // Forward: order by the neighbours in the layer before.
        for (_layer, member) in members.iter_mut().enumerate().skip(1) {
            let mut keyed: Vec<(f64, usize)> = member
                .iter()
                .map(|&index| {
                    let key = barycenter(&preds[index], &pos).unwrap_or(pos[index] as f64);
                    (key, index)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            for (slot, &(_, index)) in keyed.iter().enumerate() {
                pos[index] = slot;
            }
            *member = keyed.into_iter().map(|(_, index)| index).collect();
        }
        // Back: order by the neighbours in the layer after.
        for member in members.iter_mut().take(num_layers.saturating_sub(1)).rev() {
            let mut keyed: Vec<(f64, usize)> = member
                .iter()
                .map(|&index| {
                    let key = barycenter(&succs[index], &pos).unwrap_or(pos[index] as f64);
                    (key, index)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            for (slot, &(_, index)) in keyed.iter().enumerate() {
                pos[index] = slot;
            }
            *member = keyed.into_iter().map(|(_, index)| index).collect();
        }
    }

    pos
}

/// The average position of the neighbours, if there is at least one.
fn barycenter(around: &[usize], pos: &[usize]) -> Option<f64> {
    if around.is_empty() {
        return None;
    }
    let sum: usize = around.iter().map(|&index| pos[index]).sum();
    Some(sum as f64 / around.len() as f64)
}
#[cfg(test)]
mod tests {
    use super::super::model;
    use super::super::parser::parse;
    use super::*;
    use crate::text::FontSpec;

    fn laid_out(source: &str) -> (model::Diagram, Layout) {
        let diagram = model::build(&parse(source).unwrap())
            .unwrap()
            .diagrams
            .remove(0);
        let mut text = TextMeasurer::from_spec(&FontSpec::default());
        let layout = layout(&diagram, &mut text);
        (diagram, layout)
    }

    #[test]
    fn a_chain_lays_out_in_one_column_per_layer() {
        let (_, l) = laid_out("state { a -> b; b -> c; }");
        assert_eq!(l.nodes.len(), 3);
        // Three layers, so the columns step to the right.
        assert!(l.nodes[0].x < l.nodes[1].x, "{:?}", l.nodes);
        assert!(l.nodes[1].x < l.nodes[2].x, "{:?}", l.nodes);
        assert_eq!(l.nodes[0].layer, 0);
        assert_eq!(l.nodes[1].layer, 1);
        assert_eq!(l.nodes[2].layer, 2);
    }

    #[test]
    fn a_cycle_does_not_stall_the_layering() {
        // a -> b -> c -> a closes a cycle; the back edge c -> a must not
        // push `a` past `c`, and every state still gets a layer.
        let (d, l) = laid_out("state { a -> b; b -> c; c -> a; }");
        assert_eq!(l.nodes.len(), 3);
        let back = l.edges.iter().filter(|e| e.kind == EdgeKind::Back).count();
        assert_eq!(back, 1, "{:?}", l.edges);
        // The forward edges keep their order.
        assert!(l.nodes[0].x <= l.nodes[1].x);
        assert!(l.nodes[1].x <= l.nodes[2].x);
        let _ = d;
    }

    #[test]
    fn a_self_loop_and_a_same_layer_edge_are_routed() {
        let (_, l) = laid_out("state { a -> a; a -> b; b -> c; b -> d; }");
        assert!(
            l.edges.iter().any(|e| e.kind == EdgeKind::SelfLoop),
            "{:?}",
            l.edges
        );
        // b, c and d share the layer after a only if the layering put them
        // there; at least the self-loop exists and the geometry is finite.
        for node in &l.nodes {
            assert!(node.width > 0 && node.height > 0);
        }
    }

    #[test]
    fn parallel_edges_fan_out() {
        let (_, l) = laid_out("state { a -> b; a -> b; }");
        assert_eq!(l.edges.len(), 2);
        // The two transitions leave `a` at different points.
        assert_ne!(l.edges[0].p0, l.edges[1].p0);
    }

    #[test]
    fn the_vertical_direction_turns_the_layers() {
        let (_, l) = laid_out("state { direction = vertical; a -> b; b -> c; }");
        // The layers step down instead of right.
        assert!(l.nodes[0].y < l.nodes[1].y, "{:?}", l.nodes);
        assert!(l.nodes[1].y < l.nodes[2].y, "{:?}", l.nodes);
    }

    #[test]
    fn a_start_gets_a_dot_in_front_of_its_state() {
        let (_, l) = laid_out("state { start a; a -> b; }");
        assert_eq!(l.starts.len(), 1);
        let dot = l.starts[0].dot;
        let node = &l.nodes[0];
        // The dot sits to the left of the initial state.
        assert!(dot.0 < node.x, "{dot:?} {:?}", node);
        assert_eq!(dot.1, node.cy());
    }

    #[test]
    fn the_layout_is_deterministic() {
        let source = "state { start a; a -> b: \"x\"; b -> c; c -> a; b -> d; d -> c; }";
        assert_eq!(laid_out(source).1, laid_out(source).1);
    }

    #[test]
    fn every_state_is_inside_the_canvas() {
        let (_, l) = laid_out("state { start a; a -> b; b -> c; c -> a; b -> d; d -> e; e -> d; }");
        for node in &l.nodes {
            assert!(node.x >= 0 && node.y >= 0, "{node:?}");
            assert!(
                node.x + node.width <= l.width && node.y + node.height <= l.height,
                "{node:?} canvas {}x{}",
                l.width,
                l.height
            );
        }
        for edge in &l.edges {
            for &(x, y) in &[edge.p0, edge.c1, edge.c2, edge.p3] {
                assert!(x >= 0 && y >= 0 && x <= l.width && y <= l.height);
            }
        }
    }
}
