//! Layout: the pie -> pixel geometry.
//!
//! One slice per positive weight, each spanning its share of the full circle,
//! drawn clockwise from the top (or from the `start` attribute). The circle
//! takes the canvas that is left once the legend block is cut off the side it
//! sits on (`position = top | bottom | left | right`, the bottom being the
//! default); the legend is a plain row list, so the layout never needs the
//! font. The layout is deterministic and independent of the font.

use std::f64::consts::TAU;

use super::ast::{Attr, attr_value};
use super::model::{Diagram, Legend, LegendPosition, Slice};
use crate::core::geom::PixelBox;

/// Space around the whole drawing.
pub const MARGIN: i32 = 24;
/// Default canvas size.
pub const DEFAULT_WIDTH: i32 = 720;
pub const DEFAULT_HEIGHT: i32 = 720;
/// The height of one legend row.
pub const LEGEND_ROW_HEIGHT: i32 = 26;
/// The side of a legend colour swatch.
pub const LEGEND_SWATCH: i32 = 14;
/// Gap between the swatch and the legend text.
pub const LEGEND_TEXT_GAP: i32 = 8;
/// Gap between the circle and the legend block, on whichever side it sits.
pub const LEGEND_GAP: i32 = 20;
/// The height of the heading row of a `legend [title = …]` block.
pub const LEGEND_TITLE_HEIGHT: i32 = 24;
/// The width of the column a `position = left | right` legend takes; its
/// rows are shortened to fit it, the layout stays free of the font.
pub const LEGEND_SIDE_WIDTH: i32 = 190;
/// The hole of a `donut;` with no fraction, as a share of the radius.
pub const DEFAULT_HOLE_FRACTION: f64 = 0.5;

/// What a slice's in-wedge label says after its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowValue {
    /// The name only.
    None,
    /// The value as written (`Rent: 1200` shows `1200`).
    Value,
    /// The share of the total (`35.3%`).
    Percent,
}

/// The complete geometry of a pie diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The center of the circle.
    pub cx: i32,
    pub cy: i32,
    /// The outer radius.
    pub radius: i32,
    /// The hole radius of a donut (0 for a full pie).
    pub hole: i32,
    /// What the in-wedge labels show after the name.
    pub show_value: ShowValue,
    /// The slices with a positive weight, clockwise from `start`.
    pub slices: Vec<SliceLayout>,
    /// The legend, when it is drawn.
    pub legend: Option<LegendLayout>,
}

/// A placed slice.
#[derive(Debug, Clone, PartialEq)]
pub struct SliceLayout {
    /// The text drawn in the slice.
    pub label: String,
    /// The resolved weight.
    pub value: f64,
    /// The share of the total, in percent (0..100).
    pub percent: f64,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The start and end angle in radians, clockwise from the top.
    pub angle_start: f64,
    pub angle_end: f64,
    /// The line the slice starts on (for diagnostics).
    pub line: usize,
}

impl SliceLayout {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The angular width of the slice.
    pub fn span(&self) -> f64 {
        self.angle_end - self.angle_start
    }

    /// The middle angle of the slice.
    pub fn middle_angle(&self) -> f64 {
        (self.angle_start + self.angle_end) / 2.0
    }
}

/// The geometry of the legend block. The rows follow the order of
/// [`Layout::slices`]; the heading, when there is one, sits above them.
#[derive(Debug, Clone, PartialEq)]
pub struct LegendLayout {
    /// The x of the colour swatch.
    pub x: i32,
    /// The top of the first row.
    pub y: i32,
    /// The heading text, when the block has one.
    pub title: Option<String>,
    /// The height of the heading row (0 when there is none).
    pub title_height: i32,
    /// The distance between two rows.
    pub row_height: i32,
    /// The side of the swatch.
    pub swatch: i32,
    /// The x of the legend text.
    pub text_x: i32,
    /// The width the legend text may use.
    pub text_width: i32,
}

/// Compute the geometry of a pie.
pub fn layout(diagram: &Diagram) -> Layout {
    let width = dimension(diagram, "width", DEFAULT_WIDTH);
    let height = dimension(diagram, "height", DEFAULT_HEIGHT);
    let show_value = show_value(diagram);

    let slices: Vec<&Slice> = diagram
        .slices
        .iter()
        .filter(|slice| slice.weight > 0.0)
        .collect();

    // The block reserves its rows (plus the heading row) on its side of the
    // canvas, and the circle gets what is left.
    let block_height = legend_block_height(&diagram.legend, slices.len() as i32);
    let area = circle_area(&diagram.legend, width, height, block_height);
    let diameter = (area.width().min(area.height())).max(2);
    let radius = (diameter / 2).max(1);
    let cx = area.x1 + area.width() / 2;
    let cy = area.y1 + area.height() / 2;

    let fraction = hole_fraction(diagram);
    let hole = if fraction > 0.0 {
        (radius as f64 * fraction).round().max(1.0) as i32
    } else {
        0
    };

    let start = start_angle(diagram);
    let mut slices_out = Vec::new();
    let mut cursor = start;
    for slice in &slices {
        let span = TAU * slice.weight / diagram.total;
        slices_out.push(SliceLayout {
            label: slice.label.clone(),
            value: slice.weight,
            percent: slice.weight / diagram.total * 100.0,
            attrs: slice.attrs.clone(),
            angle_start: cursor,
            angle_end: cursor + span,
            line: slice.line,
        });
        cursor += span;
    }

    let legend = diagram.legend.shown.then(|| {
        let (x, top) = legend_box(&diagram.legend, area, diameter, block_height);
        let title_height = title_height(&diagram.legend);
        LegendLayout {
            x,
            y: top + title_height,
            title: diagram.legend.title.clone(),
            title_height,
            row_height: LEGEND_ROW_HEIGHT,
            swatch: LEGEND_SWATCH,
            text_x: x + LEGEND_SWATCH + LEGEND_TEXT_GAP,
            text_width: row_text_width(diagram.legend.position, diameter),
        }
    });

    Layout {
        width,
        height,
        cx,
        cy,
        radius,
        hole,
        show_value,
        slices: slices_out,
        legend,
    }
}

/// The height the legend block reserves: one row per slice, plus the heading
/// row when the block has one. A hidden block reserves nothing.
fn legend_block_height(legend: &Legend, rows: i32) -> i32 {
    if !legend.shown {
        return 0;
    }
    rows * LEGEND_ROW_HEIGHT + title_height(legend)
}

/// The height of the heading row, 0 when the block has no heading.
fn title_height(legend: &Legend) -> i32 {
    if legend.title.is_some() {
        LEGEND_TITLE_HEIGHT
    } else {
        0
    }
}

/// The area the circle is centered in: the canvas with the legend block and
/// the gap around it cut off the side the block sits on.
fn circle_area(legend: &Legend, width: i32, height: i32, block_height: i32) -> PixelBox {
    let x1 = MARGIN;
    let y1 = MARGIN;
    let x2 = width - MARGIN;
    let y2 = height - MARGIN;
    if !legend.shown {
        return PixelBox { x1, y1, x2, y2 };
    }
    match legend.position {
        LegendPosition::Top => PixelBox {
            x1,
            y1: (y1 + block_height + LEGEND_GAP).min(y2 - 2),
            x2,
            y2,
        },
        LegendPosition::Left => PixelBox {
            x1: (x1 + LEGEND_SIDE_WIDTH + LEGEND_GAP).min(x2 - 2),
            y1,
            x2,
            y2,
        },
        LegendPosition::Right => PixelBox {
            x1,
            y1,
            x2: (x2 - LEGEND_SIDE_WIDTH - LEGEND_GAP).max(x1 + 2),
            y2,
        },
        LegendPosition::Bottom => PixelBox {
            x1,
            y1,
            x2,
            y2: (y2 - block_height - LEGEND_GAP).max(y1 + 2),
        },
    }
}

/// The top-left corner of the legend block: the x of its swatch column and
/// the y of its heading (or of the first row when there is no heading). A
/// block above or below the circle starts where the circle's box does; a
/// side block is a column at that side, level with the circle.
fn legend_box(legend: &Legend, area: PixelBox, diameter: i32, block_height: i32) -> (i32, i32) {
    // A block above or below the circle is as wide as the circle's box, so
    // it starts where that box does; a side block is a column at its side,
    // centered along with the circle.
    let across = area.x1 + (area.width() - diameter) / 2;
    let down = area.y1 + (area.height() - block_height).max(0) / 2;
    match legend.position {
        LegendPosition::Top => (across, MARGIN),
        LegendPosition::Bottom => (across, area.y2 + LEGEND_GAP),
        LegendPosition::Left => (MARGIN, down),
        LegendPosition::Right => (area.x2 + LEGEND_GAP, down),
    }
}

/// The width a legend row may use: the column of a side block, or as wide as
/// the circle's box for a block above or below it.
fn row_text_width(position: LegendPosition, diameter: i32) -> i32 {
    match position {
        LegendPosition::Left | LegendPosition::Right => {
            LEGEND_SIDE_WIDTH - LEGEND_SWATCH - LEGEND_TEXT_GAP
        }
        _ => diameter - LEGEND_SWATCH - LEGEND_TEXT_GAP,
    }
}

/// `showvalue` (default): the percent after the name; `showvalue = value`:
/// the value; `showvalue = false`: the name only.
fn show_value(diagram: &Diagram) -> ShowValue {
    match diagram.attr("showvalue") {
        Some(value) if !crate::core::flag(Some(value)) => ShowValue::None,
        Some(value) if value.eq_ignore_ascii_case("value") => ShowValue::Value,
        _ => ShowValue::Percent,
    }
}

/// The `donut` attribute: on with a default hole, or an explicit fraction.
fn hole_fraction(diagram: &Diagram) -> f64 {
    match diagram.attr("donut") {
        None => 0.0,
        Some(value) if !crate::core::flag(Some(value)) => 0.0,
        Some(value) => match value.trim().parse::<f64>() {
            Ok(fraction) if fraction.is_finite() => fraction.clamp(0.05, 0.9),
            _ => DEFAULT_HOLE_FRACTION,
        },
    }
}

/// The `start` attribute: degrees clockwise from the top.
fn start_angle(diagram: &Diagram) -> f64 {
    diagram
        .attr("start")
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|degrees| degrees.is_finite())
        .map_or(0.0, |degrees| degrees.to_radians().rem_euclid(TAU))
}

fn dimension(diagram: &Diagram, key: &str, default: i32) -> i32 {
    diagram
        .attr(key)
        .and_then(|value| value.trim().parse::<i32>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::super::model;
    use super::super::parser::parse;
    use super::*;

    fn laid_out(source: &str) -> Layout {
        let ast = parse(source).unwrap();
        let document = model::build(&ast).unwrap();
        layout(&document.diagrams[0])
    }

    #[test]
    fn one_slice_per_positive_weight_in_source_order() {
        let layout = laid_out("pie { A: 2; B: 0; C: 1; }");
        assert_eq!(layout.slices.len(), 2);
        assert_eq!(layout.slices[0].label, "A");
        assert_eq!(layout.slices[1].label, "C");
    }

    #[test]
    fn the_slices_fill_the_circle_and_keep_source_order() {
        let layout = laid_out("pie { A: 1; B: 3; }");
        let (a, b) = (&layout.slices[0], &layout.slices[1]);
        assert!((a.angle_start - 0.0).abs() < 1e-12);
        assert!((a.angle_end - b.angle_start).abs() < 1e-12);
        assert!((b.angle_end - TAU).abs() < 1e-12);
        let ratio = b.span() / a.span();
        assert!((ratio - 3.0).abs() < 1e-9, "ratio was {ratio}");
    }

    #[test]
    fn percents_are_shares_of_the_total() {
        let layout = laid_out("pie { A: 3; B: 1; }");
        assert!((layout.slices[0].percent - 75.0).abs() < 1e-9);
        assert!((layout.slices[1].percent - 25.0).abs() < 1e-9);
    }

    #[test]
    fn the_circle_is_centered_and_the_legend_sits_below_it() {
        let layout = laid_out("pie { A: 1; B: 1; }");
        assert_eq!(layout.cx, DEFAULT_WIDTH / 2);
        let legend = layout.legend.clone().expect("a legend");
        assert!(layout.cy + layout.radius <= legend.y);
        assert_eq!(legend.y + 2 * LEGEND_ROW_HEIGHT, DEFAULT_HEIGHT - MARGIN);
        assert!(layout.radius <= (DEFAULT_WIDTH - 2 * MARGIN) / 2);
    }

    #[test]
    fn legend_and_circle_stay_inside_the_canvas() {
        let layout = laid_out("pie { width = 400; height = 300; A: 1; B: 1; C: 1; }");
        assert_eq!((layout.width, layout.height), (400, 300));
        let legend = layout.legend.clone().expect("a legend");
        assert!(legend.x >= MARGIN);
        assert!(legend.text_x + legend.text_width <= layout.width - MARGIN);
        assert!(layout.cy + layout.radius <= legend.y);
        assert!(layout.cy - layout.radius >= MARGIN);
    }

    #[test]
    fn legend_false_leaves_the_circle_the_whole_canvas() {
        let layout = laid_out("pie { legend = false; A: 1; }");
        assert!(layout.legend.is_none());
        assert_eq!(layout.cy, DEFAULT_HEIGHT / 2);
        assert!(layout.radius > laid_out("pie { A: 1; }").radius);
    }

    #[test]
    fn donut_and_start_are_read_from_the_attributes() {
        let layout = laid_out("pie { donut = true; A: 1; }");
        assert!(layout.hole > 0);
        assert!((layout.hole as f64 - layout.radius as f64 * 0.5).abs() <= 1.0);

        let layout = laid_out("pie { donut = 0.25; A: 1; }");
        assert!((layout.hole as f64 - layout.radius as f64 * 0.25).abs() <= 1.0);

        let full = laid_out("pie { donut = false; A: 1; }");
        assert_eq!(full.hole, 0);

        let rotated = laid_out("pie { start = 90; A: 1; }");
        let quarter = std::f64::consts::FRAC_PI_2;
        assert!((rotated.slices[0].angle_start - quarter).abs() < 1e-9);
    }

    #[test]
    fn showvalue_defaults_to_the_percent() {
        assert_eq!(laid_out("pie { A: 1; }").show_value, ShowValue::Percent);
        assert_eq!(
            laid_out("pie { showvalue = false; A: 1; }").show_value,
            ShowValue::None
        );
        assert_eq!(
            laid_out("pie { showvalue = value; A: 1; }").show_value,
            ShowValue::Value
        );
    }

    #[test]
    fn a_side_legend_takes_a_column_of_its_own() {
        let layout = laid_out("pie { legend [position = right]; A: 1; B: 1; C: 1; }");
        let legend = layout.legend.clone().expect("a legend");
        assert_eq!(
            legend.text_width,
            LEGEND_SIDE_WIDTH - LEGEND_SWATCH - LEGEND_TEXT_GAP
        );
        assert!(legend.x + LEGEND_SIDE_WIDTH <= DEFAULT_WIDTH - MARGIN);
        assert!(layout.cx + layout.radius + LEGEND_GAP <= legend.x);
        assert!(layout.cy + layout.radius <= DEFAULT_HEIGHT - MARGIN);
        assert!(layout.cy - layout.radius >= MARGIN);

        let left = laid_out("pie { legend [position = left]; A: 1; B: 1; C: 1; }");
        let left_legend = left.legend.clone().expect("a legend");
        assert_eq!(left_legend.x, MARGIN);
        assert!(left_legend.text_x + left_legend.text_width + LEGEND_GAP <= left.cx - left.radius);
        assert_eq!(left.radius, layout.radius);
    }

    #[test]
    fn a_top_legend_sits_above_the_circle_it_replaces() {
        let layout = laid_out("pie { legend [position = top]; A: 1; B: 1; }");
        let legend = layout.legend.clone().expect("a legend");
        assert_eq!(legend.y, MARGIN);
        assert!(legend.y + 2 * LEGEND_ROW_HEIGHT + LEGEND_GAP <= layout.cy - layout.radius);
        assert!(layout.cy + layout.radius <= DEFAULT_HEIGHT - MARGIN);
    }

    #[test]
    fn a_heading_row_lands_above_the_rows_it_replaces() {
        let plain = laid_out("pie { legend [position = bottom]; A: 1; B: 1; }");
        let plain_legend = plain.legend.clone().expect("a legend");
        let headed =
            laid_out("pie { legend [position = bottom, title = \"By month\"]; A: 1; B: 1; }");
        let legend = headed.legend.clone().expect("a legend");
        assert_eq!(legend.title.as_deref(), Some("By month"));
        assert_eq!(legend.title_height, LEGEND_TITLE_HEIGHT);

        // The rows keep their place: the heading takes a band above them and
        // the circle gives that much of the canvas back.
        assert_eq!(legend.y + 2 * LEGEND_ROW_HEIGHT, DEFAULT_HEIGHT - MARGIN);
        assert_eq!(legend.y, plain_legend.y);
        assert_eq!(
            legend.y - legend.title_height,
            plain_legend.y - plain_legend.title_height - LEGEND_TITLE_HEIGHT
        );
        assert!(headed.radius < plain.radius);
    }

    #[test]
    fn the_legend_attribute_places_the_block_as_the_statement_does() {
        let by_attribute = laid_out("pie { legend = left; A: 1; }");
        let by_statement = laid_out("pie { legend [position = left]; A: 1; }");
        assert_eq!(by_attribute.legend.clone().expect("a legend").x, MARGIN);
        assert_eq!(by_attribute.legend, by_statement.legend);
    }

    #[test]
    fn hiding_the_legend_beats_a_statement_about_where_it_goes() {
        let layout = laid_out("pie { legend [position = right]; legend = false; A: 1; }");
        assert!(layout.legend.is_none());
        assert_eq!(
            layout.radius,
            laid_out("pie { legend = false; A: 1; }").radius
        );
    }

    #[test]
    fn the_layout_is_deterministic() {
        let source = "pie { A: 2; B: 3; C: 4; }";
        assert_eq!(laid_out(source), laid_out(source));
    }
}
