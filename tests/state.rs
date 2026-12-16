//! Integration tests for the state machine diagram: the SVG, the output
//! formats, the bundle and the examples.

use std::path::PathBuf;

use swimflow::build::LoadOptions;
use swimflow::core::overlay::Overlay;
use swimflow::plugin::state::StatePlugin;
use swimflow::plugin::{DiagramPlugin, RenderContext, RenderMode, Rendered};
use swimflow::render::RenderOptions;

const SOURCE: &str = "state \"Order\" {\n\
    start idle;\n\
    state idle \"Awaiting payment\";\n\
    state paid \"Payment received\";\n\
    state done \"Completed\" [final];\n\
    idle -> paid: \"pay\";\n\
    paid -> done: \"ship\";\n\
    paid -> idle: \"cancel\"; }";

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
    StatePlugin.render(&context).expect("render")
}

fn svg(source: &str) -> String {
    render_with(source, RenderMode::Standalone, &RenderOptions::default()).sections[0]
        .svg
        .clone()
}

#[test]
fn a_state_machine_draws_states_transitions_and_markers() {
    let svg = svg(SOURCE);
    usvg::Tree::from_str(&svg, &usvg::Options::default())
        .expect("the state machine is a valid SVG");
    for label in ["Awaiting payment", "Payment received", "Completed"] {
        assert!(svg.contains(&format!(">{label}</text>")), "{label}: {svg}");
    }
    // The transitions and their event labels.
    assert!(svg.contains("class=\"state-edge\""), "{svg}");
    assert!(svg.contains(">pay</text>"), "{svg}");
    assert!(svg.contains(">cancel</text>"), "{svg}");
    // The initial dot and the final bullseye.
    assert!(svg.contains("class=\"state-start\""), "{svg}");
    assert!(svg.contains("data-final=\"true\""), "{svg}");
    assert!(svg.contains("<polygon"), "{svg}");
}

#[test]
fn a_cycle_is_drawn_as_a_back_edge() {
    let svg = svg("state { a -> b; b -> c; c -> a; }");
    // The machine lays out left to right even with the cycle; the back edge
    // is one of the routed transitions.
    assert!(svg.contains("data-kind=\"back\""), "{svg}");
    assert!(svg.contains("data-kind=\"forward\""), "{svg}");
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
fn the_vertical_direction_is_accepted() {
    let svg = svg("state { direction = vertical; a -> b; b -> c; }");
    usvg::Tree::from_str(&svg, &usvg::Options::default())
        .expect("the vertical state machine is a valid SVG");
}

#[test]
fn the_state_examples_render() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/state");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("sm") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let svg = svg(&source);
        usvg::Tree::from_str(&svg, &usvg::Options::default())
            .unwrap_or_else(|e| panic!("invalid SVG for {}: {e}", path.display()));
        render_with(&source, RenderMode::Bundle, &RenderOptions::default());
        seen += 1;
    }
    assert!(seen >= 2, "expected the state examples");
}
