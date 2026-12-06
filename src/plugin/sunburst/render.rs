//! Rendering: the sunburst layout -> SVG.
//!
//! The drawing uses the shared core primitives (`crate::core::svg`) and the
//! palette of the activity/tree diagrams: the center is the lane-header
//! yellow, the rings cycle through the soft lane colours. Outlines and text
//! are black. Labels are drawn horizontally in the middle of their segment
//! and shortened with `...` when they do not fit.

use std::f64::consts::{PI, TAU};

use crate::core::geom::PixelBox;
use crate::core::svg::{self, TextAlign, TextStyle};
use crate::render::RenderOptions;
use crate::text::TextMeasurer;

use super::ast::Attr;
use super::layout::{Layout, NodeLayout};
use super::model::Diagram;

/// Fill of the root circle.
const ROOT_FILL: &str = "#ffff99";
/// Default fills of the ring segments; the list repeats.
const RING_FILLS: &[&str] = &[
    "#cfe8ff", "#d9f2d9", "#fde0d0", "#fff3bf", "#e8f3ff", "#f3e8ff",
];
/// Default outline.
const NODE_LINE: &str = "#000000";
/// Default text color.
const TEXT_COLOR: &str = "#000000";
/// The outline width of a segment.
const NODE_STROKE_WIDTH: i32 = 1;

/// Focus styles for the interactive bundle.
///
/// The runtime makes every segment focusable so a keyboard can drill into it;
/// the labels are not tab stops of their own. The browser's default focus box is the bounding rectangle
/// of the group, which cuts across the circular rings; suppress it and mark a
/// keyboard-focused segment with a stroke along its own arc instead. A stroke
/// on the segment itself would be partly covered by the neighbours drawn after
/// it, so the runtime copies the segment's outline into the separate
/// [`FOCUS_RING`] that sits above every segment. A mouse click still moves
/// the focus, but no box is drawn around the pie.
const FOCUS_CSS: &str = "<style>\
.swimflow-sunburst .sunburst-node:focus { outline: none; }\
.swimflow-sunburst .sunburst-focus-ring { fill: none; stroke: #2563eb; stroke-width: 3px; pointer-events: none; }\
</style>\n";

/// The focus outline of a bundle, hidden until a segment has keyboard focus.
const FOCUS_RING: &str = "<path class=\"sunburst-focus-ring\" d=\"M0,0\" fill=\"none\" \
stroke=\"#2563eb\" stroke-width=\"3\" pointer-events=\"none\" display=\"none\"/>\n";

/// Render a sunburst as an SVG document.
pub fn render(diagram: &Diagram, options: &RenderOptions) -> String {
    render_inner(diagram, options, None, false, false)
}

/// Render the diagram with `focus` as the center. Used for a standalone
/// export of a drilled-down live preview.
pub fn render_focused(diagram: &Diagram, options: &RenderOptions, focus: usize) -> String {
    render_inner(diagram, options, Some(focus), true, false)
}

/// Render the full diagram for an HTML bundle, marking `focus` as the state
/// the runtime should open in.
pub fn render_bundle(diagram: &Diagram, options: &RenderOptions, focus: Option<usize>) -> String {
    render_inner(diagram, options, focus, false, true)
}

fn render_inner(
    diagram: &Diagram,
    options: &RenderOptions,
    focus: Option<usize>,
    re_root: bool,
    mark_focus: bool,
) -> String {
    let mut text = TextMeasurer::from_spec(&options.font);
    let layout = if re_root {
        super::layout::layout_focused(diagram, focus.unwrap_or(0))
    } else {
        super::layout::layout(diagram)
    };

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

    // The attribute is only there when a bundle should open at a
    // drilled-down node.
    let focus_attr = if mark_focus {
        focus
            .filter(|focus| *focus > 0)
            .map(|focus| format!(" data-focus=\"n{focus}\""))
            .unwrap_or_default()
    } else {
        String::new()
    };
    if mark_focus {
        out.push_str(FOCUS_CSS);
    }
    out.push_str(&format!(
        "<g class=\"swimflow-sunburst\" data-cx=\"{}\" data-cy=\"{}\" \
         data-inner-radius=\"{}\" data-radius=\"{}\" data-label-height=\"{}\"{focus_attr}>\n",
        layout.cx,
        layout.cy,
        layout.inner_radius,
        layout.radius,
        svg::fmt(text.line_height() * LABEL_HEIGHT),
    ));
    for (index, node) in layout.nodes.iter().enumerate() {
        draw_node(&mut out, &layout, node, index, options);
    }
    if mark_focus {
        // Drawn after every segment, so no neighbour covers the outline.
        out.push_str(FOCUS_RING);
    }
    for (index, node) in layout.nodes.iter().enumerate() {
        draw_label(
            &mut out, &mut text, &layout, node, index, options, mark_focus,
        );
    }
    out.push_str("</g>\n");

    svg::close_document(&mut out);
    out
}

fn node_id(index: usize) -> String {
    format!("n{index}")
}

fn default_fill(index: usize) -> &'static str {
    if index == 0 {
        ROOT_FILL
    } else {
        RING_FILLS[(index - 1) % RING_FILLS.len()]
    }
}

fn draw_node(
    out: &mut String,
    layout: &Layout,
    node: &NodeLayout,
    index: usize,
    options: &RenderOptions,
) {
    let parent = node.parent.map(node_id).unwrap_or_default();
    out.push_str(&format!(
        "<g class=\"sunburst-node sunburst-depth-{}\" data-id=\"{}\" data-parent=\"{parent}\" \
         data-depth=\"{}\" data-value=\"{}\" data-label=\"{}\" data-children=\"{}\" \
         data-angle-start=\"{}\" data-angle-end=\"{}\" data-r0=\"{}\" data-r1=\"{}\">\n",
        node.depth,
        node_id(index),
        node.depth,
        fmt_value(node.value),
        svg::escape_xml(&node.label),
        u8::from(node.has_children),
        svg::fmt(node.angle_start as f32),
        svg::fmt(node.angle_end as f32),
        node.r0,
        node.r1,
    ));

    let href = link_of(node, options);
    if let Some(href) = href {
        out.push_str(&format!(
            "<a href=\"{}\"{}>\n",
            svg::escape_xml(href),
            link_target(node)
        ));
    }

    let fill = paint(node.attr("color"), default_fill(index));
    let stroke = paint(node.attr("linecolor"), NODE_LINE);
    let opacity = fill_opacity(node);
    let mut extra = format!(
        " stroke-width=\"{NODE_STROKE_WIDTH}\" fill-opacity=\"{}\"",
        svg::fmt(opacity as f32)
    );
    extra.push_str(&svg::dash_style(node.attr("style")));

    if node.depth == 0 {
        svg::circle(out, layout.cx, layout.cy, node.r1, &fill, &stroke, &extra);
    } else {
        let full = node.span() >= TAU - 1e-6;
        let d = arc_path(
            layout.cx,
            layout.cy,
            node.r0,
            node.r1,
            node.angle_start,
            node.angle_end,
        );
        out.push_str(&format!(
            "<path d=\"{d}\" fill=\"{fill}\" stroke=\"{stroke}\"{extra}{}/>\n",
            if full { " fill-rule=\"evenodd\"" } else { "" }
        ));
    }

    if href.is_some() {
        out.push_str("</a>\n");
    }

    out.push_str(&format!(
        "<title>{}</title>\n</g>\n",
        svg::escape_xml(&format!("{}: {}", node.label, fmt_value(node.value)))
    ));
}

fn draw_label(
    out: &mut String,
    text: &mut TextMeasurer,
    layout: &Layout,
    node: &NodeLayout,
    index: usize,
    options: &RenderOptions,
    include_hidden: bool,
) {
    let line_height = text.line_height();
    let bold = is_bold(&node.attrs, "bold");
    let (box_, max_width, visible) = if node.depth == 0 {
        let max_width = (node.r1 as f32 * 1.6).max(1.0);
        let half = max_width / 2.0;
        (
            PixelBox {
                x1: (layout.cx as f32 - half) as i32,
                y1: (layout.cy as f32 - line_height / 2.0) as i32,
                x2: (layout.cx as f32 + half) as i32,
                y2: (layout.cy as f32 + line_height / 2.0) as i32,
            },
            max_width,
            true,
        )
    } else {
        let radius = (node.r0 + node.r1) as f32 / 2.0;
        let angle = node.middle_angle();
        let x = layout.cx as f32 + radius * angle.sin() as f32;
        let y = layout.cy as f32 - radius * angle.cos() as f32;
        // The label is horizontal, so the room it has depends on where the
        // segment is: at the top it runs along the ring, at the sides it
        // runs across it. Find the widest box around the label point that
        // stays inside the segment.
        let fit_width = fit_box_width(
            layout.cx as f64,
            layout.cy as f64,
            node.r0 as f64,
            node.r1 as f64,
            node.angle_start,
            node.angle_end,
            x as f64,
            y as f64,
            (line_height * LABEL_HEIGHT) as f64,
        ) as f32
            * 0.95;
        let visible = fit_width >= 6.0;
        if !visible && !include_hidden {
            return;
        }
        // A hidden label keeps the whole text, so the runtime can show it
        // when the node becomes the center of a drilled-down view.
        let max_width = if visible {
            fit_width
        } else {
            label_width(text, &node.label, bold).max(6.0)
        };
        (
            PixelBox {
                x1: (x - max_width / 2.0) as i32,
                y1: (y - line_height / 2.0) as i32,
                x2: (x + max_width / 2.0) as i32,
                y2: (y + line_height / 2.0) as i32,
            },
            max_width,
            visible,
        )
    };
    if box_.width() < 4 || box_.height() < 4 {
        return;
    }

    let fitted = if visible {
        fit(text, &node.label, max_width, bold)
    } else {
        Some(node.label.clone())
    };
    let (label, box_, visible) = match fitted {
        Some(label) => (label, box_, visible),
        None if include_hidden => {
            let width = label_width(text, &node.label, bold).max(6.0);
            let x = (box_.x1 as f32 + box_.x2 as f32) / 2.0;
            let y = (box_.y1 as f32 + box_.y2 as f32) / 2.0;
            let box_ = PixelBox {
                x1: (x - width / 2.0) as i32,
                y1: (y - line_height / 2.0) as i32,
                x2: (x + width / 2.0) as i32,
                y2: (y + line_height / 2.0) as i32,
            };
            (node.label.clone(), box_, false)
        }
        None => return,
    };
    let color = paint(node.attr("textcolor"), TEXT_COLOR);
    let href = link_of(node, options);
    let style = TextStyle {
        color: &color,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Center,
        underline: href.is_some(),
        bold,
    };
    // A bundle lets the runtime refit the label when a drill-down gives the
    // segment another size. It cannot measure text itself, so the widths of
    // every truncation are written out. Glyph outlines cannot be retexted.
    let fit_data = if include_hidden && !options.text_as_paths {
        format!(
            " data-text=\"{}\" data-widths=\"{}\"",
            svg::escape_xml(&node.label),
            candidate_widths(text, &node.label, bold)
        )
    } else {
        String::new()
    };
    out.push_str(&format!(
        "<g class=\"sunburst-label sunburst-depth-{}-label\" data-for=\"{}\" \
         data-text-width=\"{}\"{}{}{fit_data}>\n",
        node.depth,
        node_id(index),
        svg::fmt(label_width(text, &label, bold)),
        if visible { "" } else { " data-hidden=\"true\"" },
        if visible { "" } else { " display=\"none\"" },
    ));
    if let Some(href) = href {
        out.push_str(&format!(
            "<a href=\"{}\"{}>\n",
            svg::escape_xml(href),
            link_target(node)
        ));
    }
    svg::draw_text(out, text, &box_, &label, &style);
    if href.is_some() {
        out.push_str("</a>\n");
    }
    out.push_str("</g>\n");
}

/// The share of the line height a label needs inside its segment.
const LABEL_HEIGHT: f32 = 0.9;

/// Whether the box of `width` x `height` centred on (`x`, `y`) lies inside the
/// annular sector `r0..r1`, `start..end`. The box edges are sampled; the same
/// test is ported as `boxFits` in `runtime.js`.
#[allow(clippy::too_many_arguments)]
pub fn box_fits(
    cx: f64,
    cy: f64,
    r0: f64,
    r1: f64,
    start: f64,
    end: f64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> bool {
    let span = end - start;
    let full = span >= TAU - 1e-6;
    const STEPS: usize = 8;
    for row in [y - height / 2.0, y, y + height / 2.0] {
        for step in 0..=STEPS {
            let px = x - width / 2.0 + width * step as f64 / STEPS as f64;
            let dx = px - cx;
            let dy = row - cy;
            let r = (dx * dx + dy * dy).sqrt();
            if r < r0 || r > r1 {
                return false;
            }
            if !full {
                let angle = dx.atan2(-dy);
                if (angle - start).rem_euclid(TAU) > span {
                    return false;
                }
            }
        }
    }
    true
}

/// The widest box of `height` centred on (`x`, `y`) that [`box_fits`] the
/// sector, or 0 when not even a sliver fits.
#[allow(clippy::too_many_arguments)]
fn fit_box_width(
    cx: f64,
    cy: f64,
    r0: f64,
    r1: f64,
    start: f64,
    end: f64,
    x: f64,
    y: f64,
    height: f64,
) -> f64 {
    let fits = |width: f64| box_fits(cx, cy, r0, r1, start, end, x, y, width, height);
    if !fits(1.0) {
        return 0.0;
    }
    let (mut low, mut high) = (1.0, 2.0 * r1);
    for _ in 0..30 {
        let middle = (low + high) / 2.0;
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// The path of one annular sector. Angles are radians, clockwise from the top.
fn arc_path(cx: i32, cy: i32, r0: i32, r1: i32, start: f64, end: f64) -> String {
    let full = end - start >= TAU - 1e-6;
    let (x0, y0) = point(cx, cy, r1, start);
    let (x1, y1) = point(cx, cy, r1, end);
    let (ix1, iy1) = point(cx, cy, r0, end);
    let (ix0, iy0) = point(cx, cy, r0, start);
    if full {
        let (xm, ym) = point(cx, cy, r1, start + PI);
        let (ixm, iym) = point(cx, cy, r0, start + PI);
        return format!(
            "M{},{} A{},{} 0 1 1 {},{} A{},{} 0 1 1 {},{} Z \
             M{},{} A{},{} 0 1 0 {},{} A{},{} 0 1 0 {},{} Z",
            svg::fmt(x0),
            svg::fmt(y0),
            r1,
            r1,
            svg::fmt(xm),
            svg::fmt(ym),
            r1,
            r1,
            svg::fmt(x0),
            svg::fmt(y0),
            svg::fmt(ix0),
            svg::fmt(iy0),
            r0,
            r0,
            svg::fmt(ixm),
            svg::fmt(iym),
            r0,
            r0,
            svg::fmt(ix0),
            svg::fmt(iy0),
        );
    }
    let large = if end - start > PI { 1 } else { 0 };
    format!(
        "M{},{} A{},{} 0 {large} 1 {},{} L{},{} A{},{} 0 {large} 0 {},{} Z",
        svg::fmt(x0),
        svg::fmt(y0),
        r1,
        r1,
        svg::fmt(x1),
        svg::fmt(y1),
        svg::fmt(ix1),
        svg::fmt(iy1),
        r0,
        r0,
        svg::fmt(ix0),
        svg::fmt(iy0),
    )
}

/// The point at `radius` and `angle`. The angle is measured clockwise from
/// the top (12 o'clock), as in `runtime.js`.
fn point(cx: i32, cy: i32, radius: i32, angle: f64) -> (f32, f32) {
    (
        cx as f32 + radius as f32 * angle.sin() as f32,
        cy as f32 - radius as f32 * angle.cos() as f32,
    )
}

/// The drawn width of a label. Bold text is the regular glyphs outlined with
/// a [`svg::BOLD_STROKE`] stroke, which reaches half the stroke past the
/// first and the last glyph, so a bold label is that much wider.
fn label_width(text: &mut TextMeasurer, value: &str, bold: bool) -> f32 {
    let width = text.measure(value, None).width;
    if bold && !value.is_empty() {
        width + svg::BOLD_STROKE.parse::<f32>().unwrap_or(0.0)
    } else {
        width
    }
}

/// The widths of every label [`fit`] can produce, for the runtime: entry `i`
/// (for `i` below the character count) is the first `i` characters followed
/// by `...`, the last entry is the whole label. Widths are rounded up to two
/// decimals so a candidate never looks narrower than it is.
fn candidate_widths(text: &mut TextMeasurer, value: &str, bold: bool) -> String {
    let chars: Vec<char> = value.chars().collect();
    let mut widths = Vec::with_capacity(chars.len() + 1);
    for count in 0..chars.len() {
        let mut candidate: String = chars[..count].iter().collect();
        candidate.push_str("...");
        widths.push(label_width(text, &candidate, bold));
    }
    widths.push(label_width(text, value, bold));
    widths
        .iter()
        .map(|width| svg::fmt((width * 100.0).ceil() / 100.0))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Truncate `value` with three ASCII dots so it fits `max_width`, measured
/// with the weight the label is drawn in.
fn fit(text: &mut TextMeasurer, value: &str, max_width: f32, bold: bool) -> Option<String> {
    if max_width < 1.0 || value.is_empty() {
        return None;
    }
    if label_width(text, value, bold) <= max_width {
        return Some(value.to_string());
    }
    let dots = "...";
    if label_width(text, dots, bold) > max_width {
        return None;
    }
    let chars: Vec<char> = value.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let middle = (low + high).div_ceil(2);
        let mut candidate: String = chars[..middle].iter().collect();
        candidate.push_str(dots);
        if label_width(text, &candidate, bold) <= max_width {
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

/// The significant digits a value keeps in the SVG.
const VALUE_DIGITS: i32 = 6;

/// Format a node value with [`VALUE_DIGITS`] significant digits and no
/// exponent, so a tiny value such as `0.0004` does not print as `0` and a
/// large one keeps its integer digits. Trailing zeros are dropped.
fn fmt_value(value: f64) -> String {
    if !value.is_finite() || value == 0.0 {
        return "0".to_string();
    }
    let magnitude = value.abs().log10().floor() as i32;
    let decimals = (VALUE_DIGITS - 1 - magnitude).clamp(0, 15) as usize;
    let mut text = format!("{value:.decimals$}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" { "0".to_string() } else { text }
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

fn fill_opacity(node: &NodeLayout) -> f64 {
    node.attr("fillopacity")
        .or_else(|| node.attr("opacity"))
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(1.0)
}

fn is_bold(attrs: &[Attr], key: &str) -> bool {
    attrs
        .iter()
        .rev()
        .find(|attr| attr.key == key)
        .is_some_and(|attr| crate::core::flag(attr.value.as_deref()))
}

fn link_of<'a>(node: &'a NodeLayout, options: &RenderOptions) -> Option<&'a str> {
    node.attr("href")
        .filter(|href| !href.is_empty() && !options.no_external)
}

fn link_target(node: &NodeLayout) -> String {
    match node.attr("target") {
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

    #[test]
    fn the_root_is_yellow_and_the_rings_cycle_the_palette() {
        let svg = svg_of("sunburst { root \"All\"; A: 1; B: 1; C: 1; }");
        assert!(svg.contains(ROOT_FILL), "{svg}");
        for fill in &RING_FILLS[..3] {
            assert!(svg.contains(fill), "{fill} missing from {svg}");
        }
        assert!(svg.contains("swimflow-sunburst"), "{svg}");
    }

    #[test]
    fn every_node_has_a_label_and_a_title() {
        let svg =
            svg_of("sunburst { root \"All\"; Housing: 2 { Rent: 1; Utilities: 1; } Food: 1; }");
        for label in ["All", "Housing", "Rent", "Utilities", "Food"] {
            assert!(svg.contains(&format!(">{label}</text>")), "{label}: {svg}");
        }
        assert!(svg.contains("<title>Housing: 2</title>"), "{svg}");
    }

    #[test]
    fn a_nearly_full_ring_still_gets_its_label() {
        let svg = svg_of("sunburst { root \"All\"; Almost: 1000; Tiny: 1; }");
        assert!(svg.contains(">Almost</text>"), "{svg}");
    }

    #[test]
    fn a_tiny_segment_keeps_a_hidden_label_for_drill_down() {
        let ast = parse("sunburst { root \"All\"; Big: 1000; Tiny: 1; }").unwrap();
        let document = model::build(&ast).unwrap();
        let bundle = render_bundle(&document.diagrams[0], &RenderOptions::default(), None);
        let tiny = bundle
            .lines()
            .find(|line| line.contains("data-for=\"n2\""))
            .expect("the Tiny label");
        assert!(
            tiny.contains("data-hidden=\"true\" display=\"none\""),
            "{tiny}"
        );
        assert!(bundle.contains(">Tiny</text>"), "{bundle}");
        // A standalone file has no runtime to reveal it, so it keeps the
        // hidden label out of the SVG.
        let file = render(&document.diagrams[0], &RenderOptions::default());
        assert!(!file.contains("data-for=\"n2\""), "{file}");
    }

    #[test]
    fn colors_labels_links_and_targets_are_applied() {
        let svg = svg_of(
            "sunburst { A: 1 [label = Alpha, color = \"#cfe8ff\", textcolor = red, \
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
        let ast = parse("sunburst { A: 1 [href = \"https://example.com\"]; }").unwrap();
        let document = model::build(&ast).unwrap();
        let options = RenderOptions {
            no_external: true,
            ..RenderOptions::default()
        };
        assert!(!render(&document.diagrams[0], &options).contains("<a "));
    }

    #[test]
    fn a_long_label_is_truncated_with_three_dots() {
        let mut text = TextMeasurer::default_size();
        assert_eq!(
            fit(&mut text, "abcdefghij", 1_000.0, false).as_deref(),
            Some("abcdefghij")
        );
        let short = fit(&mut text, "a very long label", 35.0, false).unwrap();
        assert!(short.ends_with("..."), "{short:?}");
        assert!(!short.contains('…'), "{short:?}");
    }

    #[test]
    fn every_label_group_points_at_its_node() {
        let svg = svg_of("sunburst { A: 1 { A1: 1; } B: 1; }");
        for (id, depth) in [("n0", 0), ("n1", 1), ("n2", 2), ("n3", 1)] {
            assert!(
                svg.contains(&format!(
                    "class=\"sunburst-label sunburst-depth-{depth}-label\" data-for=\"{id}\""
                )),
                "{id}: {svg}"
            );
        }
    }

    #[test]
    fn nodes_carry_the_hierarchy_and_geometry() {
        let svg = svg_of("sunburst { A: 1 { A1: 1; } B: 1; }");
        assert!(svg.contains("data-id=\"n0\""), "{svg}");
        assert!(svg.contains("data-id=\"n1\""), "{svg}");
        assert!(svg.contains("data-parent=\"n0\""), "{svg}");
        assert!(svg.contains("data-parent=\"n1\""), "{svg}");
        assert!(svg.contains("data-depth=\"2\""), "{svg}");
        assert!(svg.contains("data-r1=\""), "{svg}");
    }

    #[test]
    fn the_first_segment_starts_at_the_top_and_runs_clockwise() {
        // The path starts on the outer arc at angle 0: straight above the
        // center.
        let d = arc_path(100, 100, 10, 50, 0.0, PI / 2.0);
        assert!(d.starts_with("M100,50 A50,50 0 0 1 150,100"), "{d}");
        assert_eq!(point(100, 100, 50, PI), (100.0, 150.0));
    }

    #[test]
    fn a_horizontal_label_fits_along_the_top_but_not_across_the_side() {
        // A ring from 100 to 120 around (0, 0) spanning a half circle on
        // either side of the label point.
        let top = (0.0, -110.0);
        assert!(box_fits(
            0.0, 0.0, 100.0, 120.0, -0.5, 0.5, top.0, top.1, 30.0, 8.0
        ));
        let side = (110.0, 0.0);
        let (start, end) = (PI / 2.0 - 0.5, PI / 2.0 + 0.5);
        assert!(!box_fits(
            0.0, 0.0, 100.0, 120.0, start, end, side.0, side.1, 30.0, 8.0
        ));
        assert!(box_fits(
            0.0, 0.0, 100.0, 120.0, start, end, side.0, side.1, 16.0, 8.0
        ));
        let width = fit_box_width(0.0, 0.0, 100.0, 120.0, start, end, side.0, side.1, 8.0);
        assert!(width > 10.0 && width < 20.0, "{width}");
    }

    #[test]
    fn a_bundle_label_carries_its_text_and_the_width_of_every_truncation() {
        let ast = parse("sunburst { root \"All\"; Food: 1; }").unwrap();
        let document = model::build(&ast).unwrap();
        let bundle = render_bundle(&document.diagrams[0], &RenderOptions::default(), None);
        let mut text = TextMeasurer::default_size();
        let widths = candidate_widths(&mut text, "Food", false);
        assert_eq!(widths.split(' ').count(), 5, "{widths}");
        assert!(
            bundle.contains(&format!("data-text=\"Food\" data-widths=\"{widths}\"")),
            "{bundle}"
        );
        assert!(bundle.contains("data-label-height=\""), "{bundle}");
        let file = render(&document.diagrams[0], &RenderOptions::default());
        assert!(!file.contains("data-widths"), "{file}");
    }

    #[test]
    fn a_bundle_draws_the_focus_ring_above_every_segment() {
        let ast = parse("sunburst { A: 1; B: 1; }").unwrap();
        let document = model::build(&ast).unwrap();
        let bundle = render_bundle(&document.diagrams[0], &RenderOptions::default(), None);
        let ring = bundle.find("class=\"sunburst-focus-ring\"").expect("ring");
        let last_node = bundle.rfind("class=\"sunburst-node").unwrap();
        let first_label = bundle.find("class=\"sunburst-label").unwrap();
        assert!(last_node < ring && ring < first_label, "{bundle}");
        let file = render(&document.diagrams[0], &RenderOptions::default());
        assert!(!file.contains("sunburst-focus-ring"), "{file}");
    }

    #[test]
    fn a_bold_label_is_measured_with_its_stroke() {
        let mut text = TextMeasurer::default_size();
        let regular = label_width(&mut text, "Groceries", false);
        assert!(label_width(&mut text, "Groceries", true) > regular);
        assert_eq!(
            fit(&mut text, "Groceries", regular, false).as_deref(),
            Some("Groceries")
        );
        let bold = fit(&mut text, "Groceries", regular, true).unwrap();
        assert!(bold.ends_with("..."), "{bold:?}");
    }

    #[test]
    fn values_keep_their_significant_digits() {
        assert_eq!(fmt_value(0.0004), "0.0004");
        assert_eq!(fmt_value(0.001234567), "0.00123457");
        assert_eq!(fmt_value(2.5), "2.5");
        assert_eq!(fmt_value(1500.0), "1500");
        assert_eq!(fmt_value(1234567.8), "1234568");
        assert_eq!(fmt_value(0.0), "0");
        let svg = svg_of("sunburst { A: .0004; B: 1; }");
        assert!(svg.contains("data-value=\"0.0004\""), "{svg}");
        assert!(svg.contains("<title>A: 0.0004</title>"), "{svg}");
    }

    #[test]
    fn a_single_child_fills_the_whole_ring() {
        let svg = svg_of("sunburst { A: 1; }");
        assert!(svg.contains("fill-rule=\"evenodd\""), "{svg}");
    }
}
