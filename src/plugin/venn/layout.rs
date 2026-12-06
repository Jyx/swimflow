//! Layout: the venn diagram -> pixel geometry.
//!
//! The diagram is a **hub with a ring of circles**: one inner circle sits at
//! the center and every outer circle is placed on its own radial line. The
//! distance of an outer circle is chosen so that it always overlaps the inner
//! circle by a fixed fraction of the smaller radius; a circle's own size then
//! decides whether it also reaches its neighbours. Small circles therefore
//! touch only the inner circle, while large ones overlap several others.
//!
//! The result is deterministic and independent of the font. The canvas is the
//! boxes of all circles plus a margin, or the requested `width`/`height` when
//! those are larger.

use std::f64::consts::{PI, TAU};

use super::ast::{Attr, attr_value};
use super::model::Diagram;

/// Space around the whole drawing.
pub const MARGIN: i32 = 28;
/// The radius of a circle at 100%.
pub const BASE_RADIUS: f64 = 100.0;
/// How much of the smaller radius an outer circle and the center overlap.
pub const OVERLAP: f64 = 0.85;
/// The largest `width` / `height` a diagram may request; larger values are
/// clamped so a typo cannot produce a canvas PNG conversion cannot handle.
pub const MAX_CANVAS: i32 = 10_000;

/// Default minimum canvas size.
pub const DEFAULT_WIDTH: i32 = 0;
pub const DEFAULT_HEIGHT: i32 = 0;

/// The complete geometry of a venn diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The inner circle.
    pub center: CircleLayout,
    /// The outer circles, in source order.
    pub circles: Vec<CircleLayout>,
}

/// A placed circle.
#[derive(Debug, Clone, PartialEq)]
pub struct CircleLayout {
    /// The text drawn in the circle.
    pub label: String,
    /// The radius as a percentage of [`BASE_RADIUS`].
    pub size: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The center in the final, positive canvas coordinates.
    pub cx: i32,
    pub cy: i32,
    /// The radius in pixels.
    pub radius: i32,
    /// The line the circle starts on (for diagnostics).
    pub line: usize,
}

impl CircleLayout {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// Compute the geometry of a venn diagram.
pub fn layout(diagram: &Diagram) -> Layout {
    let center_radius = BASE_RADIUS * diagram.center_size / 100.0;
    let count = diagram.circles.len();
    let mut raw = Vec::with_capacity(count);

    for (index, circle) in diagram.circles.iter().enumerate() {
        let radius = BASE_RADIUS * circle.size / 100.0;
        // The angle starts at the top and goes clockwise, so three circles
        // form the familiar triangle and four a diamond.
        let angle = -PI / 2.0 + TAU * index as f64 / count as f64;
        let distance = center_radius + radius - OVERLAP * center_radius.min(radius);
        raw.push((
            circle,
            radius,
            distance * angle.cos(),
            distance * angle.sin(),
        ));
    }

    let mut min_x = -center_radius;
    let mut max_x = center_radius;
    let mut min_y = -center_radius;
    let mut max_y = center_radius;
    for (_, radius, cx, cy) in &raw {
        min_x = min_x.min(cx - radius);
        max_x = max_x.max(cx + radius);
        min_y = min_y.min(cy - radius);
        max_y = max_y.max(cy + radius);
    }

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

    let center = CircleLayout {
        label: diagram.center_label.clone(),
        size: diagram.center_size,
        attrs: diagram.center_attrs.clone(),
        cx: shift_x.round() as i32,
        cy: shift_y.round() as i32,
        radius: radius(center_radius),
        line: 0,
    };
    let circles = raw
        .into_iter()
        .map(|(circle, r, cx, cy)| CircleLayout {
            label: circle.label.clone(),
            size: circle.size,
            attrs: circle.attrs.clone(),
            cx: (cx + shift_x).round() as i32,
            cy: (cy + shift_y).round() as i32,
            radius: radius(r),
            line: circle.line,
        })
        .collect();

    Layout {
        width: width.round().max(1.0) as i32,
        height: height.round().max(1.0) as i32,
        center,
        circles,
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
        .map(|value| value.min(MAX_CANVAS))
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

    fn distance(a: &CircleLayout, b: &CircleLayout) -> f64 {
        let dx = (a.cx - b.cx) as f64;
        let dy = (a.cy - b.cy) as f64;
        (dx * dx + dy * dy).sqrt()
    }

    fn overlaps(a: &CircleLayout, b: &CircleLayout) -> bool {
        let d = distance(a, b);
        let (small, large) = if a.radius <= b.radius {
            (a.radius as f64, b.radius as f64)
        } else {
            (b.radius as f64, a.radius as f64)
        };
        d < small + large && d > large - small
    }

    fn contains(outer: &CircleLayout, inner: &CircleLayout) -> bool {
        distance(outer, inner) + inner.radius as f64 <= outer.radius as f64
    }

    #[test]
    fn a_venn_has_a_center_and_one_circle_per_set() {
        let layout = laid_out("venn { A; B; C; }");
        assert_eq!(layout.circles.len(), 3);
        assert_eq!(layout.center.label, "");
        assert!(layout.width > 0 && layout.height > 0);
    }

    #[test]
    fn every_outer_circle_overlaps_the_center_but_does_not_contain_it() {
        let layout = laid_out("venn { A: 20%; B: 100%; C: 250%; D: 70%; }");
        for circle in &layout.circles {
            assert!(overlaps(&layout.center, circle), "{circle:?}");
            assert!(!contains(circle, &layout.center), "{circle:?}");
            assert!(!contains(&layout.center, circle), "{circle:?}");
        }
    }

    #[test]
    fn a_small_circle_only_overlaps_the_center() {
        let layout = laid_out("venn { Small: 25%; Other: 25%; Big: 120%; }");
        assert!(!overlaps(&layout.circles[0], &layout.circles[1]));
        assert!(overlaps(&layout.circles[0], &layout.center));
    }

    #[test]
    fn large_circles_also_overlap_their_neighbours() {
        let layout = laid_out("venn { A: 180%; B: 180%; C: 180%; }");
        assert!(overlaps(&layout.circles[0], &layout.circles[1]));
        assert!(overlaps(&layout.circles[1], &layout.circles[2]));
        assert!(overlaps(&layout.circles[2], &layout.circles[0]));
    }

    #[test]
    fn a_percentage_scales_the_radius() {
        let small = laid_out("venn { A: 50%; B; }");
        let large = laid_out("venn { A: 200%; B; }");
        assert_eq!(small.circles[0].radius * 4, large.circles[0].radius);
        assert_eq!(small.circles[1].radius, large.circles[1].radius);
    }

    #[test]
    fn the_canvas_can_be_grown_by_the_diagram_attributes() {
        let automatic = laid_out("venn { A; B; }");
        let sized = laid_out("venn { width = 900; height = 700; A; B; }");
        assert_eq!((sized.width, sized.height), (900, 700));
        assert!(sized.width > automatic.width && sized.height > automatic.height);
    }

    #[test]
    fn a_huge_requested_canvas_is_clamped() {
        let sized = laid_out("venn { width = 99999999; height = 50000; A; }");
        assert_eq!((sized.width, sized.height), (MAX_CANVAS, MAX_CANVAS));
    }

    #[test]
    fn circles_stay_inside_the_canvas() {
        let layout = laid_out("venn { A: 300%; B: 30%; C: 150%; D: 80%; }");
        for circle in std::iter::once(&layout.center).chain(&layout.circles) {
            assert!(circle.cx - circle.radius >= 0, "{circle:?}");
            assert!(circle.cy - circle.radius >= 0, "{circle:?}");
            assert!(circle.cx + circle.radius <= layout.width, "{circle:?}");
            assert!(circle.cy + circle.radius <= layout.height, "{circle:?}");
        }
    }

    #[test]
    fn the_layout_is_deterministic() {
        let source = "venn { A: 30%; B: 100%; C: 170%; D: 60%; }";
        assert_eq!(laid_out(source), laid_out(source));
    }
}
