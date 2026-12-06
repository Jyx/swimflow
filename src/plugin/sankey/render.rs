//! Rendering: the sankey layout -> SVG.
//!
//! Links are drawn first as translucent filled curves, then the node bars and
//! their labels. The palette is the one used by the other diagram types: the
//! first node is the lane-header yellow and the rest cycle through the soft
//! lane colours. A node or flow may override its fill with `color`.

use crate::core::geom::PixelBox;
use crate::core::svg::{self, TextAlign, TextStyle};
use crate::render::RenderOptions;
use crate::text::TextMeasurer;

use super::ast::Attr;
use super::layout::{FlowLayout, Layout, NodeLayout};
use super::model::{self, Diagram};

/// Default node fills; the list repeats.
const NODE_FILLS: &[&str] = &[
    "#ffff99", "#cfe8ff", "#d9f2d9", "#fde0d0", "#fff3bf", "#e8f3ff", "#f3e8ff",
];
/// Default outline.
const NODE_LINE: &str = "#000000";
/// Default text color.
const TEXT_COLOR: &str = "#000000";
/// The outline width of a node bar.
const NODE_STROKE_WIDTH: i32 = 1;
/// The default fill opacity of a link.
const LINK_OPACITY: f64 = 0.45;
/// The outline drawn under labels that sit over the ribbons.
const HALO_COLOR: &str = "#ffffff";
const HALO_WIDTH: i32 = 3;
const HALO_OPACITY: &str = "0.85";

/// Render a sankey diagram as an SVG document.
pub fn render(diagram: &Diagram, options: &RenderOptions) -> Result<String, String> {
    let mut text = TextMeasurer::from_spec(&options.font);
    let layout = super::layout::layout_measured(diagram, &mut text)?;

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

    // A title and a short description for screen readers and file
    // browsers; the per-node and per-flow titles carry the details.
    out.push_str(&format!(
        "<title>{}</title>\n<desc>{}</desc>\n",
        svg::escape_xml(diagram.id.as_deref().unwrap_or("Sankey diagram")),
        svg::escape_xml(&format!(
            "Sankey diagram with {} nodes and {} flows, {} in total.",
            layout.nodes.len(),
            layout.flows.len(),
            svg::fmt(diagram.total as f32)
        )),
    ));
    out.push_str("<g class=\"swimflow-sankey\">\n");
    draw_flows(&mut out, &layout, options);
    draw_nodes(&mut out, &layout, options);
    let obstacles = label_obstacles(&text, &layout);
    draw_flow_labels(&mut out, &mut text, &layout, &obstacles, options);
    draw_node_labels(&mut out, &mut text, &layout, options);
    out.push_str("</g>\n");

    svg::close_document(&mut out);
    Ok(out)
}

fn node_id(index: usize) -> String {
    format!("n{index}")
}

fn node_fill(index: usize) -> &'static str {
    NODE_FILLS[index % NODE_FILLS.len()]
}

fn draw_flows(out: &mut String, layout: &Layout, options: &RenderOptions) {
    for (index, flow) in layout.flows.iter().enumerate() {
        let source = &layout.nodes[flow.source];
        let target = &layout.nodes[flow.target];
        let fill = paint(
            flow.attr("color").or_else(|| source.attr("color")),
            node_fill(flow.source),
        );
        let opacity = fill_opacity(flow);
        // A hairline outline in the ribbon's own colour. Translucent ribbons
        // that cross or sit next to each other otherwise melt into one band:
        // the 45% fills of two links from the same node are the same colour,
        // and where they cross they darken into a wedge that reads as a flow
        // of its own. The outline keeps every ribbon's true extent visible.
        let outline = (opacity * 2.0).min(1.0);
        out.push_str(&format!(
            "<g class=\"sankey-flow\" data-id=\"f{index}\" data-source=\"{}\" \
             data-target=\"{}\" data-value=\"{}\" data-label=\"{}\">\n",
            node_id(flow.source),
            node_id(flow.target),
            model::format_value(flow.value),
            svg::escape_xml(flow.attr("label").unwrap_or("")),
        ));

        let href = link_of(flow, options);
        if let Some(href) = href {
            out.push_str(&format!(
                "<a href=\"{}\"{}>\n",
                svg::escape_xml(href),
                link_target(flow)
            ));
        }
        out.push_str(&format!(
            "<path d=\"{}\" fill=\"{fill}\" fill-opacity=\"{}\" stroke=\"{fill}\" \
             stroke-opacity=\"{}\" stroke-width=\"1\"/>\n",
            flow_path(flow),
            svg::fmt(opacity as f32),
            svg::fmt(outline as f32),
        ));
        if href.is_some() {
            out.push_str("</a>\n");
        }

        let mut title = format!(
            "{} -> {}: {}",
            source.label,
            target.label,
            model::format_value(flow.value)
        );
        if let Some(label) = flow.attr("label").filter(|label| !label.is_empty()) {
            title.push_str(&format!(" ({label})"));
        }
        out.push_str(&format!(
            "<title>{}</title>\n</g>\n",
            svg::escape_xml(&title)
        ));
    }
}

fn flow_path(flow: &FlowLayout) -> String {
    let control = flow.x1 + (flow.x2 - flow.x1) / 2.0;
    let half = flow.thickness / 2.0;
    format!(
        "M{},{} C{},{} {},{} {},{} L{},{} C{},{} {},{} {},{} Z",
        svg::fmt(flow.x1),
        svg::fmt(flow.y1 - half),
        svg::fmt(control),
        svg::fmt(flow.y1 - half),
        svg::fmt(control),
        svg::fmt(flow.y2 - half),
        svg::fmt(flow.x2),
        svg::fmt(flow.y2 - half),
        svg::fmt(flow.x2),
        svg::fmt(flow.y2 + half),
        svg::fmt(control),
        svg::fmt(flow.y2 + half),
        svg::fmt(control),
        svg::fmt(flow.y1 + half),
        svg::fmt(flow.x1),
        svg::fmt(flow.y1 + half),
    )
}

fn draw_nodes(out: &mut String, layout: &Layout, options: &RenderOptions) {
    for (index, node) in layout.nodes.iter().enumerate() {
        out.push_str(&format!(
            "<g class=\"sankey-node\" data-id=\"{}\" data-layer=\"{}\" \
             data-value-in=\"{}\" data-value-out=\"{}\" data-label=\"{}\" \
             data-x=\"{}\" data-y=\"{}\" data-w=\"{}\" data-h=\"{}\">\n",
            node_id(index),
            node.layer,
            model::format_value(node.value_in),
            model::format_value(node.value_out),
            svg::escape_xml(&node.label),
            svg::fmt(node.x),
            svg::fmt(node.y),
            svg::fmt(node.width),
            svg::fmt(node.height),
        ));

        let href = link_of(node, options);
        if let Some(href) = href {
            out.push_str(&format!(
                "<a href=\"{}\"{}>\n",
                svg::escape_xml(href),
                link_target(node)
            ));
        }

        let fill = paint(node.attr("color"), node_fill(index));
        let stroke = paint(node.attr("linecolor"), NODE_LINE);
        let box_ = PixelBox {
            x1: node.x.round() as i32,
            y1: node.y.round() as i32,
            x2: (node.x + node.width).round() as i32,
            y2: (node.y + node.height).round() as i32,
        };
        let mut extra = format!(" stroke-width=\"{NODE_STROKE_WIDTH}\"");
        extra.push_str(&svg::dash_style(node.attr("style")));
        svg::rect(out, &box_, &fill, &stroke, &extra);

        if href.is_some() {
            out.push_str("</a>\n");
        }

        out.push_str(&format!(
            "<title>{}</title>\n</g>\n",
            svg::escape_xml(&format!(
                "{}: {}",
                node.label,
                model::format_value(node.value())
            ))
        ));
    }
}

fn draw_flow_labels(
    out: &mut String,
    text: &mut TextMeasurer,
    layout: &Layout,
    obstacles: &[PixelBox],
    options: &RenderOptions,
) {
    for flow in &layout.flows {
        let Some(label) = flow.attr("label").filter(|label| !label.is_empty()) else {
            continue;
        };
        let max_width = (layout.layer_step - 12.0).max(1.0);
        let Some(label) = fit(text, label, max_width) else {
            continue;
        };
        let line_height = text.line_height();
        let center_x = (flow.x1 + flow.x2) / 2.0;
        let center_y = (flow.y1 + flow.y2) / 2.0;
        // The label sits on the middle of the link. When that spot collides
        // with a node bar or a node label (a link that spans several layers,
        // as justify alignment makes them, can pass a column), the label
        // moves up or down a line at a time until it is clear. The first
        // free offset wins, so diagrams without a collision keep their old
        // position.
        let offset = [0.0f32, -1.0, 1.0, -2.0, 2.0]
            .iter()
            .map(|steps| steps * (line_height + 2.0))
            .find(|offset| {
                let box_ = label_box(center_x, center_y + offset, max_width, line_height);
                inside(layout, &box_) && obstacles.iter().all(|other| !overlap(other, &box_))
            })
            .unwrap_or(0.0);
        let box_ = label_box(center_x, center_y + offset, max_width, line_height);
        let color = paint(flow.attr("textcolor"), TEXT_COLOR);
        let style = TextStyle {
            color: &color,
            text_as_paths: options.text_as_paths,
            align: TextAlign::Center,
            underline: false,
            bold: is_bold(&flow.attrs, "bold"),
        };
        out.push_str("<g class=\"sankey-flow-label\">\n");
        draw_halo(out, text, &box_, &label, &style);
        svg::draw_text(out, text, &box_, &label, &style);
        out.push_str("</g>\n");
    }
}

/// Draw a white outline under a label that sits on top of the ribbons, so it
/// stays readable over any link colour. The outline is a copy of the text
/// stroked wide in a group; the real text is drawn over it. It works for
/// `<text>` and for glyph paths alike.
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
        "<g class=\"sankey-halo\" stroke=\"{HALO_COLOR}\" stroke-width=\"{HALO_WIDTH}\" \
         stroke-linejoin=\"round\" stroke-opacity=\"{HALO_OPACITY}\" aria-hidden=\"true\">\n"
    ));
    svg::draw_text(out, text, box_, label, &halo);
    out.push_str("</g>\n");
}

/// The box a flow label is drawn in, centered on a point.
fn label_box(center_x: f32, center_y: f32, width: f32, line_height: f32) -> PixelBox {
    PixelBox {
        x1: (center_x - width / 2.0) as i32,
        y1: (center_y - line_height / 2.0) as i32,
        x2: (center_x + width / 2.0) as i32,
        y2: (center_y + line_height / 2.0) as i32,
    }
}

/// Whether two boxes cover any pixel together.
fn overlap(a: &PixelBox, b: &PixelBox) -> bool {
    a.x1 < b.x2 && b.x1 < a.x2 && a.y1 < b.y2 && b.y1 < a.y2
}

/// Whether a box lies fully inside the canvas.
fn inside(layout: &Layout, box_: &PixelBox) -> bool {
    box_.x1 >= 0 && box_.y1 >= 0 && box_.x2 <= layout.width && box_.y2 <= layout.height
}

/// The boxes a flow label must keep clear of: every node bar and every node
/// label box.
fn label_obstacles(text: &TextMeasurer, layout: &Layout) -> Vec<PixelBox> {
    let mut obstacles = Vec::new();
    for node in &layout.nodes {
        obstacles.push(PixelBox {
            x1: node.x as i32,
            y1: node.y as i32,
            x2: (node.x + node.width) as i32,
            y2: (node.y + node.height) as i32,
        });
        if let Some((box_, _)) = node_label_box(text, layout, node) {
            obstacles.push(box_);
        }
    }
    obstacles
}

/// The box a node's label is drawn in, and the alignment that goes with it.
/// `None` when the box is too small to draw in.
fn node_label_box(
    text: &TextMeasurer,
    layout: &Layout,
    node: &NodeLayout,
) -> Option<(PixelBox, TextAlign)> {
    let line_height = text.line_height();
    let last_layer = layout.layer_x.len().saturating_sub(1);
    let (box_, align) = if node.layer == 0 {
        let x2 = node.x - 6.0;
        let x1 = (node.x - layout.label_left + 4.0).max(2.0);
        (
            PixelBox {
                x1: x1 as i32,
                y1: (node.y + node.height / 2.0 - line_height / 2.0) as i32,
                x2: x2 as i32,
                y2: (node.y + node.height / 2.0 + line_height / 2.0) as i32,
            },
            TextAlign::Right,
        )
    } else if node.layer == last_layer {
        let x1 = node.x + node.width + 6.0;
        let x2 = (node.x + node.width + layout.label_right - 4.0).min(layout.width as f32 - 2.0);
        (
            PixelBox {
                x1: x1 as i32,
                y1: (node.y + node.height / 2.0 - line_height / 2.0) as i32,
                x2: x2 as i32,
                y2: (node.y + node.height / 2.0 + line_height / 2.0) as i32,
            },
            TextAlign::Left,
        )
    } else {
        let width = (layout.layer_step - 6.0).max(1.0);
        let x1 = node.x + node.width / 2.0 - width / 2.0;
        let above = node.y - line_height - 3.0 >= 2.0;
        let y = if above {
            node.y - line_height - 3.0
        } else {
            node.y + node.height + 3.0
        };
        (
            PixelBox {
                x1: x1 as i32,
                y1: y as i32,
                x2: (x1 + width) as i32,
                y2: (y + line_height) as i32,
            },
            TextAlign::Center,
        )
    };
    if box_.width() < 4 || box_.height() < 4 {
        None
    } else {
        Some((box_, align))
    }
}

fn draw_node_labels(
    out: &mut String,
    text: &mut TextMeasurer,
    layout: &Layout,
    options: &RenderOptions,
) {
    let last_layer = layout.layer_x.len().saturating_sub(1);
    for (index, node) in layout.nodes.iter().enumerate() {
        let Some((box_, align)) = node_label_box(text, layout, node) else {
            continue;
        };

        let Some(label) = fit(text, &node.label, box_.width() as f32) else {
            continue;
        };
        let color = paint(node.attr("textcolor"), TEXT_COLOR);
        let href = link_of(node, options);
        let style = TextStyle {
            color: &color,
            text_as_paths: options.text_as_paths,
            align,
            underline: href.is_some(),
            bold: is_bold(&node.attrs, "bold"),
        };
        out.push_str(&format!(
            "<g class=\"sankey-label\" data-for=\"{}\">\n",
            node_id(index)
        ));
        if let Some(href) = href {
            out.push_str(&format!(
                "<a href=\"{}\"{}>\n",
                svg::escape_xml(href),
                link_target(node)
            ));
        }
        // A middle column's label sits above or below its bar, where the
        // ribbons of the neighbouring nodes pass: it gets a halo.
        if node.layer != 0 && node.layer != last_layer {
            draw_halo(out, text, &box_, &label, &style);
        }
        svg::draw_text(out, text, &box_, &label, &style);
        if href.is_some() {
            out.push_str("</a>\n");
        }
        out.push_str("</g>\n");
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

fn fill_opacity(flow: &FlowLayout) -> f64 {
    flow.attr("fillopacity")
        .or_else(|| flow.attr("opacity"))
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(LINK_OPACITY)
}

fn is_bold(attrs: &[Attr], key: &str) -> bool {
    attrs
        .iter()
        .rev()
        .find(|attr| attr.key == key)
        .is_some_and(|attr| crate::core::flag(attr.value.as_deref()))
}

fn link_of<'a>(item: &'a impl Linkable, options: &RenderOptions) -> Option<&'a str> {
    item.href()
        .filter(|href| !href.is_empty() && !options.no_external)
}

fn link_target(item: &impl Linkable) -> String {
    match item.target() {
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

trait Linkable {
    fn href(&self) -> Option<&str>;
    fn target(&self) -> Option<&str>;
}

impl Linkable for NodeLayout {
    fn href(&self) -> Option<&str> {
        self.attr("href")
    }

    fn target(&self) -> Option<&str> {
        self.attr("target")
    }
}

impl Linkable for FlowLayout {
    fn href(&self) -> Option<&str> {
        self.attr("href")
    }

    fn target(&self) -> Option<&str> {
        self.attr("target")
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
        render(&document.diagrams[0], &RenderOptions::default()).unwrap()
    }

    #[test]
    fn a_sankey_draws_links_before_nodes() {
        let svg = svg_of("sankey { Coal -> Power: 30; Power -> Homes: 20; }");
        let flow = svg.find("class=\"sankey-flow\"").expect("a flow");
        let node = svg.find("class=\"sankey-node\"").expect("a node");
        assert!(flow < node, "{svg}");
        assert!(svg.contains("swimflow-sankey"), "{svg}");
        assert!(svg.contains(">Coal</text>"), "{svg}");
        assert!(svg.contains(">Homes</text>"), "{svg}");
    }

    #[test]
    fn a_flow_is_a_ribbon_with_its_full_thickness_at_both_ends() {
        let flow = FlowLayout {
            source: 0,
            target: 1,
            value: 2.0,
            attrs: Vec::new(),
            thickness: 20.0,
            x1: 100.0,
            y1: 50.0,
            x2: 300.0,
            y2: 70.0,
            line: 0,
        };
        assert_eq!(
            flow_path(&flow),
            "M100,40 C200,40 200,60 300,60 L300,80 C200,80 200,60 100,60 Z"
        );
    }

    #[test]
    fn colors_labels_links_and_targets_are_applied() {
        let svg = svg_of(
            "sankey { A [color = \"#cfe8ff\", textcolor = red, linecolor = blue, \
             label = Alpha, href = \"https://example.com\", target = _blank]; \
             A -> B: 2 [color = \"#d9f2d9\", fillopacity = 0.3, label = \"two\"]; }",
        );
        assert!(svg.contains("fill=\"#cfe8ff\""), "{svg}");
        assert!(svg.contains("fill=\"#d9f2d9\""), "{svg}");
        assert!(svg.contains("fill-opacity=\"0.3\""), "{svg}");
        assert!(svg.contains(">Alpha</text>"), "{svg}");
        assert!(svg.contains(">two</text>"), "{svg}");
        assert!(
            svg.contains(
                "<a href=\"https://example.com\" target=\"_blank\" rel=\"noopener noreferrer\">"
            ),
            "{svg}"
        );
    }

    #[test]
    fn each_ribbon_has_a_hairline_outline_in_its_own_colour() {
        let svg = svg_of("sankey { A -> B: 2; }");
        // The default fill opacity is 0.45, so the outline is 0.9.
        assert!(
            svg.contains(
                "fill=\"#ffff99\" fill-opacity=\"0.45\" stroke=\"#ffff99\" \
             stroke-opacity=\"0.9\" stroke-width=\"1\""
            ),
            "{svg}"
        );
        // A custom fill opacity carries over, doubled and capped at 1.
        let svg = svg_of("sankey { A -> B: 2 [fillopacity = 0.7]; }");
        assert!(svg.contains("stroke-opacity=\"1\""), "{svg}");
    }

    #[test]
    fn no_external_drops_the_link() {
        let ast = parse("sankey { A [href = \"https://example.com\"]; A -> B: 1; }").unwrap();
        let document = model::build(&ast).unwrap();
        let options = RenderOptions {
            no_external: true,
            ..RenderOptions::default()
        };
        assert!(
            !render(&document.diagrams[0], &options)
                .unwrap()
                .contains("<a ")
        );
    }

    #[test]
    fn a_long_label_is_truncated_with_three_dots() {
        let mut text = TextMeasurer::default_size();
        assert_eq!(
            fit(&mut text, "abcdefghij", 1_000.0).as_deref(),
            Some("abcdefghij")
        );
        let short = fit(&mut text, "a very long label", 35.0).unwrap();
        assert!(short.ends_with("..."), "{short:?}");
        assert!(!short.contains('…'), "{short:?}");
    }

    #[test]
    fn the_document_has_a_title_and_a_description() {
        let svg = svg_of("sankey \"Energy & co\" { A -> B: 2; A -> C: 3; }");
        assert!(svg.contains("<title>Energy &amp; co</title>"), "{svg}");
        assert!(
            svg.contains("<desc>Sankey diagram with 3 nodes and 2 flows, 5 in total.</desc>"),
            "{svg}"
        );
        let svg = svg_of("sankey { A -> B: 2; }");
        assert!(svg.contains("<title>Sankey diagram</title>"), "{svg}");
    }

    #[test]
    fn nodes_and_flows_carry_data_for_inspection() {
        let svg = svg_of("sankey { A -> B: 2; }");
        assert!(svg.contains("data-id=\"n0\""), "{svg}");
        assert!(svg.contains("data-id=\"n1\""), "{svg}");
        assert!(svg.contains("data-id=\"f0\""), "{svg}");
        assert!(svg.contains("data-value=\"2\""), "{svg}");
        assert!(svg.contains("data-layer=\"1\""), "{svg}");
    }
}
