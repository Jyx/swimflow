//! Integration tests for the sunburst: rings, angles, the SVG, the bundle
//! drill-down and its browser runtime.

use std::path::PathBuf;
use std::process::Command;

mod common;

use swimflow::build::LoadOptions;
use swimflow::core::overlay::Overlay;
use swimflow::core::view::ViewState;
use swimflow::plugin::sunburst::layout::{self, Layout};
use swimflow::plugin::sunburst::{SunburstPlugin, model, parser};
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
    SunburstPlugin.render(&context).expect("render")
}

fn svg(source: &str) -> String {
    render(source, RenderMode::Standalone)
        .first()
        .expect("a section")
        .svg
        .clone()
}

fn render_focused(source: &str, mode: RenderMode, focus: usize) -> Rendered {
    let mut view = ViewState::default();
    view.focus.insert("default".to_string(), focus);
    let options = RenderOptions {
        view,
        ..RenderOptions::default()
    };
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
    SunburstPlugin.render(&context).expect("render")
}

fn layout_of(source: &str) -> Layout {
    let ast = parser::parse(source).expect("parse");
    let document = model::build(&ast).expect("model");
    layout::layout(&document.diagrams[0])
}

#[test]
fn a_sunburst_renders_a_root_and_nested_rings() {
    let svg = svg("sunburst { root \"All\"; A: 2 { A1: 1; A2: 1; } B: 1; }");
    assert!(svg.contains("<svg"), "{svg}");
    assert!(svg.contains("class=\"swimflow-sunburst\""), "{svg}");
    assert_eq!(svg.matches("class=\"sunburst-node").count(), 5, "{svg}");
    for label in ["All", "A", "A1", "A2", "B"] {
        assert!(svg.contains(&format!(">{label}</text>")), "{label}: {svg}");
    }
    usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn children_fill_their_parent_and_outer_rings_are_wider() {
    let layout = layout_of("sunburst { A: 1 { A1: 1; A2: 1; } B: 2; }");
    let a = &layout.nodes[1];
    let a1 = &layout.nodes[2];
    let a2 = &layout.nodes[3];
    assert!(a1.angle_start >= a.angle_start - 1e-9);
    assert!(a2.angle_end <= a.angle_end + 1e-9);
    assert!(a1.r0 >= a.r1);
    assert!(layout.nodes[1].r1 > layout.inner_radius);
}

#[test]
fn a_child_is_a_fraction_of_an_explicit_parent() {
    let layout = layout_of("sunburst { A: 8 { A1: 1; } B: 2; }");
    let a = &layout.nodes[1];
    let a1 = &layout.nodes[2];
    assert!((a1.span() - a.span() / 8.0).abs() < 1e-9);
    assert!(a1.angle_end < a.angle_end - 1e-9);
}

#[test]
fn values_decide_the_wedges() {
    let layout = layout_of("sunburst { A: 1; B: 3; }");
    let ratio = layout.nodes[2].span() / layout.nodes[1].span();
    assert!((ratio - 3.0).abs() < 1e-9, "ratio was {ratio}");
}

#[test]
fn classes_links_and_colors_are_applied() {
    let svg = svg(
        "sunburst { class warm [color = \"#fff3bf\"]; A: 1 [class = warm, href = \"https://example.com\"]; }",
    );
    assert!(svg.contains("#fff3bf"), "{svg}");
    assert!(svg.contains("<a href=\"https://example.com\">"), "{svg}");
}

#[test]
fn several_sunbursts_are_rendered_in_definition_order() {
    let rendered = render(
        "sunburst one { A: 1; } sunburst two { B: 2; }",
        RenderMode::Bundle,
    );
    assert_eq!(rendered.sections.len(), 2);
    assert_eq!(rendered.sections[0].key, "one");
    assert_eq!(rendered.sections[1].key, "two-n1");
}

#[test]
fn a_bundle_gets_the_drilldown_runtime_and_a_file_does_not() {
    let source = "sunburst { root \"All\"; A: 2 { A1: 1; } B: 1; }";
    let bundle = render(source, RenderMode::Bundle);
    let section = &bundle.sections[0];
    assert!(section.svg.contains("data-cx=\""), "{}", section.svg);
    assert!(
        section
            .scripts
            .iter()
            .any(|script| script.contains("swimflowSunburst")),
        "{:?}",
        section.scripts
    );
    assert!(
        section.toolbar.contains("sunburst-reset"),
        "{}",
        section.toolbar
    );
    // A focused segment follows its own outline instead of the rectangular
    // bounding box of the focusable group.
    assert!(
        section.svg.contains(".sunburst-node:focus"),
        "{}",
        section.svg
    );
    assert!(
        !section.svg.contains(".sunburst-label:focus"),
        "{}",
        section.svg
    );

    let file = render(source, RenderMode::Standalone);
    assert!(file.sections[0].scripts.is_empty());
    assert!(file.sections[0].toolbar.is_empty());
    assert!(
        !file.sections[0].svg.contains("<style>"),
        "{}",
        file.sections[0].svg
    );
}

#[test]
fn an_export_can_start_at_a_focused_node() {
    let source = "sunburst { root \"All\"; A: 20 { A1: 10; A2: 10; } B: 10; }";
    // n0 is the root, n1 is A, n2/n3 its children, n4 is B.
    let bundle = render_focused(source, RenderMode::Bundle, 1);
    assert!(
        bundle.sections[0].svg.contains("data-focus=\"n1\""),
        "{}",
        bundle.sections[0].svg
    );
    assert!(
        bundle.sections[0].svg.contains(">B</text>"),
        "{}",
        bundle.sections[0].svg
    );

    let file = render_focused(source, RenderMode::Standalone, 1);
    let svg = &file.sections[0].svg;
    assert!(svg.contains("<title>A: 20</title>"), "{svg}");
    assert!(
        svg.contains(">A1</text>") && svg.contains(">A2</text>"),
        "{svg}"
    );
    assert!(!svg.contains(">B</text>"), "{svg}");
}

#[test]
fn the_sunburst_runtime_drills_in_and_resets() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node not installed; skipping the sunburst runtime test");
        return;
    }
    let dir = common::TempDir::new("swimflow-sunburst-runtime-");
    let rendered = render(
        "sunburst \"Disk\" { root \"Checkout\"; Code: 3 { Rust: 1; } Assets: 2 { Images: 1; } Tiny: 0.1; \
         Docs: 0.4 { \"Configuration reference\": 1; } }",
        RenderMode::Bundle,
    );
    let section = &rendered.sections[0];
    let page = format!(
        "<div class=\"swimflow-toolbar-slot\" data-diagram=\"default\">{}</div>\
         <section class=\"swimflow-diagram\" id=\"default\" data-diagram=\"default\">{}</section>",
        section.toolbar, section.svg
    );
    let path = dir.join("section.html");
    std::fs::write(&path, page).expect("write section");

    let harness = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/sunburst_runtime.js");
    let output = Command::new("node")
        .arg(&harness)
        .arg(&path)
        .output()
        .expect("run node");
    assert!(
        output.status.success(),
        "sunburst runtime harness failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_layout_and_the_svg_are_deterministic() {
    let source = "sunburst { A: 2 { A1: 1; A2: 1; } B: 3; C: 4; }";
    assert_eq!(layout_of(source), layout_of(source));
    assert_eq!(svg(source), svg(source));
}

/// Parse with `usvg` and re-serialize, as the activity snapshots in
/// `tests/svg.rs` do, so the comparison ignores XML formatting.
fn normalize(svg: &str) -> String {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("usvg parse");
    let options = usvg::WriteOptions {
        preserve_text: true,
        ..usvg::WriteOptions::default()
    };
    tree.to_string(&options)
}

/// Every `examples/sunburst/*.sbrst` is compared to a snapshot under
/// `tests/golden/sunburst-<name>.svg`, drawn with `--text-as-paths` so the
/// bytes do not depend on system fonts. Regenerate with
/// `UPDATE_GOLDEN=1 cargo test --test sunburst`.
#[test]
fn the_examples_match_their_golden_snapshots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut sources: Vec<PathBuf> = std::fs::read_dir(root.join("examples/sunburst"))
        .expect("examples/sunburst")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "sbrst"))
        .collect();
    sources.sort();
    assert!(!sources.is_empty(), "no sunburst examples");

    let options = RenderOptions {
        text_as_paths: true,
        ..RenderOptions::default()
    };
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    for source_path in sources {
        let source = std::fs::read_to_string(&source_path).expect("read example");
        let context = RenderContext {
            source: &source,
            path: None,
            options: &options,
            mode: RenderMode::Standalone,
            load: &load,
            pixels: false,
            overlay: &overlay,
        };
        let rendered = SunburstPlugin.render(&context).expect("render");
        let normalized = normalize(&rendered.first().expect("a section").svg);
        let stem = source_path.file_stem().unwrap().to_string_lossy();
        let golden = root.join(format!("tests/golden/sunburst-{stem}.svg"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(&golden, &normalized).expect("write golden");
            continue;
        }
        let expected = std::fs::read_to_string(&golden).unwrap_or_else(|_| {
            panic!("missing golden {} (run UPDATE_GOLDEN=1)", golden.display())
        });
        assert_eq!(
            expected, normalized,
            "SVG snapshot mismatch for {stem} (run UPDATE_GOLDEN=1 to update)"
        );
    }
}
