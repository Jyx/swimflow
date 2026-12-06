//! Layout: the euler diagram -> pixel geometry.
//!
//! An euler diagram is **nested circles**. A set's children are drawn inside
//! its circle; siblings stay separate unless an `overlap A, B, ... { ... }`
//! statement says they share a region named by the set in its body. The outermost sets sit next to each other. That
//! is the part a venn diagram cannot express: a venn draws every possible
//! intersection, while here the source decides which intersections exist.
//!
//! The layout is deterministic and independent of the font. A parent's size
//! in percent is a minimum: when its children need more room, the parent
//! grows. The canvas is the bounding box of the outermost circles plus a
//! margin, or the requested `width`/`height` when those are larger.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use super::ast::{Attr, attr_value};
use super::model::{Diagram, Disjoint, Overlap, Relationship, Set};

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
/// How much of the free lens radius the intersection set may use.
pub const PAIR_REGION: f64 = 0.85;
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
    /// Whether this set is an overlap label. It has no closed curve of its
    /// own; the shared area between its parents is the intersection.
    pub region: bool,
    /// The center in the final, positive canvas coordinates.
    pub cx: i32,
    pub cy: i32,
    /// The radius in pixels.
    pub radius: i32,
    /// The line the set starts on (for diagnostics).
    pub line: usize,
}

impl SetLayout {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// A measured set, relative to its own center.
struct Measured<'a> {
    set: &'a Set,
    radius: f64,
    units: Vec<PlacedUnit<'a>>,
    region: bool,
}

/// A child unit: one set, or a group that shares a region.
struct MeasuredUnit<'a> {
    /// The distance from the unit center to its farthest edge.
    extent: f64,
    /// The sets of the unit, relative to the unit center.
    members: Vec<Placed<'a>>,
    /// The sets that fill the shared areas of an overlap group.
    regions: Vec<RegionPlaced<'a>>,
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
    placed: Placed<'a>,
}

/// Compute the geometry of an euler diagram.
pub fn layout(diagram: &Diagram) -> Layout {
    let roots = units(&diagram.sets, &diagram.overlaps);

    let count = roots.len();
    let total_width: f64 = roots.iter().map(|root| 2.0 * root.extent).sum::<f64>()
        + ROOT_GAP * count.saturating_sub(1) as f64;
    let max_height = roots
        .iter()
        .map(|root| 2.0 * root.extent)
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
        let cx = x + root.extent;
        emit_unit(root, 0, None, cx, 0.0, shift_x, shift_y, &mut sets);
        x += 2.0 * root.extent + ROOT_GAP;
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

    for first in 0..sets.len() {
        for second in first + 1..sets.len() {
            let a = &layout.sets[scope_layout[first]];
            let b = &layout.sets[scope_layout[second]];
            let dx = (a.cx - b.cx) as f64;
            let dy = (a.cy - b.cy) as f64;
            let distance = (dx * dx + dy * dy).sqrt();
            let sum = (a.radius + b.radius) as f64;
            let difference = (a.radius - b.radius).abs() as f64;
            match super::model::relationship(overlaps, disjoints, first, second) {
                Relationship::Overlap => {
                    if distance >= sum - 1.0 {
                        return Err(format!(
                            "geometry validation failed: declared intersection between {:?} and {:?} is missing",
                            sets[first].label, sets[second].label
                        ));
                    }
                    if distance <= difference + 1.0 {
                        return Err(format!(
                            "geometry validation failed: declared intersection between {:?} and {:?} became containment",
                            sets[first].label, sets[second].label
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
            if distance + child.radius as f64 > parent.radius as f64 + 1.0 {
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
        let unit = if component.len() == 1 && overlaps[component[0]].members.len() == 2 {
            let overlap = &overlaps[component[0]];
            let region = measure(&overlap.region);
            let second = members.pop().expect("the pair has a second member");
            let first = members.pop().expect("the pair has a first member");
            pair_unit(first.1, second.1, region)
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
        members: vec![Placed {
            dx: 0.0,
            dy: 0.0,
            node,
        }],
        regions: Vec::new(),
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
    let shared = PAIR_OVERLAP * first.radius.min(second.radius);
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
            placed: Placed {
                dx: 0.0,
                dy: 0.0,
                node: region,
            },
        }],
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
/// disjoint, and uses the same pair distance for every scope. It is a
/// deterministic relaxation rather than a random force-directed layout.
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
    for &group in component {
        for &first in &overlaps[group].members {
            for &second in &overlaps[group].members {
                intersects[local_of[&first]][local_of[&second]] = true;
            }
        }
    }

    let positions = solve_component(&radii, &intersects);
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
            parent: local_of[&overlaps[group].members[0]],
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
    let extent = members_radius(&placed);
    MeasuredUnit {
        extent,
        members: placed,
        regions,
    }
}

/// Find circle centers that satisfy the declared intersection graph.
fn solve_component(radii: &[f64], intersects: &[Vec<bool>]) -> Vec<[f64; 2]> {
    let count = radii.len();
    let scale = radii.iter().copied().fold(0.0, f64::max).max(1.0) * 2.15;
    let mut positions: Vec<[f64; 2]> = (0..count)
        .map(|index| {
            let angle = TAU * index as f64 / count as f64;
            [scale * angle.cos(), scale * angle.sin()]
        })
        .collect();

    for _ in 0..2_500 {
        let mut forces = vec![[0.0, 0.0]; count];
        for first in 0..count {
            for second in first + 1..count {
                let dx = positions[first][0] - positions[second][0];
                let dy = positions[first][1] - positions[second][1];
                let distance = (dx * dx + dy * dy).sqrt().max(0.001);
                let target = if intersects[first][second] {
                    let difference = (radii[first] - radii[second]).abs() + 1.0;
                    (0.65 * (radii[first] + radii[second])).max(difference)
                } else {
                    radii[first] + radii[second] + ROOT_GAP
                };
                let correction = -0.08 * (distance - target);
                let first_weight = 1.0 / radii[first].max(1.0);
                let second_weight = 1.0 / radii[second].max(1.0);
                forces[first][0] += correction * dx / distance * first_weight;
                forces[first][1] += correction * dy / distance * first_weight;
                forces[second][0] -= correction * dx / distance * second_weight;
                forces[second][1] -= correction * dy / distance * second_weight;
            }
        }
        for (position, force) in positions.iter_mut().zip(forces) {
            position[0] += force[0];
            position[1] += force[1];
        }
    }
    positions
}

/// Find a point in the common area of a group and the radius available there.
fn common_point(positions: &[[f64; 2]], radii: &[f64], members: &[usize]) -> ([f64; 2], f64) {
    let mut point = [0.0, 0.0];
    for &member in members {
        point[0] += positions[member][0] / members.len() as f64;
        point[1] += positions[member][1] / members.len() as f64;
    }

    // Maximize the clearance from the point to the nearest circle boundary.
    // A soft minimum gives a stable direction while several circles have
    // similar clearances, then sharpens toward the limiting member.
    for step in 0..2_000 {
        let temperature = 10.0 * 0.995_f64.powi(step);
        let clearances: Vec<f64> = members
            .iter()
            .map(|&member| {
                let dx = point[0] - positions[member][0];
                let dy = point[1] - positions[member][1];
                radii[member] - (dx * dx + dy * dy).sqrt()
            })
            .collect();
        let maximum = clearances.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let weights: Vec<f64> = clearances
            .iter()
            .map(|&clearance| ((maximum - clearance) / temperature).exp())
            .collect();
        let weight_sum = weights.iter().sum::<f64>().max(0.001);
        let mut direction = [0.0, 0.0];
        for ((&member, _), &weight) in members.iter().zip(&clearances).zip(&weights) {
            let dx = point[0] - positions[member][0];
            let dy = point[1] - positions[member][1];
            let distance = (dx * dx + dy * dy).sqrt().max(0.001);
            let weight = weight / weight_sum;
            direction[0] -= dx / distance * weight;
            direction[1] -= dy / distance * weight;
        }
        point[0] += direction[0] * 0.08;
        point[1] += direction[1] * 0.08;
    }

    let clearance = members
        .iter()
        .map(|&member| {
            let dx = positions[member][0] - point[0];
            let dy = positions[member][1] - point[1];
            radii[member] - (dx * dx + dy * dy).sqrt()
        })
        .fold(f64::INFINITY, f64::min);
    (point, clearance)
}

/// Scale a measured subtree so an intersection set fits its lens.
fn scale_measured(node: &mut Measured<'_>, factor: f64) {
    node.radius *= factor;
    for unit in &mut node.units {
        unit.dx *= factor;
        unit.dy *= factor;
        scale_unit(&mut unit.unit, factor);
    }
}

fn scale_unit(unit: &mut MeasuredUnit<'_>, factor: f64) {
    unit.extent *= factor;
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
    if set.children.is_empty() {
        return Measured {
            set,
            radius: requested,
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
        radius,
        units: placed,
        region: false,
    }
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
    let first = out.len();
    for member in &unit.members {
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
    for region in &unit.regions {
        emit(
            &region.placed.node,
            depth + 1,
            Some(first + region.parent),
            cx + region.placed.dx,
            cy + region.placed.dy,
            shift_x,
            shift_y,
            out,
        );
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
        region: node.region,
        cx: (cx + shift_x).round() as i32,
        cy: (cy + shift_y).round() as i32,
        radius: radius(node.radius),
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
