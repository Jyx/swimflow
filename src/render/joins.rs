//! Join dots: where two edges to the same target run onto one line.
//!
//! Edges that loop back to one node often share the last stretch of their
//! route, so the eye sees a single line. A small dot where one edge joins the
//! other marks the place where two lines become one, as in wiring diagrams.
//!
//! Only the final polyline of each route is compared, walked backwards from
//! the target: two edges that end at the same point and follow the same path
//! for a while before parting get a dot at the point where they part.

use crate::metrics::EdgeRoute;

/// The join points, deduplicated and in a stable order, each with the index
/// of the first edge involved (whose colour the dot takes). `visible[i]` is
/// false for edges that are not drawn (`style = none`).
pub fn joins(routes: &[EdgeRoute], visible: &[bool]) -> Vec<(usize, (i32, i32))> {
    let tails: Vec<Option<Vec<(i32, i32)>>> = routes
        .iter()
        .enumerate()
        .map(|(index, route)| {
            let polyline = route.polylines.last()?;
            (visible.get(index).copied().unwrap_or(false) && polyline.len() >= 2)
                .then(|| polyline.iter().rev().copied().collect())
        })
        .collect();

    let mut found: Vec<(usize, (i32, i32))> = Vec::new();
    for (i, a) in tails.iter().enumerate() {
        let Some(a) = a else { continue };
        for b in tails.iter().skip(i + 1).flatten() {
            if let Some(point) = parting_point(a, b)
                && !found.iter().any(|(_, seen)| *seen == point)
            {
                found.push((i, point));
            }
        }
    }
    found
}

fn signum(from: (i32, i32), to: (i32, i32)) -> (i32, i32) {
    ((to.0 - from.0).signum(), (to.1 - from.1).signum())
}

fn distance(from: (i32, i32), to: (i32, i32)) -> i32 {
    (to.0 - from.0).abs().max((to.1 - from.1).abs())
}

/// Walk two orthogonal paths from a common start; return the point where they
/// part, if they share some length first and both go on afterwards.
fn parting_point(a: &[(i32, i32)], b: &[(i32, i32)]) -> Option<(i32, i32)> {
    if a.first() != b.first() {
        return None;
    }
    let start = a[0];
    let mut pos = start;
    let (mut ia, mut ib) = (1, 1);
    loop {
        while ia < a.len() && a[ia] == pos {
            ia += 1;
        }
        while ib < b.len() && b[ib] == pos {
            ib += 1;
        }
        if ia >= a.len() || ib >= b.len() {
            // One path ends on the other: no fork.
            return None;
        }
        let da = signum(pos, a[ia]);
        if da != signum(pos, b[ib]) {
            return (pos != start).then_some(pos);
        }
        let step = distance(pos, a[ia]).min(distance(pos, b[ib]));
        pos = (pos.0 + da.0 * step, pos.1 + da.1 * step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(points: &[(i32, i32)]) -> EdgeRoute {
        EdgeRoute {
            polylines: vec![points.to_vec()],
            heads: Vec::new(),
        }
    }

    #[test]
    fn two_loops_into_one_target_join_where_they_part() {
        let routes = [
            route(&[(960, 140), (976, 140), (976, 30), (320, 30), (320, 40)]),
            route(&[(1152, 60), (1168, 60), (1168, 30), (320, 30), (320, 40)]),
        ];
        assert_eq!(joins(&routes, &[true, true]), vec![(0, (976, 30))]);
    }

    #[test]
    fn edges_that_only_share_the_end_point_have_no_dot() {
        let routes = [route(&[(0, 0), (10, 0)]), route(&[(10, 20), (10, 0)])];
        assert!(joins(&routes, &[true, true]).is_empty());
    }

    #[test]
    fn hidden_edges_have_no_dot() {
        let routes = [
            route(&[(0, 10), (0, 0), (20, 0)]),
            route(&[(5, 10), (5, 0), (20, 0)]),
        ];
        assert!(joins(&routes, &[true, false]).is_empty());
        assert_eq!(joins(&routes, &[true, true]), vec![(0, (5, 0))]);
    }
}
