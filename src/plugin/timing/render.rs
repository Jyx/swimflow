//! Rendering: the timing layout -> SVG.
//!
//! The palette is the one of the other diagram types: the waveform is a black
//! polyline through the rails of its row, `Z` runs along the middle rail, and
//! an `X` or bus segment is a hexagon between the rails (grey for `X`, the
//! lane-header yellow for a bus value), and a marker is a dashed grey line with its label on top. A signal
//! may override its colours with `color` and `textcolor`.
//!
//! The diagram is static: there is no runtime and no toolbar.

use crate::core::geom::PixelBox;
use crate::core::svg::{self, TextAlign, TextStyle};
use crate::render::RenderOptions;
use crate::text::TextMeasurer;

use super::ast::{Kind, Level};
use super::layout::{self, Layout, MarkerGeom, RegionGeom, RowGeom};
use super::model::{self, Diagram};

/// The waveform and the box outlines.
const LINE: &str = "#000000";
/// The fill of an `X` (unknown) segment.
const UNKNOWN_FILL: &str = "#d9d9d9";
/// How far the ends of an `X` or bus segment slant, in pixels.
const SLANT: i32 = 4;
/// The fill of a bus value box.
const BUS_FILL: &str = "#ffff99";
/// The band behind every other row, the grid lines and the axis text.
const BAND_FILL: &str = "#f4f6f8";
const GRID_COLOR: &str = "#e3e3e3";
const AXIS_TEXT: &str = "#777777";
/// The default colour and opacity of a region.
const REGION_COLOR: &str = "#4a90d9";
const REGION_OPACITY: f32 = 0.18;
/// The marker line.
const MARKER: &str = "#555555";
/// The text colour.
const TEXT_COLOR: &str = "#000000";
/// The outline drawn under the marker labels.
const HALO_COLOR: &str = "#ffffff";
const HALO_WIDTH: i32 = 3;
const HALO_OPACITY: &str = "0.85";
/// The stroke width of a waveform.
const WAVE_WIDTH: i32 = 2;

/// Render a timing diagram as an SVG document.
pub fn render(diagram: &Diagram, options: &RenderOptions) -> String {
    let mut text = TextMeasurer::from_spec(&options.font);
    let layout = layout::layout(diagram, &mut text);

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

    // A title and a short description for screen readers and file browsers.
    out.push_str(&format!(
        "<title>{}</title>\n<desc>{}</desc>\n",
        svg::escape_xml(diagram.id.as_deref().unwrap_or("Timing diagram")),
        svg::escape_xml(&describe(diagram))
    ));
    out.push_str("<g class=\"swimflow-timing\">\n");
    draw_background(&mut out, &mut text, &layout, diagram.unit(), options);
    for (index, region) in layout.regions.iter().enumerate() {
        draw_region(&mut out, &mut text, region, index, diagram.unit(), options);
    }
    for (index, row) in layout.rows.iter().enumerate() {
        draw_signal(
            &mut out,
            &mut text,
            row,
            index,
            &layout,
            diagram.unit(),
            options,
        );
    }
    for (index, marker) in layout.markers.iter().enumerate() {
        draw_marker(&mut out, &mut text, marker, index, options);
    }
    out.push_str("</g>\n");

    svg::close_document(&mut out);
    out
}

/// Draw what sits behind the waveforms: a faint band on every other row, so
/// the eye can follow a label to its waveform, the faded grid lines, and the
/// time axis under the rows.
fn draw_background(
    out: &mut String,
    text: &mut TextMeasurer,
    layout: &Layout,
    unit: &str,
    options: &RenderOptions,
) {
    out.push_str("<g class=\"timing-bands\">\n");
    for row in layout.rows.iter().skip(1).step_by(2) {
        let band = PixelBox {
            x1: layout.label_x,
            y1: row.y,
            x2: layout.plot_end,
            y2: row.y + layout::ROW_HEIGHT,
        };
        svg::rect(out, &band, BAND_FILL, "none", "");
    }
    out.push_str("</g>\n");

    if layout.grid.is_empty() {
        return;
    }
    out.push_str(&format!(
        "<g class=\"timing-grid\" stroke=\"{GRID_COLOR}\" stroke-width=\"1\">\n"
    ));
    for line in &layout.grid {
        out.push_str(&format!(
            "<line x1=\"{x}\" y1=\"{}\" x2=\"{x}\" y2=\"{}\"/>\n",
            layout.top,
            layout.bottom,
            x = line.x
        ));
    }
    out.push_str("</g>\n");

    // The axis: the time under every labelled grid line, the unit after the
    // last one.
    out.push_str("<g class=\"timing-axis\">\n");
    let style = TextStyle {
        color: AXIS_TEXT,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Center,
        underline: false,
        bold: false,
    };
    let height = text.line_height().ceil() as i32;
    let last = layout.grid.iter().rposition(|line| line.labelled);
    for (index, line) in layout.grid.iter().enumerate() {
        if !line.labelled {
            continue;
        }
        let mut label = model::format_number(line.at);
        if Some(index) == last && !unit.is_empty() {
            label = format!("{label} {unit}");
        }
        let width = text.measure(&label, None).width.ceil() as i32 + 2;
        // Keep the label on the canvas when it sits at an edge.
        let x1 = (line.x - width / 2).clamp(0, (layout.width - width).max(0));
        let box_ = PixelBox {
            x1,
            y1: layout.axis_y,
            x2: x1 + width,
            y2: layout.axis_y + height,
        };
        svg::draw_text(out, text, &box_, &label, &style);
    }
    out.push_str("</g>\n");
}

/// Draw one region: a translucent box over each run of its rows, with its
/// label in the band on top in the region colour.
fn draw_region(
    out: &mut String,
    text: &mut TextMeasurer,
    region: &RegionGeom,
    index: usize,
    unit: &str,
    options: &RenderOptions,
) {
    let color = paint(region.attr("color"), REGION_COLOR);
    let opacity = region
        .attr("opacity")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(REGION_OPACITY, |v| v.clamp(0.0, 1.0));
    let unit = if unit.is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    out.push_str(&format!(
        "<g class=\"timing-region\" data-id=\"r{index}\" data-from=\"{}\" data-to=\"{}\">\n\
         <title>{}</title>\n",
        model::format_number(region.from),
        model::format_number(region.to),
        svg::escape_xml(&format!(
            "{}: {}{unit} to {}{unit}",
            region.label,
            model::format_number(region.from),
            model::format_number(region.to)
        ))
    ));
    for &(y1, y2) in &region.runs {
        let box_ = PixelBox {
            x1: region.x0,
            y1,
            x2: region.x1,
            y2,
        };
        let extra = format!(" fill-opacity=\"{}\"", svg::fmt(opacity));
        svg::rect(out, &box_, &color, "none", &extra);
    }

    // The label sits in the top band, centred over the region and kept on
    // the canvas; it takes the region colour unless `textcolor` says
    // otherwise.
    if !region.label.is_empty() && !region.runs.is_empty() {
        let box_ = region.label_box;
        let label_color = paint(region.attr("textcolor"), &color);
        let style = TextStyle {
            color: &label_color,
            text_as_paths: options.text_as_paths,
            align: TextAlign::Center,
            underline: false,
            bold: true,
        };
        svg::draw_text(out, text, &box_, &region.label, &style);
    }
    out.push_str("</g>\n");
}

/// The `<desc>` of the document.
fn describe(diagram: &Diagram) -> String {
    let signals = diagram.signals.len();
    let mut desc = format!(
        "Timing diagram with {signals} {}",
        if signals == 1 { "signal" } else { "signals" }
    );
    let markers = diagram.markers.len();
    if markers > 0 {
        desc.push_str(&format!(
            " and {markers} {}",
            if markers == 1 { "marker" } else { "markers" }
        ));
    }
    desc.push('.');
    let unit = diagram.unit();
    if !unit.is_empty() {
        desc.push_str(&format!(" Times are in {unit}."));
    }
    desc
}

fn signal_id(index: usize) -> String {
    format!("s{index}")
}

fn marker_id(index: usize) -> String {
    format!("m{index}")
}

/// Draw one signal: its label, its waveform and its boxes.
fn draw_signal(
    out: &mut String,
    text: &mut TextMeasurer,
    row: &RowGeom,
    index: usize,
    layout: &Layout,
    unit: &str,
    options: &RenderOptions,
) {
    let kind = match row.kind {
        Kind::Clock => "clock",
        Kind::Wave => "wave",
    };
    out.push_str(&format!(
        "<g class=\"timing-signal\" data-id=\"{}\" data-kind=\"{kind}\" \
         data-label=\"{}\">\n",
        signal_id(index),
        svg::escape_xml(&row.label)
    ));

    // The label, right-aligned in the gutter.
    let room = (layout.label_w - 2).max(4) as f32;
    if let Some(label) = layout::fit(text, &row.label, room) {
        let half = (text.line_height() / 2.0) as i32;
        let box_ = PixelBox {
            x1: layout.label_x + 4,
            y1: row.mid - half,
            x2: layout.plot_x - 6,
            y2: row.mid + half,
        };
        let color = paint(row.attr("textcolor"), TEXT_COLOR);
        let style = TextStyle {
            color: &color,
            text_as_paths: options.text_as_paths,
            align: TextAlign::Right,
            underline: false,
            bold: false,
        };
        out.push_str("<g class=\"timing-label\">\n");
        svg::draw_text(out, text, &box_, &label, &style);
        out.push_str("</g>\n");
    }

    // The waveform: a polyline through the rails. A box segment runs through
    // the middle of its row; the box (drawn after the path) covers that part.
    let points: Vec<(i32, i32)> = row
        .segments
        .iter()
        .flat_map(|seg| {
            let y = match seg.level {
                Level::Low => row.low,
                Level::High => row.high,
                Level::Unknown | Level::HiZ | Level::Bus(_) => row.mid,
            };
            [(seg.x0, y), (seg.x1, y)]
        })
        .collect();
    let color = paint(row.attr("color"), LINE);
    let style = format!(" stroke-width=\"{WAVE_WIDTH}\"");
    svg::path(out, &points, &color, &style);

    // The X and bus segments are hexagons between the rails, as in a
    // datasheet: the slanted ends of two neighbours cross at the middle, which
    // shows where the value changes. Z is just the line at the middle rail.
    let text_color = paint(row.attr("textcolor"), TEXT_COLOR);
    for seg in &row.segments {
        let (fill, value) = match &seg.level {
            Level::Unknown => (UNKNOWN_FILL, None),
            Level::Bus(text) => (BUS_FILL, Some(text.as_str())),
            Level::Low | Level::High | Level::HiZ => continue,
        };
        let fill = paint(seg.fill.as_deref(), fill);
        let slant = SLANT.min((seg.x1 - seg.x0) / 2);
        let points = [
            (seg.x0, row.mid),
            (seg.x0 + slant, row.high),
            (seg.x1 - slant, row.high),
            (seg.x1, row.mid),
            (seg.x1 - slant, row.low),
            (seg.x0 + slant, row.low),
        ];
        let points: Vec<String> = points.iter().map(|(x, y)| format!("{x},{y}")).collect();
        out.push_str(&format!(
            "<polygon class=\"timing-box\" points=\"{}\" fill=\"{fill}\" \
             stroke=\"{color}\" stroke-width=\"1\"/>\n",
            points.join(" ")
        ));
        let Some(value) = value else { continue };
        let box_ = PixelBox {
            x1: seg.x0 + slant,
            y1: row.high,
            x2: seg.x1 - slant,
            y2: row.low,
        };
        let room = (box_.width() - 2).max(1) as f32;
        if let Some(value) = layout::fit(text, value, room) {
            let style = TextStyle {
                color: &text_color,
                text_as_paths: options.text_as_paths,
                align: TextAlign::Center,
                underline: false,
                bold: false,
            };
            svg::draw_text(out, text, &box_, &value, &style);
        }
    }

    draw_hover(out, row, unit);
    out.push_str(&format!(
        "<title>{}</title>\n</g>\n",
        svg::escape_xml(&row.label)
    ));
}

/// Invisible areas over the segments of a hand-written waveform, each with a
/// `<title>`, so hovering a segment shows its level and its times in any SVG
/// viewer, without a runtime. A clock gets one area that tells its period.
fn draw_hover(out: &mut String, row: &RowGeom, unit: &str) {
    let time = |t: f64| {
        let t = model::format_number(t);
        if unit.is_empty() {
            t
        } else {
            format!("{t} {unit}")
        }
    };
    let area = |out: &mut String, x0: i32, x1: i32, tip: &str| {
        out.push_str(&format!(
            "<rect class=\"timing-hover\" x=\"{x0}\" y=\"{}\" width=\"{}\" height=\"{}\" \
             fill=\"#000000\" fill-opacity=\"0\"><title>{}</title></rect>\n",
            row.y,
            (x1 - x0).max(1),
            layout::ROW_HEIGHT,
            svg::escape_xml(tip)
        ));
    };
    if let Some(period) = row.period {
        let (Some(first), Some(last)) = (row.segments.first(), row.segments.last()) else {
            return;
        };
        let tip = format!(
            "{}: clock, period {}, {} to {}",
            row.label,
            time(period),
            time(first.from),
            time(last.to)
        );
        area(out, first.x0, last.x1, &tip);
        return;
    }
    for seg in &row.segments {
        let level = match &seg.level {
            Level::Low => "0".to_string(),
            Level::High => "1".to_string(),
            Level::Unknown => "X (unknown)".to_string(),
            Level::HiZ => "Z (high impedance)".to_string(),
            Level::Bus(value) => value.clone(),
        };
        let tip = format!(
            "{}: {level}, {} to {} ({})",
            row.label,
            time(seg.from),
            time(seg.to),
            time(seg.to - seg.from)
        );
        area(out, seg.x0, seg.x1, &tip);
    }
}

/// Draw one marker: its dashed line and its label on top.
fn draw_marker(
    out: &mut String,
    text: &mut TextMeasurer,
    marker: &MarkerGeom,
    index: usize,
    options: &RenderOptions,
) {
    out.push_str(&format!(
        "<g class=\"timing-marker\" data-id=\"{}\" data-at=\"{}\">\n",
        marker_id(index),
        model::format_number(marker.at)
    ));
    let color = paint(marker.attr("color"), MARKER);
    let extra = svg::dash_style(Some("dashed"));
    svg::line(
        out, marker.x, marker.y1, marker.x, marker.y2, &color, &extra,
    );

    // The label sits on top of the line (placed by the layout), with a halo
    // so it stays readable.
    let box_ = marker.label_box;
    let color = paint(marker.attr("textcolor"), TEXT_COLOR);
    let style = TextStyle {
        color: &color,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Center,
        underline: false,
        bold: false,
    };
    out.push_str("<g class=\"timing-marker-label\">\n");
    draw_halo(out, text, &box_, &marker.label, &style);
    svg::draw_text(out, text, &box_, &marker.label, &style);
    out.push_str("</g>\n");

    out.push_str(&format!(
        "<title>{}</title>\n</g>\n",
        svg::escape_xml(&format!(
            "{} at {}",
            marker.label,
            model::format_number(marker.at)
        ))
    ));
}

/// Draw a white outline under a label that sits on top of other drawings, so
/// it stays readable over any colour.
fn draw_halo(
    out: &mut String,
    text: &mut TextMeasurer,
    box_: &PixelBox,
    label: &str,
    style: &TextStyle<'_>,
) {
    let halo = TextStyle {
        color: HALO_COLOR,
        text_as_paths: style.text_as_paths,
        align: style.align,
        underline: false,
        bold: false,
    };
    out.push_str(&format!(
        "<g class=\"timing-halo\" stroke=\"{HALO_COLOR}\" stroke-width=\"{HALO_WIDTH}\" \
         stroke-linejoin=\"round\" stroke-opacity=\"{HALO_OPACITY}\" aria-hidden=\"true\">\n"
    ));
    svg::draw_text(out, text, box_, label, &halo);
    out.push_str("</g>\n");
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
    fn a_timing_draws_signals_and_a_waveform() {
        let svg = svg_of("timing { signal A { 0 for 2; 1 for 2; } }");
        assert!(svg.contains("swimflow-timing"), "{svg}");
        assert!(svg.contains("class=\"timing-signal\""), "{svg}");
        assert!(svg.contains(">A</text>"), "{svg}");
        assert!(svg.contains("<path"), "{svg}");
        assert!(!svg.contains("timing-box"), "{svg}");
    }

    #[test]
    fn x_and_bus_segments_are_hexagons_and_z_is_a_line() {
        let svg = svg_of("timing { signal A { X for 2; \"0xA5\" for 4; Z for 2; } }");
        assert_eq!(svg.matches("timing-box").count(), 2);
        assert!(svg.contains("<polygon class=\"timing-box\""), "{svg}");
        assert!(svg.contains(">0xA5</text>"), "{svg}");
        assert!(!svg.contains(">Z</text>"), "{svg}");
        assert!(svg.contains("fill=\"#d9d9d9\""), "{svg}");
        assert!(svg.contains("fill=\"#ffff99\""), "{svg}");
    }

    #[test]
    fn markers_draw_a_dashed_line_and_a_label() {
        let svg = svg_of("timing { signal A { 0 for 4; } marker \"START\" at 2; }");
        assert!(svg.contains("class=\"timing-marker\""), "{svg}");
        assert!(svg.contains("stroke-dasharray=\"4\""), "{svg}");
        assert!(svg.contains(">START</text>"), "{svg}");
        assert!(svg.contains("timing-halo"), "{svg}");
    }

    #[test]
    fn the_document_has_a_title_and_a_description() {
        let svg = svg_of("timing \"SPI & more\" { unit = ns; clock C; signal A { 0 for 4; } }");
        assert!(svg.contains("<title>SPI &amp; more</title>"), "{svg}");
        assert!(svg.contains("Times are in ns."), "{svg}");
        let svg = svg_of("timing { signal A { 0; } }");
        assert!(svg.contains("<title>Timing diagram</title>"), "{svg}");
        assert!(!svg.contains("Times are in"), "{svg}");
    }

    #[test]
    fn rows_are_banded_and_the_axis_is_labelled() {
        let svg = svg_of("timing { unit = ns; signal A { 0 for 4; } signal B { 1 for 4; } }");
        assert_eq!(svg.matches("fill=\"#f4f6f8\"").count(), 1, "{svg}");
        assert!(svg.contains("class=\"timing-grid\""), "{svg}");
        assert!(svg.contains(">0</text>"), "{svg}");
        assert!(svg.contains(">4 ns</text>"), "{svg}");
        let svg = svg_of("timing { grid = none; signal A { 0 for 4; } }");
        assert!(!svg.contains("timing-grid"), "{svg}");
    }

    #[test]
    fn hovering_a_segment_tells_its_level_and_times() {
        let svg = svg_of(
            "timing { unit = ns; clock C [period = 4]; signal A { 0 for 2; \"0xA5\" for 3; Z; } }",
        );
        assert!(
            svg.contains("<title>A: 0, 0 ns to 2 ns (2 ns)</title>"),
            "{svg}"
        );
        assert!(
            svg.contains("<title>A: 0xA5, 2 ns to 5 ns (3 ns)</title>"),
            "{svg}"
        );
        assert!(
            svg.contains("<title>A: Z (high impedance), 5 ns to 6 ns (1 ns)</title>"),
            "{svg}"
        );
        assert!(
            svg.contains("<title>C: clock, period 4 ns, 0 ns to 6 ns</title>"),
            "{svg}"
        );
        assert_eq!(svg.matches("timing-hover").count(), 4, "{svg}");
    }

    #[test]
    fn a_marker_label_stays_on_the_canvas() {
        // A marker at the end of the plot: the label is pulled left of its
        // line instead of running off the right edge.
        let svg = svg_of(
            "timing { grid = none; signal A { 0 for 4; } marker \"A long marker label\" at 4; }",
        );
        let line_x: f32 = attr_after(&svg, "<line x1=\"");
        let label = &svg[svg.find("timing-marker-label").unwrap()..];
        let text_x: f32 = attr_after(label, "<text x=\"");
        assert!(text_x < line_x, "{svg}");
    }

    fn attr_after(svg: &str, prefix: &str) -> f32 {
        let start = svg.find(prefix).unwrap() + prefix.len();
        let end = start + svg[start..].find('"').unwrap();
        svg[start..end].parse().unwrap()
    }

    #[test]
    fn a_region_is_a_translucent_band_with_its_label() {
        let svg = svg_of(
            "timing { unit = ms; signal A { 0 for 12; } \
             region \"Address\" from 6 to 12 [color = \"#e06666\", opacity = .3]; }",
        );
        assert!(svg.contains("class=\"timing-region\""), "{svg}");
        assert!(
            svg.contains("fill=\"#e06666\" stroke=\"none\" fill-opacity=\"0.3\""),
            "{svg}"
        );
        assert!(svg.contains(">Address</text>"), "{svg}");
        assert!(
            svg.contains("<title>Address: 6 ms to 12 ms</title>"),
            "{svg}"
        );
    }

    #[test]
    fn a_fill_colors_a_bus_hexagon() {
        let svg = svg_of("timing { signal A { \"0xA5\" for 4 [fill = \"#ccffcc\"]; } }");
        assert!(svg.contains("fill=\"#ccffcc\""), "{svg}");
        assert!(!svg.contains("fill=\"#ffff99\""), "{svg}");
    }

    #[test]
    fn a_class_colors_the_waveform() {
        let svg = svg_of(
            "timing { class dim [color = \"#888888\"]; \
             signal A [class = dim] { 0 for 2; } }",
        );
        assert!(svg.contains("stroke=\"#888888\""), "{svg}");
    }

    #[test]
    fn signals_carry_data_for_inspection() {
        let svg = svg_of("timing { clock C; signal A { 0; } }");
        assert!(svg.contains("data-id=\"s0\""), "{svg}");
        assert!(svg.contains("data-id=\"s1\""), "{svg}");
        assert!(svg.contains("data-kind=\"clock\""), "{svg}");
        assert!(svg.contains("data-kind=\"wave\""), "{svg}");
    }
}
