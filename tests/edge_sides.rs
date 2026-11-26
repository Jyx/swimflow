//! `from_side` / `to_side`: the edge attributes that pick the side of a node an
//! edge leaves and enters at. The routing itself is unit-tested next to the
//! code (`src/metrics/sides.rs`); these tests go through the public pipeline.

use swimflow::build;
use swimflow::render::{self, Format, RenderOptions};

fn svg(source: &str) -> String {
    let set = build::build_str(source).expect("build");
    let mut out = Vec::new();
    render::render(Format::Svg, &set, &mut out, &RenderOptions::default()).expect("render");
    String::from_utf8(out).expect("utf-8")
}

const SIDES: [&str; 4] = ["top", "bottom", "left", "right"];

#[test]
fn every_pair_of_sides_renders_in_both_orientations() {
    for orientation in ["portrait", "landscape"] {
        for from in SIDES {
            for to in SIDES {
                let source = format!(
                    "{{ orientation = {orientation}; lane a {{ A; C; }} lane b {{ B; }} \
                     A -> B [label = \"x\", from_side = {from}, to_side = {to}]; \
                     A -> C; C -> B; }}"
                );
                let out = svg(&source);
                usvg::Tree::from_str(&out, &usvg::Options::default())
                    .unwrap_or_else(|e| panic!("{orientation} {from}->{to}: {e}"));
            }
        }
    }
}

#[test]
fn rendering_is_deterministic() {
    let source = "{ lane a { A; B; } lane b { C; } \
                  A -> C [from_side = right]; B -> C [from_side = right]; A -> B; }";
    assert_eq!(svg(source), svg(source));
}

#[test]
fn an_edge_without_sides_renders_as_before() {
    // Naming sides on one edge must not move the routes of the others.
    let plain = svg("{ lane a { A; B; } lane b { C; } A -> B; A -> C; }");
    let sided = svg("{ lane a { A; B; } lane b { C; } A -> B; A -> C [from_side = bottom]; }");
    // The plain diagram's `A -> B` path is part of both outputs.
    let first_path = plain
        .lines()
        .find(|line| line.contains("<path") && line.contains("stroke=\"#000000\""))
        .expect("an edge path");
    assert!(sided.contains(first_path), "{first_path}");
}

#[test]
fn the_label_of_a_sided_edge_is_drawn() {
    let out = svg("{ lane a { A; } lane b { B; } \
           A -> B [label = \"direct\", from_side = right, to_side = top]; }");
    assert!(out.contains("direct"));
}

#[test]
fn a_bare_side_attribute_means_automatic() {
    let with = svg("{ A -> B [from_side]; }");
    let without = svg("{ A -> B; }");
    assert_eq!(with, without);
}

#[test]
fn values_are_case_insensitive_and_quotable() {
    let a = svg("{ lane a { A; } lane b { B; } A -> B [from_side = RIGHT, to_side = \"Top\"]; }");
    let b = svg("{ lane a { A; } lane b { B; } A -> B [from_side = right, to_side = top]; }");
    assert_eq!(a, b);
}

#[test]
fn an_invalid_side_names_the_attribute() {
    for source in [
        "{ A -> B [from_side = middle]; }",
        "{ A -> B [to_side = up]; }",
    ] {
        let err = build::build_str(source).unwrap_err().to_string();
        assert!(err.contains("_side"), "{err}");
        assert!(err.contains("top, bottom, left or right"), "{err}");
    }
}

#[test]
fn a_reversed_edge_puts_the_head_at_the_source_side() {
    // `<-` points at the source, so the head sits on the side it leaves from.
    let forward =
        svg("{ lane a { A; } lane b { B; } A -> B [from_side = right, to_side = left]; }");
    let reverse =
        svg("{ lane a { A; } lane b { B; } A <- B [from_side = right, to_side = left]; }");
    assert_ne!(forward, reverse);
}
