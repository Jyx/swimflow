//! Integration tests for the sankey diagram: layers, link thickness and SVG.

use swimflow::build::LoadOptions;
use swimflow::core::overlay::Overlay;
use swimflow::plugin::sankey::layout::{self, Layout};
use swimflow::plugin::sankey::{SankeyPlugin, model, parser};
use swimflow::plugin::{DiagramPlugin, RenderContext, RenderMode, Rendered};
use swimflow::render::RenderOptions;

fn render(source: &str, mode: RenderMode) -> Rendered {
    let options = RenderOptions::default();
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    let context = RenderContext {
        source,
        path: None,
        options: &options,
        mode,
        load: &load,
        pixels: false,
        overlay: &overlay,
    };
    SankeyPlugin.render(&context).expect("render")
}

fn svg(source: &str) -> String {
    render(source, RenderMode::Standalone)
        .first()
        .expect("a section")
        .svg
        .clone()
}

fn layout_of(source: &str) -> Layout {
    let ast = parser::parse(source).expect("parse");
    let document = model::build(&ast).expect("model");
    layout::layout(&document.diagrams[0]).expect("layout")
}

#[test]
fn a_sankey_renders_nodes_and_flows() {
    let svg = svg("sankey { Coal -> Power: 30; Gas -> Power: 20; Power -> Homes: 35; }");
    assert!(svg.contains("<svg"), "{svg}");
    assert!(svg.contains("class=\"swimflow-sankey\""), "{svg}");
    assert_eq!(svg.matches("class=\"sankey-node\"").count(), 4, "{svg}");
    assert_eq!(svg.matches("class=\"sankey-flow\"").count(), 3, "{svg}");
    for label in ["Coal", "Gas", "Power", "Homes"] {
        assert!(svg.contains(&format!(">{label}</text>")), "{label}: {svg}");
    }
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn sources_sit_left_of_targets_and_values_set_the_thickness() {
    let layout = layout_of("sankey { A -> B: 2; C -> D: 4; }");
    assert_eq!(layout.nodes.len(), 4);
    assert_eq!(layout.flows.len(), 2);
    assert!(layout.nodes[0].x < layout.nodes[1].x);
    assert_eq!((layout.nodes[0].layer, layout.nodes[1].layer), (0, 1));
    let ratio = layout.flows[1].thickness / layout.flows[0].thickness;
    assert!((ratio - 2.0).abs() < 0.01, "ratio was {ratio}");
}

#[test]
fn justify_moves_sinks_into_the_last_column() {
    let layout = layout_of("sankey { align = justify; A -> B: 2; A -> C: 1; C -> D: 1; }");
    let b = layout.nodes.iter().find(|node| node.label == "B").unwrap();
    let d = layout.nodes.iter().find(|node| node.label == "D").unwrap();
    assert_eq!(b.layer, d.layer);
    assert_eq!(b.layer, layout.layer_x.len() - 1);
    assert!((b.x - d.x).abs() < 0.01);
}

#[test]
fn justify_renders_and_keeps_the_svg_deterministic() {
    let source = "sankey { align = justify; A -> B: 2; A -> C: 1; C -> D: 1; }";
    assert_eq!(svg(source), svg(source));
    usvg::Tree::from_str(&svg(source), &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn an_unknown_align_is_reported() {
    let options = RenderOptions::default();
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    let context = RenderContext::new(
        "sankey { align = middle; A -> B: 1; }",
        &options,
        &load,
        &overlay,
    );
    let err = SankeyPlugin.render(&context).unwrap_err();
    assert!(err.to_string().contains("align"), "{err}");
}

#[test]
fn a_flow_label_dodges_a_node_label() {
    // With justify, the B -> D link spans two columns and its middle sits in
    // E's column, right where E's label is drawn.
    let source = "sankey { align = justify; A -> B: 2; A -> C: 1; C -> B: 1; \
                  B -> D: 1 [label = \"gone\"]; B -> E: 1; E -> F: 1; }";
    let svg = svg(source);
    let gone = text_position(&svg, ">gone</text>").expect("flow label drawn");
    let node = text_position(&svg, ">E</text>").expect("node label drawn");
    assert!(
        (gone.1 - node.1).abs() >= 11.0 || (gone.0 - node.0).abs() >= 60.0,
        "flow label at {gone:?} covers the node label at {node:?}"
    );
}

/// The x/y of a `<text x=… y=…>needle</text>` element.
fn text_position(svg: &str, needle: &str) -> Option<(f32, f32)> {
    let start = svg.find(needle)?;
    let prefix = &svg[..start];
    let tag = &prefix[prefix.rfind("<text ")?..];
    let x = tag.split("x=\"").nth(1)?.split('"').next()?.parse().ok()?;
    let y = tag.split("y=\"").nth(1)?.split('"').next()?.parse().ok()?;
    Some((x, y))
}

#[test]
fn a_cycle_is_reported() {
    let options = RenderOptions::default();
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    let context = RenderContext::new(
        "sankey { A -> B: 1; B -> A: 1; }",
        &options,
        &load,
        &overlay,
    );
    let err = SankeyPlugin.render(&context).unwrap_err();
    assert!(err.to_string().contains("cycle"), "{err}");
}

#[test]
fn classes_links_and_colors_are_applied() {
    let svg = svg(
        "sankey { class warm [color = \"#fff3bf\"]; A [class = warm, href = \"https://example.com\"]; A -> B: 2 [label = \"two\"]; }",
    );
    assert!(svg.contains("#fff3bf"), "{svg}");
    assert!(svg.contains("<a href=\"https://example.com\">"), "{svg}");
    assert!(svg.contains(">two</text>"), "{svg}");
}

#[test]
fn several_sankeys_are_rendered_in_definition_order() {
    let rendered = render(
        "sankey one { A -> B: 1; } sankey two { C -> D: 2; }",
        RenderMode::Bundle,
    );
    assert_eq!(rendered.sections.len(), 2);
    assert_eq!(rendered.sections[0].key, "one");
    assert_eq!(rendered.sections[1].key, "two-n1");
}

#[test]
fn the_layout_and_the_svg_are_deterministic() {
    let source = "sankey { A -> C: 1; B -> C: 2; C -> D: 3; B -> D: 1; }";
    assert_eq!(layout_of(source), layout_of(source));
    assert_eq!(svg(source), svg(source));
}

#[test]
fn the_ordering_reduces_crossings_of_long_links() {
    // The fixed four weighted sweeps without dummy nodes left three
    // crossings in this graph: X -> D skips two layers.
    let source = "sankey { A -> B: 2; B -> C: 2; C -> D: 2; X -> Y: 2; Y -> Z: 2; \
                  X -> D: 4; A -> W: 1; W -> V: 1; V -> Z: 1; }";
    let layout = layout_of(source);
    assert!(layout::crossing_count(&layout) <= 1, "{layout:?}");
    assert_eq!(layout_of(source), layout);
    let svg = svg(source);
    assert_eq!(svg, self::svg(source));
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn a_graph_without_crossings_keeps_none() {
    let layout = layout_of("sankey { A -> C: 1; B -> D: 1; C -> E: 1; D -> F: 1; }");
    assert_eq!(layout::crossing_count(&layout), 0, "{layout:?}");
}

#[test]
fn large_values_keep_every_digit() {
    let svg = svg("sankey { A -> B: 123456789; B -> C: 1234567.125; }");
    // An f32 would have written 123456792 and 1234567.12.
    assert!(svg.contains("data-value=\"123456789\""), "{svg}");
    assert!(svg.contains("data-value=\"1234567.125\""), "{svg}");
    assert!(svg.contains("A -&gt; B: 123456789</title>"), "{svg}");
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}
