//! Free-form curves for sets that circles cannot draw.
//!
//! When no arrangement of circles shows exactly the declared regions, one
//! set is drawn as a *tube* instead: a thick path that visits every region
//! the set must share and keeps clear of every region it must not. The
//! other sets stay circles. The tube is routed on a grid with a shortest
//! path search, so it is deterministic, and its outline is the contour of
//! the area within the tube's radius of the path, so it crosses the circle
//! outlines instead of running along them.

use std::collections::{BTreeMap, BinaryHeap};

/// A circle the tube is routed around.
#[derive(Debug, Clone, Copy)]
pub struct Circle {
    pub center: [f64; 2],
    pub radius: f64,
}

/// The spacing of the routing grid, in pixels.
const STEP: f64 = 4.0;
/// The spacing of the grid the outline is traced on.
const FINE: f64 = 2.0;
/// The clear space the tube keeps to a region it must not touch.
const MARGIN: f64 = 4.0;
/// How strongly the route keeps to the middle of the regions it crosses.
const BIAS: f64 = 0.3;
/// How far a simplified outline may move from the traced one.
const SIMPLIFY: f64 = 0.6;

/// Which circles hold the point, one bit each.
pub fn mask_of(circles: &[Circle], point: [f64; 2]) -> u32 {
    circles
        .iter()
        .enumerate()
        .filter(|(_, circle)| {
            (point[0] - circle.center[0]).hypot(point[1] - circle.center[1]) < circle.radius
        })
        .fold(0, |mask, (bit, _)| mask | 1 << bit)
}

/// Route a tube of radius `tube` that covers part of every region in
/// `required` (as circle masks; `0` is the area outside every circle) and
/// no other region, while leaving part of every region in `keep` (the
/// regions of the circles alone) uncovered. Returns the outline of the
/// tube and the length of its path, or `None` when no route exists.
pub fn route(
    circles: &[Circle],
    required: &[u32],
    keep: &[u32],
    tube: f64,
) -> Option<(Vec<[f64; 2]>, f64)> {
    let grid = Grid::new(circles, tube);
    let allowed = |mask: u32| required.contains(&mask);

    // How far each cell is from the nearest cell of a region the tube must
    // not touch, less half a cell so the estimate stays on the safe side.
    let clearance: Vec<f64> = grid
        .nearest(|cell| !allowed(grid.masks[cell]))
        .iter()
        .enumerate()
        .map(|(cell, nearest)| match nearest {
            Some(other) => distance(grid.point(cell), grid.point(*other)) - STEP / 2.0,
            None => f64::INFINITY,
        })
        .collect();
    let walkable = |cell: usize| clearance[cell] >= tube + MARGIN;

    // Start in the most constrained region, the one shared by the most
    // sets, at its point nearest the middle of the circles: that is where
    // the regions meet, so the branches stay short.
    let mut remaining: Vec<u32> = required.to_vec();
    remaining.sort_unstable_by_key(|mask| (std::cmp::Reverse(mask.count_ones()), *mask));
    remaining.dedup();
    let first = remaining[0];
    let middle = circles.iter().fold([0.0, 0.0], |sum, circle| {
        [
            sum[0] + circle.center[0] / circles.len() as f64,
            sum[1] + circle.center[1] / circles.len() as f64,
        ]
    });
    let start = (0..grid.len())
        .filter(|&cell| walkable(cell) && grid.masks[cell] == first)
        .min_by(|&a, &b| {
            distance(grid.point(a), middle)
                .total_cmp(&distance(grid.point(b), middle))
                .then(a.cmp(&b))
        })?;
    let mut tree = vec![start];
    let mut branches: Vec<Vec<usize>> = vec![vec![start]];
    let mut in_tree = vec![false; grid.len()];
    in_tree[start] = true;
    remaining.retain(|&mask| mask != first);

    // Grow the tree towards the nearest region it still misses. A step
    // costs more close to a forbidden region, so the tube keeps to the
    // middle of the regions it crosses.
    while !remaining.is_empty() {
        let mut cost = vec![f64::INFINITY; grid.len()];
        let mut previous = vec![usize::MAX; grid.len()];
        let mut queue = BinaryHeap::new();
        for &cell in &tree {
            cost[cell] = 0.0;
            queue.push(Entry { cost: 0.0, cell });
        }
        let mut reached = None;
        while let Some(Entry { cost: here, cell }) = queue.pop() {
            if here > cost[cell] {
                continue;
            }
            if !in_tree[cell] && remaining.contains(&grid.masks[cell]) {
                reached = Some(cell);
                break;
            }
            for (next, length) in grid.neighbours(cell) {
                if !walkable(next) {
                    continue;
                }
                let step = length * (1.0 + BIAS * tube / clearance[next].max(1.0));
                if here + step < cost[next] {
                    cost[next] = here + step;
                    previous[next] = cell;
                    queue.push(Entry {
                        cost: here + step,
                        cell: next,
                    });
                }
            }
        }
        let mut cell = reached?;
        let mut branch = Vec::new();
        while !in_tree[cell] {
            in_tree[cell] = true;
            tree.push(cell);
            branch.push(cell);
            remaining.retain(|&mask| mask != grid.masks[cell]);
            cell = previous[cell];
        }
        // From the cell it joins the tree at, out to the region reached.
        branch.push(cell);
        branch.reverse();
        branches.push(branch);
    }

    // Straighten and round each branch where the tube stays clear; the
    // stair steps of the grid would otherwise show in the outline.
    let clear = |point: [f64; 2]| grid.cell_at(point).is_some_and(walkable);
    let mut centers: Vec<[f64; 2]> = Vec::new();
    let mut length = 0.0;
    let mut seen_masks: Vec<u32> = Vec::new();
    for branch in &branches {
        let raw: Vec<[f64; 2]> = branch.iter().map(|&cell| grid.point(cell)).collect();
        // Keep the ends and one cell of each region the branch is the first
        // to visit, so straightening cannot skip a region the tube needs.
        let mut anchors = vec![0];
        for (at, &cell) in branch.iter().enumerate() {
            let mask = grid.masks[cell];
            if !seen_masks.contains(&mask) {
                seen_masks.push(mask);
                let run = branch[at..]
                    .iter()
                    .take_while(|&&other| grid.masks[other] == mask)
                    .count();
                anchors.push(at + run / 2);
            }
        }
        anchors.push(branch.len() - 1);
        anchors.sort_unstable();
        anchors.dedup();
        let mut path = vec![raw[0]];
        for pair in anchors.windows(2) {
            path.extend(
                straighten(&raw[pair[0]..=pair[1]], &clear)
                    .into_iter()
                    .skip(1),
            );
        }
        let rounded = chaikin(&path);
        let rounded = if resample(&rounded).iter().all(|&point| clear(point)) {
            rounded
        } else {
            path
        };
        length += rounded
            .windows(2)
            .map(|pair| distance(pair[0], pair[1]))
            .sum::<f64>();
        centers.extend(resample(&rounded));
    }
    let outline = simplify(&contour(&centers, tube));

    // The traced outline is not the exact union of discs, so check it on
    // the routing grid: inside it only allowed regions, and all of them.
    let mut covered = Vec::new();
    let mut left = Vec::new();
    let low = outline.iter().fold([f64::INFINITY; 2], |low, p| {
        [low[0].min(p[0]), low[1].min(p[1])]
    });
    let high = outline.iter().fold([f64::NEG_INFINITY; 2], |high, p| {
        [high[0].max(p[0]), high[1].max(p[1])]
    });
    let inside = |point: [f64; 2]| {
        point[0] >= low[0]
            && point[0] <= high[0]
            && point[1] >= low[1]
            && point[1] <= high[1]
            && contains(&outline, point)
    };
    for (cell, &room) in clearance.iter().enumerate() {
        let mask = grid.masks[cell];
        if !inside(grid.point(cell)) {
            if !left.contains(&mask) {
                left.push(mask);
            }
        } else {
            if !allowed(mask) || room < MARGIN / 2.0 {
                return None;
            }
            if !covered.contains(&mask) {
                covered.push(mask);
            }
        }
    }
    (required.iter().all(|mask| covered.contains(mask))
        && keep.iter().all(|mask| left.contains(mask)))
    .then_some((outline, length))
}

/// The routing grid: a cell every [`STEP`] pixels around the circles, with
/// room for the tube to pass outside them.
struct Grid {
    left: f64,
    top: f64,
    columns: usize,
    rows: usize,
    masks: Vec<u32>,
}

impl Grid {
    fn new(circles: &[Circle], tube: f64) -> Self {
        let pad = 4.0 * tube + 20.0;
        let left = circles
            .iter()
            .map(|circle| circle.center[0] - circle.radius)
            .fold(f64::INFINITY, f64::min)
            - pad;
        let top = circles
            .iter()
            .map(|circle| circle.center[1] - circle.radius)
            .fold(f64::INFINITY, f64::min)
            - pad;
        let right = circles
            .iter()
            .map(|circle| circle.center[0] + circle.radius)
            .fold(f64::NEG_INFINITY, f64::max)
            + pad;
        let bottom = circles
            .iter()
            .map(|circle| circle.center[1] + circle.radius)
            .fold(f64::NEG_INFINITY, f64::max)
            + pad;
        let columns = ((right - left) / STEP).ceil() as usize + 1;
        let rows = ((bottom - top) / STEP).ceil() as usize + 1;
        let mut grid = Grid {
            left,
            top,
            columns,
            rows,
            masks: Vec::new(),
        };
        grid.masks = (0..columns * rows)
            .map(|cell| mask_of(circles, grid.point(cell)))
            .collect();
        grid
    }

    /// The cell nearest to a point, if the point is on the grid.
    fn cell_at(&self, point: [f64; 2]) -> Option<usize> {
        let column = ((point[0] - self.left) / STEP).round();
        let row = ((point[1] - self.top) / STEP).round();
        if column < 0.0 || row < 0.0 {
            return None;
        }
        let (column, row) = (column as usize, row as usize);
        (column < self.columns && row < self.rows).then_some(row * self.columns + column)
    }

    fn len(&self) -> usize {
        self.columns * self.rows
    }

    fn point(&self, cell: usize) -> [f64; 2] {
        [
            self.left + (cell % self.columns) as f64 * STEP,
            self.top + (cell / self.columns) as f64 * STEP,
        ]
    }

    /// For every cell, the nearest cell that is `source`, found with two
    /// sweeps that pass each cell's nearest source on to its neighbours.
    /// It is exact up to a fraction of a cell, which the margin covers.
    fn nearest(&self, source: impl Fn(usize) -> bool) -> Vec<Option<usize>> {
        let mut nearest: Vec<Option<usize>> = (0..self.len())
            .map(|cell| source(cell).then_some(cell))
            .collect();
        let (columns, rows) = (self.columns as i64, self.rows as i64);
        let mut sweep = |order: &mut dyn Iterator<Item = (i64, i64)>, offsets: &[(i64, i64)]| {
            for (x, y) in order {
                let cell = (y * columns + x) as usize;
                let here = self.point(cell);
                for &(dx, dy) in offsets {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= columns || ny >= rows {
                        continue;
                    }
                    let Some(candidate) = nearest[(ny * columns + nx) as usize] else {
                        continue;
                    };
                    let better = nearest[cell].is_none_or(|current| {
                        distance(here, self.point(candidate)) < distance(here, self.point(current))
                    });
                    if better {
                        nearest[cell] = Some(candidate);
                    }
                }
            }
        };
        let forward: Vec<(i64, i64)> = (0..rows)
            .flat_map(|y| (0..columns).map(move |x| (x, y)))
            .collect();
        sweep(
            &mut forward.iter().copied(),
            &[(-1, -1), (0, -1), (1, -1), (-1, 0)],
        );
        sweep(
            &mut forward.iter().rev().copied(),
            &[(1, 1), (0, 1), (-1, 1), (1, 0)],
        );
        nearest
    }

    /// The eight neighbours of a cell and the distance to each.
    fn neighbours(&self, cell: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        let (column, row) = ((cell % self.columns) as i64, (cell / self.columns) as i64);
        [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ]
        .into_iter()
        .filter_map(move |(dx, dy): (i64, i64)| {
            let (x, y) = (column + dx, row + dy);
            if x < 0 || y < 0 || x >= self.columns as i64 || y >= self.rows as i64 {
                return None;
            }
            let length = if dx != 0 && dy != 0 {
                STEP * std::f64::consts::SQRT_2
            } else {
                STEP
            };
            Some((y as usize * self.columns + x as usize, length))
        })
    }
}

/// A queue entry of the shortest path search; the cheapest pops first and
/// equal costs pop the lower cell first, so the search is deterministic.
#[derive(PartialEq)]
struct Entry {
    cost: f64,
    cell: usize,
}

impl Eq for Entry {}

impl Ord for Entry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then(other.cell.cmp(&self.cell))
    }
}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Replace a polyline by fewer straight segments: from each point, jump to
/// the farthest later point that a clear straight line reaches.
fn straighten(points: &[[f64; 2]], clear: &impl Fn([f64; 2]) -> bool) -> Vec<[f64; 2]> {
    let mut out = vec![points[0]];
    let mut at = 0;
    while at + 1 < points.len() {
        let next = (at + 1..points.len())
            .rev()
            .find(|&to| segment_clear(points[at], points[to], clear))
            .unwrap_or(at + 1);
        out.push(points[next]);
        at = next;
    }
    out
}

/// Whether every point of the segment, one pixel apart, is clear.
fn segment_clear(a: [f64; 2], b: [f64; 2], clear: &impl Fn([f64; 2]) -> bool) -> bool {
    let steps = distance(a, b).ceil().max(1.0) as usize;
    (0..=steps).all(|step| {
        let t = step as f64 / steps as f64;
        clear([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
    })
}

/// Round the corners of an open polyline: two passes of Chaikin's corner
/// cutting, with both ends kept.
fn chaikin(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut current = points.to_vec();
    for _ in 0..2 {
        if current.len() < 3 {
            return current;
        }
        let mut next = vec![current[0]];
        for pair in current.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            next.push([0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]]);
            next.push([0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1]]);
        }
        next.push(current[current.len() - 1]);
        current = next;
    }
    current
}

/// Points along a polyline, at most [`STEP`] apart, both ends included.
fn resample(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = vec![points[0]];
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let steps = (distance(a, b) / STEP).ceil().max(1.0) as usize;
        for step in 1..=steps {
            let t = step as f64 / steps as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The outer outline of the points within `radius` of any center, traced
/// with marching squares on a grid of [`FINE`] pixels.
fn contour(centers: &[[f64; 2]], radius: f64) -> Vec<[f64; 2]> {
    let pad = radius + 3.0 * FINE;
    let left = centers.iter().map(|c| c[0]).fold(f64::INFINITY, f64::min) - pad;
    let top = centers.iter().map(|c| c[1]).fold(f64::INFINITY, f64::min) - pad;
    let right = centers
        .iter()
        .map(|c| c[0])
        .fold(f64::NEG_INFINITY, f64::max)
        + pad;
    let bottom = centers
        .iter()
        .map(|c| c[1])
        .fold(f64::NEG_INFINITY, f64::max)
        + pad;
    let columns = ((right - left) / FINE).ceil() as usize + 1;
    let rows = ((bottom - top) / FINE).ceil() as usize + 1;
    let point = |i: usize, j: usize| [left + i as f64 * FINE, top + j as f64 * FINE];
    // Positive inside the tube. Each center only reaches the grid points
    // near it; farther ones keep a value well outside.
    let reach = radius + 2.0 * FINE;
    let mut values = vec![radius - reach; columns * rows];
    for &center in centers {
        let from_i = ((center[0] - reach - left) / FINE).floor().max(0.0) as usize;
        let to_i = (((center[0] + reach - left) / FINE).ceil() as usize).min(columns - 1);
        let from_j = ((center[1] - reach - top) / FINE).floor().max(0.0) as usize;
        let to_j = (((center[1] + reach - top) / FINE).ceil() as usize).min(rows - 1);
        for j in from_j..=to_j {
            for i in from_i..=to_i {
                let value = radius - distance(point(i, j), center);
                let slot = &mut values[j * columns + i];
                if value > *slot {
                    *slot = value;
                }
            }
        }
    }
    let value = |i: usize, j: usize| values[j * columns + i];

    // An edge key: 0 for the horizontal edge right of grid point (i, j),
    // 1 for the vertical edge below it.
    type Key = (u8, usize, usize);
    let crossing = |key: Key| {
        let (kind, i, j) = key;
        let (a, b) = if kind == 0 {
            ((i, j), (i + 1, j))
        } else {
            ((i, j), (i, j + 1))
        };
        let (va, vb) = (value(a.0, a.1), value(b.0, b.1));
        let t = va / (va - vb);
        let (pa, pb) = (point(a.0, a.1), point(b.0, b.1));
        [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t]
    };
    let mut links: BTreeMap<Key, Vec<Key>> = BTreeMap::new();
    let mut link = |a: Key, b: Key| {
        links.entry(a).or_default().push(b);
        links.entry(b).or_default().push(a);
    };
    for j in 0..rows - 1 {
        for i in 0..columns - 1 {
            let corners = [
                value(i, j),
                value(i + 1, j),
                value(i + 1, j + 1),
                value(i, j + 1),
            ];
            let inside = corners.map(|v| v > 0.0);
            // Top, right, bottom, left.
            let edges: [Key; 4] = [(0, i, j), (1, i + 1, j), (0, i, j + 1), (1, i, j)];
            let crossed: Vec<Key> = (0..4)
                .filter(|&edge| inside[edge] != inside[(edge + 1) % 4])
                .map(|edge| edges[edge])
                .collect();
            match crossed.len() {
                2 => link(crossed[0], crossed[1]),
                4 => {
                    let center = corners.iter().sum::<f64>() > 0.0;
                    // With the center joining the inside corners, the cuts
                    // go around the outside ones, and the other way round.
                    if inside[0] == center {
                        link(edges[0], edges[1]);
                        link(edges[2], edges[3]);
                    } else {
                        link(edges[3], edges[0]);
                        link(edges[1], edges[2]);
                    }
                }
                _ => {}
            }
        }
    }

    // Walk the loops and keep the one that encloses the most area.
    let mut seen: BTreeMap<Key, bool> = BTreeMap::new();
    let mut best: Vec<[f64; 2]> = Vec::new();
    let mut best_area = 0.0;
    for &start in links.keys() {
        if seen.contains_key(&start) {
            continue;
        }
        let mut ring = Vec::new();
        let (mut previous, mut current) = (start, start);
        loop {
            seen.insert(current, true);
            ring.push(crossing(current));
            let next = links[&current]
                .iter()
                .copied()
                .find(|&next| next != previous && !seen.contains_key(&next));
            match next {
                Some(next) => {
                    previous = current;
                    current = next;
                }
                None => break,
            }
        }
        let area = signed_area(&ring).abs();
        if area > best_area {
            best_area = area;
            best = ring;
        }
    }
    best
}

fn signed_area(points: &[[f64; 2]]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// Drop the points of a closed outline that lie within [`SIMPLIFY`] of the
/// line through their neighbours (Douglas-Peucker on both halves).
fn simplify(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if points.len() < 8 {
        return points.to_vec();
    }
    let far = (1..points.len())
        .max_by(|&a, &b| {
            distance(points[0], points[a])
                .total_cmp(&distance(points[0], points[b]))
                .then(b.cmp(&a))
        })
        .unwrap_or(points.len() / 2);
    let mut out = Vec::new();
    keep(&points[..=far], &mut out);
    out.pop();
    let mut back: Vec<[f64; 2]> = points[far..].to_vec();
    back.push(points[0]);
    keep(&back, &mut out);
    out.pop();
    out
}

/// Douglas-Peucker on an open polyline; pushes the kept points, both ends
/// included.
fn keep(points: &[[f64; 2]], out: &mut Vec<[f64; 2]>) {
    let (first, last) = (points[0], points[points.len() - 1]);
    let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
    let length = dx.hypot(dy).max(1e-9);
    let (mut index, mut farthest) = (0, 0.0);
    for (at, point) in points.iter().enumerate().take(points.len() - 1).skip(1) {
        let off = ((point[0] - first[0]) * dy - (point[1] - first[1]) * dx).abs() / length;
        if off > farthest {
            (index, farthest) = (at, off);
        }
    }
    if farthest > SIMPLIFY {
        keep(&points[..=index], out);
        out.pop();
        keep(&points[index..], out);
    } else {
        out.push(first);
        out.push(last);
    }
}

/// Whether the point lies inside the closed outline (even-odd rule).
pub fn contains(outline: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut inside = false;
    let n = outline.len();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + n - 1) % n]);
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tube_touches_two_apart_circles_without_their_overlap() {
        // Two overlapping circles; the tube must enter each one's own part
        // but not the lens they share.
        let circles = [
            Circle {
                center: [-60.0, 0.0],
                radius: 100.0,
            },
            Circle {
                center: [60.0, 0.0],
                radius: 100.0,
            },
        ];
        let (outline, _) = route(&circles, &[0, 1, 2], &[1, 2, 3], 12.0).expect("a route");
        let mut masks = Vec::new();
        let mut y = -200.0;
        while y <= 200.0 {
            let mut x = -260.0;
            while x <= 260.0 {
                if contains(&outline, [x, y]) {
                    let mask = mask_of(&circles, [x, y]);
                    if !masks.contains(&mask) {
                        masks.push(mask);
                    }
                }
                x += 2.0;
            }
            y += 2.0;
        }
        masks.sort_unstable();
        assert_eq!(masks, [0, 1, 2]);
    }

    #[test]
    fn a_contour_of_one_disc_is_round() {
        let outline = contour(&[[0.0, 0.0]], 20.0);
        assert!(outline.len() > 20);
        for point in &outline {
            assert!(
                (distance(*point, [0.0, 0.0]) - 20.0).abs() < 0.5,
                "{point:?}"
            );
        }
        assert!(contains(&outline, [0.0, 0.0]));
        assert!(!contains(&outline, [25.0, 0.0]));
    }
}
