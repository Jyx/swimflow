//! The resolved euler model: labels, classes and sizes with their defaults.
//!
//! The parser keeps the explicit percentages as written. The model fills in
//! the defaults: a set without a size uses the diagram's `size` (100% when
//! that is absent). A parent's percentage is a *minimum*: the layout grows it
//! when its nested sets need more room.

use std::collections::BTreeMap;

use super::ast::{self, Attr, attr_value};

/// An overlapping pair, as indices into the surrounding set list.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlap {
    pub a: usize,
    pub b: usize,
    /// The set drawn in the shared region. Its presence is what makes the
    /// intersection a real relation instead of an empty lens.
    pub region: Set,
    /// The line the statement starts on (for diagnostics).
    pub line: usize,
}

/// A set with its label and size resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    /// The source name.
    pub name: String,
    /// The text drawn instead of the name (`label` attribute).
    pub label: String,
    /// The radius as a percentage of the layout's base radius.
    pub size: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The sets contained in this one, in source order.
    pub children: Vec<Set>,
    /// The overlapping pairs among the children, in source order.
    pub overlaps: Vec<Overlap>,
    /// The line the set starts on (for diagnostics).
    pub line: usize,
}

impl Set {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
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
    /// The overlapping pairs among the outermost sets, in source order.
    pub overlaps: Vec<Overlap>,
}

impl Diagram {
    /// The value of the diagram attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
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
        diagrams.push(Diagram {
            id: euler.id.clone(),
            attrs: euler.attrs.clone(),
            sets,
            overlaps,
        });
    }
    Ok(Document { diagrams })
}

fn build_set(
    set: &ast::Set,
    classes: &BTreeMap<&str, &[Attr]>,
    default_size: f64,
) -> Result<Set, String> {
    let attrs = resolve_attrs(&set.attrs, classes)?;
    let size = match set.size {
        Some(size) => size,
        None => size_attr(&attrs, "size")?.unwrap_or(default_size),
    };
    let label = attr_value(&attrs, "label")
        .map(str::to_string)
        .unwrap_or_else(|| set.name.clone());
    let children: Vec<Set> = set
        .children
        .iter()
        .map(|child| build_set(child, classes, default_size))
        .collect::<Result<_, _>>()?;
    let overlaps = resolve_overlaps(&set.overlaps, &children, classes, default_size)?;
    Ok(Set {
        name: set.name.clone(),
        label,
        size,
        attrs,
        children,
        overlaps,
        line: set.line,
    })
}

/// Resolve `overlap A, B { ... }` names to indices in `sets` and build the
/// set that fills the shared region.
///
/// A set can overlap only one sibling, so each overlap is a standalone pair.
/// That keeps the drawing honest: the pair shares a region, and every other
/// sibling stays separate.
fn resolve_overlaps(
    ast: &[ast::Overlap],
    sets: &[Set],
    classes: &BTreeMap<&str, &[Attr]>,
    default_size: f64,
) -> Result<Vec<Overlap>, String> {
    let mut used = vec![None::<usize>; sets.len()];
    let mut overlaps = Vec::new();
    for overlap in ast {
        let a = index_of(sets, &overlap.a, overlap.line)?;
        let b = index_of(sets, &overlap.b, overlap.line)?;
        if a == b {
            return Err(format!(
                "line {}: a set cannot overlap itself: {:?}",
                overlap.line, overlap.a
            ));
        }
        for index in [a, b] {
            if let Some(other) = used[index] {
                return Err(format!(
                    "line {}: a set can overlap only one sibling: {:?} already overlaps {:?}",
                    overlap.line, sets[index].name, sets[other].name
                ));
            }
        }
        used[a] = Some(b);
        used[b] = Some(a);
        let region = build_set(&overlap.region, classes, default_size)?;
        overlaps.push(Overlap {
            a,
            b,
            region,
            line: overlap.line,
        });
    }
    Ok(overlaps)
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
        assert_eq!((diagram.overlaps[0].a, diagram.overlaps[0].b), (0, 2));
        assert_eq!(diagram.overlaps[0].region.label, "Both");

        let document = model("euler { Root { A; B; overlap B, A { Both: 20%; } } }");
        assert_eq!(document.diagrams[0].sets[0].overlaps[0].a, 1);
        assert_eq!(document.diagrams[0].sets[0].overlaps[0].b, 0);
        assert_eq!(document.diagrams[0].sets[0].overlaps[0].region.size, 20.0);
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
    fn a_set_can_overlap_only_one_sibling() {
        let ast = parse("euler { A; B; C; overlap A, B { AB; } overlap A, C { AC; } }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("only one sibling"), "{err}");
    }

    #[test]
    fn overlap_names_must_be_unambiguous() {
        let ast = parse("euler { A; A; overlap A, B { Both; } B; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("used more than once"), "{err}");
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
}
