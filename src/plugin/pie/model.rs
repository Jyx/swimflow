//! The resolved pie model: names and values with the weights computed.
//!
//! The parser keeps the explicit values as written. The model fills in the
//! defaults: a slice without a value weighs 1, and the total is the sum of
//! the slices — the whole the percentages are shares of.

use std::collections::BTreeMap;

use super::ast::{self, Attr, attr_value};

/// Which side of the circle the legend block sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegendPosition {
    Top,
    Bottom,
    Left,
    Right,
}

impl LegendPosition {
    /// The side a word names, or `None` when it names no side at all.
    pub fn side(value: &str) -> Option<LegendPosition> {
        match value.to_ascii_lowercase().as_str() {
            "top" => Some(LegendPosition::Top),
            "left" => Some(LegendPosition::Left),
            "right" => Some(LegendPosition::Right),
            "bottom" => Some(LegendPosition::Bottom),
            _ => None,
        }
    }
}

/// The legend block: whether it is drawn, on which side, and its heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Legend {
    /// Whether the legend is drawn at all.
    pub shown: bool,
    /// The side of the circle the block sits on.
    pub position: LegendPosition,
    /// The text drawn above the rows, when it has one.
    pub title: Option<String>,
}

/// A resolved slice of a pie.
#[derive(Debug, Clone, PartialEq)]
pub struct Slice {
    /// The source name.
    pub name: String,
    /// The text drawn in the slice (`label` attribute).
    pub label: String,
    /// The resolved weight used by the layout.
    pub weight: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The line the slice starts on (for diagnostics).
    pub line: usize,
}

impl Slice {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// One resolved pie.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    /// The block name, if it has one.
    pub id: Option<String>,
    /// The label drawn in the center of a donut.
    pub label: String,
    /// The attributes of the center label.
    pub root_attrs: Vec<Attr>,
    /// Diagram-level attributes (`width`, `donut`, `showvalue`).
    pub attrs: Vec<Attr>,
    /// The legend block: shown or hidden, its side and its heading.
    pub legend: Legend,
    /// The slices, in source order.
    pub slices: Vec<Slice>,
    /// The sum of the slices (drawn in the center of a donut).
    pub total: f64,
}

impl Diagram {
    /// The value of the diagram attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// A resolved file: one or more pies.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub diagrams: Vec<Diagram>,
}

/// Build the resolved document from the syntax tree.
///
/// Class definitions are collected first, so `class` may be written before or
/// after the slices that use it. A class contributes its attributes as
/// defaults; the attributes written on the slice win. An unknown class is an
/// error, as in the activity diagram.
pub fn build(ast: &ast::Document) -> Result<Document, String> {
    let mut diagrams = Vec::new();
    for pie in &ast.pies {
        let classes: BTreeMap<&str, &[Attr]> = pie
            .classes
            .iter()
            .map(|class| (class.name.as_str(), class.attrs.as_slice()))
            .collect();
        let root_attrs = resolve_attrs(&pie.root.attrs, &classes, pie.root.line)?;
        let label = pie
            .root
            .name
            .clone()
            .or_else(|| pie.id.clone())
            .unwrap_or_else(|| "total".to_string());
        let label = attr_value(&root_attrs, "label")
            .map(str::to_string)
            .unwrap_or(label);
        let slices: Vec<Slice> = pie
            .slices
            .iter()
            .map(|slice| build_slice(slice, &classes))
            .collect::<Result<_, _>>()?;
        let total: f64 = slices
            .iter()
            .filter(|slice| slice.weight > 0.0)
            .map(|slice| slice.weight)
            .sum();
        if total <= 0.0 {
            let name = pie.id.as_deref().unwrap_or("the pie");
            return Err(format!(
                "{name} has no slice with a value above 0; a pie needs at \
                 least one slice to divide up"
            ));
        }
        diagrams.push(Diagram {
            id: pie.id.clone(),
            label,
            root_attrs,
            attrs: pie.attrs.clone(),
            legend: build_legend(pie),
            slices,
            total,
        });
    }
    Ok(Document { diagrams })
}

/// Where the legend block goes: the `legend` statement places it, the
/// `legend` attribute can hide it.
///
/// With neither, the block is drawn under the circle, as it always was. A
/// `legend [..];` statement asks for the block and puts it on the side its
/// `position` names, defaulting to the right; `legend = false;` leaves it out
/// whatever the statement says, and a `legend = right;` attribute places it
/// like the statement does.
fn build_legend(pie: &ast::Pie) -> Legend {
    let attribute = attr_value(&pie.attrs, "legend");
    let has_statement = pie.legend.line > 0;
    let position = if let Some(value) = attr_value(&pie.legend.attrs, "position") {
        LegendPosition::side(value).unwrap_or(LegendPosition::Right)
    } else if has_statement {
        LegendPosition::Right
    } else if let Some(value) = attribute {
        LegendPosition::side(value).unwrap_or(LegendPosition::Bottom)
    } else {
        LegendPosition::Bottom
    };
    Legend {
        shown: attribute.is_none_or(|value| crate::core::flag(Some(value))),
        position,
        title: attr_value(&pie.legend.attrs, "title").map(str::to_string),
    }
}

fn build_slice(slice: &ast::Slice, classes: &BTreeMap<&str, &[Attr]>) -> Result<Slice, String> {
    let attrs = resolve_attrs(&slice.attrs, classes, slice.line)?;
    // A slice without a value weighs 1, as a leaf does in the sunburst.
    let weight = slice.value.unwrap_or(1.0);
    let label = attr_value(&attrs, "label")
        .map(str::to_string)
        .unwrap_or_else(|| slice.name.clone());
    Ok(Slice {
        name: slice.name.clone(),
        label,
        weight,
        attrs,
        line: slice.line,
    })
}

/// Apply the class named by the `class` attribute, then the slice's own
/// attributes. The slice wins because [`attr_value`] reads the list backwards.
/// An unknown class is reported with the `line` of the slice that uses it.
fn resolve_attrs(
    attrs: &[Attr],
    classes: &BTreeMap<&str, &[Attr]>,
    line: usize,
) -> Result<Vec<Attr>, String> {
    let mut merged = Vec::new();
    if let Some(class_name) = attr_value(attrs, "class") {
        let class_attrs = classes
            .get(class_name)
            .ok_or_else(|| format!("line {line}: unknown class: {class_name}"))?;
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
    fn slices_without_a_value_weigh_one() {
        let document = model("pie { A; B: 2; }");
        assert_eq!(document.diagrams[0].slices[0].weight, 1.0);
        assert_eq!(document.diagrams[0].slices[1].weight, 2.0);
        assert_eq!(document.diagrams[0].total, 3.0);
    }

    #[test]
    fn a_class_provides_defaults_and_the_slice_overrides_them() {
        let document = model(
            "pie { class warm [color = \"#fff3bf\", textcolor = red]; \
             A: 1 [class = warm, textcolor = blue]; }",
        );
        let a = &document.diagrams[0].slices[0];
        assert_eq!(a.attr("color"), Some("#fff3bf"));
        assert_eq!(a.attr("textcolor"), Some("blue"));
        assert_eq!(a.attr("class"), Some("warm"));
    }

    #[test]
    fn classes_may_be_defined_after_use() {
        let document = model("pie { A: 1 [class = later]; class later [color = green]; }");
        assert_eq!(document.diagrams[0].slices[0].attr("color"), Some("green"));
    }

    #[test]
    fn an_unknown_class_is_an_error() {
        let ast = parse("pie { A [class = nope]; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("unknown class"), "{err}");
        assert!(err.contains("nope"), "{err}");

        let ast = parse("pie {\n  A: 1;\n  B [class = nope];\n}").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.starts_with("line 3: "), "{err}");
    }

    #[test]
    fn a_pie_without_a_positive_slice_is_an_error() {
        let ast = parse("pie empty { A: 0; B: 0; }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("empty has no slice"), "{err}");

        let ast = parse("pie { }").unwrap();
        let err = build(&ast).unwrap_err();
        assert!(err.contains("no slice"), "{err}");
    }

    #[test]
    fn the_legend_defaults_to_the_side_below_the_circle() {
        let document = model("pie { A: 1; }");
        let legend = &document.diagrams[0].legend;
        assert!(legend.shown);
        assert_eq!(legend.position, LegendPosition::Bottom);
        assert!(legend.title.is_none());
    }

    #[test]
    fn a_legend_statement_asks_for_the_block_on_a_side() {
        // A statement without a `position` goes to the right.
        let document = model("pie { legend [title = \"By month\"]; A: 1; }");
        let legend = &document.diagrams[0].legend;
        assert!(legend.shown);
        assert_eq!(legend.position, LegendPosition::Right);
        assert_eq!(legend.title.as_deref(), Some("By month"));

        for (word, side) in [
            ("top", LegendPosition::Top),
            ("bottom", LegendPosition::Bottom),
            ("left", LegendPosition::Left),
            ("right", LegendPosition::Right),
        ] {
            let source = format!("pie {{ legend [position = {word}]; A: 1; }}");
            let placed = model(&source);
            let placed_legend = &placed.diagrams[0].legend;
            assert_eq!(placed_legend.position, side, "{word}");
        }

        // A side the word does not name leaves the block on the right.
        let document = model("pie { legend [position = wherever]; A: 1; }");
        assert_eq!(document.diagrams[0].legend.position, LegendPosition::Right);
    }

    #[test]
    fn the_legend_attribute_hides_the_block_or_moves_it() {
        let document = model("pie { legend = false; A: 1; }");
        assert!(!document.diagrams[0].legend.shown);
        // Hiding wins over a statement about the side.
        let document = model("pie { legend [position = left]; legend = false; A: 1; }");
        assert!(!document.diagrams[0].legend.shown);
        // A word that is not a side only says the block is wanted.
        let document = model("pie { legend = yes; A: 1; }");
        let legend = &document.diagrams[0].legend;
        assert!(legend.shown);
        assert_eq!(legend.position, LegendPosition::Bottom);
        // The attribute places the block too, as the statement does.
        let document = model("pie { legend = top; A: 1; }");
        assert_eq!(document.diagrams[0].legend.position, LegendPosition::Top);
    }

    #[test]
    fn a_slice_called_legend_is_still_a_slice() {
        let document = model("pie { legend; legend [color = red]; legend: 3; }");
        let diagram = &document.diagrams[0];
        assert_eq!(diagram.slices.len(), 3);
        assert!(diagram.legend.title.is_none());
        assert_eq!(diagram.legend.position, LegendPosition::Bottom);
    }

    #[test]
    fn labels_and_center_defaults_are_resolved() {
        let document = model("pie Budget { root \"Monthly\"; A: 1; }");
        assert_eq!(document.diagrams[0].label, "Monthly");
        let document = model("pie { A: 1 [label = Alpha]; }");
        assert_eq!(document.diagrams[0].slices[0].label, "Alpha");
        let unnamed = model("pie named { A: 1; }");
        assert_eq!(unnamed.diagrams[0].label, "named");
        assert_eq!(model("pie { A: 1; }").diagrams[0].label, "total");
    }
}
