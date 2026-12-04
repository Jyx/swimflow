//! Integration tests for the venn diagram: sizes, overlaps and the SVG.

use swimflow::build::LoadOptions;
use swimflow::core::overlay::Overlay;
use swimflow::plugin::venn::layout::{self, CircleLayout, Layout};
use swimflow::plugin::venn::{VennPlugin, model, parser};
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
    VennPlugin.render(&context).expect("render")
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
    layout::layout(&document.diagrams[0])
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

#[test]
fn a_venn_renders_a_center_and_its_outer_circles() {
    let svg = svg("venn { center \"All\"; A: 100%; B: 60%; }");
    assert!(svg.contains("<svg"), "{svg}");
    assert!(svg.contains("class=\"swimflow-venn\""), "{svg}");
    assert_eq!(svg.matches("class=\"venn-circle").count(), 3, "{svg}");
    assert!(svg.contains(">All</text>"), "{svg}");
    assert!(svg.contains("<title>A (100%)</title>"), "{svg}");
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn a_small_circle_only_overlaps_the_inner_one_while_a_large_one_reaches_others() {
    let layout = layout_of("venn { Small: 25%; Medium: 100%; Big: 180%; }");
    assert!(overlaps(&layout.center, &layout.circles[0]));
    assert!(!overlaps(&layout.circles[0], &layout.circles[1]));
    assert!(!overlaps(&layout.circles[0], &layout.circles[2]));
    assert!(overlaps(&layout.circles[1], &layout.circles[2]));
}

#[test]
fn sizes_scale_the_circles_and_the_canvas_grows() {
    let small = layout_of("venn { A: 50%; B: 50%; }");
    let large = layout_of("venn { A: 150%; B: 150%; }");
    assert!(large.circles[0].radius > small.circles[0].radius);
    assert!(large.width > small.width && large.height > small.height);
}

#[test]
fn classes_links_and_colors_are_applied() {
    let svg = svg(
        "venn { class warm [color = \"#fff3bf\"]; A: 80% [class = warm, href = \"https://example.com\"]; }",
    );
    assert!(svg.contains("#fff3bf"), "{svg}");
    assert!(svg.contains("<a href=\"https://example.com\">"), "{svg}");
}

#[test]
fn several_venns_are_rendered_in_definition_order() {
    let rendered = render(
        "venn one { A: 100%; } venn two { B: 100%; }",
        RenderMode::Bundle,
    );
    assert_eq!(rendered.sections.len(), 2);
    assert_eq!(rendered.sections[0].key, "one");
    assert_eq!(rendered.sections[1].key, "two-n1");
}

#[test]
fn the_layout_and_the_svg_are_deterministic() {
    let source = "venn { A: 30%; B: 100%; C: 170%; D: 60%; }";
    assert_eq!(layout_of(source), layout_of(source));
    assert_eq!(svg(source), svg(source));
}
