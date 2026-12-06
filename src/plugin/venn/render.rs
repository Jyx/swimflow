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
    draw_label(out, text, &layout.center, &layout.center, 0, true, options);
    for (index, circle) in layout.circles.iter().enumerate() {
        draw_label(out, text, circle, &layout.center, index + 1, false, options);
    }
}

fn draw_label(
    out: &mut String,
    text: &mut TextMeasurer,
    circle: &CircleLayout,
    center: &CircleLayout,
    index: usize,
    is_center: bool,
    options: &RenderOptions,
) {
    let line_height = text.line_height();
    let (anchor_x, anchor_y, max_width) = if is_center {
        (
            circle.cx as f32,
            circle.cy as f32,
            (circle.radius as f32 * 1.5).max(1.0),
        )
    } else {
        // Push the label outwards, away from the inner circle, so it sits in
        // the part of the outer circle that the center does not cover.
        let dx = (circle.cx - center.cx) as f32;
        let dy = (circle.cy - center.cy) as f32;
        let distance = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = if distance > 0.0 {
            (dx / distance, dy / distance)
        } else {
            (0.0, -1.0)
        };
        let offset = circle.radius as f32 * 0.35;
        (
            circle.cx as f32 + ux * offset,
            circle.cy as f32 + uy * offset,
            (circle.radius as f32 * 1.2).max(1.0),
        )
    };

    // Bold glyphs are outlined, which makes them a little wider than measured.
    let bold = is_bold(circle);
    let fit_width = if bold { max_width - 1.0 } else { max_width };
    let Some(label) = fit(text, &circle.label, fit_width) else {
        return;
    };
    let half_height = (line_height / 2.0).ceil() as i32;
    let half_width = (max_width / 2.0).ceil() as i32;
    let box_ = PixelBox {
        x1: anchor_x as i32 - half_width,
        y1: anchor_y as i32 - half_height,
        x2: anchor_x as i32 + half_width,
        y2: anchor_y as i32 + half_height,
    };

    let color = paint(circle.attr("textcolor"), TEXT_COLOR);
    let href = link_of(circle, options);
    let style = TextStyle {
        color: &color,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Center,
        underline: href.is_some(),
        bold,
    };
    out.push_str(&format!(
        "<g class=\"venn-label venn-{}-label\" data-for=\"{}\">\n",
        if is_center { "center" } else { "circle" },
        node_id(index)
    ));
    if let Some(href) = href {
        out.push_str(&format!(
            "<a href=\"{}\"{}>\n",
            svg::escape_xml(href),
            link_target(circle)
        ));
    }
    svg::draw_text(out, text, &box_, &label, &style);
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
}
