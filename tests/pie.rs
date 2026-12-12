//! Integration tests for the pie chart: slices, percentages, the legend,
//! the donut center and the SVG.

use std::path::PathBuf;

use swimflow::build::LoadOptions;
use swimflow::core::overlay::Overlay;
use swimflow::plugin::pie::layout::{self, Layout, ShowValue};
use swimflow::plugin::pie::{PiePlugin, model, parser};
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
    PiePlugin.render(&context).expect("render")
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

#[test]
fn a_pie_renders_one_wedge_and_one_legend_row_per_slice() {
    let svg = svg("pie { Rent: 1200; Food: 600; Other: 200; }");
    assert!(svg.contains("<svg"), "{svg}");
    assert!(svg.contains("class=\"swimflow-pie\""), "{svg}");
    assert_eq!(svg.matches("class=\"pie-slice\"").count(), 3, "{svg}");
    assert_eq!(svg.matches("class=\"pie-legend-item\"").count(), 3, "{svg}");
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn slices_are_proportional_and_fill_the_circle() {
    let layout = layout_of("pie { A: 1; B: 3; C: 1; }");
    let total = std::f64::consts::TAU;
    let sum: f64 = layout.slices.iter().map(|slice| slice.span()).sum();
    assert!((sum - total).abs() < 1e-9, "sum was {sum}");
    let ratio = layout.slices[1].span() / layout.slices[0].span();
    assert!((ratio - 3.0).abs() < 1e-9, "ratio was {ratio}");
    assert!((layout.slices[0].percent - 20.0).abs() < 1e-9);
}

#[test]
fn slices_without_a_value_weigh_one() {
    let layout = layout_of("pie { A; B; C: 2; }");
    assert_eq!(layout.slices.len(), 3);
    assert!((layout.slices[0].percent - 25.0).abs() < 1e-9);
    assert!((layout.slices[2].percent - 50.0).abs() < 1e-9);
}

#[test]
fn the_title_and_the_legend_carry_value_and_percent() {
    let svg = svg("pie { Rent: 1200; Food: 600; }");
    assert!(svg.contains("<title>Rent: 1200 (66.7%)</title>"), "{svg}");
    assert!(svg.contains(">Rent: 1200 (66.7%)</text>"), "{svg}");
}

#[test]
fn a_slice_too_thin_for_its_label_is_still_in_the_legend() {
    let svg = svg("pie { Huge: 1000000; Tiny: 1; }");
    // Only the huge slice holds text inside the wedge.
    assert_eq!(svg.matches("class=\"pie-label\"").count(), 1, "{svg}");
    assert!(svg.contains(">Tiny"), "{svg}");
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn a_donut_punches_a_hole_and_draws_the_center() {
    let layout = layout_of("pie Budget { donut = 0.4; root \"Total\"; A: 2; B: 2; }");
    assert!(layout.hole > 0);
    assert!((layout.hole as f64 - layout.radius as f64 * 0.4).abs() <= 1.0);

    let svg = svg("pie Budget { donut = true; root \"Total\"; A: 2; B: 2; }");
    assert!(svg.contains("class=\"pie-center\""), "{svg}");
    assert!(svg.contains(">Total</text>"), "{svg}");
    assert!(svg.contains(">4</text>"), "{svg}");
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn start_rotates_the_first_slice() {
    let layout = layout_of("pie { start = 180; A: 1; }");
    assert!((layout.slices[0].angle_start - std::f64::consts::PI).abs() < 1e-9);
}

#[test]
fn showvalue_switches_between_percent_and_value() {
    assert_eq!(
        layout_of("pie { A: 3; B: 1; }").show_value,
        ShowValue::Percent
    );
    assert_eq!(
        layout_of("pie { showvalue = value; A: 3; B: 1; }").show_value,
        ShowValue::Value
    );
    let svg = svg("pie { A: 3 [showvalue = value]; B: 1; }");
    assert!(svg.contains(">A 3</text>"), "{svg}");
    assert!(svg.contains(">B 25%</text>"), "{svg}");
}

#[test]
fn legend_false_draws_no_rows_and_gives_the_circle_the_room() {
    let plain = layout_of("pie { A: 1; }");
    let without = layout_of("pie { legend = false; A: 1; }");
    assert!(without.legend.is_none());
    assert!(without.radius > plain.radius);
    assert!(!svg("pie { legend = false; A: 1; }").contains("pie-legend-item"));
}

#[test]
fn a_legend_statement_places_the_block_on_the_side_it_names() {
    // Without one the block stays below the circle, as it always was.
    let below = layout_of("pie { A: 1; B: 1; C: 1; }");
    let legend = below.legend.clone().expect("a legend");
    assert!(legend.y >= below.cy + below.radius);

    let right = layout_of("pie { legend [position = right]; A: 1; B: 1; C: 1; }");
    let legend = right.legend.clone().expect("a legend");
    assert!(legend.x >= right.cx + right.radius);
    assert!(legend.x + layout::LEGEND_SIDE_WIDTH <= right.width);
    assert!(legend.text_x + legend.text_width <= right.width);

    let left = layout_of("pie { legend [position = left]; A: 1; B: 1; C: 1; }");
    let legend = left.legend.clone().expect("a legend");
    assert_eq!(legend.x, layout::MARGIN);
    assert!(legend.text_x + legend.text_width <= left.cx - left.radius);

    let top = layout_of("pie { legend [position = top]; A: 1; B: 1; C: 1; }");
    let legend = top.legend.clone().expect("a legend");
    assert_eq!(legend.y, layout::MARGIN);
    assert!(legend.y + 3 * layout::LEGEND_ROW_HEIGHT <= top.cy - top.radius);

    // A statement without a `position` goes to the right, and a bottom
    // legend keeps the band under the circle.
    let side = layout_of("pie { legend [title = \"By month\"]; A: 1; B: 1; C: 1; }");
    let legend = side.legend.clone().expect("a legend");
    assert!(legend.x >= side.cx + side.radius);
    assert_eq!(legend.title.as_deref(), Some("By month"));
    assert_eq!(legend.title_height, layout::LEGEND_TITLE_HEIGHT);

    let bottom = layout_of("pie { legend [position = bottom]; A: 1; B: 1; C: 1; }");
    let legend = bottom.legend.clone().expect("a legend");
    assert!(legend.y >= bottom.cy + bottom.radius);
    assert!(legend.y + 3 * layout::LEGEND_ROW_HEIGHT <= bottom.height);
}

#[test]
fn the_legend_keeps_the_rows_outside_the_canvas_on_every_side() {
    for statement in [
        "legend [position = top]",
        "legend [position = bottom]",
        "legend [position = left]",
        "legend [position = right]",
        "legend [position = right, title = \"By month\"]",
        "legend = false",
    ] {
        let source = format!("pie {{ width = 900; height = 420; {statement}; A: 3; B: 1; }}");
        let layout = layout_of(&source);
        let svg = svg(&source);
        assert!(svg.contains("swimflow-pie"), "{source}");
        usvg::Tree::from_str(&svg, &usvg::Options::default())
            .unwrap_or_else(|e| panic!("invalid SVG for {source}: {e}"));
        match statement {
            "legend = false" => assert!(layout.legend.is_none(), "{source}"),
            _ => {
                let legend = layout.legend.clone().expect("a legend");
                assert!(
                    legend.x >= layout::MARGIN && legend.x < layout.width,
                    "{source}"
                );
                assert!(
                    legend.x + legend.text_width <= layout.width - layout::MARGIN,
                    "{source}"
                );
                assert!(
                    legend.text_x + legend.text_width <= layout.width - layout::MARGIN,
                    "{source}"
                );
            }
        }
    }
}

#[test]
fn the_heading_of_a_legend_is_drawn_above_its_rows() {
    let with_heading = svg("pie { legend [title = \"By month\", position = right]; A: 3; B: 1; }");
    assert!(
        with_heading.contains("class=\"pie-legend-title\""),
        "{with_heading}"
    );
    assert!(with_heading.contains(">By month</text>"), "{with_heading}");
    assert!(!svg("pie { A: 1; }").contains("pie-legend-title"));
}

#[test]
fn classes_colors_and_links_are_applied() {
    let svg = svg(
        "pie { class warm [color = \"#fff3bf\"]; A: 1 [class = warm, \
         href = \"https://example.com\"]; }",
    );
    assert!(svg.contains("#fff3bf"), "{svg}");
    assert!(svg.contains("<a href=\"https://example.com\">"), "{svg}");
}

#[test]
fn several_pies_are_rendered_in_definition_order() {
    let rendered = render("pie one { A: 1; } pie two { B: 2; }", RenderMode::Bundle);
    assert_eq!(rendered.sections.len(), 2);
    assert_eq!(rendered.sections[0].key, "one");
    assert_eq!(rendered.sections[1].key, "two-n1");
}

#[test]
fn the_bundle_is_a_plain_section_without_runtime() {
    let rendered = render("pie { A: 1; B: 1; }", RenderMode::Bundle);
    let section = &rendered.sections[0];
    assert!(section.scripts.is_empty());
    assert!(section.toolbar.is_empty());
    assert!(section.svg.contains("swimflow-pie"));
}

#[test]
fn errors_carry_the_position() {
    let options = RenderOptions::default();
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    let context = RenderContext::new("pie {\n  A: nope;\n}", &options, &load, &overlay);
    let err = PiePlugin.render(&context).expect_err("rejected");
    let text = err.to_string();
    assert!(text.contains("line 2"), "{text}");

    let context = RenderContext::new(
        "pie {\n  A: 1 {\n    B: 1;\n  }\n}",
        &options,
        &load,
        &overlay,
    );
    let err = PiePlugin.render(&context).expect_err("rejected");
    assert!(err.to_string().contains("sunburst"), "{err}");

    let context = RenderContext::new("pie { A: 0; }", &options, &load, &overlay);
    let err = PiePlugin.render(&context).expect_err("rejected");
    assert!(err.to_string().contains("no slice"), "{err}");
}

/// Every `examples/pie/*.pie` renders and stays a valid SVG, so the public
/// showcase doubles as a regression corpus.
#[test]
fn the_examples_render() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let sources: Vec<PathBuf> = std::fs::read_dir(root.join("examples/pie"))
        .expect("examples/pie")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "pie"))
        .collect();
    assert!(!sources.is_empty(), "no pie examples");

    for source_path in sources {
        let source = std::fs::read_to_string(&source_path).expect("read example");
        let svg = svg(&source);
        assert!(svg.contains("swimflow-pie"), "{}", source_path.display());
        usvg::Tree::from_str(&svg, &usvg::Options::default())
            .unwrap_or_else(|e| panic!("invalid SVG for {}: {e}", source_path.display()));
    }
}

#[test]
fn the_layout_and_the_svg_are_deterministic() {
    let source = "pie { A: 2; B: 3; C: 4; donut = true; }";
    assert_eq!(layout_of(source), layout_of(source));
    assert_eq!(svg(source), svg(source));
}
