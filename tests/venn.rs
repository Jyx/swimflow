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

#[test]
fn the_svg_converts_to_png_and_pdf() {
    let source = "venn Team { center \"All\" [bold]; A: 80% [style = dashed]; B; C: 40%; }";
    let svg = svg(source);
    let font = RenderOptions::default().font;
    let png = swimflow::core::formats::svg_to_png(&svg, &font, 1.0).expect("png");
    assert!(png.starts_with(b"\x89PNG"));
    let pdf = swimflow::core::formats::svg_to_pdf(&svg, &font).expect("pdf");
    assert!(pdf.starts_with(b"%PDF"));
}

#[test]
fn text_as_paths_leaves_no_text_elements() {
    let ast = parser::parse("venn Team { center \"All\"; A: 80%; B; }").expect("parse");
    let document = model::build(&ast).expect("model");
    let options = RenderOptions {
        text_as_paths: true,
        ..RenderOptions::default()
    };
    let svg = swimflow::plugin::venn::render::render(&document.diagrams[0], &options);
    assert!(!svg.contains("<text"), "{svg}");
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn many_circles_all_reach_the_center_and_stay_on_the_canvas() {
    let names: String = (0..12)
        .map(|i| format!("S{i}: {}%; ", 20 + i * 15))
        .collect();
    let source = format!("venn {{ {names} }}");
    let layout = layout_of(&source);
    assert_eq!(layout.circles.len(), 12);
    for circle in &layout.circles {
        assert!(overlaps(&layout.center, circle), "{circle:?}");
        assert!(circle.cx - circle.radius >= 0 && circle.cy - circle.radius >= 0);
        assert!(circle.cx + circle.radius <= layout.width);
        assert!(circle.cy + circle.radius <= layout.height);
    }
    usvg::Tree::from_str(&svg(&source), &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn model_errors_name_the_line() {
    let options = RenderOptions::default();
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    let context = RenderContext::new(
        "venn {\n  A;\n  B [class = missing];\n}\n",
        &options,
        &load,
        &overlay,
    );
    let err = VennPlugin.render(&context).unwrap_err().to_string();
    assert!(err.contains("line 3: unknown class: missing"), "{err}");
}

fn render_error(source: &str) -> String {
    let options = RenderOptions::default();
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    let context = RenderContext::new(source, &options, &load, &overlay);
    match VennPlugin.render(&context) {
        Ok(_) => panic!("expected an error for {source}"),
        Err(err) => err.to_string(),
    }
}

#[test]
fn a_size_above_the_cap_is_a_clear_error() {
    let err = render_error("venn {\n  A: 100%;\n  B: 100000%;\n}\n");
    assert!(err.contains("at most 1000%"), "{err}");
    assert!(err.contains('3'), "{err}");
}
