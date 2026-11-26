//! Edges that leave or enter a node at a side the file asked for.
//!
//! The automatic routes of `metrics.rs` are a port of the reference and always
//! leave a node at the bottom (portrait) or the right (landscape). The
//! `from_side` / `to_side` edge attributes override that, per edge:
//!
//! ```text
//! A -> B [from_side = right, to_side = top];
//! ```
//!
//! An edge that names neither attribute is routed exactly as before. An edge
//! that names one keeps the automatic side at the other end, which is read back
//! from its automatic route.
//!
//! The route is orthogonal with at most three bends: a short stub that leaves
//! the node at a right angle, then the fewest turns that reach the stub of the
//! target. It does not steer around other nodes, so it is the author's choice of
//! sides that keeps it clear of them.
//!
//! Several edges that use the same side of a node would sit on top of one
//! another, so the ones that ask for a side are spread along it: ordered by the
//! position of the node at the other end, so the lines do not cross, and kept
//! off the middle of the side when an automatic edge already uses that point.

use std::collections::BTreeMap;

use super::{CELLSIZE, Diagram, Edge, EdgeRoute, Head, Metrics, Node, PixelBox, Side};
use crate::build::model::Direction;

/// Which end of an edge an endpoint is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    From,
    To,
}

/// The shortest stub that still leaves room for an arrowhead.
const MIN_STUB: i32 = CELLSIZE * 3 / 2;

impl Metrics {
    /// Route an edge that names `from_side` and/or `to_side`.
    pub(super) fn sided_route(&self, diagram: &Diagram, edge: &Edge) -> EdgeRoute {
        let from = diagram.node(edge.from);
        let to = diagram.node(edge.to);
        let (from_side, to_side) = self.resolved_sides(diagram, edge);
        let slots = self.side_slots(diagram);
        let index = diagram
            .edges
            .iter()
            .position(|other| std::ptr::eq(other, edge));
        let offset = |end: End| {
            index
                .and_then(|index| slots.get(&(index, end)).copied())
                .unwrap_or(0)
        };
        let (from_offset, to_offset) = (offset(End::From), offset(End::To));

        let start = self.anchor(from, from_side, from_offset);
        let end = self.anchor(to, to_side, to_offset);
        let polyline = orthogonal_route(
            start,
            from_side,
            end,
            to_side,
            self.stub(from_side),
            self.stub(to_side),
            self.span_height / 2,
        );

        let hstyle = edge.attrs.get("hstyle").and_then(|v| v.as_deref());
        let mut heads = [None, None];
        if matches!(edge.dir, Direction::Reverse | Direction::Bidirectional) {
            heads[0] = Some(head_at(from_side));
        }
        if matches!(edge.dir, Direction::Forward | Direction::Bidirectional) {
            heads[1] = Some(head_at(to_side));
        }
        super::reverse_heads(&mut heads, hstyle);

        let mut head_polygons = Vec::new();
        if let Some(head) = heads[0] {
            head_polygons.push(self.head_polygon(from, head, hstyle, from_offset));
        }
        if let Some(head) = heads[1] {
            head_polygons.push(self.head_polygon(to, head, hstyle, to_offset));
        }

        EdgeRoute {
            polylines: vec![polyline],
            heads: head_polygons,
        }
    }

    /// The side an edge leaves and enters at: the attribute where there is one,
    /// otherwise the side its automatic route uses.
    fn resolved_sides(&self, diagram: &Diagram, edge: &Edge) -> (Side, Side) {
        let (auto_from, auto_to) = if edge.from_side.is_some() && edge.to_side.is_some() {
            (Side::Bottom, Side::Top)
        } else {
            self.auto_sides(diagram, edge)
        };
        (
            edge.from_side.unwrap_or(auto_from),
            edge.to_side.unwrap_or(auto_to),
        )
    }

    /// The sides the automatic route of an edge uses at its two ends.
    fn auto_sides(&self, diagram: &Diagram, edge: &Edge) -> (Side, Side) {
        let polylines = self.auto_shaft(diagram, edge);
        let first = polylines.first().and_then(|line| line.first());
        let last = polylines.last().and_then(|line| line.last());
        let from_box = self.cell(diagram.node(edge.from));
        let to_box = self.cell(diagram.node(edge.to));
        (
            first.map_or(Side::Bottom, |&point| nearest_side(&from_box, point)),
            last.map_or(Side::Top, |&point| nearest_side(&to_box, point)),
        )
    }

    /// The point of a node side an edge attaches to, slid `offset` along it.
    fn anchor(&self, node: &Node, side: Side, offset: i32) -> (i32, i32) {
        let box_ = self.cell(node);
        let (x, y) = side_midpoint(&box_, side);
        if side.is_horizontal() {
            (x, y + offset)
        } else {
            (x + offset, y)
        }
    }

    /// Length of the straight piece that leaves a node at a right angle.
    fn stub(&self, side: Side) -> i32 {
        let span = if side.is_horizontal() {
            self.span_width
        } else {
            self.span_height
        };
        (span / 4).max(MIN_STUB)
    }

    /// Where along its side each explicit endpoint sits, as an offset from the
    /// middle. Endpoints that stay in the middle have no entry.
    ///
    /// Only sides that some edge asked for are touched, so a diagram without
    /// `from_side` / `to_side` costs nothing and keeps its routes.
    fn side_slots(&self, diagram: &Diagram) -> BTreeMap<(usize, End), i32> {
        struct Endpoint {
            edge: usize,
            end: End,
            explicit: bool,
            key: i32,
        }

        let mut groups: BTreeMap<(u32, Side), Vec<Endpoint>> = BTreeMap::new();
        for (index, edge) in diagram.edges.iter().enumerate() {
            if edge.from_side.is_none() && edge.to_side.is_none() {
                // An automatic edge still occupies the middle of its sides.
                let (from_side, to_side) = self.auto_sides(diagram, edge);
                for (end, node, other, side) in [
                    (End::From, edge.from, edge.to, from_side),
                    (End::To, edge.to, edge.from, to_side),
                ] {
                    groups.entry((node.0, side)).or_default().push(Endpoint {
                        edge: index,
                        end,
                        explicit: false,
                        key: self.along(diagram, other, side),
                    });
                }
                continue;
            }
            let (from_side, to_side) = self.resolved_sides(diagram, edge);
            for (end, node, other, side, explicit) in [
                (
                    End::From,
                    edge.from,
                    edge.to,
                    from_side,
                    edge.from_side.is_some(),
                ),
                (End::To, edge.to, edge.from, to_side, edge.to_side.is_some()),
            ] {
                groups.entry((node.0, side)).or_default().push(Endpoint {
                    edge: index,
                    end,
                    explicit,
                    key: self.along(diagram, other, side),
                });
            }
        }

        let mut slots = BTreeMap::new();
        for ((node, side), mut endpoints) in groups {
            if !endpoints.iter().any(|endpoint| endpoint.explicit) {
                continue;
            }
            let middle_taken = endpoints.iter().any(|endpoint| !endpoint.explicit);
            endpoints.retain(|endpoint| endpoint.explicit);
            endpoints.sort_by_key(|endpoint| (endpoint.key, endpoint.edge, endpoint.end));

            let box_ = self.cell(diagram.node(crate::build::model::NodeId(node)));
            let length = if side.is_horizontal() {
                box_.height()
            } else {
                box_.width()
            };
            let count = endpoints.len() as i32;
            let total = count + i32::from(middle_taken);
            let step = (CELLSIZE * 2).min(length / (total + 1));

            if middle_taken {
                // Alternate right and left of the occupied middle, nearest
                // first, but keep the order along the side by the key.
                let mut offsets: Vec<i32> = (0..count)
                    .map(|n| {
                        let distance = n / 2 + 1;
                        if n % 2 == 0 {
                            distance * step
                        } else {
                            -distance * step
                        }
                    })
                    .collect();
                offsets.sort_unstable();
                for (endpoint, offset) in endpoints.iter().zip(offsets) {
                    slots.insert((endpoint.edge, endpoint.end), offset);
                }
            } else {
                for (n, endpoint) in endpoints.iter().enumerate() {
                    let offset = (2 * n as i32 - (count - 1)) * step / 2;
                    if offset != 0 {
                        slots.insert((endpoint.edge, endpoint.end), offset);
                    }
                }
            }
        }
        slots
    }

    /// Where the node at the other end of an edge lies along a side, so
    /// endpoints can be ordered to keep their lines from crossing.
    fn along(&self, diagram: &Diagram, node: crate::build::model::NodeId, side: Side) -> i32 {
        let box_ = self.cell(diagram.node(node));
        if side.is_horizontal() {
            (box_.y1 + box_.y2) / 2
        } else {
            (box_.x1 + box_.x2) / 2
        }
    }
}

/// The middle of one side of a box.
fn side_midpoint(box_: &PixelBox, side: Side) -> (i32, i32) {
    match side {
        Side::Top => box_.top(),
        Side::Bottom => box_.bottom(),
        Side::Left => box_.left(),
        Side::Right => box_.right(),
    }
}

/// The side of a box whose middle is nearest to a point.
fn nearest_side(box_: &PixelBox, point: (i32, i32)) -> Side {
    [Side::Bottom, Side::Top, Side::Right, Side::Left]
        .into_iter()
        .min_by_key(|&side| {
            let (x, y) = side_midpoint(box_, side);
            (x - point.0).abs() + (y - point.1).abs()
        })
        .unwrap_or(Side::Bottom)
}

/// The arrowhead that sits on a node side, pointing into the node.
fn head_at(side: Side) -> Head {
    match side {
        Side::Top => Head::Down,
        Side::Bottom => Head::Up,
        Side::Left => Head::Right,
        Side::Right => Head::Left,
    }
}

/// The unit step that leaves a node through a side.
fn outward(side: Side) -> (i32, i32) {
    match side {
        Side::Top => (0, -1),
        Side::Bottom => (0, 1),
        Side::Left => (-1, 0),
        Side::Right => (1, 0),
    }
}

/// An orthogonal polyline from `start` (on `from_side`) to `end` (on
/// `to_side`). `detour` is how far to swing out when the target lies behind.
fn orthogonal_route(
    start: (i32, i32),
    from_side: Side,
    end: (i32, i32),
    to_side: Side,
    from_stub: i32,
    to_stub: i32,
    detour: i32,
) -> Vec<(i32, i32)> {
    let (fx, fy) = outward(from_side);
    let (tx, ty) = outward(to_side);
    let p1 = (start.0 + fx * from_stub, start.1 + fy * from_stub);
    let q1 = (end.0 + tx * to_stub, end.1 + ty * to_stub);

    let mut points = vec![start, p1];
    if from_side.is_horizontal() != to_side.is_horizontal() {
        // One turn when it can be made without doubling back, else two.
        let corner = if from_side.is_horizontal() {
            (q1.0, p1.1)
        } else {
            (p1.0, q1.1)
        };
        let leaves_forward = (corner.0 - p1.0) * fx >= 0 && (corner.1 - p1.1) * fy >= 0;
        let enters_forward = (q1.0 - corner.0) * tx <= 0 && (q1.1 - corner.1) * ty <= 0;
        if leaves_forward && enters_forward {
            points.push(corner);
        } else if from_side.is_horizontal() {
            points.push((p1.0, q1.1));
        } else {
            points.push((q1.0, p1.1));
        }
    } else if from_side == to_side {
        // Both ends face the same way: swing out past whichever stub is farther.
        if from_side.is_horizontal() {
            let x = if fx > 0 {
                p1.0.max(q1.0)
            } else {
                p1.0.min(q1.0)
            };
            points.push((x, p1.1));
            points.push((x, q1.1));
        } else {
            let y = if fy > 0 {
                p1.1.max(q1.1)
            } else {
                p1.1.min(q1.1)
            };
            points.push((p1.0, y));
            points.push((q1.0, y));
        }
    } else if from_side.is_horizontal() {
        // Facing each other across a gap, or the target is behind. Facing, the
        // turn is made at the stub, which keeps it off the lane divider that
        // usually runs midway between two nodes.
        if (q1.0 - p1.0) * fx >= 0 {
            points.push((p1.0, q1.1));
        } else {
            let y = if p1.1 == q1.1 {
                p1.1 + detour
            } else {
                (p1.1 + q1.1) / 2
            };
            points.push((p1.0, y));
            points.push((q1.0, y));
        }
    } else if (q1.1 - p1.1) * fy >= 0 {
        points.push((q1.0, p1.1));
    } else {
        let x = if p1.0 == q1.0 {
            p1.0 + detour
        } else {
            (p1.0 + q1.0) / 2
        };
        points.push((x, p1.1));
        points.push((x, q1.1));
    }
    points.push(q1);
    points.push(end);
    tidy(points)
}

/// Drop repeated points and points in the middle of a straight run.
fn tidy(points: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = Vec::with_capacity(points.len());
    for point in points {
        if out.last() == Some(&point) {
            continue;
        }
        while out.len() >= 2 {
            let a = out[out.len() - 2];
            let b = out[out.len() - 1];
            if (a.0 == b.0 && b.0 == point.0) || (a.1 == b.1 && b.1 == point.1) {
                out.pop();
            } else {
                break;
            }
        }
        out.push(point);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build;

    fn metrics(source: &str) -> (build::model::DocumentSet, Metrics) {
        let set = build::build_str(source).unwrap();
        let metrics = Metrics::new(&set.root().diagrams[0]);
        (set, metrics)
    }

    #[test]
    fn facing_sides_make_a_z_with_two_bends() {
        let path = orthogonal_route((0, 0), Side::Right, (100, 40), Side::Left, 16, 16, 20);
        assert_eq!(path, vec![(0, 0), (16, 0), (16, 40), (100, 40)]);
    }

    #[test]
    fn perpendicular_sides_turn_once() {
        let path = orthogonal_route((0, 0), Side::Right, (100, 60), Side::Top, 16, 12, 20);
        assert_eq!(path, vec![(0, 0), (100, 0), (100, 60)]);
    }

    #[test]
    fn a_corner_behind_the_node_is_not_used() {
        // The target is to the left of a right-hand exit: no doubling back.
        let path = orthogonal_route((100, 0), Side::Right, (0, 60), Side::Top, 16, 12, 20);
        assert_eq!(path, vec![(100, 0), (116, 0), (116, 48), (0, 48), (0, 60)]);
    }

    #[test]
    fn the_same_side_swings_out_past_both_stubs() {
        let path = orthogonal_route((0, 0), Side::Right, (0, 80), Side::Right, 16, 16, 20);
        assert_eq!(path, vec![(0, 0), (16, 0), (16, 80), (0, 80)]);
    }

    #[test]
    fn a_target_behind_goes_around() {
        let path = orthogonal_route((100, 0), Side::Right, (0, 80), Side::Left, 16, 16, 20);
        assert_eq!(
            path,
            vec![(100, 0), (116, 0), (116, 40), (-16, 40), (-16, 80), (0, 80)]
        );
    }

    #[test]
    fn an_edge_without_sides_is_untouched() {
        let (set, m) = metrics("{ A -> B; }");
        let diagram = &set.root().diagrams[0];
        let route = m.edge_route(diagram, &diagram.edges[0]);
        assert_eq!(route.polylines.len(), 1);
        // Portrait: out of the bottom, into the top.
        let line = &route.polylines[0];
        assert_eq!(
            line.first(),
            Some(&m.cell(diagram.node(diagram.edges[0].from)).bottom())
        );
        assert_eq!(
            line.last(),
            Some(&m.cell(diagram.node(diagram.edges[0].to)).top())
        );
    }

    #[test]
    fn a_side_moves_the_endpoint_and_the_arrowhead() {
        let (set, m) = metrics("{ A -> B [from_side = right, to_side = left]; }");
        let diagram = &set.root().diagrams[0];
        let route = m.edge_route(diagram, &diagram.edges[0]);
        let from = m.cell(diagram.node(diagram.edges[0].from));
        let to = m.cell(diagram.node(diagram.edges[0].to));
        let line = &route.polylines[0];
        assert_eq!(line.first(), Some(&from.right()));
        assert_eq!(line.last(), Some(&to.left()));
        // The arrowhead points into the left side of the target.
        assert!(route.heads[0].iter().all(|&(x, _)| x <= to.left().0));
    }

    #[test]
    fn a_missing_end_keeps_its_automatic_side() {
        let (set, m) = metrics("{ A -> B [from_side = right]; }");
        let diagram = &set.root().diagrams[0];
        let route = m.edge_route(diagram, &diagram.edges[0]);
        let to = m.cell(diagram.node(diagram.edges[0].to));
        // Portrait enters from the top.
        assert_eq!(route.polylines[0].last(), Some(&to.top()));
    }

    #[test]
    fn edges_sharing_a_side_are_spread_in_order() {
        let (set, m) = metrics(
            "{ lane a { A; } lane b { B; } lane c { C; }
               A -> B [from_side = right]; A -> C [from_side = right]; }",
        );
        let diagram = &set.root().diagrams[0];
        let y = |index: usize| m.edge_route(diagram, &diagram.edges[index]).polylines[0][0].1;
        assert_ne!(y(0), y(1));
    }

    #[test]
    fn an_explicit_edge_keeps_off_the_middle_an_automatic_one_uses() {
        let (set, m) = metrics(
            "{ lane a { A; } lane b { B; } lane c { C; }
               A -> B; A -> C [from_side = bottom]; }",
        );
        let diagram = &set.root().diagrams[0];
        let auto = m.edge_route(diagram, &diagram.edges[0]).polylines[0][0];
        let explicit = m.edge_route(diagram, &diagram.edges[1]).polylines[0][0];
        assert_ne!(auto, explicit);
        assert_eq!(auto.1, explicit.1);
    }

    #[test]
    fn an_invalid_side_is_a_build_error() {
        let err = build::build_str("{ A -> B [from_side = middle]; }").unwrap_err();
        assert!(err.to_string().contains("from_side"), "{err}");
    }

    #[test]
    fn sides_work_in_landscape_too() {
        let (set, m) =
            metrics("{ orientation = landscape; A -> B [from_side = bottom, to_side = top]; }");
        let diagram = &set.root().diagrams[0];
        let route = m.edge_route(diagram, &diagram.edges[0]);
        let from = m.cell(diagram.node(diagram.edges[0].from));
        let to = m.cell(diagram.node(diagram.edges[0].to));
        assert_eq!(route.polylines[0].first(), Some(&from.bottom()));
        assert_eq!(route.polylines[0].last(), Some(&to.top()));
    }
}
