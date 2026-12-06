//! The resolved venn model: labels, classes and sizes with their defaults.
//!
//! The parser keeps the explicit percentages as written. The model fills in
//! the defaults: an outer circle without a size uses the diagram's `size`
//! (100% when that is absent), and the center uses 100% unless its attributes
//! say otherwise.

use std::collections::BTreeMap;

use super::ast::{self, Attr, attr_value};

/// The largest size a circle may have, in percent. Beyond this the canvas
/// gets so large that PNG/PDF conversion fails, so it is an error.
pub const MAX_SIZE: f64 = 1000.0;

/// Check a size against [`MAX_SIZE`].
pub fn check_max_size(value: f64) -> Result<(), String> {
    if value > MAX_SIZE {
        return Err(format!(
            "a size must be at most {}%: {value}%",
            MAX_SIZE as i64
        ));
    }
    Ok(())
}

/// An outer circle with its label and size resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct Circle {
    /// The source name.
    pub name: String,
    /// The text drawn instead of the name (`label` attribute).
    pub label: String,
    /// The radius as a percentage of the layout's base radius.
    pub size: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The line the circle starts on (for diagnostics).
    pub line: usize,
}

impl Circle {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// One resolved venn diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// The label of the inner circle.
    pub center_label: String,
    /// The size of the inner circle as a percentage.
    pub center_size: f64,
    /// The attributes of the inner circle.
    pub center_attrs: Vec<Attr>,
    /// Diagram-level attributes (`size`, `width`, `height`).
    pub attrs: Vec<Attr>,
    /// The outer circles, in source order.
    pub circles: Vec<Circle>,
}

impl Diagram {
    /// The value of the diagram attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// A resolved file: one or more venn diagrams.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub diagrams: Vec<Diagram>,
}

/// Build the resolved document from the syntax tree.
///
/// Class definitions are collected first, so `class` may be written before or
/// after the circles that use it. A class contributes its attributes as
/// defaults; the attributes written on the circle win. An unknown class is an
/// error, as in the other diagram types.
pub fn build(ast: &ast::Document) -> Result<Document, String> {
    let mut diagrams = Vec::new();
    for venn in &ast.venns {
        let mut classes: BTreeMap<&str, &[Attr]> = BTreeMap::new();
        let mut first_line: BTreeMap<&str, usize> = BTreeMap::new();
        for class in &venn.classes {
            if let Some(first) = first_line.get(class.name.as_str()) {
                return Err(format!(
                    "line {}: duplicate class: {} (first defined on line {first})",
                    class.line, class.name
                ));
            }
            first_line.insert(&class.name, class.line);
            classes.insert(&class.name, &class.attrs);
        }
        let default_size = size_attr(&venn.attrs, "size")?.unwrap_or(100.0);
        let center_attrs = resolve_attrs(&venn.center.attrs, &classes)?;
        let center_size = size_attr(&center_attrs, "size")?.unwrap_or(100.0);
        let center_label = attr_value(&center_attrs, "label")
            .map(str::to_string)
            .unwrap_or_else(|| {
                venn.center
                    .name
                    .clone()
                    .or_else(|| venn.id.clone())
                    .unwrap_or_default()
            });
        let circles = venn
            .circles
            .iter()
            .map(|circle| build_circle(circle, &classes, default_size))
            .collect::<Result<_, _>>()?;
        diagrams.push(Diagram {
            id: venn.id.clone(),
            center_label,
            center_size,
            center_attrs,
            attrs: venn.attrs.clone(),
            circles,
        });
    }
    Ok(Document { diagrams })
}

fn build_circle(
    circle: &ast::Circle,
    classes: &BTreeMap<&str, &[Attr]>,
    default_size: f64,
) -> Result<Circle, String> {
    let attrs = resolve_attrs(&circle.attrs, classes)?;
    let size = match circle.size {
        Some(size) => size,
        None => size_attr(&attrs, "size")?.unwrap_or(default_size),
    };
    let label = attr_value(&attrs, "label")
        .map(str::to_string)
        .unwrap_or_else(|| circle.name.clone());
    Ok(Circle {
        name: circle.name.clone(),
        label,
        size,
        attrs,
        line: circle.line,
    })
}

/// A size attribute is a percentage too; a trailing `%` is accepted in case
/// the value is written by a class or copied from a circle declaration.
fn size_attr(attrs: &[Attr], key: &str) -> Result<Option<f64>, String> {
    let Some(attr) = find_attr(attrs, key) else {
        return Ok(None);
    };
    let raw = attr.value.as_deref().unwrap_or_default();
    let text = raw.trim();
    let text = text.strip_suffix('%').unwrap_or(text).trim();
    let value = text
        .parse::<f64>()
        .map_err(|_| at_line(attr.line, format!("invalid size: {raw:?}")))?;
    if !value.is_finite() || value <= 0.0 {
        return Err(at_line(
            attr.line,
            format!("a size must be greater than zero: {raw:?}"),
        ));
    }
    check_max_size(value)?;
    Ok(Some(value))
}

/// The last attribute `key` that has a value (the one [`attr_value`] reads).
fn find_attr<'a>(attrs: &'a [Attr], key: &str) -> Option<&'a Attr> {
    attrs
        .iter()
        .rev()
        .find(|attr| attr.key == key && attr.value.is_some())
}

/// Prefix a model error with its source line, as the parser does.
fn at_line(line: usize, message: String) -> String {
    if line == 0 {
        message
    } else {
        format!("line {line}: {message}")
    }
}

/// Apply the class named by the `class` attribute, then the circle's own
/// attributes. The circle wins because [`attr_value`] reads the list backwards.
fn resolve_attrs(attrs: &[Attr], classes: &BTreeMap<&str, &[Attr]>) -> Result<Vec<Attr>, String> {
    let mut merged = Vec::new();
    if let Some(attr) = find_attr(attrs, "class") {
        let class_name = attr.value.as_deref().unwrap_or_default();
        let class_attrs = classes
            .get(class_name)
            .ok_or_else(|| at_line(attr.line, format!("unknown class: {class_name}")))?;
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
    fn circles_default_to_one_hundred_percent() {
        let document = model("venn { A; B: 40%; C: 120; }");
        let circles = &document.diagrams[0].circles;
        assert_eq!(circles[0].size, 100.0);
        assert_eq!(circles[1].size, 40.0);
        assert_eq!(circles[2].size, 120.0);
    }

    #[test]
    fn the_diagram_sets_the_default_size() {
        let document = model("venn { size = 75; A; B: 150%; }");
        let circles = &document.diagrams[0].circles;
        assert_eq!(circles[0].size, 75.0);
        assert_eq!(circles[1].size, 150.0);
    }

    #[test]
    fn a_class_can_set_the_size_and_label() {
        let document = model(
            "venn { class big [size = 140, label = Large, color = red]; A [class = big]; B [class = big, label = Small]; }",
        );
        let circles = &document.diagrams[0].circles;
        assert_eq!(circles[0].size, 140.0);
        assert_eq!(circles[0].label, "Large");
        assert_eq!(circles[1].label, "Small");
        assert_eq!(circles[0].attr("color"), Some("red"));
    }

    #[test]
    fn the_center_defaults_to_the_diagram_name() {
        let named = model("venn Products { A; }");
        assert_eq!(named.diagrams[0].center_label, "Products");
        let unnamed = model("venn { A; }");
        assert_eq!(unnamed.diagrams[0].center_label, "");
        let explicit = model("venn Products { center \"All products\"; A; }");
        assert_eq!(explicit.diagrams[0].center_label, "All products");
    }

    #[test]
    fn the_center_size_can_be_set() {
        let document = model("venn { center \"All\" [size = 130]; A; }");
        assert_eq!(document.diagrams[0].center_size, 130.0);
    }

    #[test]
    fn classes_may_be_defined_after_use_and_on_the_center() {
        let document = model(
            "venn { center \"All\" [class = later]; A [class = later]; class later [color = green]; }",
        );
        assert_eq!(document.diagrams[0].center_attrs[0].key, "color");
        assert_eq!(document.diagrams[0].circles[0].attr("color"), Some("green"));
    }

    #[test]
    fn an_unknown_class_is_an_error() {
        let ast = parse("venn { A [class = nope]; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("unknown class"), "{err}");
        assert!(err.contains("nope"), "{err}");
        let ast = parse("venn {\n  A;\n  B [class = nope];\n}").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.starts_with("line 3: "), "{err}");
    }

    #[test]
    fn a_size_attribute_may_carry_a_percent_sign() {
        let document = model(
            "venn { size = 60%; class big [size = 140%]; center [size = 120%]; A; B [class = big]; }",
        );
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.center_size, 120.0);
        assert_eq!(diagram.circles[0].size, 60.0);
        assert_eq!(diagram.circles[1].size, 140.0);
    }

    #[test]
    fn a_duplicate_class_is_an_error_with_both_lines() {
        let ast =
            parse("venn {\n  class warm [color = red];\n  A;\n  class warm [color = blue];\n}")
                .unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("line 4"), "{err}");
        assert!(err.contains("duplicate class: warm"), "{err}");
        assert!(err.contains("line 2"), "{err}");

        // The same name in another venn block is fine.
        let ast = parse("venn a { class warm; A; } venn b { class warm; B; }").unwrap();
        assert!(build(&ast).is_ok());
    }

    #[test]
    fn an_invalid_size_attribute_is_an_error() {
        let ast = parse("venn { size = huge; A; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("invalid size"), "{err}");

        let ast = parse("venn {\n  A [size = 0];\n}").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("greater than zero"), "{err}");
        assert!(err.starts_with("line 2: "), "{err}");
    }
}
