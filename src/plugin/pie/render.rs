//! Rendering: the pie layout -> SVG.
//!
//! The drawing uses the shared core primitives (`crate::core::svg`) and the
//! palette of the sunburst: slices cycle through the soft lane colours,
//! outlines and text are black. A slice's label sits in the middle of the
//! wedge, shortened with `...` when it does not fit; the legend block lists
//! every slice with its colour, value and percent on the side of the circle
//! its `position` names, under a heading when `title` gives it one.

use std::f64::consts::{PI, TAU};

use crate::core::attr::paint;
use crate::core::geom::PixelBox;
use crate::core::svg::{self, TextAlign, TextStyle};
use crate::plugin::sunburst::render::fit_box_width;
use crate::render::RenderOptions;
use crate::text::TextMeasurer;

use super::ast::{Attr, attr_value};
use super::layout::{Layout, LegendLayout, ShowValue, SliceLayout};
use super::model::Diagram;

/// Default fills of the slices; the list repeats.
const SLICE_FILLS: &[&str] = &[
    "#cfe8ff", "#d9f2d9", "#fde0d0", "#fff3bf", "#e8f3ff", "#f3e8ff",
];
/// Default outline.
const NODE_LINE: &str = "#000000";
/// Default text color.
const TEXT_COLOR: &str = "#000000";
/// The outline width of a slice and a legend swatch.
const NODE_STROKE_WIDTH: i32 = 1;
/// The share of the line height a label needs inside its slice.
const LABEL_HEIGHT: f32 = 0.9;

/// Render a pie as an SVG document.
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

    out.push_str(&format!(
        "<g class=\"swimflow-pie\" data-cx=\"{}\" data-cy=\"{}\" \
         data-radius=\"{}\" data-hole=\"{}\">\n",
        layout.cx, layout.cy, layout.radius, layout.hole
    ));
    for (index, slice) in layout.slices.iter().enumerate() {
        draw_slice(&mut out, &layout, slice, index, options);
    }
    if layout.hole > 0 {
        draw_center(&mut out, &mut text, &layout, diagram, options);
    }
    for (index, slice) in layout.slices.iter().enumerate() {
        draw_label(&mut out, &mut text, &layout, slice, index, options);
    }
    if let Some(legend) = &layout.legend {
        if let Some(title) = legend.title.as_ref() {
            draw_legend_title(&mut out, &mut text, legend, title, options);
        }
        for (index, slice) in layout.slices.iter().enumerate() {
            draw_legend_row(&mut out, &mut text, legend, slice, index, options);
        }
    }
    out.push_str("</g>\n");

    svg::close_document(&mut out);
    out
}

fn slice_id(index: usize) -> String {
    format!("n{index}")
}

fn default_fill(index: usize) -> &'static str {
    SLICE_FILLS[index % SLICE_FILLS.len()]
}

fn draw_slice(
    out: &mut String,
    layout: &Layout,
    slice: &SliceLayout,
    index: usize,
    options: &RenderOptions,
) {
    out.push_str(&format!(
        "<g class=\"pie-slice\" data-id=\"{}\" data-value=\"{}\" data-percent=\"{}\" \
         data-angle-start=\"{}\" data-angle-end=\"{}\">\n",
        slice_id(index),
        fmt_value(slice.value),
        fmt_percent(slice.percent),
        svg::fmt(slice.angle_start as f32),
        svg::fmt(slice.angle_end as f32),
    ));

    let href = link_of(slice, options.no_external);
    if let Some(href) = href {
        out.push_str(&format!(
            "<a href=\"{}\"{}>\n",
            svg::escape_xml(href),
            link_target(slice)
        ));
    }

    let fill = paint(slice.attr("color"), default_fill(index));
    let stroke = paint(slice.attr("linecolor"), NODE_LINE);
    let opacity = fill_opacity(slice);
    let extra = format!(
        " stroke-width=\"{NODE_STROKE_WIDTH}\" fill-opacity=\"{}\"{}",
        svg::fmt(opacity as f32),
        svg::dash_style(slice.attr("style"))
    );

    let full = slice.span() >= TAU - 1e-6;
    if full && layout.hole == 0 {
        svg::circle(
            out,
            layout.cx,
            layout.cy,
            layout.radius,
            fill,
            stroke,
            &extra,
        );
    } else {
        let d = wedge_path(
            layout.cx,
            layout.cy,
            layout.radius,
            layout.hole,
            slice.angle_start,
            slice.angle_end,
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
        svg::escape_xml(&format!(
            "{}: {} ({}%)",
            slice.label,
            fmt_value(slice.value),
            fmt_percent(slice.percent)
        ))
    ));
}

/// The path of one slice: a wedge from the center (or from the donut hole)
/// between two radii. Angles are radians, clockwise from the top.
fn wedge_path(cx: i32, cy: i32, radius: i32, hole: i32, start: f64, end: f64) -> String {
    let (x0, y0) = point(cx, cy, radius, start);
    let (x1, y1) = point(cx, cy, radius, end);
    if end - start >= TAU - 1e-6 {
        // A full ring: two circles, the inner one wound the other way.
        let (xm, ym) = point(cx, cy, radius, start + PI);
        let (ix0, iy0) = point(cx, cy, hole, start);
        let (ixm, iym) = point(cx, cy, hole, start + PI);
        return format!(
            "M{},{} A{},{} 0 1 1 {},{} A{},{} 0 1 1 {},{} Z \
             M{},{} A{},{} 0 1 0 {},{} A{},{} 0 1 0 {},{} Z",
            svg::fmt(x0),
            svg::fmt(y0),
            radius,
            radius,
            svg::fmt(xm),
            svg::fmt(ym),
            radius,
            radius,
            svg::fmt(x0),
            svg::fmt(y0),
            svg::fmt(ix0),
            svg::fmt(iy0),
            hole,
            hole,
            svg::fmt(ixm),
            svg::fmt(iym),
            hole,
            hole,
            svg::fmt(ix0),
            svg::fmt(iy0),
        );
    }
    let large = if end - start > PI { 1 } else { 0 };
    if hole <= 0 {
        format!(
            "M{},{} L{},{} A{},{} 0 {large} 1 {},{} Z",
            cx,
            cy,
            svg::fmt(x0),
            svg::fmt(y0),
            radius,
            radius,
            svg::fmt(x1),
            svg::fmt(y1),
        )
    } else {
        let (ix1, iy1) = point(cx, cy, hole, end);
        let (ix0, iy0) = point(cx, cy, hole, start);
        format!(
            "M{},{} A{},{} 0 {large} 1 {},{} L{},{} A{},{} 0 {large} 0 {},{} Z",
            svg::fmt(x0),
            svg::fmt(y0),
            radius,
            radius,
            svg::fmt(x1),
            svg::fmt(y1),
            svg::fmt(ix1),
            svg::fmt(iy1),
            hole,
            hole,
            svg::fmt(ix0),
            svg::fmt(iy0),
        )
    }
}

/// The point at `radius` and `angle`, clockwise from the top (12 o'clock),
/// the same convention as the sunburst.
fn point(cx: i32, cy: i32, radius: i32, angle: f64) -> (f32, f32) {
    (
        cx as f32 + radius as f32 * angle.sin() as f32,
        cy as f32 - radius as f32 * angle.cos() as f32,
    )
}

/// The label and the total in the hole of a donut.
fn draw_center(
    out: &mut String,
    text: &mut TextMeasurer,
    layout: &Layout,
    diagram: &Diagram,
    options: &RenderOptions,
) {
    let line_height = text.line_height();
    if (layout.hole as f32) < line_height * 1.5 {
        return;
    }
    let bold = is_bold(&diagram.root_attrs, "bold");
    let color = paint(attr_value(&diagram.root_attrs, "textcolor"), TEXT_COLOR);
    let half = layout.hole as f32 * 0.85;
    let label_box = PixelBox {
        x1: (layout.cx as f32 - half) as i32,
        y1: (layout.cy as f32 - 1.5 * line_height) as i32,
        x2: (layout.cx as f32 + half) as i32,
        y2: (layout.cy as f32 - 0.5 * line_height) as i32,
    };
    let value_box = PixelBox {
        x1: label_box.x1,
        y1: (layout.cy as f32 + 0.5 * line_height) as i32,
        x2: label_box.x2,
        y2: (layout.cy as f32 + 1.5 * line_height) as i32,
    };
    let value = fmt_value(diagram.total);

    out.push_str("<g class=\"pie-center\">\n");
    let style = TextStyle {
        color,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Center,
        underline: false,
        bold,
    };
    if let Some(label) = fit(text, &diagram.label, half * 2.0, bold) {
        svg::draw_text(out, text, &label_box, &label, &style);
    }
    if let Some(value) = fit(text, &value, half * 2.0, bold) {
        svg::draw_text(out, text, &value_box, &value, &style);
    }
    out.push_str("</g>\n");
}

/// Draw the label inside a slice: the name, and the value or percent when the
/// diagram asks for it. A slice too thin for the text shows nothing; the
/// legend below the circle lists it anyway.
fn draw_label(
    out: &mut String,
    text: &mut TextMeasurer,
    layout: &Layout,
    slice: &SliceLayout,
    index: usize,
    options: &RenderOptions,
) {
    let line_height = text.line_height();
    let bold = is_bold(&slice.attrs, "bold");
    let full = slice.span() >= TAU - 1e-6;

    let (x, y) = if full {
        (layout.cx as f32, layout.cy as f32)
    } else {
        let radius = if layout.hole > 0 {
            (layout.hole + layout.radius) as f32 / 2.0
        } else {
            layout.radius as f32 * 0.6
        };
        let angle = slice.middle_angle();
        (
            layout.cx as f32 + radius * angle.sin() as f32,
            layout.cy as f32 - radius * angle.cos() as f32,
        )
    };

    let fit_width = fit_box_width(
        layout.cx as f64,
        layout.cy as f64,
        layout.hole as f64,
        layout.radius as f64,
        slice.angle_start,
        slice.angle_end,
        x as f64,
        y as f64,
        (line_height * LABEL_HEIGHT) as f64,
    ) as f32
        * 0.95;
    if fit_width < 6.0 {
        return;
    }

    let value = match effective_show_value(layout, slice) {
        ShowValue::None => String::new(),
        ShowValue::Value => format!(" {}", fmt_value(slice.value)),
        ShowValue::Percent => format!(" {}%", fmt_percent(slice.percent)),
    };
    let label = match fit(text, &format!("{}{value}", slice.label), fit_width, bold) {
        Some(label) => label,
        None => match fit(text, &slice.label, fit_width, bold) {
            Some(label) => label,
            None => return,
        },
    };

    let half = fit_width / 2.0;
    let box_ = PixelBox {
        x1: (x - half) as i32,
        y1: (y - line_height / 2.0) as i32,
        x2: (x + half) as i32,
        y2: (y + line_height / 2.0) as i32,
    };
    if box_.width() < 4 || box_.height() < 4 {
        return;
    }

    let color = paint(slice.attr("textcolor"), TEXT_COLOR);
    let href = link_of(slice, options.no_external);
    let style = TextStyle {
        color,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Center,
        underline: false,
        bold,
    };
    out.push_str(&format!(
        "<g class=\"pie-label\" data-for=\"{}\">\n",
        slice_id(index)
    ));
    if let Some(href) = href {
        out.push_str(&format!(
            "<a href=\"{}\"{}>\n",
            svg::escape_xml(href),
            link_target(slice)
        ));
    }
    svg::draw_text(out, text, &box_, &label, &style);
    if href.is_some() {
        out.push_str("</a>\n");
    }
    out.push_str("</g>\n");
}

/// Draw the heading of the legend block: the text of `legend [title = …]`,
/// above its rows and shortened the way a row label is.
fn draw_legend_title(
    out: &mut String,
    text: &mut TextMeasurer,
    legend: &LegendLayout,
    title: &str,
    options: &RenderOptions,
) {
    if legend.title_height == 0 || legend.text_width < 6 {
        return;
    }
    let box_ = PixelBox {
        x1: legend.text_x,
        y1: legend.y - legend.title_height,
        x2: legend.text_x + legend.text_width,
        y2: legend.y,
    };
    if box_.height() < 4 {
        return;
    }
    let style = TextStyle {
        color: TEXT_COLOR,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Left,
        underline: false,
        bold: false,
    };
    out.push_str("<g class=\"pie-legend-title\">\n");
    if let Some(fitted) = fit(text, title, box_.width() as f32, false) {
        svg::draw_text(out, text, &box_, &fitted, &style);
    }
    out.push_str("</g>\n");
}

/// Draw one legend row: a colour swatch and `name: value (percent%)`.
fn draw_legend_row(
    out: &mut String,
    text: &mut TextMeasurer,
    legend: &LegendLayout,
    slice: &SliceLayout,
    index: usize,
    options: &RenderOptions,
) {
    let center_y = legend.y + index as i32 * legend.row_height + legend.row_height / 2;
    let swatch = PixelBox {
        x1: legend.x,
        y1: center_y - legend.swatch / 2,
        x2: legend.x + legend.swatch,
        y2: center_y + legend.swatch / 2,
    };
    let fill = paint(slice.attr("color"), default_fill(index));
    let stroke = paint(slice.attr("linecolor"), NODE_LINE);

    out.push_str(&format!(
        "<g class=\"pie-legend-item\" data-for=\"{}\">\n",
        slice_id(index)
    ));
    svg::rect(
        out,
        &swatch,
        fill,
        stroke,
        &format!(
            " stroke-width=\"{NODE_STROKE_WIDTH}\"{}",
            svg::dash_style(slice.attr("style"))
        ),
    );
    if legend.text_width >= 6 {
        let bold = is_bold(&slice.attrs, "bold");
        let text_value = format!(
            "{}: {} ({}%)",
            slice.label,
            fmt_value(slice.value),
            fmt_percent(slice.percent)
        );
        if let Some(label) = fit(text, &text_value, legend.text_width as f32, bold) {
            let box_ = PixelBox {
                x1: legend.text_x,
                y1: center_y - legend.row_height / 2,
                x2: legend.text_x + legend.text_width,
                y2: center_y + legend.row_height / 2,
            };
            let color = paint(slice.attr("textcolor"), TEXT_COLOR);
            let style = TextStyle {
                color,
                text_as_paths: options.text_as_paths,
                align: TextAlign::Left,
                underline: false,
                bold,
            };
            svg::draw_text(out, text, &box_, &label, &style);
        }
    }
    out.push_str("</g>\n");
}

/// The value a slice's label shows: its own `showvalue` attribute when it has
/// one, the diagram's default otherwise.
fn effective_show_value(layout: &Layout, slice: &SliceLayout) -> ShowValue {
    match slice.attr("showvalue") {
        Some(value) if !crate::core::flag(Some(value)) => ShowValue::None,
        Some(value) if value.eq_ignore_ascii_case("value") => ShowValue::Value,
        Some(_) => ShowValue::Percent,
        None => layout.show_value,
    }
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

/// Format a value with [`VALUE_DIGITS`] significant digits and no exponent.
/// Trailing zeros are dropped.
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

/// Format a percentage with one decimal; `25.0%` is written `25%`.
fn fmt_percent(percent: f64) -> String {
    if !percent.is_finite() {
        return "0".to_string();
    }
    let mut text = format!("{percent:.1}");
    if text.ends_with(".0") {
        text.truncate(text.len() - 2);
    }
    text
}

fn fill_opacity(slice: &SliceLayout) -> f64 {
    slice
        .attr("fillopacity")
        .or_else(|| slice.attr("opacity"))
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

fn link_of(slice: &SliceLayout, no_external: bool) -> Option<&str> {
    slice
        .attr("href")
        .filter(|href| !href.is_empty() && !no_external)
}
fn link_target(slice: &SliceLayout) -> String {
    match slice.attr("target") {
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
    fn the_slices_cycle_the_palette() {
        let svg = svg_of("pie { A: 1; B: 1; C: 1; }");
        for fill in &SLICE_FILLS[..3] {
            assert!(svg.contains(fill), "{fill} missing from {svg}");
        }
        assert!(svg.contains("swimflow-pie"), "{svg}");
        assert_eq!(svg.matches("class=\"pie-slice\"").count(), 3, "{svg}");
    }

    #[test]
    fn every_slice_has_a_label_a_title_and_a_legend_row() {
        let svg = svg_of("pie { Rent: 1200; Food: 600; }");
        assert!(svg.contains(">Rent 66.7%</text>"), "{svg}");
        assert!(svg.contains("<title>Rent: 1200 (66.7%)</title>"), "{svg}");
        assert_eq!(svg.matches("class=\"pie-legend-item\"").count(), 2, "{svg}");
        assert!(svg.contains(">Rent: 1200 (66.7%)</text>"), "{svg}");
    }

    #[test]
    fn a_thin_slice_keeps_its_label_out_of_the_wedge() {
        // One slice of a millionth of the circle cannot hold any text.
        let svg = svg_of("pie { Huge: 1000000; Tiny: 1; }");
        assert_eq!(svg.matches("class=\"pie-label\"").count(), 1, "{svg}");
        // ...but the legend still lists it.
        assert!(
            svg.contains(">Tiny: 1 (0%)</text>") || svg.contains(">Tiny: 1 (0.0%)</text>"),
            "{svg}"
        );
    }

    #[test]
    fn showvalue_changes_the_in_wedge_label() {
        let svg = svg_of("pie { showvalue = false; A: 3; B: 1; }");
        assert!(svg.contains(">A</text>"), "{svg}");
        assert!(!svg.contains(">A 75%"), "{svg}");

        let svg = svg_of("pie { showvalue = value; A: 3; B: 1; }");
        assert!(svg.contains(">A 3</text>"), "{svg}");

        let svg = svg_of("pie { A: 3 [showvalue = false]; B: 1; }");
        assert!(svg.contains(">B 25%</text>"), "{svg}");
    }

    #[test]
    fn a_single_slice_is_one_circle() {
        let svg = svg_of("pie { Only: 5; }");
        assert!(svg.contains("<circle"), "{svg}");
        assert!(svg.contains(">Only 100%</text>"), "{svg}");
    }

    #[test]
    fn a_donut_draws_a_ring_and_a_center() {
        let svg = svg_of("pie Budget { donut = true; root \"Total\"; A: 2; B: 2; }");
        assert!(svg.contains("class=\"pie-center\""), "{svg}");
        assert!(svg.contains(">Total</text>"), "{svg}");
        assert!(svg.contains(">4</text>"), "{svg}");
        // No slice is a plain circle: the hole makes it a ring.
        assert!(!svg.contains("<circle"), "{svg}");
    }

    #[test]
    fn legend_false_draws_no_rows() {
        let svg = svg_of("pie { legend = false; A: 1; }");
        assert!(!svg.contains("pie-legend-item"), "{svg}");
    }

    #[test]
    fn a_heading_sits_above_the_rows_of_a_side_legend() {
        let svg = svg_of("pie { legend [title = \"By month\", position = right]; A: 3; B: 1; }");
        assert!(svg.contains("class=\"pie-legend-title\""), "{svg}");
        assert!(svg.contains(">By month</text>"), "{svg}");
        assert_eq!(svg.matches("class=\"pie-legend-item\"").count(), 2, "{svg}");
        // A pie without the statement draws its block without a heading.
        assert!(!svg_of("pie { A: 1; }").contains("pie-legend-title"));
    }

    #[test]
    fn colors_links_and_targets_are_applied() {
        let svg = svg_of(
            "pie { A: 1 [color = \"#cfe8ff\", textcolor = red, linecolor = blue, \
             fillopacity = 0.3, href = \"https://example.com\", target = _blank, \
             bold, style = dashed]; }",
        );
        assert!(svg.contains("fill=\"#cfe8ff\""), "{svg}");
        assert!(svg.contains("stroke=\"blue\""), "{svg}");
        assert!(svg.contains("fill-opacity=\"0.3\""), "{svg}");
        assert!(svg.contains("stroke-dasharray"), "{svg}");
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
        let ast = parse("pie { A: 1 [href = \"https://example.com\"]; }").unwrap();
        let document = model::build(&ast).unwrap();
        let options = RenderOptions {
            no_external: true,
            ..RenderOptions::default()
        };
        assert!(!render(&document.diagrams[0], &options).contains("<a "));
    }

    #[test]
    fn the_wedge_path_starts_at_the_top_and_runs_clockwise() {
        let d = wedge_path(100, 100, 50, 0, 0.0, PI / 2.0);
        assert!(
            d.starts_with("M100,100 L100,50 A50,50 0 0 1 150,100"),
            "{d}"
        );
        assert_eq!(point(100, 100, 50, PI), (100.0, 150.0));
    }

    #[test]
    fn a_donut_wedge_carries_its_inner_arc() {
        let d = wedge_path(100, 100, 50, 20, 0.0, PI / 2.0);
        assert!(
            d.starts_with("M100,50 A50,50 0 0 1 150,100 L120,100 A20,20 0 0 0 100,80"),
            "{d}"
        );
    }

    #[test]
    fn percents_drop_a_trailing_zero() {
        assert_eq!(fmt_percent(66.66666), "66.7");
        assert_eq!(fmt_percent(25.0), "25");
        assert_eq!(fmt_percent(0.0001), "0");
    }

    #[test]
    fn values_keep_their_significant_digits() {
        assert_eq!(fmt_value(0.0004), "0.0004");
        assert_eq!(fmt_value(1500.0), "1500");
        assert_eq!(fmt_value(0.0), "0");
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
    fn the_svg_is_deterministic() {
        let source = "pie { A: 2; B: 3; C: 4; }";
        assert_eq!(svg_of(source), svg_of(source));
    }
}
