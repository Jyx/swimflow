//! Integration tests for the timing diagram: the SVG, the output formats,
//! the bundle and the examples.

use std::path::PathBuf;

use swimflow::build::LoadOptions;
use swimflow::core::overlay::Overlay;
use swimflow::plugin::timing::TimingPlugin;
use swimflow::plugin::{DiagramPlugin, RenderContext, RenderMode, Rendered};
use swimflow::render::RenderOptions;

const SOURCE: &str = "timing { unit = ns;\n\
    clock SCLK [period = 2];\n\
    signal CS { 1 for 2; 0 for 6; 1 for 2; }\n\
    signal MOSI { X for 2; 0 for 2; 1 for 4; }\n\
    marker \"M\" at 4; }";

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
    TimingPlugin.render(&context).expect("render")
}

fn svg(source: &str) -> String {
    render_with(source, RenderMode::Standalone, &RenderOptions::default()).sections[0]
        .svg
        .clone()
}

#[test]
fn a_timing_draws_every_signal() {
    let svg = svg(SOURCE);
    usvg::Tree::from_str(&svg, &usvg::Options::default())
        .expect("the timing diagram is a valid SVG");
    for label in ["SCLK", "CS", "MOSI"] {
        assert!(svg.contains(&format!(">{label}</text>")), "{label}: {svg}");
    }
    assert!(svg.contains("data-kind=\"clock\""), "{svg}");
    assert!(svg.contains("data-kind=\"wave\""), "{svg}");
    // The X segment is a box, the marker a dashed line.
    assert!(svg.contains("timing-box"), "{svg}");
    assert!(svg.contains("stroke-dasharray=\"4\""), "{svg}");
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
fn the_bundle_is_static() {
    let rendered = render_with(SOURCE, RenderMode::Bundle, &RenderOptions::default());
    let section = &rendered.sections[0];
    assert!(section.scripts.is_empty());
    assert!(section.toolbar.is_empty());
}

#[test]
fn the_timing_examples_render() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/timing");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("timing") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let svg = svg(&source);
        usvg::Tree::from_str(&svg, &usvg::Options::default())
            .unwrap_or_else(|e| panic!("invalid SVG for {}: {e}", path.display()));
        render_with(&source, RenderMode::Bundle, &RenderOptions::default());
        seen += 1;
    }
    assert!(seen >= 2, "expected the timing examples");
}
