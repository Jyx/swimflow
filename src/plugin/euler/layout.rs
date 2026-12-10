//! Layout: the euler diagram -> pixel geometry.
//!
//! An euler diagram is **nested circles**. A set's children are drawn inside
//! its circle; siblings stay separate unless an `overlap A, B, ... { ... }`
//! statement says they share a region named by the set in its body. The outermost sets sit next to each other. That
//! is the part a venn diagram cannot express: a venn draws every possible
//! intersection, while here the source decides which intersections exist.
//!
//! A set may also be a rounded rectangle (`shape = rect`) or an ellipse
//! (`shape = ellipse`). Such a parent arranges its children in a grid (or a
//! row or a column, `arrange = row | column`) rather than on a ring, and two
//! rect siblings may overlap side by side.
//!
//! The layout is deterministic and independent of the font. A parent's size
//! in percent is a minimum: when its children need more room, the parent
//! grows. The canvas is the bounding box of the outermost circles plus a
//! margin, or the requested `width`/`height` when those are larger.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use super::ast::{Attr, attr_value};
use super::model::{Diagram, Disjoint, Overlap, Relationship, Set, Shape};

/// Space around the whole drawing.
pub const MARGIN: i32 = 28;
/// The radius of a circle at 100%.
pub const BASE_RADIUS: f64 = 100.0;
/// Space between two sibling circles inside a parent.
pub const NEST_GAP: f64 = 18.0;
/// Space between a child's extent and its parent's edge.
pub const NEST_PADDING: f64 = 30.0;
/// Space between two outermost circles.
pub const ROOT_GAP: f64 = 40.0;
/// How much of the smaller radius an overlapping pair shares.
pub const PAIR_OVERLAP: f64 = 0.6;
/// How much of the smaller radius two sets share when a third set shares
/// the region in the middle with them.
pub const TRIPLE_OVERLAP: f64 = 1.0;
/// How much of the free lens radius the intersection set may use.
pub const PAIR_REGION: f64 = 0.85;
/// The smallest shared width of an overlapping pair, in pixels, as long as
/// the smaller set is large enough to keep it a partial overlap.
pub const MIN_OVERLAP: f64 = 4.0;
/// The half-height of a rect set as a fraction of its half-width.
pub const RECT_HEIGHT: f64 = 0.6;
/// The half-height of an ellipse set as a fraction of its half-width.
pub const ELLIPSE_HEIGHT: f64 = 0.65;
/// The corner radius of a rect set.
pub const RECT_CORNER: i32 = 12;
/// Extra room above the children of a rect or ellipse parent for its label.
pub const LABEL_BAND: f64 = 26.0;
/// Default minimum canvas size.
pub const DEFAULT_WIDTH: i32 = 0;
pub const DEFAULT_HEIGHT: i32 = 0;

/// The complete geometry of an euler diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The sets in depth-first source order.
    pub sets: Vec<SetLayout>,
}

/// A placed set.
#[derive(Debug, Clone, PartialEq)]
pub struct SetLayout {
    /// The text drawn in the circle.
    pub label: String,
    /// The requested radius as a percentage of [`BASE_RADIUS`]. A parent may
    /// be larger than this in the drawing.
    pub size: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// Nesting depth; the outermost sets are at depth 0.
    pub depth: usize,
    /// The index of the containing set in [`Layout::sets`], if any.
    pub parent: Option<usize>,
    /// Whether the set contains other sets. Its label then moves to the top.
    pub has_children: bool,
    /// The closed curve the set is drawn with.
    pub shape: Shape,
    /// Whether this set is an overlap label. It has no closed curve of its
    /// own; the shared area between its parents is the intersection.
    pub region: bool,
    /// For an overlap label, the indices in [`Layout::sets`] of the sets
    /// whose circles share the region; empty for an ordinary set.
    pub members: Vec<usize>,
    /// Where the label goes when the center is not a good place: a set in a
    /// group of overlaps labels the part of its circle that only it covers.
    pub label_at: Option<(i32, i32)>,
    /// The free radius around [`SetLayout::label_at`].
    pub label_room: i32,
    /// The center in the final, positive canvas coordinates.
    pub cx: i32,
    pub cy: i32,
    /// The radius in pixels. For a rect or an ellipse it is the larger of
    /// the half-width and the half-height.
    pub radius: i32,
    /// Half the width and half the height of the shape, in pixels. For a
    /// circle both are the radius.
    pub half_width: i32,
    pub half_height: i32,
    /// The clockwise rotation of the shape in degrees around its center.
    /// Only the ellipses of a four-set overlap are rotated.
    pub angle: i32,
    /// The outline of a [`Shape::Curve`] in canvas coordinates; empty for
    /// every other shape.
    pub path: Vec<[i32; 2]>,
    /// The line the set starts on (for diagnostics).
    pub line: usize,
}

impl SetLayout {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The corner radius of a rect set.
    pub fn corner(&self) -> i32 {
        corner_radius(self.half_width, self.half_height)
    }
}

/// The corner radius of a rect with the given half sizes.
pub fn corner_radius(half_width: i32, half_height: i32) -> i32 {
    RECT_CORNER.min(half_width).min(half_height).max(0)
}

/// A measured set, relative to its own center.
struct Measured<'a> {
    set: &'a Set,
    /// The curve drawn; the set's own shape unless the layout picks another.
    shape: Shape,
    /// The clockwise rotation in degrees.
    angle: f64,
    /// The outline of a curve, relative to the center.
    outline: Vec<[f64; 2]>,
    /// The radius of the smallest circle around the set's center that holds
    /// the shape; for a circle, its radius.
    radius: f64,
    half_w: f64,
    half_h: f64,
    units: Vec<PlacedUnit<'a>>,
    region: bool,
}

/// A child unit: one set, or a group that shares a region.
struct MeasuredUnit<'a> {
    /// The distance from the unit center to its farthest edge.
    extent: f64,
    /// Half the size of a box around the unit center that holds it.
    half_w: f64,
    half_h: f64,
    /// The sets of the unit, relative to the unit center.
    members: Vec<Placed<'a>>,
    /// The sets that fill the shared areas of an overlap group.
    regions: Vec<RegionPlaced<'a>>,
    /// Where a member's own label goes, relative to the unit center, and
    /// the room around it, when its center is not a good place.
    labels: Vec<Option<([f64; 2], f64)>>,
}

struct Placed<'a> {
    dx: f64,
    dy: f64,
    node: Measured<'a>,
}

struct PlacedUnit<'a> {
    dx: f64,
    dy: f64,
    unit: MeasuredUnit<'a>,
}

/// A shared region and the member whose hierarchy owns it.
struct RegionPlaced<'a> {
    parent: usize,
    /// The members (unit-local indices) whose circles share the region.
    members: Vec<usize>,
    placed: Placed<'a>,
}

/// Compute the geometry of an euler diagram.
pub fn layout(diagram: &Diagram) -> Layout {
    let roots = units(&diagram.sets, &diagram.overlaps);

    let count = roots.len();
    let total_width: f64 = roots.iter().map(|root| 2.0 * root.half_w).sum::<f64>()
        + ROOT_GAP * count.saturating_sub(1) as f64;
    let max_height = roots
        .iter()
        .map(|root| 2.0 * root.half_h)
        .fold(0.0, f64::max);
    let min_x = -total_width / 2.0;
    let max_x = total_width / 2.0;
    let min_y = -max_height / 2.0;
    let max_y = max_height / 2.0;

    let margin = MARGIN as f64;
    let mut width = max_x - min_x + 2.0 * margin;
    let mut height = max_y - min_y + 2.0 * margin;
    let requested_width = dimension(diagram, "width", DEFAULT_WIDTH) as f64;
    let requested_height = dimension(diagram, "height", DEFAULT_HEIGHT) as f64;
    let extra_width = (requested_width - width).max(0.0);
    let extra_height = (requested_height - height).max(0.0);
    width += extra_width;
    height += extra_height;

    let shift_x = margin - min_x + extra_width / 2.0;
    let shift_y = margin - min_y + extra_height / 2.0;

    let mut sets = Vec::new();
    let mut x = -total_width / 2.0;
    for root in &roots {
        let cx = x + root.half_w;
        emit_unit(root, 0, None, cx, 0.0, shift_x, shift_y, &mut sets);
        x += 2.0 * root.half_w + ROOT_GAP;
    }

    Layout {
        width: width.round().max(1.0) as i32,
        height: height.round().max(1.0) as i32,
        sets,
    }
}

/// Validate the generated geometry against the relationship model.
///
/// The current geometry backend uses circles. This check keeps the backend
/// honest: declared intersections must be partial overlaps, declared and
/// unspecified disjoint pairs must stay apart, and nested sets must remain
/// inside their parents.
pub fn validate(diagram: &Diagram, layout: &Layout) -> Result<(), String> {
    validate_scope(
        &diagram.sets,
        &diagram.overlaps,
        &diagram.disjoints,
        layout,
        None,
    )
}

fn validate_scope(
    sets: &[Set],
    overlaps: &[Overlap],
    disjoints: &[Disjoint],
    layout: &Layout,
    layout_parent: Option<usize>,
) -> Result<(), String> {
    let scope_layout: Vec<usize> = layout
        .sets
        .iter()
        .enumerate()
        .filter(|(_, set)| !set.region && set.parent == layout_parent)
        .map(|(index, _)| index)
        .collect();
    if scope_layout.len() != sets.len() {
        return Err(format!(
            "geometry validation failed: expected {} sets in the scope, found {}",
            sets.len(),
            scope_layout.len()
        ));
    }

    if scope_layout
        .iter()
        .any(|&index| irregular(&layout.sets[index]))
    {
        validate_zones(sets, overlaps, layout, &scope_layout, layout_parent)?;
        return validate_children(sets, layout, &scope_layout);
    }

    for first in 0..sets.len() {
        for second in first + 1..sets.len() {
            let a = &layout.sets[scope_layout[first]];
            let b = &layout.sets[scope_layout[second]];
            if a.shape != Shape::Circle || b.shape != Shape::Circle {
                validate_shapes(sets, overlaps, disjoints, first, second, a, b)?;
                continue;
            }
            let dx = (a.cx - b.cx) as f64;
            let dy = (a.cy - b.cy) as f64;
            let distance = (dx * dx + dy * dy).sqrt();
            let sum = (a.radius + b.radius) as f64;
            let difference = (a.radius - b.radius).abs() as f64;
            match super::model::relationship(overlaps, disjoints, first, second) {
                Relationship::Overlap => {
                    if distance >= sum - 1.0 {
                        return Err(format!(
                            "geometry validation failed: declared intersection between {:?} and {:?} is missing{}",
                            sets[first].label,
                            sets[second].label,
                            size_hint(a, b)
                        ));
                    }
                    if distance <= difference + 1.0 {
                        return Err(format!(
                            "geometry validation failed: declared intersection between {:?} and {:?} became containment{}",
                            sets[first].label,
                            sets[second].label,
                            size_hint(a, b)
                        ));
                    }
                }
                Relationship::Disjoint | Relationship::Unspecified => {
                    if distance < sum - 1.0 {
                        return Err(format!(
                            "geometry validation failed: unintended intersection between {:?} and {:?}",
                            sets[first].label, sets[second].label
                        ));
                    }
                }
            }
        }
    }

    // Three sets that overlap pairwise may or may not share a region of
    // all three; it must be there exactly when the source declares it.
    let circle = |index: usize| {
        let set = &layout.sets[scope_layout[index]];
        ([set.cx as f64, set.cy as f64], set.radius as f64)
    };
    let pairwise = |a: usize, b: usize| {
        super::model::relationship(overlaps, disjoints, a, b) == Relationship::Overlap
    };
    for first in 0..sets.len() {
        for second in first + 1..sets.len() {
            for third in second + 1..sets.len() {
                if !(pairwise(first, second) && pairwise(first, third) && pairwise(second, third)) {
                    continue;
                }
                let depth = triple_depth(&[circle(first), circle(second), circle(third)]);
                let declared = overlaps.iter().any(|overlap| {
                    [first, second, third]
                        .iter()
                        .all(|member| overlap.members.contains(member))
                });
                let names = (&sets[first].label, &sets[second].label, &sets[third].label);
                if declared && depth <= 1.0 {
                    return Err(format!(
                        "geometry validation failed: the region shared by {:?}, {:?} and {:?} is missing",
                        names.0, names.1, names.2
                    ));
                }
                if !declared && depth >= -1.0 {
                    return Err(format!(
                        "geometry validation failed: unintended region shared by {:?}, {:?} and {:?}",
                        names.0, names.1, names.2
                    ));
                }
            }
        }
    }

    // An overlap label must sit in the area its sets share and outside
    // every other set of the scope.
    for region in layout.sets.iter().filter(|set| set.region) {
        let Some(&owner) = region.members.first() else {
            continue;
        };
        if layout.sets[owner].parent != layout_parent {
            continue;
        }
        for &index in &scope_layout {
            let set = &layout.sets[index];
            let dx = (set.cx - region.cx) as f64;
            let dy = (set.cy - region.cy) as f64;
            let distance = (dx * dx + dy * dy).sqrt();
            let inside = region.members.contains(&index);
            if inside && distance >= set.radius as f64 || !inside && distance <= set.radius as f64 {
                return Err(format!(
                    "geometry validation failed: the label {:?} is not in the area it names",
                    region.label
                ));
            }
        }
    }

    validate_children(sets, layout, &scope_layout)
}

/// Check that nested sets stay inside their parents, then each nested scope.
fn validate_children(sets: &[Set], layout: &Layout, scope_layout: &[usize]) -> Result<(), String> {
    for (model_index, model_set) in sets.iter().enumerate() {
        let parent_index = scope_layout[model_index];
        let parent = &layout.sets[parent_index];
        let child_layout: Vec<usize> = layout
            .sets
            .iter()
            .enumerate()
            .filter(|(_, set)| !set.region && set.parent == Some(parent_index))
            .map(|(index, _)| index)
            .collect();
        if child_layout.len() != model_set.children.len() {
            return Err(format!(
                "geometry validation failed: expected {} children of {:?}, found {}",
                model_set.children.len(),
                model_set.label,
                child_layout.len()
            ));
        }
        for (child_model, child_index) in model_set.children.iter().zip(&child_layout) {
            let child = &layout.sets[*child_index];
            let dx = (parent.cx - child.cx) as f64;
            let dy = (parent.cy - child.cy) as f64;
            let distance = (dx * dx + dy * dy).sqrt();
            let contained = if parent.shape == Shape::Circle && child.shape == Shape::Circle {
                distance + child.radius as f64 <= parent.radius as f64 + 1.0
            } else {
                contains(parent, child)
            };
            if !contained {
                return Err(format!(
                    "geometry validation failed: {:?} is not contained in {:?}",
                    child_model.label, parent.label
                ));
            }
        }
        validate_scope(
            &model_set.children,
            &model_set.overlaps,
            &model_set.disjoints,
            layout,
            Some(parent_index),
        )?;
    }
    Ok(())
}

/// A hint for an overlap that the integer geometry cannot draw: one set is
/// too small next to the other.
fn size_hint(a: &SetLayout, b: &SetLayout) -> String {
    let (small, large) = if a.radius <= b.radius { (a, b) } else { (b, a) };
    if small.radius as f64 >= 2.0 * MIN_OVERLAP {
        return String::new();
    }
    format!(
        "; {:?} ({}px) is too small next to {:?} ({}px) to share a visible area, \
         so make {:?} larger or {:?} smaller",
        small.label, small.radius, large.label, large.radius, small.label, large.label
    )
}

/// Check one pair of sibling sets when at least one is not a circle.
fn validate_shapes(
    sets: &[Set],
    overlaps: &[Overlap],
    disjoints: &[Disjoint],
    first: usize,
    second: usize,
    a: &SetLayout,
    b: &SetLayout,
) -> Result<(), String> {
    let separation = separation(a, b);
    match super::model::relationship(overlaps, disjoints, first, second) {
        Relationship::Overlap => {
            if separation >= -1.0 {
                return Err(format!(
                    "geometry validation failed: declared intersection between {:?} and {:?} is missing{}",
                    sets[first].label,
                    sets[second].label,
                    size_hint(a, b)
                ));
            }
            if contains(a, b) || contains(b, a) {
                return Err(format!(
                    "geometry validation failed: declared intersection between {:?} and {:?} became containment",
                    sets[first].label, sets[second].label
                ));
            }
        }
        Relationship::Disjoint | Relationship::Unspecified => {
            if separation < -1.0 {
                return Err(format!(
                    "geometry validation failed: unintended intersection between {:?} and {:?}",
                    sets[first].label, sets[second].label
                ));
            }
        }
    }
    Ok(())
}

/// The number of points an outline is sampled with.
const OUTLINE_POINTS: usize = 128;

/// Points on the outline of a placed set, in order. The polygon is convex.
fn outline(set: &SetLayout) -> Vec<[f64; 2]> {
    let (cx, cy) = (set.cx as f64, set.cy as f64);

    if set.angle != 0 {
        let (sin, cos) = (set.angle as f64).to_radians().sin_cos();
        let (w, h) = (set.half_width as f64, set.half_height as f64);
        return (0..OUTLINE_POINTS)
            .map(|index| {
                let t = TAU * index as f64 / OUTLINE_POINTS as f64;
                let (x, y) = (w * t.cos(), h * t.sin());
                [cx + x * cos - y * sin, cy + x * sin + y * cos]
            })
            .collect();
    }
    let (w, h) = (set.half_width as f64, set.half_height as f64);
    match set.shape {
        Shape::Curve => set
            .path
            .iter()
            .map(|point| [point[0] as f64, point[1] as f64])
            .collect(),
        Shape::Circle | Shape::Ellipse => {
            let (rx, ry) = if set.shape == Shape::Circle {
                (set.radius as f64, set.radius as f64)
            } else {
                (w, h)
            };
            (0..OUTLINE_POINTS)
                .map(|index| {
                    let angle = TAU * index as f64 / OUTLINE_POINTS as f64;
                    [cx + rx * angle.cos(), cy + ry * angle.sin()]
                })
                .collect()
        }
        Shape::Rect => {
            let corner = set.corner() as f64;
            let per_corner = OUTLINE_POINTS / 4;
            let centers = [
                [w - corner, h - corner],
                [-(w - corner), h - corner],
                [-(w - corner), -(h - corner)],
                [w - corner, -(h - corner)],
            ];
            let mut points = Vec::with_capacity(OUTLINE_POINTS);
            for (quarter, center) in centers.iter().enumerate() {
                for step in 0..per_corner {
                    let angle = PI / 2.0 * (quarter as f64 + step as f64 / (per_corner - 1) as f64);
                    points.push([
                        cx + center[0] + corner * angle.cos(),
                        cy + center[1] + corner * angle.sin(),
                    ]);
                }
            }
            points
        }
    }
}

/// Whether the point lies inside the set, with a 1px tolerance.
pub fn inside(set: &SetLayout, x: f64, y: f64) -> bool {
    let tolerance = 1.0;
    let (sin, cos) = (-(set.angle as f64)).to_radians().sin_cos();
    let (rx, ry) = (x - set.cx as f64, y - set.cy as f64);
    let dx = (rx * cos - ry * sin).abs();
    let dy = (rx * sin + ry * cos).abs();
    let (w, h) = (set.half_width as f64, set.half_height as f64);
    match set.shape {
        Shape::Curve => super::curve::contains(&outline(set), [x, y]),
        Shape::Circle => dx.hypot(dy) <= set.radius as f64 + tolerance,
        Shape::Ellipse => {
            let (rx, ry) = (w + tolerance, h + tolerance);
            (dx / rx).powi(2) + (dy / ry).powi(2) <= 1.0
        }
        Shape::Rect => {
            if dx > w + tolerance || dy > h + tolerance {
                return false;
            }
            let corner = set.corner() as f64;
            let (ex, ey) = (dx - (w - corner), dy - (h - corner));
            ex <= 0.0 || ey <= 0.0 || ex.hypot(ey) <= corner + tolerance
        }
    }
}

/// Whether `outer` holds all of `inner`.
fn contains(outer: &SetLayout, inner: &SetLayout) -> bool {
    outline(inner)
        .iter()
        .all(|point| inside(outer, point[0], point[1]))
}

/// The signed distance between two convex sets along the best separating
/// axis: positive when they are apart, minus the depth when they intersect.
fn separation(a: &SetLayout, b: &SetLayout) -> f64 {
    // Boxes that are apart settle it without sampling.
    let half = |set: &SetLayout| {
        if set.angle == 0 {
            (set.half_width, set.half_height)
        } else {
            (set.radius, set.radius)
        }
    };
    let ((aw, ah), (bw, bh)) = (half(a), half(b));
    let gap_x = (a.cx - b.cx).abs() as f64 - (aw + bw) as f64;
    let gap_y = (a.cy - b.cy).abs() as f64 - (ah + bh) as f64;
    let boxes = gap_x.max(gap_y);
    if boxes >= 0.0 {
        return boxes;
    }
    let first = outline(a);
    let second = outline(b);
    let mut best = f64::NEG_INFINITY;
    for polygon in [&first, &second] {
        for index in 0..polygon.len() {
            let p = polygon[index];
            let q = polygon[(index + 1) % polygon.len()];
            let (nx, ny) = (q[1] - p[1], p[0] - q[0]);
            let length = nx.hypot(ny);
            if length < 1e-9 {
                continue;
            }
            let (nx, ny) = (nx / length, ny / length);
            let project = |points: &[[f64; 2]]| {
                points
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), point| {
                        let value = point[0] * nx + point[1] * ny;
                        (low.min(value), high.max(value))
                    })
            };
            let (a_low, a_high) = project(&first);
            let (b_low, b_high) = project(&second);
            best = best.max((b_low - a_high).max(a_low - b_high));
        }
    }
    best
}

/// Measure the sets of one scope and group overlapping sets into units.
///
/// Overlap statements that share a set form one component. This lets a set
/// have several distinct intersections while keeping unrelated sets apart.
fn units<'a>(sets: &'a [Set], overlaps: &'a [Overlap]) -> Vec<MeasuredUnit<'a>> {
    let measured: Vec<Measured<'a>> = sets.iter().map(measure).collect();
    let components = overlap_components(overlaps);
    let mut slots: Vec<Option<Measured<'a>>> = measured.into_iter().map(Some).collect();
    let mut unit_at: Vec<Option<MeasuredUnit<'a>>> = (0..slots.len()).map(|_| None).collect();
    let mut consumed = vec![false; slots.len()];

    for component in components {
        let mut member_indices: Vec<usize> = component
            .iter()
            .flat_map(|&group| &overlaps[group].members)
            .copied()
            .collect();
        member_indices.sort_unstable();
        member_indices.dedup();
        let first = member_indices
            .iter()
            .copied()
            .min()
            .expect("an overlap component has members");
        let mut members = Vec::with_capacity(member_indices.len());
        for &index in &member_indices {
            consumed[index] = true;
            members.push((index, slots[index].take().expect("the member is free")));
        }
        let four_way = component
            .iter()
            .any(|&group| overlaps[group].members.len() == 4);
        let unit = if four_way {
            four_ellipse_unit(&component, overlaps, members)
        } else if component.len() == 1 && overlaps[component[0]].members.len() == 2 {
            let overlap = &overlaps[component[0]];
            let region = measure(&overlap.region);
            let second = members.pop().expect("the pair has a second member");
            let first = members.pop().expect("the pair has a first member");
            if first.1.set.shape == Shape::Rect {
                rect_pair_unit(first.1, second.1, region)
            } else {
                pair_unit(first.1, second.1, region)
            }
        } else {
            shared_component_unit(&component, overlaps, members)
        };
        unit_at[first] = Some(unit);
    }

    let mut units = Vec::new();
    for index in 0..slots.len() {
        if let Some(unit) = unit_at[index].take() {
            units.push(unit);
        } else if !consumed[index] {
            let node = slots[index].take().expect("the set is free");
            units.push(single_unit(node));
        }
    }
    units
}

/// Find connected overlap groups. Two groups belong to the same component when
/// they name a set in common.
fn overlap_components(overlaps: &[Overlap]) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..overlaps.len()).collect();
    fn root(parent: &mut [usize], mut index: usize) -> usize {
        while parent[index] != index {
            index = parent[index];
        }
        index
    }
    let mut first_group = BTreeMap::new();
    for (group, overlap) in overlaps.iter().enumerate() {
        for &member in &overlap.members {
            if let Some(&previous) = first_group.get(&member) {
                let a = root(&mut parent, group);
                let b = root(&mut parent, previous);
                if a != b {
                    parent[b] = a;
                }
            } else {
                first_group.insert(member, group);
            }
        }
    }

    let mut by_root: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for group in 0..overlaps.len() {
        let root = root(&mut parent, group);
        by_root.entry(root).or_default().push(group);
    }
    let mut components: Vec<Vec<usize>> = by_root.into_values().collect();
    components.sort_by_key(|component| {
        component
            .iter()
            .flat_map(|&group| &overlaps[group].members)
            .copied()
            .min()
            .unwrap_or(usize::MAX)
    });
    components
}

fn single_unit<'a>(node: Measured<'a>) -> MeasuredUnit<'a> {
    MeasuredUnit {
        extent: node.radius,
        half_w: node.half_w,
        half_h: node.half_h,
        members: vec![Placed {
            dx: 0.0,
            dy: 0.0,
            node,
        }],
        regions: Vec::new(),
        labels: Vec::new(),
    }
}

/// Two sets side by side with a lens, and the set that fills the lens.
/// The distance keeps the requested fraction of the smaller radius inside
/// both circles.
fn pair_unit<'a>(
    first: Measured<'a>,
    second: Measured<'a>,
    mut region: Measured<'a>,
) -> MeasuredUnit<'a> {
    let smaller = first.radius.min(second.radius);
    let shared = (PAIR_OVERLAP * smaller).max(MIN_OVERLAP.min(smaller));
    let distance = (first.radius + second.radius - shared).max(1.0);

    // Put the shared area at the unit center. The circles need not have
    // equal radii, so their center offsets can differ.
    let first_low = (distance - second.radius).max(0.0);
    let first_high = first.radius.min(distance);
    let first_offset = ((first_low + first_high) / 2.0).clamp(first_low, first_high);
    let second_offset = distance - first_offset;

    // The largest circle centered in the lens is bounded by both members.
    // Shrink the intersection set (and its own children) to fit it.
    let free = (first.radius - first_offset)
        .min(second.radius - second_offset)
        .max(0.01);
    let limit = free * PAIR_REGION;
    if region.radius > limit {
        let factor = limit / region.radius;
        scale_measured(&mut region, factor);
    }
    region.region = true;

    let extent = (first_offset + first.radius).max(second_offset + second.radius);
    MeasuredUnit {
        extent,
        half_w: extent,
        half_h: extent,
        members: vec![
            Placed {
                dx: -first_offset,
                dy: 0.0,
                node: first,
            },
            Placed {
                dx: second_offset,
                dy: 0.0,
                node: second,
            },
        ],
        regions: vec![RegionPlaced {
            parent: 0,
            members: vec![0, 1],
            placed: Placed {
                dx: 0.0,
                dy: 0.0,
                node: region,
            },
        }],
        labels: Vec::new(),
    }
}

/// Two rect sets side by side whose sides overlap, and the set that fills
/// the shared rectangle. The shared rectangle is at the unit center.
fn rect_pair_unit<'a>(
    first: Measured<'a>,
    second: Measured<'a>,
    mut region: Measured<'a>,
) -> MeasuredUnit<'a> {
    let narrower = first.half_w.min(second.half_w);
    let shared = (PAIR_OVERLAP * narrower).max(MIN_OVERLAP.min(narrower));
    let first_dx = -(first.half_w - shared / 2.0);
    let second_dx = second.half_w - shared / 2.0;
    let left = first_dx - first.half_w;
    let right = second_dx + second.half_w;
    let middle = (left + right) / 2.0;

    let corner = RECT_CORNER as f64;
    let limit_w = (shared / 2.0 * PAIR_REGION).max(0.01);
    let limit_h = ((first.half_h.min(second.half_h) - corner) * PAIR_REGION).max(0.01);
    let factor = (limit_w / region.half_w.max(0.01)).min(limit_h / region.half_h.max(0.01));
    if factor < 1.0 {
        scale_measured(&mut region, factor);
    }
    region.region = true;

    let half_h = first.half_h.max(second.half_h);
    let half_w = (right - left) / 2.0;
    let members = vec![
        Placed {
            dx: first_dx - middle,
            dy: 0.0,
            node: first,
        },
        Placed {
            dx: second_dx - middle,
            dy: 0.0,
            node: second,
        },
    ];
    let extent = members
        .iter()
        .map(|member| member.dx.abs() + member.node.radius)
        .fold(0.0, f64::max);
    MeasuredUnit {
        extent,
        half_w,
        half_h,
        members,
        regions: vec![RegionPlaced {
            parent: 0,
            members: vec![0, 1],
            placed: Placed {
                dx: -middle,
                dy: 0.0,
                node: region,
            },
        }],
        labels: Vec::new(),
    }
}

fn members_radius(members: &[Placed<'_>]) -> f64 {
    members
        .iter()
        .map(|member| (member.dx * member.dx + member.dy * member.dy).sqrt() + member.node.radius)
        .fold(0.0, f64::max)
}

/// Lay out a component whose overlap statements share one or more sets.
///
/// The solver keeps declared intersections partial, keeps all other pairs
/// apart, and creates a region shared by three sets only when the source
/// declares it. It is a deterministic relaxation rather than a random
/// force-directed layout.
fn shared_component_unit<'a>(
    component: &[usize],
    overlaps: &'a [Overlap],
    members: Vec<(usize, Measured<'a>)>,
) -> MeasuredUnit<'a> {
    let local_of: BTreeMap<usize, usize> = members
        .iter()
        .enumerate()
        .map(|(local, (global, _))| (*global, local))
        .collect();
    let radii: Vec<f64> = members.iter().map(|(_, member)| member.radius).collect();
    let mut intersects = vec![vec![false; members.len()]; members.len()];
    let mut triples = Vec::new();
    for &group in component {
        let locals: Vec<usize> = overlaps[group]
            .members
            .iter()
            .map(|member| local_of[member])
            .collect();
        for &first in &locals {
            for &second in &locals {
                intersects[first][second] = true;
            }
        }
        if let [a, b, c] = locals[..] {
            triples.push(sorted_triple(a, b, c));
        }
    }

    let positions = solve_component(&radii, &intersects, &triples, &Spread::default());
    let members = if component_ok(&positions, &radii, &intersects, &triples) {
        members
    } else {
        let graph = Graph {
            local_of: &local_of,
            radii: &radii,
            intersects: &intersects,
            triples: &triples,
        };
        match curve_component_unit(component, overlaps, members, &graph) {
            Ok(unit) => return unit,
            // Keep the circles; validation then reports what is missing.
            Err(members) => members,
        }
    };
    let origin_x = positions.iter().map(|point| point[0]).sum::<f64>() / positions.len() as f64;
    let origin_y = positions.iter().map(|point| point[1]).sum::<f64>() / positions.len() as f64;

    let mut regions = Vec::new();
    for &group in component {
        let local_members: Vec<usize> = overlaps[group]
            .members
            .iter()
            .map(|member| local_of[member])
            .collect();
        let (point, clearance) = common_point(&positions, &radii, &local_members);
        let mut region = measure(&overlaps[group].region);
        let limit = clearance.max(0.01) * PAIR_REGION;
        if region.radius > limit {
            let factor = limit / region.radius;
            scale_measured(&mut region, factor);
        }
        region.region = true;
        regions.push(RegionPlaced {
            parent: local_members[0],
            members: local_members,
            placed: Placed {
                dx: point[0] - origin_x,
                dy: point[1] - origin_y,
                node: region,
            },
        });
    }

    let placed: Vec<Placed<'a>> = members
        .into_iter()
        .enumerate()
        .map(|(local, (_, node))| Placed {
            dx: positions[local][0] - origin_x,
            dy: positions[local][1] - origin_y,
            node,
        })
        .collect();
    // In a group of overlaps a set's center may lie in a shared area, so a
    // leaf labels the part that only it covers.
    let labels = placed
        .iter()
        .enumerate()
        .map(|(local, member)| {
            if !member.node.units.is_empty() {
                return None;
            }
            let (point, room) = common_point(&positions, &radii, &[local]);
            Some(([point[0] - origin_x, point[1] - origin_y], room))
        })
        .collect();
    let extent = members_radius(&placed);
    MeasuredUnit {
        extent,
        half_w: extent,
        half_h: extent,
        members: placed,
        regions,
        labels,
    }
}

/// The four ellipses of a four-set venn diagram, in units of the scale:
/// center, half-width, half-height and the clockwise rotation in degrees.
/// They are the usual construction that shows all fifteen regions; each
/// pair is mirrored about the vertical axis.
const FOUR_ELLIPSES: [([f64; 2], f64, f64, f64); 4] = [
    ([-0.147, 0.05], 0.36, 0.225, 40.0),
    ([-0.047, -0.05], 0.36, 0.225, 40.0),
    ([0.047, -0.05], 0.36, 0.225, 140.0),
    ([0.147, 0.05], 0.36, 0.225, 140.0),
];
/// The half-width of a four-set ellipse as a multiple of the largest
/// member radius.
const FOUR_SCALE: f64 = 2.0;

/// A rotated ellipse in unit-local coordinates.
#[derive(Clone, Copy)]
struct Ellipse {
    center: [f64; 2],
    half_w: f64,
    half_h: f64,
    angle: f64,
}

impl Ellipse {
    /// The point in the ellipse's own frame.
    fn local(&self, point: [f64; 2]) -> [f64; 2] {
        let (sin, cos) = (-self.angle).to_radians().sin_cos();
        let (x, y) = (point[0] - self.center[0], point[1] - self.center[1]);
        [x * cos - y * sin, x * sin + y * cos]
    }

    fn contains(&self, point: [f64; 2]) -> bool {
        let [x, y] = self.local(point);
        (x / self.half_w).powi(2) + (y / self.half_h).powi(2) <= 1.0
    }

    /// Half the size of the box around the rotated ellipse.
    fn half_box(&self) -> (f64, f64) {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let (w, h) = (self.half_w, self.half_h);
        (
            (w * w * cos * cos + h * h * sin * sin).sqrt(),
            (w * w * sin * sin + h * h * cos * cos).sqrt(),
        )
    }
}

/// Which of the ellipses hold the point, one bit each.
fn zone_mask(ellipses: &[Ellipse], point: [f64; 2]) -> u32 {
    ellipses
        .iter()
        .enumerate()
        .filter(|(_, ellipse)| ellipse.contains(point))
        .fold(0, |mask, (bit, _)| mask | 1 << bit)
}

/// The height of the band a label needs: a text line and some air.
const LABEL_LINE: f64 = 16.0;

/// The regions of a group of ellipses on a one-pixel grid, row by row.
struct ZoneGrid {
    left: f64,
    top: f64,
    /// The spacing of the samples, in pixels.
    step: f64,
    rows: Vec<Vec<u32>>,
}

impl ZoneGrid {
    fn new(ellipses: &[Ellipse], half: (f64, f64)) -> Self {
        ZoneGrid::sample([-half.0, -half.1], [half.0, half.1], 1.0, |point| {
            zone_mask(ellipses, point)
        })
    }

    /// Sample `mask` every `step` pixels over the box from `low` to `high`.
    fn sample(low: [f64; 2], high: [f64; 2], step: f64, mask: impl Fn([f64; 2]) -> u32) -> Self {
        let width = ((high[0] - low[0]) / step).ceil() as usize;
        let height = ((high[1] - low[1]) / step).ceil() as usize;
        let rows = (0..=height)
            .map(|row| {
                (0..=width)
                    .map(|column| mask([low[0] + column as f64 * step, low[1] + row as f64 * step]))
                    .collect()
            })
            .collect();
        ZoneGrid {
            left: low[0],
            top: low[1],
            step,
            rows,
        }
    }

    /// Where the label of the zone `mask` goes: the middle of the widest
    /// horizontal run whose whole label band lies in the zone, and half
    /// that run. Rows nearer the middle of the band win ties, so a label
    /// does not hug an outline above or below it.
    fn label_point(&self, mask: u32) -> ([f64; 2], f64) {
        let band = (LABEL_LINE / self.step).round().max(1.0) as usize;
        let height = self.rows.len();
        let width = self.rows.first().map_or(0, Vec::len);
        let mut best: Option<(usize, usize, usize)> = None;
        let mut band_for = band;
        // A zone too thin for the full band still gets a label: try
        // thinner bands until one fits.
        while best.is_none() && band_for > 0 {
            for top in 0..height.saturating_sub(band_for) {
                let rows = &self.rows[top..=top + band_for];
                let columns = (0..width).map(|column| rows.iter().all(|row| row[column] == mask));
                let mut run = 0;
                for (column, fits) in columns.enumerate() {
                    run = if fits { run + 1 } else { 0 };
                    if run > 0 && best.is_none_or(|(_, _, length)| run > length) {
                        best = Some((top + band_for / 2, column + 1 - run, run));
                    }
                }
            }
            band_for /= 2;
        }
        let Some((row, from, length)) = best else {
            return ([0.0, 0.0], 0.0);
        };
        let step = self.step;
        let x = self.left + (from as f64 + (length as f64 - 1.0) / 2.0) * step;
        (
            [x, self.top + row as f64 * step],
            length as f64 * step / 2.0,
        )
    }
}

/// Lay out four sets that share a region as rotated ellipses.
///
/// Circles cannot show every region of four sets, so the layout picks
/// ellipses instead; the source does not ask for them. The model has
/// already checked that every region is declared and that the members have
/// no children.
fn four_ellipse_unit<'a>(
    component: &[usize],
    overlaps: &'a [Overlap],
    members: Vec<(usize, Measured<'a>)>,
) -> MeasuredUnit<'a> {
    let local_of: BTreeMap<usize, usize> = members
        .iter()
        .enumerate()
        .map(|(local, (global, _))| (*global, local))
        .collect();
    let scale = FOUR_SCALE
        * members
            .iter()
            .map(|(_, member)| member.radius)
            .fold(0.0, f64::max)
        / FOUR_ELLIPSES[0].1;
    let ellipses: Vec<Ellipse> = FOUR_ELLIPSES
        .iter()
        .map(|&(center, half_w, half_h, angle)| Ellipse {
            center: [center[0] * scale, center[1] * scale],
            half_w: half_w * scale,
            half_h: half_h * scale,
            angle,
        })
        .collect();
    let (half_w, half_h) = ellipses.iter().fold((0.0_f64, 0.0_f64), |(w, h), ellipse| {
        let (bw, bh) = ellipse.half_box();
        (
            w.max(ellipse.center[0].abs() + bw),
            h.max(ellipse.center[1].abs() + bh),
        )
    });

    let grid = ZoneGrid::new(&ellipses, (half_w, half_h));
    let mut regions = Vec::new();
    for &group in component {
        let local_members: Vec<usize> = overlaps[group]
            .members
            .iter()
            .map(|member| local_of[member])
            .collect();
        let mask = local_members
            .iter()
            .fold(0, |mask, local| mask | 1 << local);
        let (point, clearance) = grid.label_point(mask);
        let mut region = measure(&overlaps[group].region);
        let limit = clearance.max(0.01) * PAIR_REGION;
        if region.radius > limit {
            let factor = limit / region.radius;
            scale_measured(&mut region, factor);
        }
        region.region = true;
        regions.push(RegionPlaced {
            parent: local_members[0],
            members: local_members,
            placed: Placed {
                dx: point[0],
                dy: point[1],
                node: region,
            },
        });
    }

    let labels = (0..members.len())
        .map(|local| Some(grid.label_point(1 << local)))
        .collect();
    let placed: Vec<Placed<'a>> = members
        .into_iter()
        .zip(&ellipses)
        .map(|((_, mut node), ellipse)| {
            node.shape = Shape::Ellipse;
            node.angle = ellipse.angle;
            node.half_w = ellipse.half_w;
            node.half_h = ellipse.half_h;
            node.radius = ellipse.half_w;
            Placed {
                dx: ellipse.center[0],
                dy: ellipse.center[1],
                node,
            }
        })
        .collect();
    MeasuredUnit {
        extent: members_radius(&placed),
        half_w,
        half_h,
        members: placed,
        regions,
        labels,
    }
}

/// Check a scope with rotated shapes by sampling: the regions drawn must be
/// exactly the declared ones, and every overlap label must sit in its own.
fn validate_zones(
    sets: &[Set],
    overlaps: &[Overlap],
    layout: &Layout,
    scope_layout: &[usize],
    layout_parent: Option<usize>,
) -> Result<(), String> {
    let shapes: Vec<&SetLayout> = scope_layout
        .iter()
        .map(|&index| &layout.sets[index])
        .collect();
    let mask_at = |x: f64, y: f64| {
        shapes
            .iter()
            .enumerate()
            .filter(|(_, set)| inside_strict(set, x, y))
            .fold(0u64, |mask, (bit, _)| mask | 1 << bit)
    };
    let points: Vec<[f64; 2]> = shapes.iter().flat_map(|set| outline(set)).collect();
    let low = points.iter().fold([f64::INFINITY; 2], |low, p| {
        [low[0].min(p[0]), low[1].min(p[1])]
    });
    let high = points.iter().fold([f64::NEG_INFINITY; 2], |high, p| {
        [high[0].max(p[0]), high[1].max(p[1])]
    });
    let mut found = std::collections::BTreeSet::new();
    let mut y = low[1];
    while y <= high[1] {
        let mut x = low[0];
        while x <= high[0] {
            found.insert(mask_at(x, y));
            x += 2.0;
        }
        y += 2.0;
    }
    let declared: Vec<u64> = overlaps
        .iter()
        .map(|overlap| overlap.members.iter().fold(0, |mask, &m| mask | 1 << m))
        .collect();
    let names = |mask: u64| {
        (0..sets.len())
            .filter(|bit| mask & 1 << bit != 0)
            .map(|bit| format!("{:?}", sets[bit].label))
            .collect::<Vec<_>>()
            .join(", ")
    };
    for &mask in &found {
        if mask.count_ones() >= 2 && !declared.contains(&mask) {
            return Err(format!(
                "geometry validation failed: unintended region shared by {}",
                names(mask)
            ));
        }
    }
    for &mask in &declared {
        if !found.contains(&mask) {
            return Err(format!(
                "geometry validation failed: the region shared by {} is missing",
                names(mask)
            ));
        }
    }
    for region in layout.sets.iter().filter(|set| set.region) {
        let Some(&owner) = region.members.first() else {
            continue;
        };
        if layout.sets[owner].parent != layout_parent {
            continue;
        }
        let (x, y) = (region.cx as f64, region.cy as f64);
        let wrong = scope_layout.iter().any(|&index| {
            region.members.contains(&index) != inside_strict(&layout.sets[index], x, y)
        });
        if wrong {
            return Err(format!(
                "geometry validation failed: the label {:?} is not in the area it names",
                region.label
            ));
        }
    }
    Ok(())
}

/// Whether the set is a shape whose regions are checked by sampling: a
/// rotated ellipse or a curve.
pub fn irregular(set: &SetLayout) -> bool {
    set.angle != 0 || set.shape == Shape::Curve
}

/// Whether the point lies inside the set, without a tolerance.
fn inside_strict(set: &SetLayout, x: f64, y: f64) -> bool {
    let (sin, cos) = (-(set.angle as f64)).to_radians().sin_cos();
    let (rx, ry) = (x - set.cx as f64, y - set.cy as f64);
    let (dx, dy) = (rx * cos - ry * sin, rx * sin + ry * cos);
    match set.shape {
        Shape::Circle => dx.hypot(dy) < set.radius as f64,
        Shape::Ellipse => {
            (dx / set.half_width as f64).powi(2) + (dy / set.half_height as f64).powi(2) < 1.0
        }
        Shape::Rect | Shape::Curve => inside(set, x, y),
    }
}

/// The radius of a curve's tube as a fraction of the smallest circle.
const TUBE: f64 = 0.18;
/// The tube widths tried, as multiples of [`TUBE`], widest first.
const TUBE_FACTORS: [f64; 5] = [1.6, 1.3, 1.0, 0.7, 0.5];
/// How much longer than the shortest route a wider tube's route may be.
const DETOUR: f64 = 1.25;
/// The layouts tried for the circles around a curve, compact first: the
/// change to the gap between circles that do not overlap, as a multiple
/// of the smallest radius, and whether overlaps keep a firm depth. The
/// first is the plain layout; the others trade gap for overlap depth.
const CURVE_SPREADS: [(f64, bool); 5] = [
    (0.0, false),
    (-0.2, true),
    (0.0, true),
    (0.35, true),
    (0.7, true),
];
/// The half-width, in pixels, beyond which more room for a label does not
/// count when spreads are compared: enough for a short word.
const ROOM_CAP: f64 = 20.0;
/// The half-width, in pixels, a label needs to count as readable: about
/// three letters.
const MIN_ROOM: f64 = 12.0;
/// The sample spacing, in pixels, used to compare the label room of
/// spreads; coarser than the final placement, which is only done once.
const SCORE_STEP: f64 = 2.0;
/// The smallest tube radius, in pixels.
const MIN_TUBE: f64 = 6.0;

/// The overlap graph of a component, in member-local indices.
struct Graph<'g> {
    local_of: &'g BTreeMap<usize, usize>,
    radii: &'g [f64],
    intersects: &'g [Vec<bool>],
    triples: &'g [[usize; 3]],
}

/// Lay out a component that circles cannot draw by turning one set into a
/// free-form curve (see [`super::curve`]).
///
/// The candidates are the leaf circles with the most overlaps first. For
/// each, the other sets are laid out as circles without it, and the curve
/// is routed through exactly the regions it must share with them. The
/// first candidate that works wins; when none does, the members come back
/// unchanged.
fn curve_component_unit<'a>(
    component: &[usize],
    overlaps: &'a [Overlap],
    members: Vec<(usize, Measured<'a>)>,
    graph: &Graph<'_>,
) -> Result<MeasuredUnit<'a>, Vec<(usize, Measured<'a>)>> {
    use super::curve::Circle;

    let count = members.len();
    let zones: Vec<u32> = component
        .iter()
        .map(|&group| {
            overlaps[group]
                .members
                .iter()
                .fold(0, |mask, member| mask | 1 << graph.local_of[member])
        })
        .collect();
    let degree = |local: usize| {
        (0..count)
            .filter(|&other| other != local && graph.intersects[local][other])
            .count()
    };
    let mut candidates: Vec<usize> = (0..count)
        .filter(|&local| {
            let node = &members[local].1;
            node.units.is_empty() && node.set.shape == Shape::Circle
        })
        .collect();
    candidates.sort_by_key(|&local| (std::cmp::Reverse(degree(local)), local));

    for chosen in candidates {
        let others: Vec<usize> = (0..count).filter(|&local| local != chosen).collect();
        let at = |local: usize| others.iter().position(|&other| other == local);
        let radii: Vec<f64> = others.iter().map(|&local| graph.radii[local]).collect();
        let intersects: Vec<Vec<bool>> = others
            .iter()
            .map(|&a| others.iter().map(|&b| graph.intersects[a][b]).collect())
            .collect();
        let triples: Vec<[usize; 3]> = graph
            .triples
            .iter()
            .filter_map(|triple| {
                let [a, b, c] = triple.map(at);
                Some(sorted_triple(a?, b?, c?))
            })
            .collect();
        // The regions of the circles the curve must reach: each declared
        // region that has the curve in it, without the curve. The empty
        // mask is the part only the curve covers.
        let remap = |mask: u32| {
            others
                .iter()
                .enumerate()
                .filter(|(_, local)| mask & 1 << **local != 0)
                .fold(0u32, |out, (bit, _)| out | 1 << bit)
        };
        let mut required = vec![0];
        let mut keep: Vec<u32> = (0..others.len()).map(|bit| 1 << bit).collect();
        for &zone in &zones {
            if zone & 1 << chosen != 0 {
                required.push(remap(zone & !(1 << chosen)));
            } else {
                keep.push(remap(zone));
            }
        }
        // A pair whose shared region the curve enters overlaps deeply, so
        // the piece the curve cuts out of it is large enough for a label.
        let mut deep = vec![vec![false; others.len()]; others.len()];
        for &mask in &required {
            if mask.count_ones() == 2 {
                let first = mask.trailing_zeros() as usize;
                let second = (mask & !(1 << first)).trailing_zeros() as usize;
                deep[first][second] = true;
                deep[second][first] = true;
            }
        }
        let smallest = radii.iter().copied().fold(f64::INFINITY, f64::min);

        // Spread the circles apart so the tube has room between them. A
        // wider spread is only kept when its labels have more room, so the
        // diagram stays as compact as the labels allow.
        // Every region gets a label: the declared ones and each leaf's own.
        let mut labelled = zones.clone();
        labelled.extend(
            (0..count)
                .filter(|&local| members[local].1.units.is_empty())
                .map(|local| 1u32 << local),
        );
        let mut best: Option<(LabelRoom, Vec<Circle>, Vec<[f64; 2]>)> = None;
        for (gap, firm) in CURVE_SPREADS {
            let spread = Spread {
                gap: ROOT_GAP + gap * smallest,
                deep: Some(&deep),
                firm,
            };
            let positions = solve_component(&radii, &intersects, &triples, &spread);
            if !component_ok(&positions, &radii, &intersects, &triples) {
                continue;
            }
            let circles: Vec<Circle> = positions
                .iter()
                .zip(&radii)
                .map(|(&center, &radius)| Circle { center, radius })
                .collect();
            let Some((_, outline)) = widest_route(&circles, &required, &keep, smallest) else {
                continue;
            };
            // The spread is judged by the room of all its labels, each
            // counted up to what a short word needs, so making a cramped
            // label readable counts more than widening a roomy one.
            let grid = CurveGrid::new(count, &others, &circles, &outline, SCORE_STEP).grid;
            let rooms: Vec<f64> = labelled
                .iter()
                .map(|&zone| grid.label_point(zone).1)
                .collect();
            // First the labels that stay readable, then the total room.
            let readable = rooms.iter().filter(|&&room| room >= MIN_ROOM).count();
            let total: f64 = rooms.iter().map(|room| room.min(ROOM_CAP)).sum();
            let room = (readable, total);
            let better =
                |best: &(usize, f64)| room.0 > best.0 || room.0 == best.0 && room.1 > best.1;
            if best
                .as_ref()
                .is_none_or(|(best_room, _, _)| better(best_room))
            {
                best = Some((room, circles, outline));
            }
        }
        let Some((_, circles, outline)) = best else {
            continue;
        };
        return Ok(curve_unit(
            component, overlaps, members, graph, chosen, &others, &circles, outline,
        ));
    }
    Err(members)
}

/// Route the widest tube that does not need a long detour. Returns the
/// index into [`TUBE_FACTORS`] (`0` is the widest) and the outline.
fn widest_route(
    circles: &[super::curve::Circle],
    required: &[u32],
    keep: &[u32],
    smallest: f64,
) -> Option<(usize, Vec<[f64; 2]>)> {
    // A wider tube leaves more room for labels, but may only fit on a long
    // detour; take the widest whose path is not much longer than the
    // shortest one.
    let routes: Vec<(usize, Vec<[f64; 2]>, f64)> = TUBE_FACTORS
        .iter()
        .enumerate()
        .filter_map(|(index, factor)| {
            super::curve::route(
                circles,
                required,
                keep,
                (TUBE * smallest * factor).max(MIN_TUBE),
            )
            .map(|(outline, length)| (index, outline, length))
        })
        .collect();
    let shortest = routes
        .iter()
        .map(|(_, _, length)| *length)
        .fold(f64::INFINITY, f64::min);
    routes
        .into_iter()
        .find(|(_, _, length)| *length <= shortest * DETOUR)
        .map(|(index, outline, _)| (index, outline))
}

/// The regions of a curve and its circles on a one-pixel grid, with the
/// box around the drawing and the box around the curve.
struct CurveGrid {
    grid: ZoneGrid,
    low: [f64; 2],
    high: [f64; 2],
    curve_low: [f64; 2],
    curve_high: [f64; 2],
}

impl CurveGrid {
    /// `others[bit]` is the member-local index of circle `bit`; the one
    /// member that is not in `others` is the curve.
    fn new(
        count: usize,
        others: &[usize],
        circles: &[super::curve::Circle],
        outline: &[[f64; 2]],
        step: f64,
    ) -> Self {
        let curve_low = outline.iter().fold([f64::INFINITY; 2], |low, p| {
            [low[0].min(p[0]), low[1].min(p[1])]
        });
        let curve_high = outline.iter().fold([f64::NEG_INFINITY; 2], |high, p| {
            [high[0].max(p[0]), high[1].max(p[1])]
        });
        let mut low = curve_low;
        let mut high = curve_high;
        for circle in circles {
            low[0] = low[0].min(circle.center[0] - circle.radius);
            low[1] = low[1].min(circle.center[1] - circle.radius);
            high[0] = high[0].max(circle.center[0] + circle.radius);
            high[1] = high[1].max(circle.center[1] + circle.radius);
        }
        let circle_of = |local: usize| others.iter().position(|&other| other == local);
        let in_curve = |point: [f64; 2]| {
            point[0] >= curve_low[0]
                && point[0] <= curve_high[0]
                && point[1] >= curve_low[1]
                && point[1] <= curve_high[1]
                && super::curve::contains(outline, point)
        };
        // Which members hold a point, in member-local bits.
        let mask = |point: [f64; 2]| {
            let circles = super::curve::mask_of(circles, point);
            let mut out = 0;
            for local in 0..count {
                let held = match circle_of(local) {
                    Some(bit) => circles & 1 << bit != 0,
                    None => in_curve(point),
                };
                if held {
                    out |= 1 << local;
                }
            }
            out
        };
        CurveGrid {
            grid: ZoneGrid::sample(low, high, step, mask),
            low,
            high,
            curve_low,
            curve_high,
        }
    }
}

/// Assemble the unit of a routed curve and its circles: positions relative
/// to the unit center, and the labels on the widest line of their regions.
#[allow(clippy::too_many_arguments)]
fn curve_unit<'a>(
    component: &[usize],
    overlaps: &'a [Overlap],
    members: Vec<(usize, Measured<'a>)>,
    graph: &Graph<'_>,
    chosen: usize,
    others: &[usize],
    circles: &[super::curve::Circle],
    outline: Vec<[f64; 2]>,
) -> MeasuredUnit<'a> {
    let count = members.len();
    let circle_of = |local: usize| others.iter().position(|&other| other == local);
    let CurveGrid {
        grid,
        low,
        high,
        curve_low,
        curve_high,
    } = CurveGrid::new(count, others, circles, &outline, 1.0);
    let origin = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];

    let mut regions = Vec::new();
    for &group in component {
        let local_members: Vec<usize> = overlaps[group]
            .members
            .iter()
            .map(|member| graph.local_of[member])
            .collect();
        let zone = local_members
            .iter()
            .fold(0, |zone, local| zone | 1 << local);
        let (point, room) = grid.label_point(zone);
        let mut region = measure(&overlaps[group].region);
        let limit = room.max(0.01) * PAIR_REGION;
        if region.radius > limit {
            let factor = limit / region.radius;
            scale_measured(&mut region, factor);
        }
        region.region = true;
        regions.push(RegionPlaced {
            parent: local_members[0],
            members: local_members,
            placed: Placed {
                dx: point[0] - origin[0],
                dy: point[1] - origin[1],
                node: region,
            },
        });
    }

    let labels = members
        .iter()
        .enumerate()
        .map(|(local, (_, node))| {
            if !node.units.is_empty() {
                return None;
            }
            let (point, room) = grid.label_point(1 << local);
            Some(([point[0] - origin[0], point[1] - origin[1]], room))
        })
        .collect();
    let placed: Vec<Placed<'a>> = members
        .into_iter()
        .enumerate()
        .map(|(local, (_, mut node))| {
            if let Some(bit) = circle_of(local) {
                let center = circles[bit].center;
                return Placed {
                    dx: center[0] - origin[0],
                    dy: center[1] - origin[1],
                    node,
                };
            }
            debug_assert_eq!(local, chosen);
            let center = [
                (curve_low[0] + curve_high[0]) / 2.0,
                (curve_low[1] + curve_high[1]) / 2.0,
            ];
            node.shape = Shape::Curve;
            node.outline = outline
                .iter()
                .map(|point| [point[0] - center[0], point[1] - center[1]])
                .collect();
            node.half_w = (curve_high[0] - curve_low[0]) / 2.0;
            node.half_h = (curve_high[1] - curve_low[1]) / 2.0;
            node.radius = node
                .outline
                .iter()
                .map(|point| point[0].hypot(point[1]))
                .fold(0.0, f64::max);
            Placed {
                dx: center[0] - origin[0],
                dy: center[1] - origin[1],
                node,
            }
        })
        .collect();
    MeasuredUnit {
        extent: members_radius(&placed),
        half_w: (high[0] - low[0]) / 2.0,
        half_h: (high[1] - low[1]) / 2.0,
        members: placed,
        regions,
        labels,
    }
}

fn sorted_triple(a: usize, b: usize, c: usize) -> [usize; 3] {
    let mut triple = [a, b, c];
    triple.sort_unstable();
    triple
}

/// How many starting arrangements the solver tries before it gives up.
const SOLVER_ATTEMPTS: usize = 8;
/// Relaxation steps per attempt.
const SOLVER_STEPS: usize = 1_500;
/// The clear margin, in pixels, that the solver wants between the boundary
/// cases it must avoid (touching, containment, an accidental shared region).
const SOLVER_MARGIN: f64 = 3.0;

/// How well a layout fits its labels: how many are readable, then their
/// total room.
type LabelRoom = (usize, f64);

/// The least share of the smaller radius two overlapping circles keep in
/// common when a curve pushes the circles apart.
const KEEP_OVERLAP: f64 = 0.45;

/// How far apart the solver keeps circles. A curve passes between them,
/// so the layout of a curve's circles asks for more room.
struct Spread<'s> {
    /// The smallest gap between two circles that do not overlap.
    gap: f64,
    /// The overlapping pairs whose shared region a curve enters; they
    /// overlap as deeply as the pairs of a three-set region.
    deep: Option<&'s [Vec<bool>]>,
    /// Whether overlaps keep [`KEEP_OVERLAP`] of the smaller radius.
    firm: bool,
}

impl Default for Spread<'_> {
    fn default() -> Self {
        Spread {
            gap: ROOT_GAP,
            deep: None,
            firm: false,
        }
    }
}

/// Find circle centers that satisfy the declared intersection graph.
///
/// Every pair has a range of acceptable distances: a declared pair must
/// overlap without one circle containing the other, and any other pair must
/// stay a gap apart. Inside its range a pair is only pulled gently toward a
/// preferred distance, so several constraints on one set can all be met.
/// Three mutually overlapping sets share a region only when the source
/// declares it, so such a triangle prefers a long or a short distance.
///
/// The starting arrangements are fixed rotations and mirror images of a
/// ring; the first one whose result satisfies every constraint wins.
fn solve_component(
    radii: &[f64],
    intersects: &[Vec<bool>],
    triples: &[[usize; 3]],
    spread: &Spread<'_>,
) -> Vec<[f64; 2]> {
    let count = radii.len();
    let mut first_result = None;
    for attempt in 0..SOLVER_ATTEMPTS {
        let positions = relax(radii, intersects, triples, attempt, spread);
        if component_ok(&positions, radii, intersects, triples) {
            return positions;
        }
        first_result.get_or_insert(positions);
    }
    first_result.unwrap_or_else(|| vec![[0.0, 0.0]; count])
}

/// The acceptable distance range of a pair and the distance it prefers.
fn pair_range(
    radii: &[f64],
    intersects: &[Vec<bool>],
    triples: &[[usize; 3]],
    first: usize,
    second: usize,
    spread: &Spread<'_>,
) -> (f64, f64, f64) {
    let (a, b) = (radii[first], radii[second]);
    let small = a.min(b);
    if !intersects[first][second] {
        let low = a + b + spread.gap;
        return (low, f64::INFINITY, low);
    }
    let low = (a - b).abs() + (0.2 * small).max(SOLVER_MARGIN);
    // When a curve spreads the circles apart, an overlap keeps a firm
    // depth so its region stays large enough for a label.
    let least = if spread.firm { KEEP_OVERLAP } else { 0.2 };
    let high = a + b - (least * small).max(SOLVER_MARGIN);
    let mut in_declared = false;
    let mut in_undeclared = false;
    let shared = intersects[first]
        .iter()
        .zip(&intersects[second])
        .enumerate()
        .filter(|&(third, (&a, &b))| a && b && third != first && third != second);
    for (third, _) in shared {
        if triples.contains(&sorted_triple(first, second, third)) {
            in_declared = true;
        } else {
            in_undeclared = true;
        }
    }
    let deep = spread.deep.is_some_and(|deep| deep[first][second]);
    let preferred = if in_declared || deep && !in_undeclared {
        // Close together, as in a three-set venn diagram, so the middle
        // region and the three lenses around it all have room for a label.
        a + b - TRIPLE_OVERLAP * small
    } else if in_undeclared {
        // Far apart, so the three lenses do not meet in the middle.
        a + b - 0.2 * small
    } else {
        a + b - PAIR_OVERLAP * small
    };
    (low, high.max(low), preferred.clamp(low, high.max(low)))
}

fn relax(
    radii: &[f64],
    intersects: &[Vec<bool>],
    triples: &[[usize; 3]],
    attempt: usize,
    spread: &Spread<'_>,
) -> Vec<[f64; 2]> {
    let count = radii.len();
    let scale = radii.iter().copied().fold(0.0, f64::max).max(1.0) * 2.15;
    let rotation = attempt / 2;
    let mirror = attempt % 2 == 1;
    let mut positions: Vec<[f64; 2]> = (0..count)
        .map(|index| {
            let slot = (index + rotation) % count;
            let slot = if mirror { (count - slot) % count } else { slot };
            let angle = TAU * slot as f64 / count as f64 + 0.3 * attempt as f64;
            [scale * angle.cos(), scale * angle.sin()]
        })
        .collect();

    let ranges: Vec<Vec<(f64, f64, f64)>> = (0..count)
        .map(|first| {
            (0..count)
                .map(|second| pair_range(radii, intersects, triples, first, second, spread))
                .collect()
        })
        .collect();

    for _ in 0..SOLVER_STEPS {
        let mut moves = vec![[0.0, 0.0]; count];
        for first in 0..count {
            for second in first + 1..count {
                let dx = positions[first][0] - positions[second][0];
                let dy = positions[first][1] - positions[second][1];
                let distance = (dx * dx + dy * dy).sqrt().max(0.001);
                let (low, high, preferred) = ranges[first][second];
                // A violated range is corrected firmly, a met one only
                // nudged toward the preferred distance.
                let error = if distance < low {
                    0.25 * (distance - low)
                } else if distance > high {
                    0.25 * (distance - high)
                } else if high.is_finite() {
                    0.02 * (distance - preferred)
                } else {
                    0.0
                };
                if error == 0.0 {
                    continue;
                }
                // The larger set moves less.
                let total = radii[first] + radii[second];
                let first_share = radii[second] / total;
                let second_share = radii[first] / total;
                let (ux, uy) = (dx / distance, dy / distance);
                moves[first][0] -= error * ux * first_share;
                moves[first][1] -= error * uy * first_share;
                moves[second][0] += error * ux * second_share;
                moves[second][1] += error * uy * second_share;
            }
        }
        for (position, step) in positions.iter_mut().zip(moves) {
            position[0] += step[0];
            position[1] += step[1];
        }
    }
    positions
}

/// Whether a solved component meets every constraint with a clear margin.
fn component_ok(
    positions: &[[f64; 2]],
    radii: &[f64],
    intersects: &[Vec<bool>],
    triples: &[[usize; 3]],
) -> bool {
    let count = radii.len();
    for first in 0..count {
        for second in first + 1..count {
            let distance = point_distance(positions[first], positions[second]);
            let (a, b) = (radii[first], radii[second]);
            if intersects[first][second] {
                if distance >= a + b - SOLVER_MARGIN || distance <= (a - b).abs() + SOLVER_MARGIN {
                    return false;
                }
            } else if distance <= a + b + SOLVER_MARGIN {
                return false;
            }
        }
    }
    for first in 0..count {
        for second in first + 1..count {
            for third in second + 1..count {
                if !(intersects[first][second]
                    && intersects[first][third]
                    && intersects[second][third])
                {
                    continue;
                }
                let circles = [
                    (positions[first], radii[first]),
                    (positions[second], radii[second]),
                    (positions[third], radii[third]),
                ];
                let depth = triple_depth(&circles);
                let declared = triples.contains(&[first, second, third]);
                if declared && depth < SOLVER_MARGIN || !declared && depth > -SOLVER_MARGIN {
                    return false;
                }
            }
        }
    }
    true
}

fn point_distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// How far three pairwise overlapping circles reach into each other.
///
/// The shared region of three such circles, if there is one, has corners
/// where two of the outlines cross. The result is the largest depth of
/// such a crossing inside the third circle: positive when the three share
/// a region, negative (the distance to the nearest miss) when they do not.
pub fn triple_depth(circles: &[([f64; 2], f64); 3]) -> f64 {
    let mut best = f64::NEG_INFINITY;
    for (a, b, c) in [(0, 1, 2), (0, 2, 1), (1, 2, 0)] {
        for point in crossings(circles[a], circles[b]) {
            let (center, radius) = circles[c];
            best = best.max(radius - point_distance(point, center));
        }
    }
    best
}

/// The points where two circle outlines cross (none, or two).
fn crossings(first: ([f64; 2], f64), second: ([f64; 2], f64)) -> Vec<[f64; 2]> {
    let ((p, r0), (q, r1)) = (first, second);
    let d = point_distance(p, q);
    if d <= f64::EPSILON || d >= r0 + r1 || d <= (r0 - r1).abs() {
        return Vec::new();
    }
    let along = (d * d + r0 * r0 - r1 * r1) / (2.0 * d);
    let across = (r0 * r0 - along * along).max(0.0).sqrt();
    let (ux, uy) = ((q[0] - p[0]) / d, (q[1] - p[1]) / d);
    let base = [p[0] + along * ux, p[1] + along * uy];
    vec![
        [base[0] - across * uy, base[1] + across * ux],
        [base[0] + across * uy, base[1] - across * ux],
    ]
}

/// Find a point in the area shared by `members` and by no other set of the
/// component, and the radius available around it.
///
/// The point starts at the centroid of the members and climbs toward the
/// largest clearance: inside every member and outside every other circle.
/// A soft minimum gives a stable direction while several circles have
/// similar clearances, then sharpens toward the limiting one.
fn common_point(positions: &[[f64; 2]], radii: &[f64], members: &[usize]) -> ([f64; 2], f64) {
    let mut point = [0.0, 0.0];
    for &member in members {
        point[0] += positions[member][0] / members.len() as f64;
        point[1] += positions[member][1] / members.len() as f64;
    }
    // A positive clearance means the point is on the right side of the
    // outline of circle `index`, by that many pixels.
    let clearance_of = |point: [f64; 2], index: usize| {
        let distance = point_distance(point, positions[index]);
        if members.contains(&index) {
            radii[index] - distance
        } else {
            distance - radii[index]
        }
    };

    for step in 0..2_000 {
        let temperature = 10.0 * 0.995_f64.powi(step);
        let clearances: Vec<f64> = (0..positions.len())
            .map(|index| clearance_of(point, index))
            .collect();
        let minimum = clearances.iter().copied().fold(f64::INFINITY, f64::min);
        let mut direction = [0.0, 0.0];
        let mut weight_sum = 0.0;
        for (index, &clearance) in clearances.iter().enumerate() {
            let weight = ((minimum - clearance) / temperature).exp();
            weight_sum += weight;
            let dx = point[0] - positions[index][0];
            let dy = point[1] - positions[index][1];
            let distance = (dx * dx + dy * dy).sqrt().max(0.001);
            // Toward a member's center, away from any other one.
            let sign = if members.contains(&index) { -1.0 } else { 1.0 };
            direction[0] += sign * dx / distance * weight;
            direction[1] += sign * dy / distance * weight;
        }
        let weight_sum = f64::max(weight_sum, 0.001);
        point[0] += direction[0] / weight_sum * 0.08;
        point[1] += direction[1] / weight_sum * 0.08;
    }

    let clearance = (0..positions.len())
        .map(|index| clearance_of(point, index))
        .fold(f64::INFINITY, f64::min);
    (point, clearance)
}

/// Scale a measured subtree so an intersection set fits its lens.
fn scale_measured(node: &mut Measured<'_>, factor: f64) {
    node.radius *= factor;
    for point in &mut node.outline {
        point[0] *= factor;
        point[1] *= factor;
    }
    node.half_w *= factor;
    node.half_h *= factor;
    for unit in &mut node.units {
        unit.dx *= factor;
        unit.dy *= factor;
        scale_unit(&mut unit.unit, factor);
    }
}

fn scale_unit(unit: &mut MeasuredUnit<'_>, factor: f64) {
    unit.extent *= factor;
    for (point, room) in unit.labels.iter_mut().flatten() {
        point[0] *= factor;
        point[1] *= factor;
        *room *= factor;
    }
    unit.half_w *= factor;
    unit.half_h *= factor;
    for member in &mut unit.members {
        member.dx *= factor;
        member.dy *= factor;
        scale_measured(&mut member.node, factor);
    }
    for region in &mut unit.regions {
        region.placed.dx *= factor;
        region.placed.dy *= factor;
        scale_measured(&mut region.placed.node, factor);
    }
}

/// Compute a set's own radius and the positions of its child units.
fn measure(set: &Set) -> Measured<'_> {
    let requested = BASE_RADIUS * set.size / 100.0;
    if set.shape != Shape::Circle {
        return measure_box(set, requested);
    }
    if set.children.is_empty() {
        return Measured {
            set,
            shape: set.shape,
            angle: 0.0,
            outline: Vec::new(),
            radius: requested,
            half_w: requested,
            half_h: requested,
            units: Vec::new(),
            region: false,
        };
    }

    let units = units(&set.children, &set.overlaps);
    let placed = place_units(units);
    let fit = placed
        .iter()
        .map(|child| (child.dx * child.dx + child.dy * child.dy).sqrt() + child.unit.extent)
        .fold(0.0, f64::max)
        + NEST_PADDING;
    let radius = requested.max(fit);
    Measured {
        set,
        shape: set.shape,
        angle: 0.0,
        outline: Vec::new(),
        radius,
        half_w: radius,
        half_h: radius,
        units: placed,
        region: false,
    }
}

/// Measure a rect or ellipse set: its children sit in a grid below the
/// label, and the shape grows until the grid fits.
fn measure_box(set: &Set, requested: f64) -> Measured<'_> {
    let height = if set.shape == Shape::Rect {
        RECT_HEIGHT
    } else {
        ELLIPSE_HEIGHT
    };
    let mut half_w = requested;
    let mut half_h = requested * height;
    let mut placed = Vec::new();
    if !set.children.is_empty() {
        let units = units(&set.children, &set.overlaps);
        let (grid, content_w, content_h) = grid_units(units, set.attr("arrange"));
        // The box that holds the children with padding and the label band.
        let mut box_w = content_w + NEST_PADDING;
        let mut box_h = content_h + NEST_PADDING + LABEL_BAND / 2.0;
        if set.shape == Shape::Ellipse {
            // An ellipse through the corners of a box: scale both axes by
            // the square root of two.
            box_w *= std::f64::consts::SQRT_2;
            box_h *= std::f64::consts::SQRT_2;
        }
        half_w = half_w.max(box_w);
        half_h = half_h.max(box_h);
        placed = grid
            .into_iter()
            .map(|mut unit| {
                unit.dy += LABEL_BAND / 2.0;
                unit
            })
            .collect();
    }
    let radius = if set.shape == Shape::Rect {
        half_w.hypot(half_h)
    } else {
        half_w.max(half_h)
    };
    Measured {
        set,
        shape: set.shape,
        angle: 0.0,
        outline: Vec::new(),
        radius,
        half_w,
        half_h,
        units: placed,
        region: false,
    }
}

/// Put child units in a grid centered on the parent. Returns the placed
/// units and half the width and height of the grid.
fn grid_units<'a>(
    units: Vec<MeasuredUnit<'a>>,
    arrange: Option<&str>,
) -> (Vec<PlacedUnit<'a>>, f64, f64) {
    let n = units.len();
    let columns = match arrange.map(str::trim) {
        Some("row") => n,
        Some("column") => 1,
        _ => (1..=n).find(|columns| columns * columns >= n).unwrap_or(1),
    }
    .max(1);
    let rows = n.div_ceil(columns);
    let mut widths = vec![0.0_f64; columns];
    let mut heights = vec![0.0_f64; rows];
    for (index, unit) in units.iter().enumerate() {
        let (row, column) = (index / columns, index % columns);
        widths[column] = widths[column].max(2.0 * unit.half_w);
        heights[row] = heights[row].max(2.0 * unit.half_h);
    }
    let total_w = widths.iter().sum::<f64>() + NEST_GAP * (columns - 1) as f64;
    let total_h = heights.iter().sum::<f64>() + NEST_GAP * (rows - 1) as f64;
    let column_x: Vec<f64> = (0..columns)
        .map(|column| {
            -total_w / 2.0
                + widths[..column].iter().sum::<f64>()
                + NEST_GAP * column as f64
                + widths[column] / 2.0
        })
        .collect();
    let row_y: Vec<f64> = (0..rows)
        .map(|row| {
            -total_h / 2.0
                + heights[..row].iter().sum::<f64>()
                + NEST_GAP * row as f64
                + heights[row] / 2.0
        })
        .collect();
    let placed = units
        .into_iter()
        .enumerate()
        .map(|(index, unit)| PlacedUnit {
            dx: column_x[index % columns],
            dy: row_y[index / columns],
            unit,
        })
        .collect();
    (placed, total_w / 2.0, total_h / 2.0)
}

/// Put child units on a ring inside their parent.
fn place_units<'a>(units: Vec<MeasuredUnit<'a>>) -> Vec<PlacedUnit<'a>> {
    let n = units.len();
    if n == 1 {
        // One child is offset a little so the parent's label stays readable
        // at the top and the shared part is visible below it.
        return units
            .into_iter()
            .map(|unit| {
                let dy = unit.extent * 0.25;
                PlacedUnit { dx: 0.0, dy, unit }
            })
            .collect();
    }

    // Keep a gap at the top by starting half a step before the vertical.
    // Adjacent units are the closest pair, so their chord decides the ring:
    // 2 * ring * sin(pi / n).
    let chord = (PI / n as f64).sin();
    let ring = units
        .iter()
        .zip(units.iter().cycle().skip(1))
        .take(n)
        .map(|(a, b)| (a.extent + b.extent + NEST_GAP) / (2.0 * chord))
        .fold(0.0, f64::max);
    // The first unit is to the left of the gap, so the sets read clockwise
    // from the top left, in source order.
    let start = -PI / 2.0 - PI / n as f64;
    let mut placed: Vec<PlacedUnit<'a>> = units
        .into_iter()
        .enumerate()
        .map(|(index, unit)| {
            let angle = start + TAU * index as f64 / n as f64;
            PlacedUnit {
                dx: ring * angle.cos(),
                dy: ring * angle.sin(),
                unit,
            }
        })
        .collect();

    // Units of different sizes leave the ring lopsided. Center them
    // horizontally so the parent does not grow around empty space; the
    // vertical position stays, which keeps the gap for the label.
    let left = placed
        .iter()
        .map(|unit| unit.dx - unit.unit.extent)
        .fold(f64::INFINITY, f64::min);
    let right = placed
        .iter()
        .map(|unit| unit.dx + unit.unit.extent)
        .fold(f64::NEG_INFINITY, f64::max);
    let shift = (left + right) / 2.0;
    for unit in &mut placed {
        unit.dx -= shift;
    }
    placed
}

/// Flatten a unit's members into absolute positions.
#[allow(clippy::too_many_arguments)]
fn emit_unit(
    unit: &MeasuredUnit<'_>,
    depth: usize,
    parent: Option<usize>,
    cx: f64,
    cy: f64,
    shift_x: f64,
    shift_y: f64,
    out: &mut Vec<SetLayout>,
) {
    // A member is followed by its own nested sets, so remember where each
    // one starts.
    let mut member_at = Vec::with_capacity(unit.members.len());
    for member in &unit.members {
        member_at.push(out.len());
        emit(
            &member.node,
            depth,
            parent,
            cx + member.dx,
            cy + member.dy,
            shift_x,
            shift_y,
            out,
        );
    }
    for (&at, label) in member_at.iter().zip(&unit.labels) {
        if let Some((point, room)) = label {
            out[at].label_at = Some((
                (cx + point[0] + shift_x).round() as i32,
                (cy + point[1] + shift_y).round() as i32,
            ));
            out[at].label_room = radius(*room);
        }
    }
    for region in &unit.regions {
        let at = out.len();
        emit(
            &region.placed.node,
            depth + 1,
            Some(member_at[region.parent]),
            cx + region.placed.dx,
            cy + region.placed.dy,
            shift_x,
            shift_y,
            out,
        );
        out[at].members = region
            .members
            .iter()
            .map(|&local| member_at[local])
            .collect();
    }
}

/// Flatten a measured set into absolute positions, parents first.
#[allow(clippy::too_many_arguments)]
fn emit(
    node: &Measured<'_>,
    depth: usize,
    parent: Option<usize>,
    cx: f64,
    cy: f64,
    shift_x: f64,
    shift_y: f64,
    out: &mut Vec<SetLayout>,
) {
    let index = out.len();
    out.push(SetLayout {
        label: node.set.label.clone(),
        size: node.set.size,
        attrs: node.set.attrs.clone(),
        depth,
        parent,
        has_children: !node.units.is_empty(),
        shape: node.shape,
        region: node.region,
        members: Vec::new(),
        label_at: None,
        label_room: 0,
        cx: (cx + shift_x).round() as i32,
        cy: (cy + shift_y).round() as i32,
        radius: if node.shape == Shape::Circle {
            radius(node.radius)
        } else {
            radius(node.half_w.max(node.half_h))
        },
        half_width: radius(node.half_w),
        half_height: radius(node.half_h),
        angle: node.angle.round() as i32,
        path: node
            .outline
            .iter()
            .map(|point| {
                [
                    (cx + point[0] + shift_x).round() as i32,
                    (cy + point[1] + shift_y).round() as i32,
                ]
            })
            .collect(),
        line: node.set.line,
    });
    for child in &node.units {
        emit_unit(
            &child.unit,
            depth + 1,
            Some(index),
            cx + child.dx,
            cy + child.dy,
            shift_x,
            shift_y,
            out,
        );
    }
}

fn radius(value: f64) -> i32 {
    value.round().max(1.0) as i32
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

    fn distance(a: &SetLayout, b: &SetLayout) -> f64 {
        let dx = (a.cx - b.cx) as f64;
        let dy = (a.cy - b.cy) as f64;
        (dx * dx + dy * dy).sqrt()
    }

    fn overlaps(a: &SetLayout, b: &SetLayout) -> bool {
        let d = distance(a, b);
        d < (a.radius + b.radius) as f64 - 1.0
            && d > (a.radius as f64 - b.radius as f64).abs() + 1.0
    }

    fn contains(outer: &SetLayout, inner: &SetLayout) -> bool {
        distance(outer, inner) + inner.radius as f64 <= outer.radius as f64 + 1.0
    }

    #[test]
    fn an_euler_has_one_circle_per_set() {
        let layout = laid_out("euler { A; B; C; }");
        assert_eq!(layout.sets.len(), 3);
        assert!(layout.width > 0 && layout.height > 0);
    }

    #[test]
    fn nested_sets_are_inside_their_parent() {
        let layout = laid_out("euler { Animals { Mammals { Dogs; Cats; } Birds; } }");
        let animals = &layout.sets[0];
        let mammals = &layout.sets[1];
        let birds = &layout.sets[4];
        assert_eq!(animals.depth, 0);
        assert_eq!(mammals.depth, 1);
        assert_eq!(birds.depth, 1);
        assert_eq!(mammals.parent, Some(0));
        assert_eq!(birds.parent, Some(0));
        assert!(contains(animals, mammals), "{animals:?} {mammals:?}");
        assert!(contains(animals, birds), "{animals:?} {birds:?}");
        assert!(contains(mammals, &layout.sets[2]), "{mammals:?}");
    }

    #[test]
    fn sibling_sets_do_not_overlap() {
        let layout = laid_out("euler { Animals { Mammals; Birds; Fish; Insects; } }");
        let children: Vec<_> = layout.sets.iter().filter(|set| set.depth == 1).collect();
        for (index, a) in children.iter().enumerate() {
            for b in &children[index + 1..] {
                assert!(
                    distance(a, b) > (a.radius + b.radius) as f64 - 1.0,
                    "{a:?} {b:?}"
                );
            }
        }
    }

    #[test]
    fn overlapping_siblings_share_a_region_and_stay_inside_the_parent() {
        let layout = laid_out("euler { Root { A: 70%; B: 70%; overlap A, B { Both; } C: 45%; } }");
        let root = &layout.sets[0];
        let a = &layout.sets[1];
        let b = &layout.sets[2];
        let both = &layout.sets[3];
        let c = &layout.sets[4];
        assert_eq!(both.label, "Both");
        assert_eq!(both.parent, Some(1));
        assert!(overlaps(a, b), "{a:?} {b:?}");
        assert!(!overlaps(a, both), "{a:?} {both:?}");
        assert!(!overlaps(b, both), "{b:?} {both:?}");
        assert!(!overlaps(a, c), "{a:?} {c:?}");
        assert!(!overlaps(b, c), "{b:?} {c:?}");
        assert!(contains(root, a), "{root:?} {a:?}");
        assert!(contains(root, b), "{root:?} {b:?}");
        assert!(contains(root, both), "{root:?} {both:?}");
        assert!(contains(root, c), "{root:?} {c:?}");
        assert!(contains(a, both), "{a:?} {both:?}");
        assert!(contains(b, both), "{b:?} {both:?}");
    }

    #[test]
    fn outermost_sets_can_overlap_too() {
        let layout = laid_out("euler { A: 70%; B: 70%; overlap A, B { Both; } C: 45%; }");
        let a = &layout.sets[0];
        let b = &layout.sets[1];
        let both = &layout.sets[2];
        let c = &layout.sets[3];
        assert!(overlaps(a, b), "{a:?} {b:?}");
        assert!(!overlaps(a, both), "{a:?} {both:?}");
        assert!(!overlaps(b, both), "{b:?} {both:?}");
        assert!(!overlaps(a, c), "{a:?} {c:?}");
        assert!(!overlaps(b, c), "{b:?} {c:?}");
        assert!(contains(a, both), "{a:?} {both:?}");
        assert!(contains(b, both), "{b:?} {both:?}");
    }

    #[test]
    fn outermost_sets_do_not_overlap() {
        let layout = laid_out("euler { Cloud: 100%; On-prem: 80%; Edge: 50%; }");
        for (index, a) in layout.sets.iter().enumerate() {
            for b in &layout.sets[index + 1..] {
                assert!(
                    distance(a, b) > (a.radius + b.radius) as f64 - 1.0,
                    "{a:?} {b:?}"
                );
            }
        }
    }

    fn checked(source: &str) -> Layout {
        let ast = parse(source).unwrap();
        let document = model::build(&ast).unwrap();
        let layout = layout(&document.diagrams[0]);
        validate(&document.diagrams[0], &layout).unwrap_or_else(|err| panic!("{err}: {layout:?}"));
        layout
    }

    fn named<'a>(layout: &'a Layout, label: &str) -> &'a SetLayout {
        layout.sets.iter().find(|set| set.label == label).unwrap()
    }

    #[test]
    fn one_set_can_overlap_four_others_that_stay_apart() {
        let layout = checked(
            "euler { A; B; C; D; E; overlap A,B {x;} overlap A,C {x;} overlap A,D {x;} overlap A,E {x;} }",
        );
        let a = named(&layout, "A");
        for other in ["B", "C", "D", "E"] {
            assert!(overlaps(a, named(&layout, other)), "{other}: {layout:?}");
        }
    }

    #[test]
    fn three_pairwise_overlaps_do_not_add_a_shared_middle() {
        let layout = checked(
            "euler { A; B; C; overlap A, B { AB; } overlap B, C { BC; } overlap A, C { AC; } }",
        );
        let circle = |label: &str| {
            let set = named(&layout, label);
            ([set.cx as f64, set.cy as f64], set.radius as f64)
        };
        assert!(triple_depth(&[circle("A"), circle("B"), circle("C")]) < 0.0);
        // Each label is outside the third circle.
        let ab = named(&layout, "AB");
        assert!(distance(ab, named(&layout, "C")) > named(&layout, "C").radius as f64);
    }

    #[test]
    fn four_sets_that_share_a_region_become_rotated_ellipses() {
        let layout = checked(
            "euler { A; B; C; D; E; \
             overlap A, B {x;} overlap A, C {x;} overlap A, D {x;} overlap B, C {x;} \
             overlap B, D {x;} overlap C, D {x;} overlap A, B, C {x;} overlap A, B, D {x;} \
             overlap A, C, D {x;} overlap B, C, D {x;} overlap A, B, C, D { All; } }",
        );
        for label in ["A", "B", "C", "D"] {
            let set = named(&layout, label);
            assert_eq!(set.shape, Shape::Ellipse, "{set:?}");
            assert_ne!(set.angle, 0, "{set:?}");
        }
        // A set outside the overlap keeps its circle.
        assert_eq!(named(&layout, "E").shape, Shape::Circle);
        assert_eq!(named(&layout, "E").angle, 0);
        let all = named(&layout, "All");
        assert_eq!(all.members.len(), 4);
    }

    #[test]
    fn a_zone_label_sits_on_the_widest_line_of_its_region() {
        let ellipse = Ellipse {
            center: [0.0, 0.0],
            half_w: 100.0,
            half_h: 40.0,
            angle: 0.0,
        };
        let grid = ZoneGrid::new(&[ellipse], (100.0, 40.0));
        let (point, half) = grid.label_point(1);
        // The widest line of an upright ellipse is through its center.
        assert!(point[0].abs() <= 1.0 && point[1].abs() <= 1.0, "{point:?}");
        assert!(half > 90.0 && half <= 100.0, "{half}");
    }

    #[test]
    fn a_wheel_draws_its_hub_as_a_curve_and_the_rim_as_circles() {
        // A touches a ring of four sets but none of the regions they share.
        let layout = checked(
            "euler { A; B; C; D; E; overlap A,B {x;} overlap A,C {x;} overlap A,D {x;} \
             overlap A,E {x;} overlap B,C {x;} overlap C,D {x;} overlap D,E {x;} overlap E,B {x;} }",
        );
        assert_eq!(named(&layout, "A").shape, Shape::Curve, "{layout:?}");
        for label in ["B", "C", "D", "E"] {
            assert_eq!(named(&layout, label).shape, Shape::Circle, "{layout:?}");
        }
        // The circles are spread so every region, the ring's included, has
        // room for a short label.
        for region in layout.sets.iter().filter(|set| set.region) {
            assert!(region.radius >= 8, "{region:?}");
        }
    }

    #[test]
    fn four_sets_that_overlap_only_in_pairs_get_one_curve() {
        let layout = checked(
            "euler { A; B; C; D; overlap A,B {x;} overlap A,C {x;} overlap A,D {x;} \
             overlap B,C {x;} overlap B,D {x;} overlap C,D {x;} }",
        );
        let curves = layout
            .sets
            .iter()
            .filter(|set| set.shape == Shape::Curve)
            .count();
        assert_eq!(curves, 1, "{layout:?}");
    }

    #[test]
    fn sets_that_circles_can_draw_stay_circles() {
        let layout = checked(
            "euler { A; B; C; overlap A, B { AB; } overlap B, C { BC; } overlap A, C { AC; } }",
        );
        assert!(layout.sets.iter().all(|set| set.shape == Shape::Circle));
    }

    #[test]
    fn zone_validation_detects_a_missing_region() {
        let source = "euler { A; B; C; D; \
             overlap A, B {x;} overlap A, C {x;} overlap A, D {x;} overlap B, C {x;} \
             overlap B, D {x;} overlap C, D {x;} overlap A, B, C {x;} overlap A, B, D {x;} \
             overlap A, C, D {x;} overlap B, C, D {x;} overlap A, B, C, D { All; } }";
        let document = model::build(&parse(source).unwrap()).unwrap();
        let mut layout = layout(&document.diagrams[0]);
        layout.sets[0].cx -= 1_000;
        let err = validate(&document.diagrams[0], &layout).unwrap_err();
        assert!(
            err.contains("is missing") || err.contains("not in the area"),
            "{err}"
        );
    }

    #[test]
    fn a_region_belongs_to_its_own_sets_after_nested_ones() {
        let layout =
            checked("euler { A { X; Y; } B; C; overlap A, B { AB; } overlap B, C { BC; } }");
        let bc = named(&layout, "BC");
        let b = layout.sets.iter().position(|set| set.label == "B").unwrap();
        let c = layout.sets.iter().position(|set| set.label == "C").unwrap();
        assert_eq!(bc.parent, Some(b), "{layout:?}");
        assert_eq!(bc.members, [b, c], "{layout:?}");
    }

    #[test]
    fn geometry_validation_detects_a_misplaced_label() {
        let ast = parse("euler { A: 70%; B: 70%; overlap A, B { Both; } }").unwrap();
        let document = model::build(&ast).unwrap();
        let mut layout = layout(&document.diagrams[0]);
        layout.sets[2].cx = layout.sets[0].cx;
        let err = validate(&document.diagrams[0], &layout).unwrap_err();
        assert!(err.contains("not in the area it names"), "{err}");
    }

    #[test]
    fn a_parent_grows_to_fit_its_children() {
        let small = laid_out("euler { Parent: 20% { A; B; C; } }");
        let large = laid_out("euler { Parent: 400% { A; B; C; } }");
        assert!(small.sets[0].radius >= small.sets[1].radius);
        assert!(large.sets[0].radius > small.sets[0].radius);
        assert_eq!(small.sets[1].radius, large.sets[1].radius);
    }

    #[test]
    fn children_read_in_source_order_and_are_centered() {
        let layout = laid_out("euler { Root { Big: 200%; Small: 40%; } }");
        let (root, big, small) = (&layout.sets[0], &layout.sets[1], &layout.sets[2]);
        assert!(big.cx < small.cx, "{big:?} {small:?}");
        let left = big.cx - big.radius;
        let right = small.cx + small.radius;
        assert!(((left + right) / 2 - root.cx).abs() <= 1, "{layout:?}");
        // Side by side, the parent is no wider than the pair plus padding.
        let pair = (right - left) as f64 / 2.0;
        assert!(
            root.radius as f64 <= pair + NEST_PADDING + 1.0,
            "{layout:?}"
        );
    }

    #[test]
    fn a_percentage_scales_the_radius() {
        let small = laid_out("euler { A: 50%; B; }");
        let large = laid_out("euler { A: 200%; B; }");
        assert_eq!(small.sets[0].radius * 4, large.sets[0].radius);
        assert_eq!(small.sets[1].radius, large.sets[1].radius);
    }

    #[test]
    fn geometry_validation_detects_a_missing_declared_intersection() {
        let ast = parse("euler { A: 70%; B: 70%; overlap A, B { Both; } }").unwrap();
        let document = model::build(&ast).unwrap();
        let mut layout = layout(&document.diagrams[0]);
        assert!(validate(&document.diagrams[0], &layout).is_ok());
        layout.sets[1].cx += 1_000;
        let err = validate(&document.diagrams[0], &layout).unwrap_err();
        assert!(err.contains("declared intersection"), "{err}");
    }

    #[test]
    fn the_canvas_can_be_grown_by_the_diagram_attributes() {
        let automatic = laid_out("euler { A; B; }");
        let sized = laid_out("euler { width = 900; height = 700; A; B; }");
        assert!(sized.width >= 900);
        assert!(sized.height >= 700);
        assert!(sized.width > automatic.width);
        assert!(sized.height > automatic.height);
    }
}
