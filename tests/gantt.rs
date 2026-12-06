//! Integration tests for the gantt diagram: the model, the SVG, the bundle
//! runtime, the view of an export and the examples.

use std::path::PathBuf;
use std::process::Command;

mod common;

use swimflow::build::LoadOptions;
use swimflow::core::overlay::Overlay;
use swimflow::core::view::ViewState;
use swimflow::plugin::gantt::GanttPlugin;
use swimflow::plugin::{DiagramPlugin, RenderContext, RenderMode, Rendered};
use swimflow::render::RenderOptions;

const SOURCE: &str = "gantt { unit = ms;\n\
    lane A { task a at 0 for 10; task b after a for 10; }\n\
    lane B [collapsed] { task c at 0 for 5; }\n\
    milestone m after b; }";

fn render_with(source: &str, mode: RenderMode, options: &RenderOptions) -> Rendered {
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    let context = RenderContext {
        source,
        path: None,
        options,
        mode,
        load: &load,
        pixels: false,
        overlay: &overlay,
    };
    GanttPlugin.render(&context).expect("render")
}

fn svg(source: &str) -> String {
    render_with(source, RenderMode::Standalone, &RenderOptions::default()).sections[0]
        .svg
        .clone()
}

#[test]
fn a_folded_lane_leaves_a_plain_export_with_only_its_header() {
    let svg = svg(SOURCE);
    assert!(svg.contains("data-id=\"l1\""), "{svg}");
    assert!(!svg.contains("data-id=\"t2\""), "{svg}");
    assert!(svg.contains("data-id=\"t3\""), "{svg}");
}

#[test]
fn an_export_reproduces_the_view_of_the_page() {
    let mut view = ViewState::default();
    view.collapsed
        .insert("default".to_string(), [0usize, 1].into());
    view.hidden.insert(
        "default".to_string(),
        ["t3".to_string(), "zoom:2".to_string()].into(),
    );
    let options = RenderOptions {
        view,
        ..RenderOptions::default()
    };
    let wide = render_with(SOURCE, RenderMode::Standalone, &options).sections[0]
        .svg
        .clone();
    assert!(!wide.contains("data-id=\"t0\""), "lanes folded: {wide}");
    assert!(!wide.contains("data-id=\"t3\""), "hidden item: {wide}");
    assert!(wide.contains("data-zoom=\"2\""), "{wide}");
    let plain = svg(SOURCE);
    let width = |s: &str| -> i32 {
        let rest = &s[s.find("viewBox=\"0 0 ").unwrap() + 13..];
        rest[..rest.find(' ').unwrap()].parse().unwrap()
    };
    assert!(width(&wide) > width(&plain));
}

#[test]
fn every_format_is_produced() {
    let options = RenderOptions::default();
    let rendered = render_with(SOURCE, RenderMode::Standalone, &options);
    for format in [
        swimflow::render::Format::Svg,
        swimflow::render::Format::Png,
        swimflow::render::Format::Pdf,
    ] {
        let bytes = swimflow::plugin::render_output(format, &rendered, &options).expect("output");
        assert!(!bytes.is_empty(), "{format:?}");
    }
}

#[test]
fn the_runtime_folds_hides_and_zooms_against_the_fake_dom() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node not installed; skipping the gantt runtime test");
        return;
    }
    let dir = common::TempDir::new("swimflow-gantt-runtime-");
    let rendered = render_with(SOURCE, RenderMode::Bundle, &RenderOptions::default());
    let section = &rendered.sections[0];
    let path = dir.join("section.html");
    // The toolbar needs a critical-path button: `m` follows `b` which follows
    // `a`, so the chain is critical.
    let page = format!(
        "<div class=\"swimflow-toolbar-slot\" data-diagram=\"default\">{}</div>\
         <section class=\"swimflow-diagram\" id=\"default\" data-diagram=\"default\">{}</section>",
        section.toolbar, section.svg
    );
    std::fs::write(&path, page).expect("write section");

    let harness = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gantt_runtime.js");
    let output = Command::new("node")
        .arg(&harness)
        .arg(&path)
        .output()
        .expect("run node");
    assert!(
        output.status.success(),
        "gantt runtime harness failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_gantt_examples_render() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/gantt");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("gantt") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let svg = svg(&source);
        usvg::Tree::from_str(&svg, &usvg::Options::default())
            .unwrap_or_else(|e| panic!("invalid SVG for {}: {e}", path.display()));
        let bundle = render_with(&source, RenderMode::Bundle, &RenderOptions::default());
        assert!(bundle.sections[0].toolbar.contains("gantt-collapse-all"));
        seen += 1;
    }
    assert!(seen >= 2, "expected the gantt examples");
}
