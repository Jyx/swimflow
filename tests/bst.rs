//! Integration tests for the BST diagram: the keys and the order check
//! this type adds, and the tree drawing, folding and runtime it reuses.
//!
//! The tree behaviour itself belongs to the tree plugin (`tests/tree.rs`);
//! what is checked here is that a `bst` block gets it for free and that
//! anything that is not a search tree is rejected with the line it broke on.

use swimflow::build::LoadOptions;
use swimflow::core::overlay::Overlay;
use swimflow::plugin::bst::{BstPlugin, check};
use swimflow::plugin::tree;
use swimflow::plugin::{DiagramPlugin, DumpKind, RenderContext, RenderMode, Rendered};
use swimflow::render::RenderOptions;

fn render(source: &str, mode: RenderMode) -> Rendered {
    render_with(source, mode, &RenderOptions::default())
}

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
    BstPlugin.render(&context).expect("render")
}

fn svg(source: &str) -> String {
    render(source, RenderMode::Standalone).sections[0]
        .svg
        .clone()
}

/// The error a source is reported with, as the command line prints it.
fn error(source: &str) -> String {
    let options = RenderOptions::default();
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    match BstPlugin.render(&RenderContext::new(source, &options, &load, &overlay)) {
        Ok(_) => panic!("this source must be rejected"),
        Err(err) => err.to_string(),
    }
}

/// Parse a `bst` source and check the first block, the way the plugin does.
fn checked(source: &str) -> Result<(), String> {
    let document = tree::parser::parse_with("bst", source).expect("parse");
    check::check(&document.trees[0])
}

/// The width of the canvas, from the `width="…"` of the `<svg …>` tag.
fn width(svg: &str) -> i32 {
    let tag = svg.split("<svg").nth(1).expect("the svg tag");
    let value = tag
        .split("width=\"")
        .nth(1)
        .expect("a width")
        .split('"')
        .next();
    value.expect("a width").parse::<i32>().expect("a number")
}

/// The height of the canvas, from the `height="…"` of the `<svg …>` tag.
fn height(svg: &str) -> i32 {
    let tag = svg.split("<svg").nth(1).expect("the svg tag");
    let value = tag
        .split("height=\"")
        .nth(1)
        .expect("a height")
        .split('"')
        .next();
    value.expect("a height").parse::<i32>().expect("a number")
}

/// The x/y of a `<text …>needle</text>` element.
fn text_position(svg: &str, needle: &str) -> Option<(f32, f32)> {
    let start = svg.find(needle)?;
    let prefix = &svg[..start];
    let tag = &prefix[prefix.rfind("<text ").expect("the text tag")..];
    let x = tag.split("x=\"").nth(1)?.split('"').next()?.parse().ok()?;
    let y = tag.split("y=\"").nth(1)?.split('"').next()?.parse().ok()?;
    Some((x, y))
}

#[test]
fn a_search_tree_is_drawn_with_its_keys_and_the_tree_classes() {
    let source = "bst { root 50; 30 { 20; 40; } 70 { 60; 80; } }";
    let drawing = svg(source);
    assert!(
        drawing.contains("class=\"swimflow-tree\""),
        "the tree drawing is reused"
    );
    for key in ["50", "30", "20", "40", "70", "60", "80"] {
        assert!(
            drawing.contains(&format!(">{key}</text>")),
            "{key}: {drawing}"
        );
    }
    usvg::Tree::from_str(&drawing, &usvg::Options::default()).expect("valid SVG");
    assert_eq!(
        drawing,
        self::svg(source),
        "the same source gives the same bytes"
    );
}

#[test]
fn the_smaller_key_of_a_pair_is_drawn_on_the_left() {
    let drawing = svg("bst { root 50; 30 { 20; 40; } 70 { 60; 80; } }");
    let left = text_position(&drawing, ">20</text>").expect("the left leaf");
    let right = text_position(&drawing, ">40</text>").expect("the right leaf");
    assert!(left.0 < right.0, "20 at {left:?}, 40 at {right:?}");
    assert_eq!(left.1, right.1, "the two leaves sit on one row");

    // The whole left subtree stays left of the root, the right subtree right.
    let root = text_position(&drawing, ">50</text>").expect("the root");
    let small = text_position(&drawing, ">30</text>").expect("the left subtree");
    assert!(small.0 < root.0, "30 at {small:?}, 50 at {root:?}");
    let large = text_position(&drawing, ">70</text>").expect("the right subtree");
    assert!(large.0 > root.0, "70 at {large:?}, 50 at {root:?}");
}

#[test]
fn negative_keys_and_a_landscape_tree_work_the_same_way() {
    let source =
        "bst {\n  orientation = landscape;\n  root 0;\n\n  -10 { -20; -5; }\n  10 { 5; 20; }\n}";
    let drawing = svg(source);
    for key in ["0", "-10", "-20", "-5", "10", "5", "20"] {
        assert!(
            drawing.contains(&format!(">{key}</text>")),
            "{key}: {drawing}"
        );
    }
    assert!(
        drawing.contains("data-orientation=\"landscape\""),
        "{drawing}"
    );
    usvg::Tree::from_str(&drawing, &usvg::Options::default()).expect("valid SVG");
}

#[test]
fn an_ordered_tree_passes_the_check() {
    for source in [
        "bst { root 50; 30; 70; }",
        "bst { root 50; 30 { 20; 40; } 70 { 60; 80; } }",
        "bst 50 { 30; 70; }",
        "bst { root 50; 30 { 20 { 10; } } 70; }",
        "bst { root 0; -10 { -20; -5; } 10 { 5; 20; } }",
        "bst { root 50; 70 { 60; 90; } }",
    ] {
        assert!(checked(source).is_ok(), "{source}");
    }
}

#[test]
fn a_key_has_to_be_a_whole_number() {
    let report = error("bst { root 50; top; }");
    assert!(report.contains("not a whole number"), "{report}");
    assert!(report.contains("\"top\""), "{report}");
    assert!(report.contains("line 1"), "{report}");
}

#[test]
fn a_node_has_at_most_two_children() {
    let report = error("bst { root 50; 30 { 10; 20; 40; } }");
    assert!(report.contains("at most two children"), "{report}");

    // The line of the node that has too many children is reported.
    let report = error("bst \"T\" {\n  root 50;\n\n  30 {\n    10;\n    20;\n    40;\n  }\n}");
    assert!(report.contains("line 4"), "{report}");
}

#[test]
fn the_order_holds_for_the_whole_subtree() {
    // 55 hangs under 30, so its range ends at 30 and at the root 50.
    let report = error("bst { root 50; 30 { 20; 55; } }");
    assert!(
        report.contains("the key 55 is not smaller than 50"),
        "{report}"
    );
    let report = error("bst { root 50; 70 { 45; 80; } }");
    assert!(
        report.contains("the key 45 is not greater than 50"),
        "{report}"
    );
}

#[test]
fn two_children_are_written_left_first() {
    let report = error("bst { root 50; 70 { 60; 90; } 30; }");
    assert!(
        report.contains("the children of 50 are written the wrong way round"),
        "{report}"
    );
    // One child says its own side by its key, so it needs no order.
    assert!(
        checked("bst { root 50; 70 { 60; 90; } }").is_ok(),
        "a chain to the right"
    );
    assert!(
        checked("bst { root 50; 30 { 20; } }").is_ok(),
        "a chain to the left"
    );
}

#[test]
fn a_key_used_twice_is_reported() {
    let report = error("bst { root 50; 50; }");
    assert!(report.contains("the key 50 is used twice"), "{report}");
    // The duplicate of an uncle is caught by the range, not by the name.
    let report = error("bst { root 50; 30 { 20; 30; } }");
    assert!(
        report.contains("the key 30 is not greater than 30"),
        "{report}"
    );
}

#[test]
fn a_block_needs_a_key_for_its_root() {
    let report = error("bst { A; }");
    assert!(report.contains("needs a root key"), "{report}");
    // A block name is only a name, so such a block still has to say its root.
    let report = error("bst \"Search tree\" { 30; }");
    assert!(report.contains("needs a root key"), "{report}");
    assert!(report.contains("\"Search tree\""), "{report}");
    // A block named with a number says the root key itself.
    assert!(
        checked("bst 50 { 30; 70; }").is_ok(),
        "a numeric block name is a key"
    );
}

#[test]
fn a_branch_gets_the_fold_circles_the_tree_draws() {
    let open = svg("bst { root 50; 30 { 20; 40; } 70; }");
    // One circle for the root and one for 30; 70 is a leaf and gets none.
    assert_eq!(open.matches("class=\"tree-toggle\"").count(), 2, "{open}");
    assert!(open.contains("aria-label=\"Collapse\""), "{open}");

    let folded = svg("bst { root 50; 30 [collapsed] { 20; 40; } 70; }");
    assert!(folded.contains("aria-label=\"Expand\""), "{folded}");
    // The folded subtree stays in the document so it can be unfolded.
    assert!(folded.contains(">20</text>"), "{folded}");
    // A folded branch takes no room: the canvas is narrower.
    assert!(width(&folded) < width(&open), "{folded} vs {open}");

    // `collapsed = false` unfolds again.
    let off = svg("bst { root 50; 30 [collapsed = false] { 20; } 70; }");
    assert!(off.contains("aria-label=\"Collapse\""), "{off}");
}

#[test]
fn a_download_carries_the_folds_the_preview_made() {
    // n0 is 50, n1 is 30, n2 is 70, n3 is 20, n4 is 60, n5 is 10.
    let source = "bst { root 50; 30 { 20 { 10; } } 70 { 60; } }";
    let mut options = RenderOptions::default();
    options
        .view
        .collapsed
        .insert("default".to_string(), [3usize].into());
    let rendered = render_with(source, RenderMode::Standalone, &options);
    let folded = rendered.sections[0].svg.clone();
    let open = svg(source);
    assert!(
        height(&folded) < height(&open),
        "the child of 20 takes no room"
    );
    assert!(folded.contains(">10</text>"), "{folded}");

    // Hiding the fold circles is the other thing the preview can ask for.
    let mut hidden = RenderOptions::default();
    hidden
        .view
        .hidden
        .insert("default".to_string(), ["folding".to_string()].into());
    let rendered = render_with(source, RenderMode::Standalone, &hidden);
    let circles = rendered.sections[0].svg.clone();
    assert!(!circles.contains("tree-toggle"), "{circles}");
}

#[test]
fn a_bundle_runs_the_tree_runtime_with_the_folding_toolbar() {
    use swimflow::core::html;
    let rendered = render("bst { root 50; 30 { 20; } 70; }", RenderMode::Bundle);
    let section = &rendered.sections[0];
    let scripts = &section.scripts;
    let toolbar = &section.toolbar;
    assert!(
        scripts.contains(&tree::RUNTIME),
        "the bundle carries the shared runtime: {scripts:?}"
    );
    assert!(toolbar.contains("tree-collapse-all"), "{toolbar}");

    let page = html::bundle(&rendered.sections, &section.key, "");
    assert_eq!(page.matches(">Collapse all</button>").count(), 1, "{page}");
    assert_eq!(page.matches(">Expand all</button>").count(), 1, "{page}");
    assert_eq!(page.matches(">Hide folding</button>").count(), 1, "{page}");
    // The runtime is inlined once, however many sections ask for it.
    let both = render(
        "bst one { root 50; 30 { 20; } } bst two { root 40; 30; }",
        RenderMode::Bundle,
    );
    let page = html::bundle(&both.sections, &both.sections[0].key, "");
    assert_eq!(page.matches("function layoutTree").count(), 1, "{page}");

    // A tree with nothing to fold gets no buttons; neither does a file.
    let flat = render("bst { root 50; }", RenderMode::Bundle).sections[0]
        .toolbar
        .clone();
    assert!(flat.is_empty(), "{flat}");
    let file = render("bst { root 50; 30 { 20; } }", RenderMode::Standalone);
    assert!(file.sections[0].toolbar.is_empty(), "a file has no buttons");
}

#[test]
fn ref_opens_another_bst_block_of_the_file() {
    let source = "bst \"Whole\" {\n  root 50;\n  30 [ref = \"sub\"];\n  70;\n}\n\nbst \"sub\" {\n  root 30;\n  20;\n  40;\n}\n";
    let bundle = render(source, RenderMode::Bundle);
    assert_eq!(bundle.sections.len(), 2, "one section per block");
    assert_eq!(bundle.sections[1].key, "sub-n1", "{:?}", bundle.sections);
    assert!(bundle.warnings.is_empty(), "{:?}", bundle.warnings);
    let first = &bundle.sections[0].svg;
    assert!(first.contains("data-target=\"sub-n1\""), "{first}");

    // A standalone file cannot navigate, so the link is shown disabled.
    let file = svg(source);
    assert!(file.contains("data-link-disabled=\"true\""), "{file}");
}

#[test]
fn a_ref_that_leads_nowhere_is_a_warning_and_stays_visible() {
    let rendered = render("bst { root 50; 30 [ref = \"gone\"]; }", RenderMode::Bundle);
    assert_eq!(rendered.warnings.len(), 1, "{:?}", rendered.warnings);
    assert!(
        rendered.warnings[0].contains("unknown bst \"gone\""),
        "{:?}",
        rendered.warnings
    );
    assert!(
        !rendered.sections[0].svg.contains("data-target"),
        "{:?}",
        rendered.sections[0].svg
    );

    // A `bst` plugin warns about other files the way the tree plugin does.
    let rendered = render(
        "bst { root 50; 30 [ref = \"other.bst#sub\"]; }",
        RenderMode::Bundle,
    );
    assert!(
        rendered.warnings[0].contains("another file"),
        "{:?}",
        rendered.warnings
    );
}

#[test]
fn the_dumps_name_the_keys_and_their_boxes() {
    let options = RenderOptions::default();
    let load = LoadOptions::default();
    let overlay = Overlay::new();
    let context = RenderContext::new("bst { root 50; 30 { 20; } }", &options, &load, &overlay);

    let model = BstPlugin
        .dump(DumpKind::Model, &context)
        .expect("the model dump");
    assert!(
        model.contains("bst -\n  root 50\n  key 30\n    key 20"),
        "{model}"
    );

    let geometry = BstPlugin
        .dump(DumpKind::Geometry, &context)
        .expect("the geometry dump");
    assert!(geometry.contains("node \"20\" depth 2"), "{geometry}");
}
