//! Layout: the euler diagram -> pixel geometry.
//!
//! An euler diagram is **nested circles**. A set's children are drawn inside
//! its circle; siblings stay separate unless an `overlap A, B { ... }`
//! statement says they share a region named by the set in its body. The outermost sets sit next to each other. That
//! is the part a venn diagram cannot express: a venn draws every possible
//! intersection, while here the source decides which intersections exist.
//!
//! The layout is deterministic and independent of the font. A parent's size
//! in percent is a minimum: when its children need more room, the parent
//! grows. The canvas is the bounding box of the outermost circles plus a
//! margin, or the requested `width`/`height` when those are larger.

use std::f64::consts::{PI, TAU};

use super::ast::{Attr, attr_value};
use super::model::{Diagram, Overlap, Set};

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
    /// Whether this set is an overlap region. A region is the lens itself,
    /// so it is labelled but has no circle of its own.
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

/// A child unit: one set, or a pair that shares a region.
struct MeasuredUnit<'a> {
    /// The distance from the unit center to its farthest edge.
    extent: f64,
    /// The sets of the unit, relative to the unit center.
    members: Vec<Placed<'a>>,
    /// The set that fills an overlap pair's lens, if this unit is a pair.
    region: Option<Placed<'a>>,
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

/// Measure the sets of one scope and group overlapping pairs into units.
fn units<'a>(sets: &'a [Set], overlaps: &'a [Overlap]) -> Vec<MeasuredUnit<'a>> {
    let measured: Vec<Measured<'a>> = sets.iter().map(measure).collect();
    let mut partner = vec![None::<usize>; measured.len()];
    let mut region = vec![None::<&'a Set>; measured.len()];
    for overlap in overlaps {
        partner[overlap.a] = Some(overlap.b);
        partner[overlap.b] = Some(overlap.a);
        region[overlap.a] = Some(&overlap.region);
        region[overlap.b] = Some(&overlap.region);
    }

    let mut used = vec![false; measured.len()];
    let mut slots: Vec<Option<Measured<'a>>> = measured.into_iter().map(Some).collect();
    let mut units = Vec::new();
    for index in 0..slots.len() {
        if used[index] {
            continue;
        }
        used[index] = true;
        let first = slots[index].take().expect("the first member is free");
        match partner[index] {
            Some(other) => {
                used[other] = true;
                let second = slots[other].take().expect("the partner is free");
                let region = region[index].expect("the pair has a region");
                units.push(pair_unit(first, second, measure(region)));
            }
            None => units.push(single_unit(first)),
        }
    }
    units
}

fn single_unit<'a>(node: Measured<'a>) -> MeasuredUnit<'a> {
    MeasuredUnit {
        extent: node.radius,
        members: vec![Placed {
            dx: 0.0,
            dy: 0.0,
            node,
        }],
        region: None,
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
    let half = distance / 2.0;

    // The largest circle centered in the lens is bounded by the smaller
    // circle. Shrink the intersection set (and its own children) to fit it.
    let free = (first.radius.min(second.radius) - half).max(1.0);
    let limit = free * PAIR_REGION;
    if region.radius > limit {
        let factor = limit / region.radius;
        scale_measured(&mut region, factor);
    }
    region.region = true;

    let extent = half + first.radius.max(second.radius);
    MeasuredUnit {
        extent,
        members: vec![
            Placed {
                dx: -half,
                dy: 0.0,
                node: first,
            },
            Placed {
                dx: half,
                dy: 0.0,
                node: second,
            },
        ],
        region: Some(Placed {
            dx: 0.0,
            dy: 0.0,
            node: region,
        }),
    }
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
    if let Some(region) = &mut unit.region {
        region.dx *= factor;
        region.dy *= factor;
        scale_measured(&mut region.node, factor);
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
    let start = -PI / 2.0 + PI / n as f64;
    units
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
        .collect()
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
    if let Some(region) = &unit.region {
        emit(
            &region.node,
            depth + 1,
            Some(first),
            cx + region.dx,
            cy + region.dy,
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
    fn a_percentage_scales_the_radius() {
        let small = laid_out("euler { A: 50%; B; }");
        let large = laid_out("euler { A: 200%; B; }");
        assert_eq!(small.sets[0].radius * 4, large.sets[0].radius);
        assert_eq!(small.sets[1].radius, large.sets[1].radius);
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
