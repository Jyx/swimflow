//! Rendering: the state machine layout -> SVG.
//!
//! The palette is the one of the other diagram types: a state is a rounded
//! box in the light participant blue-grey of the sequence diagram with a
//! dark outline, a transition is a grey curve with a filled arrow head and
//! its event label on a white halo, the initial state is a solid dot in
//! front of its state and a final state is a bullseye. A state may override
//! its colours with `color`, `linecolor` and `textcolor`; a transition with
//! `color` (the shorthand for the line and the label) and `textcolor`.
//!
//! The diagram is static: there is no runtime and no toolbar.

use crate::core::attr::paint;
use crate::core::svg::{self, TextAlign, TextStyle};
use crate::render::RenderOptions;
use crate::text::TextMeasurer;

use super::layout::{self, EdgeGeom, EdgeKind, Layout, NodeGeom, StartGeom};
use super::model::Diagram;

/// The fill of a state box.
const STATE_FILL: &str = "#eef2f7";
/// The outline of a state box and the bullseye of a final state.
const STATE_LINE: &str = "#33415c";
/// The text colour.
const TEXT_COLOR: &str = "#111827";
/// The transition lines, the arrow heads and the initial-state dots.
const EDGE_COLOR: &str = "#555555";
/// The outline drawn under the edge labels.
const HALO_COLOR: &str = "#ffffff";
const HALO_WIDTH: i32 = 3;
const HALO_OPACITY: &str = "0.85";
/// The stroke width of a transition.
const EDGE_WIDTH: &str = "1.5";

/// Render a state machine as an SVG document.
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
        svg::escape_xml(diagram.id.as_deref().unwrap_or("State machine")),
        svg::escape_xml(&describe(diagram))
    ));
    out.push_str("<g class=\"swimflow-state\">\n");
    for (index, edge) in layout.edges.iter().enumerate() {
        draw_edge(&mut out, edge, index, &layout);
    }
    for (index, node) in layout.nodes.iter().enumerate() {
        draw_node(&mut out, &mut text, node, index, options);
    }
    for (index, edge) in layout.edges.iter().enumerate() {
        draw_edge_label(&mut out, &mut text, edge, index, options);
    }
    for start in &layout.starts {
        draw_start(&mut out, start, &layout);
    }
    out.push_str("</g>\n");

    svg::close_document(&mut out);
    out
}

/// The `<desc>` of the document.
fn describe(diagram: &Diagram) -> String {
    let states = diagram.states.len();
    let transitions = diagram.transitions.len();
    format!(
        "State machine with {states} {} and {transitions} {}.",
        if states == 1 { "state" } else { "states" },
        if transitions == 1 {
            "transition"
        } else {
            "transitions"
        }
    )
}

fn node_id(index: usize) -> String {
    format!("st{index}")
}

fn edge_id(index: usize) -> String {
    format!("e{index}")
}

/// Draw one state: the box (or the bullseye of a final state) and its label.
fn draw_node(
    out: &mut String,
    text: &mut TextMeasurer,
    node: &NodeGeom,
    index: usize,
    options: &RenderOptions,
) {
    let fill = paint(node.attr("color"), STATE_FILL);
    let line = paint(node.attr("linecolor"), STATE_LINE);
    let text_color = paint(node.attr("textcolor"), TEXT_COLOR);
    let extra = paint_extra(node);

    out.push_str(&format!(
        "<g class=\"state-node\" data-id=\"{}\" data-label=\"{}\"{}{}>\n",
        node_id(index),
        svg::escape_xml(&node.label),
        if node.is_start {
            " data-initial=\"true\""
        } else {
            ""
        },
        if node.is_final {
            " data-final=\"true\""
        } else {
            ""
        }
    ));

    if node.is_final {
        // The bullseye of a final state: a ring with a filled dot in it.
        let cx = node.cx();
        let cy = node.cy();
        svg::circle(
            out,
            cx,
            cy,
            layout::FINAL_R,
            fill,
            line,
            &format!(" stroke-width=\"2\"{extra}"),
        );
        svg::circle(out, cx, cy, layout::FINAL_INNER, line, "none", "");
    } else {
        let box_ = node.box_();
        svg::rounded_rect(out, &box_, layout::NODE_RADIUS, fill, line, &extra);
    }

    // The label: centred in the box, or beside the bullseye of a final
    // state. `bold` is on only when the attribute is set (a bare `bold` or
    // `bold = true`); it is off by default.
    let bold = node
        .attrs
        .iter()
        .rev()
        .find(|attr| attr.key == "bold")
        .is_some_and(|attr| crate::core::flag(attr.value.as_deref()));
    let style = TextStyle {
        color: text_color,
        text_as_paths: options.text_as_paths,
        align: if node.side_label.is_some() {
            TextAlign::Left
        } else {
            TextAlign::Center
        },
        underline: false,
        bold,
    };
    let label_box = if node.is_final {
        node.side_label.unwrap_or_default()
    } else {
        node.box_()
    };
    if !node.label.is_empty() {
        svg::draw_text(out, text, &label_box, &node.label, &style);
    }

    out.push_str(&format!(
        "<title>{}</title>\n</g>\n",
        svg::escape_xml(&state_tooltip(node))
    ));
}

/// The `fill-opacity` and dash pattern of a state outline.
fn paint_extra(node: &NodeGeom) -> String {
    let mut extra = String::new();
    if let Some(value) = node.attr("opacity")
        && let Ok(value) = value.parse::<f32>()
        && value.is_finite()
    {
        extra.push_str(&format!(
            " fill-opacity=\"{}\"",
            svg::fmt(value.clamp(0.0, 1.0))
        ));
    }
    extra.push_str(&svg::dash_style(node.attr("style")));
    extra
}

/// What a state's `<title>` says.
fn state_tooltip(node: &NodeGeom) -> String {
    let mut tip = node.label.clone();
    let mut notes = Vec::new();
    if node.is_start {
        notes.push("initial");
    }
    if node.is_final {
        notes.push("final");
    }
    if !notes.is_empty() {
        tip.push_str(&format!(" ({})", notes.join(", ")));
    }
    tip
}

/// Draw one transition: its curve and its arrow head.
fn draw_edge(out: &mut String, edge: &EdgeGeom, index: usize, layout: &Layout) {
    // `color` is the shorthand: it paints the line, the head and the label;
    // the specific attributes win over it.
    let line = paint(
        edge.attr("linecolor").or_else(|| edge.attr("color")),
        EDGE_COLOR,
    );
    let kind = match edge.kind {
        EdgeKind::Forward => "forward",
        EdgeKind::Same => "same",
        EdgeKind::Back => "back",
        EdgeKind::SelfLoop => "self",
    };
    out.push_str(&format!(
        "<g class=\"state-edge\" data-id=\"{}\" data-from=\"st{}\" data-to=\"st{}\" \
         data-kind=\"{kind}\">\n",
        edge_id(index),
        edge.from,
        edge.to
    ));

    let d = format!(
        "M{} {} C{} {} {} {} {} {}",
        edge.p0.0, edge.p0.1, edge.c1.0, edge.c1.1, edge.c2.0, edge.c2.1, edge.p3.0, edge.p3.1
    );
    let style = format!(
        " stroke-width=\"{EDGE_WIDTH}\"{}",
        svg::dash_style(edge.attr("style"))
    );
    out.push_str(&format!(
        "<path class=\"state-edge-line\" d=\"{d}\" fill=\"none\" \
         stroke=\"{line}\"{style}/>\n"
    ));

    // The arrow head: a filled triangle at the target, pointing along the
    // curve where it meets the state.
    let (dx, dy) = arrow_direction(edge);
    let tip = edge.p3;
    let base = (
        tip.0 - (dx * f64::from(layout::ARROW_LEN)).round() as i32,
        tip.1 - (dy * f64::from(layout::ARROW_LEN)).round() as i32,
    );
    let wing = (
        (-dy * f64::from(layout::ARROW_WING)).round() as i32,
        (dx * f64::from(layout::ARROW_WING)).round() as i32,
    );
    let points = [
        tip,
        (base.0 + wing.0, base.1 + wing.1),
        (base.0 - wing.0, base.1 - wing.1),
    ];
    svg::polygon(out, &points, line, line);

    out.push_str(&format!(
        "<title>{}</title>\n</g>\n",
        svg::escape_xml(&edge_tooltip(edge, layout))
    ));
}

/// The direction an edge meets its target: along the curve's end tangent.
fn arrow_direction(edge: &EdgeGeom) -> (f64, f64) {
    let dx = f64::from(edge.p3.0 - edge.c2.0);
    let dy = f64::from(edge.p3.1 - edge.c2.1);
    let len = dx.hypot(dy);
    if len < 1e-6 {
        return (1.0, 0.0);
    }
    (dx / len, dy / len)
}

/// What a transition's `<title>` says.
fn edge_tooltip(edge: &EdgeGeom, layout: &Layout) -> String {
    let from = &layout.nodes[edge.from].label;
    let to = &layout.nodes[edge.to].label;
    match &edge.label {
        Some(label) if !label.is_empty() => format!("{from} -> {to}: {label}"),
        _ => format!("{from} -> {to}"),
    }
}

/// Draw the event label of one transition, on a white halo so it stays
/// readable over the lines behind it.
fn draw_edge_label(
    out: &mut String,
    text: &mut TextMeasurer,
    edge: &EdgeGeom,
    index: usize,
    options: &RenderOptions,
) {
    let Some(box_) = &edge.label_box else {
        return;
    };
    // `color` stands in for the label colour unless `textcolor` says
    // otherwise.
    let color = paint(
        edge.attr("textcolor").or_else(|| edge.attr("color")),
        TEXT_COLOR,
    );
    let style = TextStyle {
        color,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Center,
        underline: false,
        bold: false,
    };
    out.push_str(&format!(
        "<g class=\"state-edge-label\" data-edge=\"e{index}\">\n"
    ));
    // The halo: the same text outlined in white underneath.
    let halo = TextStyle {
        color: HALO_COLOR,
        text_as_paths: style.text_as_paths,
        align: style.align,
        underline: false,
        bold: false,
    };
    out.push_str(&format!(
        "<g stroke=\"{HALO_COLOR}\" stroke-width=\"{HALO_WIDTH}\" \
         stroke-linejoin=\"round\" stroke-opacity=\"{HALO_OPACITY}\" aria-hidden=\"true\">\n"
    ));
    svg::draw_text(out, text, box_, edge.label.as_deref().unwrap_or(""), &halo);
    out.push_str("</g>\n");
    svg::draw_text(out, text, box_, edge.label.as_deref().unwrap_or(""), &style);
    out.push_str("</g>\n");
}

/// Draw one initial-state marker: the dot and the arrow to its state.
fn draw_start(out: &mut String, start: &StartGeom, layout: &Layout) {
    let node = &layout.nodes[start.state];
    // The dot sits in front of the state: to the left in the horizontal
    // direction, above in the vertical one.
    let (dx, dy) = if start.vertical { (0, 1) } else { (1, 0) };

    out.push_str(&format!(
        "<g class=\"state-start\" data-state=\"st{}\">\n",
        start.state
    ));
    svg::circle(
        out,
        start.dot.0,
        start.dot.1,
        layout::DOT_R,
        EDGE_COLOR,
        "none",
        "",
    );

    // The line from the dot to the state, with the arrow head at the state.
    let x1 = start.dot.0 + dx * layout::DOT_R;
    let y1 = start.dot.1 + dy * layout::DOT_R;
    let (x2, y2) = if start.vertical {
        (node.cx(), node.y)
    } else {
        (node.x, node.cy())
    };
    svg::line(
        out,
        x1,
        y1,
        x2,
        y2,
        EDGE_COLOR,
        &format!(" stroke-width=\"{EDGE_WIDTH}\""),
    );
    let points = [
        (x2, y2),
        (
            x2 - dx * layout::ARROW_LEN + dy * layout::ARROW_WING,
            y2 - dy * layout::ARROW_LEN + dx * layout::ARROW_WING,
        ),
        (
            x2 - dx * layout::ARROW_LEN - dy * layout::ARROW_WING,
            y2 - dy * layout::ARROW_LEN - dx * layout::ARROW_WING,
        ),
    ];
    svg::polygon(out, &points, EDGE_COLOR, EDGE_COLOR);

    out.push_str(&format!(
        "<title>{}</title>\n</g>\n",
        svg::escape_xml(&format!("initial state {}", node.label))
    ));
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
    fn a_machine_draws_states_and_transitions() {
        let svg = svg_of("state { start idle; idle -> paid: \"pay\"; state paid; }");
        assert!(svg.contains("swimflow-state"), "{svg}");
        assert!(svg.contains("class=\"state-node\""), "{svg}");
        assert!(svg.contains(">idle</text>"), "{svg}");
        assert!(svg.contains("class=\"state-edge\""), "{svg}");
        assert!(svg.contains(">pay</text>"), "{svg}");
        assert!(svg.contains("<polygon"), "{svg}");
    }

    #[test]
    fn the_initial_state_gets_a_dot_and_a_final_state_a_bullseye() {
        let svg = svg_of("state { start idle; idle -> done; state done [final]; }");
        assert!(svg.contains("class=\"state-start\""), "{svg}");
        assert_eq!(svg.matches("<circle").count(), 3, "{svg}");
        assert!(svg.contains("data-initial=\"true\""), "{svg}");
        assert!(svg.contains("data-final=\"true\""), "{svg}");
    }

    #[test]
    fn the_document_has_a_title_and_a_description() {
        let svg = svg_of("state \"Order & more\" { a -> b; }");
        assert!(svg.contains("<title>Order &amp; more</title>"), "{svg}");
        assert!(
            svg.contains("State machine with 2 states and 1 transition."),
            "{svg}"
        );
    }

    #[test]
    fn a_class_colours_a_state() {
        let svg = svg_of(
            "state { class done [color = \"#d9ead3\", linecolor = \"#6aa84f\"]; \
             state done [class = done]; a -> done; }",
        );
        assert!(svg.contains("fill=\"#d9ead3\""), "{svg}");
        assert!(svg.contains("stroke=\"#6aa84f\""), "{svg}");
    }

    #[test]
    fn bold_is_off_unless_the_attribute_is_set() {
        // Without `bold` the label is drawn plain (no bold outline).
        let plain = svg_of("state { state a \"Plain\"; }");
        assert!(!plain.contains("stroke-width=\"0.6\""), "{plain}");
        // A bare `bold` turns the label bold.
        let bold = svg_of("state { state a \"Bold\" [bold]; }");
        assert!(bold.contains("stroke-width=\"0.6\""), "{bold}");
        // An explicit `bold = false` wins over a bold class.
        let off = svg_of(
            "state { class strong [bold]; \
             state a \"A\" [class = strong, bold = false]; }",
        );
        assert!(!off.contains("stroke-width=\"0.6\""), "{off}");
    }

    #[test]
    fn a_transition_color_is_the_shorthand() {
        let svg = svg_of("state { a -> b: \"go\" [color = \"#cc0000\"]; }");
        assert!(svg.contains("stroke=\"#cc0000\""), "{svg}");
    }

    #[test]
    fn states_and_edges_carry_data_for_inspection() {
        let svg = svg_of("state { a -> b; b -> b; }");
        assert!(svg.contains("data-id=\"st0\""), "{svg}");
        assert!(svg.contains("data-id=\"e0\""), "{svg}");
        assert!(svg.contains("data-kind=\"forward\""), "{svg}");
        assert!(svg.contains("data-kind=\"self\""), "{svg}");
        assert!(svg.contains("data-from=\"st1\""), "{svg}");
    }
}
