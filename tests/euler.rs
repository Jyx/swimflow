//! Integration tests for the euler diagram: nesting, separation and the SVG.

use swimflow::build::LoadOptions;
use swimflow::core::overlay::Overlay;
use swimflow::plugin::euler::layout::{self, Layout, SetLayout};
use swimflow::plugin::euler::{EulerPlugin, model, parser};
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
    EulerPlugin.render(&context).expect("render")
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

fn distance(a: &SetLayout, b: &SetLayout) -> f64 {
    let dx = (a.cx - b.cx) as f64;
    let dy = (a.cy - b.cy) as f64;
    (dx * dx + dy * dy).sqrt()
}

fn contains(outer: &SetLayout, inner: &SetLayout) -> bool {
    distance(outer, inner) + inner.radius as f64 <= outer.radius as f64 + 1.0
}

fn overlaps(a: &SetLayout, b: &SetLayout) -> bool {
    let d = distance(a, b);
    d < (a.radius + b.radius) as f64 - 1.0 && d > (a.radius as f64 - b.radius as f64).abs() + 1.0
}

#[test]
fn an_euler_renders_nested_sets() {
    let svg = svg("euler { Animals { Mammals { Dogs; Cats; } Birds; } }");
    assert!(svg.contains("<svg"), "{svg}");
    assert!(svg.contains("class=\"swimflow-euler\""), "{svg}");
    assert_eq!(svg.matches("class=\"euler-set").count(), 5, "{svg}");
    for label in ["Animals", "Mammals", "Dogs", "Cats", "Birds"] {
        assert!(svg.contains(&format!(">{label}</text>")), "{label}: {svg}");
    }
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn nested_sets_are_contained_and_siblings_stay_apart() {
    let layout = layout_of("euler { Animals { Mammals { Dogs; Cats; } Birds; Fish; } }");
    let animals = &layout.sets[0];
    let mammals = &layout.sets[1];
    let birds = &layout.sets[4];
    let fish = &layout.sets[5];
    assert_eq!(animals.depth, 0);
    assert_eq!(mammals.depth, 1);
    assert_eq!(mammals.parent, Some(0));
    assert_eq!(birds.parent, Some(0));
    assert!(contains(animals, mammals), "{animals:?} {mammals:?}");
    assert!(contains(animals, birds), "{animals:?} {birds:?}");
    assert!(contains(animals, fish), "{animals:?} {fish:?}");
    assert!(contains(mammals, &layout.sets[2]), "{mammals:?}");
    assert!(contains(mammals, &layout.sets[3]), "{mammals:?}");
    for (index, a) in [mammals, birds, fish].iter().enumerate() {
        for b in &[mammals, birds, fish][index + 1..] {
            assert!(
                distance(a, b) > (a.radius + b.radius) as f64 - 1.0,
                "{a:?} {b:?}"
            );
        }
    }
}

#[test]
fn overlapping_sets_share_a_lens_and_other_siblings_stay_apart() {
    let layout = layout_of("euler { Root { A: 70%; B: 70%; overlap A, B { Both; } C: 45%; } }");
    let root = &layout.sets[0];
    let a = &layout.sets[1];
    let b = &layout.sets[2];
    let both = &layout.sets[3];
    let c = &layout.sets[4];
    assert_eq!(both.label, "Both");
    assert!(both.region);
    assert!(overlaps(a, b), "{a:?} {b:?}");
    assert!(contains(a, both), "{a:?} {both:?}");
    assert!(contains(b, both), "{b:?} {both:?}");
    assert!(!overlaps(a, c), "{a:?} {c:?}");
    assert!(!overlaps(b, c), "{b:?} {c:?}");
    assert!(contains(root, a), "{root:?} {a:?}");
    assert!(contains(root, b), "{root:?} {b:?}");
    assert!(contains(root, both), "{root:?} {both:?}");
    assert!(contains(root, c), "{root:?} {c:?}");
}

#[test]
fn an_intersection_percentage_scales_only_the_label() {
    let large = layout_of("euler { A: 70%; B: 70%; overlap A, B { Both: 100%; } }");
    let small = layout_of("euler { A: 70%; B: 70%; overlap A, B { Both: 10%; } }");
    assert_eq!(large.sets[0].radius, small.sets[0].radius);
    assert_eq!(large.sets[1].radius, small.sets[1].radius);
    assert!(large.sets[2].radius > small.sets[2].radius);
}

#[test]
fn an_explicit_disjoint_relationship_is_recorded_and_kept_apart() {
    let source = "euler { A: 70%; B: 70%; disjoint A, B; }";
    let ast = parser::parse(source).expect("parse");
    let document = model::build(&ast).expect("model");
    assert_eq!(
        document.diagrams[0].relationship(0, 1),
        model::Relationship::Disjoint
    );
    let layout = layout_of(source);
    let a = &layout.sets[0];
    let b = &layout.sets[1];
    assert!(distance(a, b) > (a.radius + b.radius) as f64, "{a:?} {b:?}");
}

#[test]
fn an_overlap_region_stays_inside_unequal_circles() {
    let layout = layout_of("euler { A: 100%; B: 20%; overlap A, B { Both; } }");
    let a = &layout.sets[0];
    let b = &layout.sets[1];
    let both = &layout.sets[2];
    assert!(contains(a, both), "{a:?} {both:?}");
    assert!(contains(b, both), "{b:?} {both:?}");
}

#[test]
fn a_set_can_intersect_two_disjoint_neighbours() {
    let layout =
        layout_of("euler { A: 70%; B: 70%; C: 70%; overlap A, B { AB; } overlap B, C { BC; } }");
    let a = &layout.sets[0];
    let b = &layout.sets[1];
    let c = &layout.sets[2];
    assert!(overlaps(a, b), "{a:?} {b:?}");
    assert!(overlaps(b, c), "{b:?} {c:?}");
    assert!(
        distance(a, c) > (a.radius + c.radius) as f64,
        "undeclared intersection was introduced: {a:?} {c:?}"
    );
}

#[test]
fn a_three_way_overlap_without_its_pairs_is_reported_instead_of_drawn_incorrectly() {
    let source = "euler { A: 70%; B: 70%; C: 45%; overlap A, B, C { Both: 100%; } }";
    let ast = parser::parse(source).expect("parse");
    let err = model::build(&ast).expect_err("unsupported geometry");
    assert!(err.contains("also share one of"), "{err}");

    let source = "euler { A; B; C; D; overlap A, B, C, D { All; } }";
    let ast = parser::parse(source).expect("parse");
    let err = model::build(&ast).expect_err("unsupported geometry");
    assert!(err.contains("four sets that share a region"), "{err}");
}

const THREE_WAY: &str = "euler {
  Design; Code; Test;
  overlap Design, Code { Prototypes; }
  overlap Code, Test { \"Unit tests\"; }
  overlap Design, Test { Specs; }
  overlap Design, Code, Test { Reviews; }
}";

#[test]
fn three_sets_can_share_a_labelled_middle_region() {
    let ast = parser::parse(THREE_WAY).expect("parse");
    let document = model::build(&ast).expect("model");
    let diagram = &document.diagrams[0];
    let layout = layout::layout(diagram);
    layout::validate(diagram, &layout).expect("valid geometry");

    let set = |label: &str| layout.sets.iter().find(|set| set.label == label).unwrap();
    let circle = |label: &str| {
        let set = set(label);
        ([set.cx as f64, set.cy as f64], set.radius as f64)
    };
    let inside =
        |region: &str, label: &str| distance(set(region), set(label)) < set(label).radius as f64;
    assert!(layout::triple_depth(&[circle("Design"), circle("Code"), circle("Test")]) > 0.0);
    for label in ["Design", "Code", "Test"] {
        assert!(inside("Reviews", label), "{label}: {layout:?}");
    }
    assert!(!inside("Prototypes", "Test"), "{layout:?}");
    assert!(!inside("Unit tests", "Design"), "{layout:?}");
    assert!(!inside("Specs", "Code"), "{layout:?}");
    assert_eq!(set("Reviews").members.len(), 3);

    let svg = svg(THREE_WAY);
    assert_eq!(svg.matches("<circle").count(), 3, "{svg}");
    assert_eq!(svg.matches("data-region=\"true\"").count(), 4, "{svg}");
    assert!(svg.contains(">Reviews</text>"), "{svg}");
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn the_three_way_layout_is_deterministic() {
    assert_eq!(svg(THREE_WAY), svg(THREE_WAY));
}

#[test]
fn outermost_sets_are_drawn_next_to_each_other() {
    let layout = layout_of("euler { Cloud: 100%; On-prem: 80%; Edge: 50%; }");
    let roots: Vec<_> = layout.sets.iter().filter(|set| set.depth == 0).collect();
    assert_eq!(roots.len(), 3);
    for (index, a) in roots.iter().enumerate() {
        for b in &roots[index + 1..] {
            assert!(
                distance(a, b) > (a.radius + b.radius) as f64 - 1.0,
                "{a:?} {b:?}"
            );
        }
    }
}

#[test]
fn sizes_scale_the_circles_and_the_canvas_grows() {
    let small = layout_of("euler { A: 50%; B: 50%; }");
    let large = layout_of("euler { A: 150%; B: 150%; }");
    assert!(large.sets[0].radius > small.sets[0].radius);
    assert!(large.width > small.width && large.height > small.height);
}

#[test]
fn classes_links_and_colors_are_applied() {
    let svg = svg(
        "euler { class warm [color = \"#fff3bf\"]; A: 80% [class = warm, href = \"https://example.com\"]; }",
    );
    assert!(svg.contains("#fff3bf"), "{svg}");
    assert!(svg.contains("<a href=\"https://example.com\">"), "{svg}");
}

#[test]
fn several_eulers_are_rendered_in_definition_order() {
    let rendered = render("euler one { A; } euler two { B; }", RenderMode::Bundle);
    assert_eq!(rendered.sections.len(), 2);
    assert_eq!(rendered.sections[0].key, "one");
    assert_eq!(rendered.sections[1].key, "two-n1");
}

#[test]
fn the_layout_and_the_svg_are_deterministic() {
    let source = "euler { Animals { Mammals { Dogs; Cats; } Birds; Fish; } }";
    assert_eq!(layout_of(source), layout_of(source));
    assert_eq!(svg(source), svg(source));
}

fn box_contains(outer: &SetLayout, inner: &SetLayout) -> bool {
    (outer.cx - inner.cx).abs() + inner.half_width <= outer.half_width
        && (outer.cy - inner.cy).abs() + inner.half_height <= outer.half_height
}

fn boxes_apart(a: &SetLayout, b: &SetLayout) -> bool {
    (a.cx - b.cx).abs() >= a.half_width + b.half_width
        || (a.cy - b.cy).abs() >= a.half_height + b.half_height
}

const LAYERS: &str = "euler { System [shape = rect, arrange = column] { \
     Top [shape = rect, arrange = row] { A [shape = rect]; B [shape = rect]; C [shape = rect]; } \
     Middle [shape = rect] { D [shape = rect]; E [shape = rect]; overlap D, E { DE; } \
         F [shape = ellipse] { G: 40%; H: 40%; } } \
     Bottom [shape = rect, arrange = row] { I; J [shape = ellipse]; } } }";

#[test]
fn rect_sets_hold_their_children_and_keep_siblings_apart() {
    let layout = layout_of(LAYERS);
    let named = |label: &str| {
        layout
            .sets
            .iter()
            .find(|set| set.label == label)
            .unwrap_or_else(|| panic!("{label}"))
    };
    let system = named("System");
    for layer in ["Top", "Middle", "Bottom"] {
        assert!(box_contains(system, named(layer)), "{layer}");
    }
    // A column stacks the layers from top to bottom.
    assert!(named("Top").cy < named("Middle").cy && named("Middle").cy < named("Bottom").cy);
    // A row puts the parts side by side.
    assert_eq!(named("A").cy, named("C").cy);
    assert!(named("A").cx < named("B").cx && named("B").cx < named("C").cx);
    for (first, second) in [
        ("A", "B"),
        ("B", "C"),
        ("Top", "Middle"),
        ("I", "J"),
        ("E", "F"),
    ] {
        assert!(boxes_apart(named(first), named(second)), "{first} {second}");
    }
    // The rect pair shares a strip, and the region sits in it.
    let (d, e, de) = (named("D"), named("E"), named("DE"));
    assert!(!boxes_apart(d, e));
    assert!(
        box_contains(d, de) && box_contains(e, de),
        "{d:?} {e:?} {de:?}"
    );
    assert!(de.region);
}

#[test]
fn rect_sets_render_a_valid_svg_png_and_pdf() {
    let svg = svg(LAYERS);
    assert!(svg.contains("data-shape=\"rect\""), "{svg}");
    assert!(svg.contains("data-shape=\"ellipse\""), "{svg}");
    assert!(svg.contains("<ellipse"), "{svg}");
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");

    let font = swimflow::text::FontSpec::default();
    let png = swimflow::core::formats::svg_to_png(&svg, &font, 1.0).expect("png");
    assert_eq!(&png[1..4], b"PNG");
    let pdf = swimflow::core::formats::svg_to_pdf(&svg, &font).expect("pdf");
    assert!(pdf.starts_with(b"%PDF-"));

    assert_eq!(layout_of(LAYERS), layout_of(LAYERS));
    assert_eq!(svg, self::svg(LAYERS));
}

#[test]
fn overlaps_of_unsupported_shapes_are_rejected_with_a_line() {
    for (source, message) in [
        (
            "euler { A [shape = rect];\nB;\noverlap A, B { AB; } }",
            "line 3: \"A\" and \"B\" have different shapes",
        ),
        (
            "euler { A [shape = ellipse]; B [shape = ellipse];\noverlap A, B { AB; } }",
            "line 2: \"A\" has shape = ellipse",
        ),
        (
            "euler { A [shape = rect]; B [shape = rect]; C [shape = rect];\n\
             overlap A, B { AB; } overlap B, C { BC; } overlap A, C { AC; }\n\
             overlap A, B, C { ABC; } }",
            "line 2:",
        ),
    ] {
        let ast = parser::parse(source).expect("parse");
        let err = model::build(&ast).expect_err("rejected");
        assert!(err.contains(message), "{err}");
    }
}

#[test]
fn a_tiny_set_can_overlap_a_huge_one_or_is_told_to_grow() {
    let layout = layout_of("euler { A: 3%; B: 1000%; overlap A, B { AB; } }");
    assert!(overlaps(&layout.sets[0], &layout.sets[1]), "{layout:?}");

    let ast = parser::parse("euler { A: 1%; B: 1000%; overlap A, B { AB; } }").expect("parse");
    let document = model::build(&ast).expect("model");
    let layout = layout::layout(&document.diagrams[0]);
    let err = layout::validate(&document.diagrams[0], &layout).expect_err("too small");
    assert!(err.contains("too small next to"), "{err}");
    assert!(err.contains("make \"A\" larger"), "{err}");
}

#[test]
fn every_example_renders_and_passes_the_geometry_check() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/euler");
    let mut sources: Vec<_> = std::fs::read_dir(&root)
        .expect("examples/euler")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "elr"))
        .collect();
    sources.sort();
    assert!(sources.len() >= 7, "{sources:?}");
    for path in sources {
        let source = std::fs::read_to_string(&path).expect("read");
        let svg = svg(&source);
        assert!(svg.starts_with("<svg") || svg.contains("<svg"), "{path:?}");
    }
}

#[test]
fn a_set_that_circles_cannot_draw_becomes_a_curve() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/euler/release-crew.elr"),
    )
    .expect("read");
    let layout = layout_of(&source);
    let curves: Vec<&SetLayout> = layout
        .sets
        .iter()
        .filter(|set| set.shape == model::Shape::Curve)
        .collect();
    assert_eq!(curves.len(), 1, "{layout:?}");
    assert_eq!(curves[0].label, "Code");
    assert!(curves[0].path.len() > 8);
    let svg = svg(&source);
    assert_eq!(svg.matches("<path d=\"M").count(), 1, "{svg}");
}
