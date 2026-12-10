//! The resolved euler model: labels, classes and sizes with their defaults.
//!
//! The parser keeps the explicit percentages as written. The model fills in
//! the defaults: a set without a size uses the diagram's `size` (100% when
//! that is absent). A parent's percentage is a *minimum*: the layout grows it
//! when its nested sets need more room.

use std::collections::BTreeMap;

use super::ast::{self, Attr, attr_value};

/// An overlapping group, as indices into the surrounding set list.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlap {
    /// The sets that share the region.
    pub members: Vec<usize>,
    /// The label description for the shared region. It is not a separate set
    /// and does not create a closed curve.
    pub region: Set,
    /// The line the statement starts on (for diagnostics).
    pub line: usize,
}

/// An explicitly disjoint group, as indices into the surrounding set list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disjoint {
    /// The sets whose intersection is explicitly empty.
    pub members: Vec<usize>,
    /// The line the statement starts on (for diagnostics).
    pub line: usize,
}

/// The declared relationship between two sets in one scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relationship {
    /// The source explicitly declares a non-empty intersection.
    Overlap,
    /// The source explicitly declares an empty intersection.
    Disjoint,
    /// The source does not establish a relationship between the sets.
    Unspecified,
}

/// The closed curve a set is drawn with (`shape` attribute).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// A circle; the default.
    #[default]
    Circle,
    /// A rectangle with rounded corners.
    Rect,
    /// An ellipse, wider than it is tall.
    Ellipse,
    /// A free-form outline. The source cannot ask for it: the layout picks
    /// it for a set that circles cannot draw.
    Curve,
}

impl Shape {
    /// The name used in the source and in the SVG.
    pub fn name(self) -> &'static str {
        match self {
            Shape::Circle => "circle",
            Shape::Rect => "rect",
            Shape::Ellipse => "ellipse",
            Shape::Curve => "curve",
        }
    }
}

/// A set with its label and size resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    /// The source name.
    pub name: String,
    /// The text drawn instead of the name (`label` attribute).
    pub label: String,
    /// The radius as a percentage of the layout's base radius for an ordinary
    /// set. For an overlap label it is a nominal label scale.
    pub size: f64,
    /// The closed curve the set is drawn with.
    pub shape: Shape,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The sets contained in this one, in source order.
    pub children: Vec<Set>,
    /// The overlapping groups among the children, in source order.
    pub overlaps: Vec<Overlap>,
    /// The explicitly disjoint groups among the children, in source order.
    pub disjoints: Vec<Disjoint>,
    /// The line the set starts on (for diagnostics).
    pub line: usize,
}

impl Set {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The declared relationship between two direct children.
    pub fn relationship(&self, first: usize, second: usize) -> Relationship {
        relationship(&self.overlaps, &self.disjoints, first, second)
    }
}

/// One resolved euler diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// Diagram-level attributes (`size`, `width`, `height`).
    pub attrs: Vec<Attr>,
    /// The outermost sets, in source order.
    pub sets: Vec<Set>,
    /// The overlapping groups among the outermost sets, in source order.
    pub overlaps: Vec<Overlap>,
    /// The explicitly disjoint groups among the outermost sets, in source
    /// order.
    pub disjoints: Vec<Disjoint>,
}

impl Diagram {
    /// The value of the diagram attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The declared relationship between two outermost sets.
    pub fn relationship(&self, first: usize, second: usize) -> Relationship {
        relationship(&self.overlaps, &self.disjoints, first, second)
    }
}

/// A resolved file: one or more euler diagrams.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub diagrams: Vec<Diagram>,
}

/// Build the resolved document from the syntax tree.
///
/// Class definitions are collected first, so `class` may be written before or
/// after the sets that use it. A class contributes its attributes as defaults;
/// the attributes written on the set win. An unknown class is an error, as in
/// the other diagram types.
pub fn build(ast: &ast::Document) -> Result<Document, String> {
    let mut diagrams = Vec::new();
    for euler in &ast.eulers {
        let classes: BTreeMap<&str, &[Attr]> = euler
            .classes
            .iter()
            .map(|class| (class.name.as_str(), class.attrs.as_slice()))
            .collect();
        let default_size = size_attr(&euler.attrs, "size")?.unwrap_or(100.0);
        let sets: Vec<Set> = euler
            .sets
            .iter()
            .map(|set| build_set(set, &classes, default_size))
            .collect::<Result<_, _>>()?;
        let overlaps = resolve_overlaps(&euler.overlaps, &sets, &classes, default_size)?;
        let disjoints = resolve_disjoints(&euler.disjoints, &sets, &overlaps)?;
        diagrams.push(Diagram {
            id: euler.id.clone(),
            attrs: euler.attrs.clone(),
            sets,
            overlaps,
            disjoints,
        });
    }
    Ok(Document { diagrams })
}

fn build_set(
    set: &ast::Set,
    classes: &BTreeMap<&str, &[Attr]>,
    default_size: f64,
) -> Result<Set, String> {
    let at_line = |message: String| format!("line {}: {message}", set.line);
    let attrs = resolve_attrs(&set.attrs, classes).map_err(at_line)?;
    let size = match set.size {
        Some(size) => size,
        None => size_attr(&attrs, "size")
            .map_err(at_line)?
            .unwrap_or(default_size),
    };
    let label = attr_value(&attrs, "label")
        .map(str::to_string)
        .unwrap_or_else(|| set.name.clone());
    let shape = shape_attr(&attrs);
    let children: Vec<Set> = set
        .children
        .iter()
        .map(|child| build_set(child, classes, default_size))
        .collect::<Result<_, _>>()?;
    let overlaps = resolve_overlaps(&set.overlaps, &children, classes, default_size)?;
    let disjoints = resolve_disjoints(&set.disjoints, &children, &overlaps)?;
    Ok(Set {
        name: set.name.clone(),
        label,
        size,
        shape,
        attrs,
        children,
        overlaps,
        disjoints,
        line: set.line,
    })
}

/// Resolve `overlap A, B, ... { ... }` names to indices in `sets` and build
/// the label description for the shared region.
///
/// A set may belong to more than one overlap group. Each group names its own
/// shared region; unrelated pairs have no declared relationship.
fn resolve_overlaps(
    ast: &[ast::Overlap],
    sets: &[Set],
    classes: &BTreeMap<&str, &[Attr]>,
    default_size: f64,
) -> Result<Vec<Overlap>, String> {
    let mut overlaps = Vec::new();
    for overlap in ast {
        let members: Vec<usize> = overlap
            .members
            .iter()
            .map(|name| index_of(sets, name, overlap.line))
            .collect::<Result<_, _>>()?;
        for (position, &index) in members.iter().enumerate() {
            if members[..position].contains(&index) {
                return Err(format!(
                    "line {}: a set cannot overlap itself: {:?}",
                    overlap.line, sets[index].name
                ));
            }
        }
        if members.len() > 4 {
            return Err(format!(
                "line {}: a {}-way overlap with one shared region cannot be drawn without \
                 adding regions the source does not declare; at most four sets can share \
                 one region",
                overlap.line,
                members.len()
            ));
        }
        let mut sorted = members.clone();
        sorted.sort_unstable();
        if let Some(previous) = overlaps.iter().find(|previous: &&Overlap| {
            let mut other = previous.members.clone();
            other.sort_unstable();
            other == sorted
        }) {
            return Err(format!(
                "line {}: these sets already share a region declared on line {}",
                overlap.line, previous.line
            ));
        }
        let first_shape = sets[members[0]].shape;
        for &index in &members {
            if sets[index].shape == Shape::Ellipse {
                return Err(format!(
                    "line {}: {:?} has shape = ellipse; only circle and rect sets can \
                     overlap, and only with a set of the same shape",
                    overlap.line, sets[index].name
                ));
            }
            if sets[index].shape != first_shape {
                return Err(format!(
                    "line {}: {:?} and {:?} have different shapes; an overlap needs \
                     circle sets only or two rect sets",
                    overlap.line, sets[members[0]].name, sets[index].name
                ));
            }
        }
        if first_shape == Shape::Rect && members.len() > 2 {
            return Err(format!(
                "line {}: only two rect sets can share a region; a {}-way overlap \
                 needs circle sets",
                overlap.line,
                members.len()
            ));
        }
        if first_shape == Shape::Rect
            && let Some(shared) = members.iter().find(|&&index| {
                overlaps
                    .iter()
                    .any(|other: &Overlap| other.members.contains(&index))
            })
        {
            return Err(format!(
                "line {}: the rect set {:?} is already in another overlap; a rect set \
                 can overlap only one other set",
                overlap.line, sets[*shared].name
            ));
        }
        let region = build_set(&overlap.region, classes, default_size)?;
        overlaps.push(Overlap {
            members,
            region,
            line: overlap.line,
        });
    }

    // Three circles that share a middle region also share a region two at a
    // time. Each of those must be declared too, so the drawing has no
    // region the source does not name.
    for overlap in overlaps.iter().filter(|overlap| overlap.members.len() == 3) {
        let m = &overlap.members;
        for (first, second) in [(m[0], m[1]), (m[0], m[2]), (m[1], m[2])] {
            let declared = overlaps.iter().any(|pair| {
                pair.members.len() == 2
                    && pair.members.contains(&first)
                    && pair.members.contains(&second)
            });
            if !declared {
                return Err(format!(
                    "line {}: circles that share a region of three sets also share one \
                     of {:?} and {:?}; declare it with overlap {:?}, {:?} {{ ... }}",
                    overlap.line,
                    sets[first].name,
                    sets[second].name,
                    sets[first].name,
                    sets[second].name
                ));
            }
        }
    }
    for overlap in overlaps.iter().filter(|overlap| overlap.members.len() == 4) {
        check_four_way(overlap, &overlaps, sets)?;
    }
    Ok(overlaps)
}

/// Check a four-set overlap. It is drawn as four ellipses that show every
/// one of the fifteen regions, so the source must name each of them, and
/// the four sets must not take part in other overlaps or have children.
fn check_four_way(overlap: &Overlap, overlaps: &[Overlap], sets: &[Set]) -> Result<(), String> {
    let m = &overlap.members;
    for &index in m {
        if !sets[index].children.is_empty() {
            return Err(format!(
                "line {}: {:?} is in a four-set overlap and cannot contain other sets",
                overlap.line, sets[index].name
            ));
        }
    }
    let mut subsets: Vec<Vec<usize>> = Vec::new();
    for mask in 1u32..15 {
        if mask.count_ones() >= 2 {
            subsets.push(
                (0..4)
                    .filter(|bit| mask & (1 << bit) != 0)
                    .map(|bit| m[bit])
                    .collect(),
            );
        }
    }
    for subset in &subsets {
        let declared = overlaps.iter().any(|other| {
            other.members.len() == subset.len() && subset.iter().all(|i| other.members.contains(i))
        });
        if !declared {
            let names: Vec<String> = subset
                .iter()
                .map(|&i| format!("{:?}", sets[i].name))
                .collect();
            return Err(format!(
                "line {}: four sets that share a region also share one of {}; declare it \
                 with overlap {} {{ ... }}",
                overlap.line,
                names.join(" and "),
                names.join(", ")
            ));
        }
    }
    if let Some(other) = overlaps.iter().find(|other| {
        other.members.iter().any(|i| m.contains(i)) && other.members.iter().any(|i| !m.contains(i))
    }) {
        return Err(format!(
            "line {}: the sets of the four-set overlap on line {} cannot overlap other sets",
            other.line, overlap.line
        ));
    }
    Ok(())
}

/// Resolve explicit disjoint statements and reject contradictory overlaps.
fn resolve_disjoints(
    ast: &[ast::Disjoint],
    sets: &[Set],
    overlaps: &[Overlap],
) -> Result<Vec<Disjoint>, String> {
    let mut disjoints = Vec::new();
    for disjoint in ast {
        let members: Vec<usize> = disjoint
            .members
            .iter()
            .map(|name| index_of(sets, name, disjoint.line))
            .collect::<Result<_, _>>()?;
        for (position, &index) in members.iter().enumerate() {
            if members[..position].contains(&index) {
                return Err(format!(
                    "line {}: a set cannot be disjoint from itself: {:?}",
                    disjoint.line, sets[index].name
                ));
            }
        }
        for first in 0..members.len() {
            for second in first + 1..members.len() {
                if relationship(overlaps, &[], members[first], members[second])
                    == Relationship::Overlap
                {
                    return Err(format!(
                        "line {}: {:?} and {:?} cannot be both overlapping and disjoint",
                        disjoint.line, sets[members[first]].name, sets[members[second]].name
                    ));
                }
            }
        }
        disjoints.push(Disjoint {
            members,
            line: disjoint.line,
        });
    }
    Ok(disjoints)
}

/// The declared relationship between two sets in one scope.
pub(crate) fn relationship(
    overlaps: &[Overlap],
    disjoints: &[Disjoint],
    first: usize,
    second: usize,
) -> Relationship {
    if overlaps
        .iter()
        .any(|overlap| overlap.members.contains(&first) && overlap.members.contains(&second))
    {
        Relationship::Overlap
    } else if disjoints
        .iter()
        .any(|disjoint| disjoint.members.contains(&first) && disjoint.members.contains(&second))
    {
        Relationship::Disjoint
    } else {
        Relationship::Unspecified
    }
}

/// The index of the direct child called `name`, or an error when it is
/// missing or ambiguous.
fn index_of(sets: &[Set], name: &str, line: usize) -> Result<usize, String> {
    let mut found = None;
    for (index, set) in sets.iter().enumerate() {
        if set.name == name {
            if found.is_some() {
                return Err(format!(
                    "line {line}: the set name {name:?} is used more than once"
                ));
            }
            found = Some(index);
        }
    }
    found.ok_or_else(|| format!("line {line}: unknown set: {name}"))
}

/// A size attribute is a percentage too; a trailing `%` is accepted in case
/// the value is written by a class or copied from a set declaration.
fn size_attr(attrs: &[Attr], key: &str) -> Result<Option<f64>, String> {
    let Some(raw) = attr_value(attrs, key) else {
        return Ok(None);
    };
    let text = raw.trim();
    let text = text.strip_suffix('%').unwrap_or(text).trim();
    let value = text
        .parse::<f64>()
        .map_err(|_| format!("invalid size: {raw:?}"))?;
    if !value.is_finite() || value <= 0.0 {
        return Err(format!("a size must be greater than zero: {raw:?}"));
    }
    Ok(Some(value))
}

/// The `shape` attribute: `rect`, `ellipse`, or a circle for anything else.
///
/// The attribute was ignored before shapes existed, so another value is kept
/// as an unknown attribute and draws the default circle, as it always did.
fn shape_attr(attrs: &[Attr]) -> Shape {
    match attr_value(attrs, "shape").map(str::trim) {
        Some("rect") => Shape::Rect,
        Some("ellipse") => Shape::Ellipse,
        _ => Shape::Circle,
    }
}

/// Apply the class named by the `class` attribute, then the set's own
/// attributes. The set wins because [`attr_value`] reads the list backwards.
fn resolve_attrs(attrs: &[Attr], classes: &BTreeMap<&str, &[Attr]>) -> Result<Vec<Attr>, String> {
    let mut merged = Vec::new();
    if let Some(class_name) = attr_value(attrs, "class") {
        let class_attrs = classes
            .get(class_name)
            .ok_or_else(|| format!("unknown class: {class_name}"))?;
        merged.extend(class_attrs.iter().cloned());
    }
    merged.extend(attrs.iter().cloned());
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::super::parser::parse;
    use super::*;

    fn model(source: &str) -> Document {
        build(&parse(source).unwrap()).unwrap()
    }

    #[test]
    fn sets_default_to_one_hundred_percent() {
        let document = model("euler { A; B: 40%; C: 120; }");
        let sets = &document.diagrams[0].sets;
        assert_eq!(sets[0].size, 100.0);
        assert_eq!(sets[1].size, 40.0);
        assert_eq!(sets[2].size, 120.0);
    }

    #[test]
    fn the_diagram_sets_the_default_size() {
        let document = model("euler { size = 75; A; B: 150%; }");
        let sets = &document.diagrams[0].sets;
        assert_eq!(sets[0].size, 75.0);
        assert_eq!(sets[1].size, 150.0);
    }

    #[test]
    fn a_class_can_set_the_size_and_label() {
        let document = model(
            "euler { class big [size = 140, label = Large, color = red]; A [class = big]; B [class = big, label = Small]; }",
        );
        let sets = &document.diagrams[0].sets;
        assert_eq!(sets[0].size, 140.0);
        assert_eq!(sets[0].label, "Large");
        assert_eq!(sets[1].label, "Small");
        assert_eq!(sets[0].attr("color"), Some("red"));
    }

    #[test]
    fn nested_sets_are_resolved_recursively() {
        let document = model("euler { Animals { Mammals { Dogs; Cats; } Birds; } }");
        let animals = &document.diagrams[0].sets[0];
        assert_eq!(animals.children.len(), 2);
        assert_eq!(animals.children[0].children.len(), 2);
        assert_eq!(animals.children[0].children[0].label, "Dogs");
    }

    #[test]
    fn classes_may_be_defined_after_use_and_on_children() {
        let document =
            model("euler { Parent { Child [class = later]; } class later [color = green]; }");
        assert_eq!(
            document.diagrams[0].sets[0].children[0].attr("color"),
            Some("green")
        );
    }

    #[test]
    fn overlap_names_resolve_to_indices() {
        let document = model("euler { A; B; C; overlap A, C { Both; } }");
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.overlaps.len(), 1);
        assert_eq!(diagram.overlaps[0].members, [0, 2]);
        assert_eq!(diagram.overlaps[0].region.label, "Both");

        let document = model("euler { Root { A; B; overlap B, A { Both: 20%; } } }");
        assert_eq!(document.diagrams[0].sets[0].overlaps[0].members, [1, 0]);
        assert_eq!(document.diagrams[0].sets[0].overlaps[0].region.size, 20.0);
    }

    const FOUR: &str = "euler { A; B; C; D; \
        overlap A, B {x;} overlap A, C {x;} overlap A, D {x;} overlap B, C {x;} \
        overlap B, D {x;} overlap C, D {x;} overlap A, B, C {x;} overlap A, B, D {x;} \
        overlap A, C, D {x;} overlap B, C, D {x;} overlap A, B, C, D { All; } }";

    #[test]
    fn a_five_way_overlap_is_rejected() {
        let ast = parse("euler { A; B; C; D; E; overlap A, B, C, D, E { All; } }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("at most four"), "{err}");
    }

    #[test]
    fn a_four_way_overlap_needs_every_smaller_region() {
        let ast = parse("euler { A; B; C; D; overlap A, B, C, D { All; } }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("overlap \"A\", \"B\" {"), "{err}");

        let document = model(FOUR);
        assert_eq!(document.diagrams[0].overlaps.len(), 11);
    }

    #[test]
    fn a_four_way_overlap_keeps_its_sets_to_itself() {
        let source = FOUR
            .replace("A; B;", "A; B; E;")
            .replace("} }", "} overlap A, E {y;} }");
        let err = build(&parse(&source).unwrap()).unwrap_err();
        assert!(err.contains("cannot overlap other sets"), "{err}");

        let source = FOUR.replace("A; B;", "A { X; } B;");
        let err = build(&parse(&source).unwrap()).unwrap_err();
        assert!(err.contains("cannot contain other sets"), "{err}");
    }

    #[test]
    fn a_three_way_overlap_needs_every_pair() {
        let ast = parse("euler {\n A; B; C;\n overlap A, B { AB; }\n overlap A, B, C { All; }\n}")
            .unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.starts_with("line 4:"), "{err}");
        assert!(err.contains("overlap \"A\", \"C\""), "{err}");

        let document = model(
            "euler { A; B; C; overlap A, B, C { All; } overlap A, B { AB; } \
             overlap B, C { BC; } overlap A, C { AC; } }",
        );
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.overlaps[0].members, [0, 1, 2]);
        assert_eq!(diagram.relationship(0, 2), Relationship::Overlap);
    }

    #[test]
    fn an_overlap_needs_known_distinct_sets() {
        let ast = parse("euler { A; B; overlap A, Missing { Both; } }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("unknown set"), "{err}");
        assert!(err.contains("Missing"), "{err}");

        let ast = parse("euler { A; overlap A, A { Both; } }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("cannot overlap itself"), "{err}");
    }

    #[test]
    fn a_set_can_have_more_than_one_overlap_group() {
        let document = model("euler { A; B; C; overlap A, B { AB; } overlap B, C { BC; } }");
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.overlaps.len(), 2);
        assert_eq!(diagram.overlaps[0].members, [0, 1]);
        assert_eq!(diagram.overlaps[1].members, [1, 2]);
    }

    #[test]
    fn overlap_names_must_be_unambiguous() {
        let ast = parse("euler { A; A; overlap A, B { Both; } B; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("used more than once"), "{err}");
    }

    #[test]
    fn explicit_relationships_are_distinct_from_unspecified_pairs() {
        let document = model("euler { A; B; C; overlap A, B { AB; } disjoint A, C; }");
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.relationship(0, 1), Relationship::Overlap);
        assert_eq!(diagram.relationship(0, 2), Relationship::Disjoint);
        assert_eq!(diagram.relationship(1, 2), Relationship::Unspecified);
    }

    #[test]
    fn contradictory_relationships_are_rejected() {
        let ast = parse("euler { A; B; overlap A, B { AB; } disjoint A, B; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("both overlapping and disjoint"), "{err}");
    }

    #[test]
    fn the_shape_attribute_defaults_to_a_circle() {
        let document = model(
            "euler { class box [shape = rect]; A; B [shape = rect]; C [shape = ellipse]; D [class = box]; }",
        );
        let shapes: Vec<Shape> = document.diagrams[0]
            .sets
            .iter()
            .map(|set| set.shape)
            .collect();
        assert_eq!(
            shapes,
            [Shape::Circle, Shape::Rect, Shape::Ellipse, Shape::Rect]
        );

        // Before shapes existed the attribute was ignored, so an unknown
        // value still draws a circle rather than failing.
        let document = model("euler { A [shape = star]; }");
        assert_eq!(document.diagrams[0].sets[0].shape, Shape::Circle);
        assert_eq!(document.diagrams[0].sets[0].attr("shape"), Some("star"));
    }

    #[test]
    fn overlaps_of_other_shapes_are_limited() {
        let ok = "euler { A [shape = rect]; B [shape = rect]; overlap A, B { AB; } }";
        assert!(build(&parse(ok).unwrap()).is_ok());

        let mixed = "euler { A [shape = rect]; B;\n overlap A, B { AB; } }";
        let err = build(&parse(mixed).unwrap()).unwrap_err();
        assert!(
            err.contains("line 2:") && err.contains("different shapes"),
            "{err}"
        );

        let ellipse = "euler { A [shape = ellipse]; B [shape = ellipse]; overlap A, B { AB; } }";
        let err = build(&parse(ellipse).unwrap()).unwrap_err();
        assert!(
            err.contains("line 1:") && err.contains("shape = ellipse"),
            "{err}"
        );

        let chain = "euler { A [shape = rect]; B [shape = rect]; C [shape = rect];\n \
                     overlap A, B { AB; }\n overlap B, C { BC; } }";
        let err = build(&parse(chain).unwrap()).unwrap_err();
        assert!(
            err.contains("line 3:") && err.contains("already in another overlap"),
            "{err}"
        );
    }

    #[test]
    fn an_unknown_class_is_an_error() {
        let ast = parse("euler { A [class = nope]; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("unknown class"), "{err}");
        assert!(err.contains("nope"), "{err}");
    }

    #[test]
    fn an_invalid_size_attribute_is_an_error() {
        let ast = parse("euler { size = huge; A; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("invalid size"), "{err}");

        let ast = parse("euler { A [size = 0]; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("greater than zero"), "{err}");
    }

    #[test]
    fn set_errors_name_the_line() {
        let ast = parse("euler {\n  A;\n  B [class = nope];\n}").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.starts_with("line 3: unknown class"), "{err}");

        let ast = parse("euler {\n  A [size = big];\n}").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.starts_with("line 2: invalid size"), "{err}");
    }

    #[test]
    fn the_same_overlap_group_cannot_be_declared_twice() {
        let ast =
            parse("euler {\n  A; B;\n  overlap A, B { X; }\n  overlap B, A { Y; }\n}").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("line 4"), "{err}");
        assert!(err.contains("declared on line 3"), "{err}");
    }
}
