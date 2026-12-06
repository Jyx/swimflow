//! Rendering: the venn layout -> SVG.
//!
//! The drawing uses the shared core primitives (`crate::core::svg`) and the
//! palette of the activity/tree diagrams. The inner circle is the lane-header
//! yellow; the outer circles cycle through the soft lane colours. Fills are
//! translucent so every overlap stays visible. Outlines and text are black.

use crate::core::geom::PixelBox;
use crate::core::svg::{self, TextAlign, TextStyle};
use crate::render::RenderOptions;
use crate::text::TextMeasurer;

use super::layout::{CircleLayout, Layout};
use super::model::Diagram;

/// Fill of the inner circle.
const CENTER_FILL: &str = "#ffff99";
/// Default fills of the outer circles; the list repeats for more circles.
const OUTER_FILLS: &[&str] = &[
    "#cfe8ff", "#d9f2d9", "#fde0d0", "#fff3bf", "#e8f3ff", "#f3e8ff",
];
/// Default outline.
const CIRCLE_LINE: &str = "#000000";
/// Default text color.
const TEXT_COLOR: &str = "#000000";
/// The fill opacity of the inner and the outer circles.
const CENTER_OPACITY: f64 = 0.55;
const OUTER_OPACITY: f64 = 0.5;

/// Render a venn diagram as an SVG document.
pub fn render(diagram: &Diagram, options: &RenderOptions) -> String {
    let mut text = TextMeasurer::from_spec(&options.font);
    let layout = super::layout::layout(diagram);

    let mut out = String::new();
    svg::open_document(
        &mut out,
        &svg::DocumentOptions {
            width: layout.width,
            height: layout.height,
            font: &options.font,
            embed_font: options.embed_font,
            text_as_paths: options.text_as_paths,
            nodoctype: options.nodoctype,
            noviewbox: options.noviewbox,
            transparent: options.transparent,
        },
    );

    insert_description(&mut out, diagram, &layout);
    out.push_str("<g class=\"swimflow-venn\">\n");
    draw_shapes(&mut out, &layout, options);
    draw_labels(&mut out, &mut text, &layout, options);
    out.push_str("</g>\n");

    svg::close_document(&mut out);
    out
}

/// Put a `<title>` and a `<desc>` right after the `<svg>` start tag, so a
/// screen reader (and a viewer's tooltip) can name the diagram and list its
/// sets without reading the drawing.
fn insert_description(out: &mut String, diagram: &Diagram, layout: &Layout) {
    let name = diagram
        .id
        .clone()
        .filter(|id| !id.is_empty())
        .or_else(|| Some(layout.center.label.clone()).filter(|label| !label.is_empty()))
        .unwrap_or_else(|| "Venn diagram".to_string());
    let sets: Vec<String> = layout
        .circles
        .iter()
        .map(|circle| title(circle, false))
        .collect();
    let count = sets.len();
    let noun = if count == 1 { "circle" } else { "circles" };
    let desc = format!(
        "Venn diagram: inner circle {}, overlapped by {count} {noun}: {}.",
        title(&layout.center, true),
        sets.join(", ")
    );
    let block = format!(
        "<title>{}</title>\n<desc>{}</desc>\n",
        svg::escape_xml(&name),
        svg::escape_xml(&desc)
    );
    let at = out
        .find("<svg ")
        .and_then(|start| out[start..].find('\n').map(|end| start + end + 1))
        .unwrap_or(out.len());
    out.insert_str(at, &block);
}

/// The id of a circle in the SVG (the center is `n0`).
fn node_id(index: usize) -> String {
    format!("n{index}")
}

fn draw_shapes(out: &mut String, layout: &Layout, options: &RenderOptions) {
    draw_shape(out, &layout.center, 0, true, CENTER_FILL, options);
    for (index, circle) in layout.circles.iter().enumerate() {
        let fill = OUTER_FILLS[index % OUTER_FILLS.len()];
        draw_shape(out, circle, index + 1, false, fill, options);
    }
}

fn draw_shape(
    out: &mut String,
    circle: &CircleLayout,
    index: usize,
    center: bool,
    default_fill: &str,
    options: &RenderOptions,
) {
    let id = node_id(index);
    let kind = if center { "center" } else { "circle" };
    out.push_str(&format!(
        "<g class=\"venn-circle venn-{kind}\" data-id=\"{id}\" data-kind=\"{kind}\" \
         data-size=\"{}\" data-x=\"{}\" data-y=\"{}\" data-r=\"{}\">\n",
        svg::fmt(circle.size as f32),
        circle.cx,
        circle.cy,
        circle.radius,
    ));

    let fill = paint(circle.attr("color"), default_fill);
    let stroke = paint(circle.attr("linecolor"), CIRCLE_LINE);
    let opacity = fill_opacity(circle, center);
    let mut extra = format!(" fill-opacity=\"{}\"", svg::fmt(opacity as f32));
    extra.push_str(&svg::dash_style(circle.attr("style")));

    let href = link_of(circle, options);
    if let Some(href) = href {
        out.push_str(&format!(
            "<a href=\"{}\"{}>\n",
            svg::escape_xml(href),
            link_target(circle)
        ));
    }
    svg::circle(
        out,
        circle.cx,
        circle.cy,
        circle.radius,
        &fill,
        &stroke,
        &extra,
    );
    if href.is_some() {
        out.push_str("</a>\n");
    }

    out.push_str(&format!(
        "<title>{}</title>\n",
        svg::escape_xml(&title(circle, center))
    ));
    out.push_str("</g>\n");
}

fn draw_labels(
    out: &mut String,
    text: &mut TextMeasurer,
    layout: &Layout,
    options: &RenderOptions,
) {
    let placed = place_labels(text, layout);
    for (index, (circle, placed)) in std::iter::once(&layout.center)
        .chain(&layout.circles)
        .zip(placed)
        .enumerate()
    {
        if let Some(placed) = placed {
            draw_label(out, text, circle, &placed, index, options);
        }
    }
}

/// Fill of the plate drawn behind a label that sits over an overlap.
const PLATE_FILL: &str = "#ffffff";
/// Opacity of that plate.
const PLATE_OPACITY: f64 = 0.8;
/// Padding around a label box, in pixels (plates and collision tests).
const LABEL_PAD: f32 = 3.0;
/// How many times a colliding outer label is moved before it is shortened.
const NUDGE_STEPS: usize = 6;
/// How many times a colliding outer label is shortened before giving up.
const SHORTEN_STEPS: usize = 8;

/// A label ready to draw: its text, center and measured size.
#[derive(Debug, Clone, PartialEq)]
struct Placed {
    label: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    /// Draw a translucent plate behind the text because it covers overlaps.
    plate: bool,
}

impl Placed {
    fn bounds(&self) -> (f32, f32, f32, f32) {
        let half_w = self.width / 2.0 + LABEL_PAD;
        let half_h = self.height / 2.0;
        (
            self.x - half_w,
            self.y - half_h,
            self.x + half_w,
            self.y + half_h,
        )
    }

    fn collides(&self, other: &Placed) -> bool {
        let (ax1, ay1, ax2, ay2) = self.bounds();
        let (bx1, by1, bx2, by2) = other.bounds();
        ax1 < bx2 && bx1 < ax2 && ay1 < by2 && by1 < ay2
    }
}

/// Place every label: the center first, then the outer circles in source
/// order. The result is in circle order (center first); `None` means the
/// circle has no label or no room for one.
fn place_labels(text: &mut TextMeasurer, layout: &Layout) -> Vec<Option<Placed>> {
    let mut placed = vec![place_center(text, layout)];
    for circle in &layout.circles {
        let label = place_outer(text, circle, &layout.center, &placed);
        placed.push(label);
    }
    placed
}

/// Bold glyphs are outlined, which makes them a little wider than measured,
/// so a bold label is fitted to a slightly narrower width.
fn bold_slack(circle: &CircleLayout) -> f32 {
    if is_bold(circle) { 1.0 } else { 0.0 }
}

/// The center label. It stays inside the part of the inner circle that no
/// outer circle covers when it fits there; otherwise it is shortened to 1.5
/// times the radius and drawn on a translucent plate so it stays readable
/// over the overlaps.
fn place_center(text: &mut TextMeasurer, layout: &Layout) -> Option<Placed> {
    let center = &layout.center;
    if center.label.is_empty() {
        return None;
    }
    let height = text.line_height();
    let full = text.measure(&center.label, None).width;
    let placed = |label: String, width: f32, plate: bool| Placed {
        label,
        x: center.cx as f32,
        y: center.cy as f32,
        width,
        height,
        plate,
    };
    if full + bold_slack(center) <= free_width(center, &layout.circles, height) {
        return Some(placed(center.label.clone(), full, false));
    }
    let label = fit(
        text,
        &center.label,
        (center.radius as f32 * 1.5).max(1.0) - bold_slack(center),
    )?;
    let width = text.measure(&label, None).width;
    Some(placed(label, width, !layout.circles.is_empty()))
}

/// The width of the widest box, centered on the inner circle and one line
/// high, that no outer circle reaches into. A fixed bisection keeps the
/// result deterministic.
fn free_width(center: &CircleLayout, circles: &[CircleLayout], height: f32) -> f32 {
    let (y1, y2) = (
        center.cy as f32 - height / 2.0,
        center.cy as f32 + height / 2.0,
    );
    let clear = |half: f32| {
        let (x1, x2) = (center.cx as f32 - half, center.cx as f32 + half);
        circles.iter().all(|circle| {
            let (ox, oy) = (circle.cx as f32, circle.cy as f32);
            let nx = ox.clamp(x1, x2) - ox;
            let ny = oy.clamp(y1, y2) - oy;
            nx * nx + ny * ny >= (circle.radius as f32).powi(2)
        })
    };
    if !clear(0.0) {
        return 0.0;
    }
    let (mut low, mut high) = (0.0f32, center.radius as f32 * 0.75);
    if clear(high) {
        return high * 2.0;
    }
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if clear(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low * 2.0 - 2.0 * LABEL_PAD).max(0.0)
}

/// An outer label: pushed outwards along the circle's radius, into the part
/// the inner circle does not cover. When it collides with a label placed
/// before it (a large neighbour), it is first moved further out in fixed
/// steps, then shortened step by step, so the result is deterministic.
fn place_outer(
    text: &mut TextMeasurer,
    circle: &CircleLayout,
    center: &CircleLayout,
    earlier: &[Option<Placed>],
) -> Option<Placed> {
    let dx = (circle.cx - center.cx) as f32;
    let dy = (circle.cy - center.cy) as f32;
    let distance = (dx * dx + dy * dy).sqrt();
    let (ux, uy) = if distance > 0.0 {
        (dx / distance, dy / distance)
    } else {
        (0.0, -1.0)
    };
    let radius = circle.radius as f32;
    let height = text.line_height();
    let collides = |candidate: &Placed| {
        earlier
            .iter()
            .flatten()
            .any(|other| candidate.collides(other))
    };
    let at = |label: &str, width: f32, offset: f32| Placed {
        label: label.to_string(),
        x: circle.cx as f32 + ux * offset,
        y: circle.cy as f32 + uy * offset,
        width,
        height,
        plate: false,
    };

    let mut max_width = (radius * 1.2).max(1.0);
    let label = fit(text, &circle.label, max_width - bold_slack(circle))?;
    let width = text.measure(&label, None).width;
    let base = radius * 0.35;
    let first = at(&label, width, base);
    if !collides(&first) {
        return Some(first);
    }
    // Move outwards, but keep the label inside its own circle.
    let limit = (radius - height).max(base);
    for step in 1..=NUDGE_STEPS {
        let offset = base + (limit - base) * step as f32 / NUDGE_STEPS as f32;
        let candidate = at(&label, width, offset);
        if !collides(&candidate) {
            return Some(candidate);
        }
    }
    // Still in the way: shorten at the outermost position.
    let mut last = at(&label, width, limit);
    for _ in 0..SHORTEN_STEPS {
        max_width *= 0.75;
        let Some(short) = fit(text, &circle.label, max_width - bold_slack(circle)) else {
            break;
        };
        let width = text.measure(&short, None).width;
        last = at(&short, width, limit);
        if !collides(&last) {
            return Some(last);
        }
    }
    last.plate = true;
    Some(last)
}

fn draw_label(
    out: &mut String,
    text: &mut TextMeasurer,
    circle: &CircleLayout,
    placed: &Placed,
    index: usize,
    options: &RenderOptions,
) {
    let is_center = index == 0;
    let half_height = (placed.height / 2.0).ceil() as i32;
    let half_width = (placed.width / 2.0 + LABEL_PAD).ceil() as i32;
    let (x, y) = (placed.x.round() as i32, placed.y.round() as i32);
    let box_ = PixelBox {
        x1: x - half_width,
        y1: y - half_height,
        x2: x + half_width,
        y2: y + half_height,
    };

    let color = paint(circle.attr("textcolor"), TEXT_COLOR);
    let href = link_of(circle, options);
    let style = TextStyle {
        color: &color,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Center,
        underline: href.is_some(),
        bold: is_bold(circle),
    };
    out.push_str(&format!(
        "<g class=\"venn-label venn-{}-label\" data-for=\"{}\">\n",
        if is_center { "center" } else { "circle" },
        node_id(index)
    ));
    if placed.plate {
        let extra = format!(
            " class=\"venn-label-plate\" fill-opacity=\"{}\"",
            svg::fmt(PLATE_OPACITY as f32)
        );
        svg::rounded_rect(out, &box_, 3, PLATE_FILL, "none", &extra);
    }
    if let Some(href) = href {
        out.push_str(&format!(
            "<a href=\"{}\"{}>\n",
            svg::escape_xml(href),
            link_target(circle)
        ));
    }
    svg::draw_text(out, text, &box_, &placed.label, &style);
    if href.is_some() {
        out.push_str("</a>\n");
    }
    out.push_str("</g>\n");
}

fn title(circle: &CircleLayout, center: bool) -> String {
    let size = svg::fmt(circle.size as f32);
    if center && circle.label.is_empty() {
        format!("center ({size}%)")
    } else if circle.label.is_empty() {
        format!("{size}%")
    } else {
        format!("{} ({size}%)", circle.label)
    }
}

/// Truncate `value` with three ASCII dots so it fits `max_width`.
fn fit(text: &mut TextMeasurer, value: &str, max_width: f32) -> Option<String> {
    if max_width < 1.0 || value.is_empty() {
        return None;
    }
    if text.measure(value, None).width <= max_width {
        return Some(value.to_string());
    }
    let dots = "...";
    if text.measure(dots, None).width > max_width {
        return None;
    }
    let chars: Vec<char> = value.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let middle = (low + high).div_ceil(2);
        let mut candidate: String = chars[..middle].iter().collect();
        candidate.push_str(dots);
        if text.measure(&candidate, None).width <= max_width {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let mut fitted: String = chars[..low].iter().collect();
    fitted.truncate(fitted.trim_end().len());
    fitted.push_str(dots);
    Some(fitted)
}

/// A color attribute, with `none`/`transparent` meaning no paint.
fn paint(value: Option<&str>, default: &str) -> String {
    match value {
        Some(v) if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") => {
            "none".to_string()
        }
        Some(v) if !v.is_empty() => v.to_string(),
        _ => default.to_string(),
    }
}

/// The `fillopacity` attribute (or its alias `opacity`), clamped to 0..1.
fn fill_opacity(circle: &CircleLayout, center: bool) -> f64 {
    circle
        .attr("fillopacity")
        .or_else(|| circle.attr("opacity"))
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(if center {
            CENTER_OPACITY
        } else {
            OUTER_OPACITY
        })
}

/// Whether a circle's label is drawn bold: a bare `bold`, or `bold = true`.
fn is_bold(circle: &CircleLayout) -> bool {
    circle
        .attrs
        .iter()
        .rev()
        .find(|attr| attr.key == "bold")
        .is_some_and(|attr| crate::core::flag(attr.value.as_deref()))
}

fn link_of<'a>(circle: &'a CircleLayout, options: &RenderOptions) -> Option<&'a str> {
    circle
        .attr("href")
        .filter(|href| !href.is_empty() && !options.no_external)
}

/// The `target` of an external link, as in HTML.
fn link_target(circle: &CircleLayout) -> String {
    match circle.attr("target") {
        Some(target) if !target.is_empty() => {
            let rel = if target.eq_ignore_ascii_case("_self") {
                ""
            } else {
                " rel=\"noopener noreferrer\""
            };
            format!(" target=\"{}\"{rel}", svg::escape_xml(target))
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::model;
    use super::super::parser::parse;
    use super::*;

    fn svg_of(source: &str) -> String {
        let ast = parse(source).unwrap();
        let document = model::build(&ast).unwrap();
        render(&document.diagrams[0], &RenderOptions::default())
    }

    fn fitted(source: &str, width: f32) -> Option<String> {
        let mut text = TextMeasurer::default_size();
        fit(&mut text, source, width)
    }

    #[test]
    fn the_center_is_yellow_and_the_outer_circles_cycle_the_palette() {
        let svg = svg_of("venn { center \"All\"; A; B; C; }");
        assert!(svg.contains(CENTER_FILL), "{svg}");
        for fill in &OUTER_FILLS[..3] {
            assert!(svg.contains(fill), "{fill} missing from {svg}");
        }
        assert!(svg.contains("fill-opacity=\"0.5\""), "{svg}");
    }

    #[test]
    fn every_circle_has_a_label_and_the_size_is_in_the_title() {
        let svg = svg_of("venn { center \"All\"; Frontend: 80%; Backend: 120%; }");
        for label in ["All", "Frontend", "Backend"] {
            assert!(svg.contains(&format!(">{label}</text>")), "{label}: {svg}");
        }
        assert!(svg.contains("<title>Frontend (80%)</title>"), "{svg}");
    }

    #[test]
    fn colors_labels_links_and_targets_are_applied() {
        let svg = svg_of(
            "venn { A: 80% [label = Alpha, color = \"#cfe8ff\", textcolor = red, \
             linecolor = blue, fillopacity = 0.3, href = \"https://example.com\", \
             target = _blank, bold]; }",
        );
        assert!(svg.contains("fill=\"#cfe8ff\""), "{svg}");
        assert!(svg.contains("fill=\"red\""), "{svg}");
        assert!(svg.contains("stroke=\"blue\""), "{svg}");
        assert!(svg.contains("fill-opacity=\"0.3\""), "{svg}");
        assert!(svg.contains(">Alpha</text>"), "{svg}");
        assert!(
            svg.contains(
                "<a href=\"https://example.com\" target=\"_blank\" rel=\"noopener noreferrer\">"
            ),
            "{svg}"
        );
        assert!(svg.contains("stroke-width=\"0.6\""), "{svg}");
    }

    #[test]
    fn no_external_drops_the_link() {
        let ast = parse("venn { A [href = \"https://example.com\"]; }").unwrap();
        let document = model::build(&ast).unwrap();
        let options = RenderOptions {
            no_external: true,
            ..RenderOptions::default()
        };
        assert!(!render(&document.diagrams[0], &options).contains("<a "));
    }

    #[test]
    fn a_long_label_is_truncated_with_three_dots() {
        assert_eq!(fitted("abcdefghij", 1_000.0).as_deref(), Some("abcdefghij"));
        let short = fitted("a very long label", 35.0).unwrap();
        assert!(short.ends_with("..."), "{short:?}");
        assert!(!short.contains('…'), "{short:?}");
    }

    #[test]
    fn the_document_has_a_title_and_a_description() {
        let svg = svg_of("venn Team { center \"All <3\"; A: 80%; B; }");
        let start = svg.find("<svg ").unwrap();
        let after_tag = &svg[start + svg[start..].find('\n').unwrap() + 1..];
        assert!(
            after_tag.starts_with("<title>Team</title>\n<desc>"),
            "{svg}"
        );
        assert!(
            svg.contains(
                "<desc>Venn diagram: inner circle All &lt;3 (100%), overlapped by 2 circles: \
                 A (80%), B (100%).</desc>"
            ),
            "{svg}"
        );
        let unnamed = svg_of("venn { X; }");
        assert!(unnamed.contains("<title>Venn diagram</title>"), "{unnamed}");
        assert!(unnamed.contains("inner circle center (100%)"), "{unnamed}");
    }

    #[test]
    fn circles_carry_the_geometry_for_a_runtime() {
        let svg = svg_of("venn { A: 80%; B; }");
        assert!(
            svg.contains("class=\"venn-circle venn-center\" data-id=\"n0\""),
            "{svg}"
        );
        assert!(svg.contains("data-id=\"n1\""), "{svg}");
        assert!(svg.contains("data-size=\"80\""), "{svg}");
        assert!(svg.contains("data-r=\""), "{svg}");
    }

    fn placed_of(source: &str) -> Vec<Option<Placed>> {
        let ast = parse(source).unwrap();
        let document = model::build(&ast).unwrap();
        let layout = super::super::layout::layout(&document.diagrams[0]);
        place_labels(&mut TextMeasurer::default_size(), &layout)
    }

    #[test]
    fn a_center_label_in_free_space_has_no_plate() {
        let placed = placed_of("venn { center \"All\"; A: 20%; }");
        let center = placed[0].as_ref().unwrap();
        assert_eq!(center.label, "All");
        assert!(!center.plate);
        assert!(!svg_of("venn { center \"All\"; A: 20%; }").contains("venn-label-plate"));
    }

    #[test]
    fn a_center_label_over_overlaps_gets_a_plate() {
        let source = "venn { center \"Everything we share\"; A; B; C; }";
        let center = placed_of(source)[0].clone().unwrap();
        assert!(center.plate, "{center:?}");
        assert!(svg_of(source).contains("class=\"venn-label-plate\""));
    }

    #[test]
    fn labels_of_large_neighbours_do_not_collide() {
        let mut source = String::from("venn { center \"Core\"; ");
        for index in 0..24 {
            source.push_str(&format!("\"Engineering team {index}\": 200%; "));
        }
        source.push('}');
        let source = source.as_str();
        let placed: Vec<Placed> = placed_of(source).into_iter().flatten().collect();
        assert_eq!(placed.len(), 25);
        for (i, a) in placed.iter().enumerate() {
            for b in &placed[i + 1..] {
                if !a.plate && !b.plate {
                    assert!(!a.collides(b), "{a:?} collides with {b:?}");
                }
            }
        }
        assert_eq!(placed_of(source), placed_of(source));
    }
}
