//! Layout: the gantt model -> pixel geometry.
//!
//! One row per item, a label column on the left, the time axis on top. Every
//! time maps to a pixel with [`Layout::x`]; the bundle runtime uses the same
//! formula (`runtime.js`), so a zoom only moves things along the axis.
//!
//! The axis ticks come in *levels*: the same range with finer and finer
//! steps. The standalone chart draws the coarsest one that is readable; a
//! bundle draws all of them and the runtime shows the one that fits the zoom.

use crate::core::geom::PixelBox;
use crate::text::TextMeasurer;

use super::model::{self, Diagram, Row, format_number};

pub const PADDING: i32 = 16;
pub const ROW_HEIGHT: i32 = 28;
pub const BAR_HEIGHT: i32 = 16;
pub const AXIS_HEIGHT: i32 = 30;
pub const TITLE_HEIGHT: i32 = 30;
/// How far a lane's label is indented per level.
pub const INDENT: i32 = 16;
/// The room of the fold control in front of a lane label.
pub const TOGGLE: i32 = 16;
/// The room of the hide control behind a label.
pub const HIDE: i32 = 16;
/// The smallest distance between two axis ticks, in pixels.
pub const MIN_TICK: f64 = 70.0;
/// How far the time axis can be zoomed.
pub const MAX_ZOOM: f64 = 32.0;
/// The room right of the plot, for the last tick label.
pub const RIGHT: i32 = 40;
/// The half size of a milestone diamond.
pub const DIAMOND: i32 = 8;
const DEFAULT_WIDTH: i32 = 1000;
const MAX_LABEL: f32 = 260.0;
const MIN_PLOT: i32 = 240;

/// One row, placed.
#[derive(Debug, Clone, PartialEq)]
pub struct RowGeom {
    pub row: Row,
    pub y: i32,
    /// The label, shortened to fit.
    pub label: String,
    /// The left edge of the label text.
    pub text_x: i32,
}

/// One axis tick.
#[derive(Debug, Clone, PartialEq)]
pub struct Tick {
    pub t: f64,
    pub label: String,
}

/// The ticks of one step.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    pub step: f64,
    pub ticks: Vec<Tick>,
}

/// The geometry of a gantt chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    pub title: Option<PixelBox>,
    /// The left edge and the width of the label column.
    pub label_x: i32,
    pub label_w: i32,
    /// The left edge and the width of the plot (at the view's zoom).
    pub plot_x: i32,
    pub plot_w: i32,
    /// The top of the axis band and of the first row.
    pub axis_y: i32,
    pub top: i32,
    pub t0: f64,
    pub t1: f64,
    pub rows: Vec<RowGeom>,
    pub levels: Vec<Level>,
    /// The level a static chart (and the first view) draws.
    pub base: usize,
}

impl Layout {
    /// The pixel of a time.
    pub fn x(&self, t: f64) -> i32 {
        self.plot_x + ((t - self.t0) / (self.t1 - self.t0) * self.plot_w as f64).round() as i32
    }

    /// The bottom of the last row.
    pub fn bottom(&self) -> i32 {
        self.top + self.rows.len() as i32 * ROW_HEIGHT
    }

    /// The geometry of `row`, if it is drawn.
    pub fn row_y(&self, row: Row) -> Option<i32> {
        self.rows.iter().find(|r| r.row == row).map(|r| r.y)
    }
}

/// The steps an axis can take, smallest first.
fn ladder(calendar: bool) -> Vec<f64> {
    let mut steps = Vec::new();
    if calendar {
        steps.extend([1.0, 2.0, 5.0, 7.0, 14.0, 28.0]);
        for k in 2..=9 {
            for m in [1.0, 2.0, 5.0] {
                steps.push(m * 10f64.powi(k));
            }
        }
    } else {
        for k in -6..=12 {
            for m in [1.0, 2.0, 5.0] {
                steps.push(m * 10f64.powi(k));
            }
        }
    }
    steps
}

/// Shorten `value` with three dots so it fits `max_width`.
pub fn fit(text: &mut TextMeasurer, value: &str, max_width: f32) -> String {
    if text.measure(value, None).width <= max_width {
        return value.to_string();
    }
    let chars: Vec<char> = value.chars().collect();
    (0..chars.len())
        .rev()
        .find_map(|n| {
            let candidate: String =
                chars[..n].iter().collect::<String>().trim_end().to_string() + "...";
            (text.measure(&candidate, None).width <= max_width).then_some(candidate)
        })
        .unwrap_or_default()
}

fn tick_label(diagram: &Diagram, t: f64) -> String {
    match diagram.calendar {
        Some(origin) => {
            let (y, m, d) = model::civil_from_days(origin + t.round() as i64);
            format!("{y:04}-{m:02}-{d:02}")
        }
        None => format_number(t),
    }
}

/// Lay a diagram out. With `interactive` every row is placed (the runtime
/// folds them); otherwise only the rows the view shows.
pub fn layout(diagram: &Diagram, text: &mut TextMeasurer, interactive: bool) -> Layout {
    let rows = diagram.visible_rows(interactive);
    // The label column and the range come from every row, whatever the view
    // hides, so an export looks like the screen it was made on.
    let everything = diagram.visible_rows(true);
    let canvas = diagram
        .attr("width")
        .and_then(|w| w.parse::<f64>().ok())
        .map_or(DEFAULT_WIDTH, |w| (w as i32).clamp(400, 8000));

    // The label column.
    let mut text_w = 0.0f32;
    for &row in &everything {
        let (label, indent) = row_label(diagram, row);
        text_w = text_w.max(text.measure(label, None).width.min(MAX_LABEL) + indent as f32);
    }
    let label_w = (text_w.ceil() as i32 + TOGGLE + HIDE + 2 * PADDING).clamp(120, 400);
    let label_x = PADDING;
    let plot_x = label_x + label_w;
    let base_w = (canvas - plot_x - RIGHT).max(MIN_PLOT);
    let plot_w = (base_w as f64 * diagram.zoom).round() as i32;

    // The range and the steps.
    let (a, b) = diagram.extent();
    let b = if b <= a { a + 1.0 } else { b };
    let steps = ladder(diagram.calendar.is_some());
    let step = steps
        .iter()
        .copied()
        .find(|&s| s * base_w as f64 / ((b - a) + 2.0 * s) >= MIN_TICK)
        .unwrap_or(*steps.last().unwrap());
    let t0 = (a / step).floor() * step;
    let mut t1 = (b / step).ceil() * step;
    if t1 <= t0 {
        t1 = t0 + step;
    }
    let base_index = steps.iter().position(|&s| s == step).unwrap_or(0);
    let floor_index = steps
        .iter()
        .position(|&s| s * MAX_ZOOM >= step)
        .unwrap_or(base_index);
    let mut levels = Vec::new();
    for &s in &steps[floor_index..=base_index] {
        let first = (t0 / s).ceil() as i64;
        let last = (t1 / s).floor() as i64;
        let ticks = (first..=last)
            .map(|k| {
                let t = (k as f64 * s * 1e9).round() / 1e9;
                Tick {
                    t,
                    label: tick_label(diagram, t),
                }
            })
            .collect();
        levels.push(Level { step: s, ticks });
    }
    let base = levels.len() - 1;
    // The level that keeps the ticks at least MIN_TICK apart at this zoom.
    let base = levels
        .iter()
        .position(|l| l.step * plot_w as f64 / (t1 - t0) >= MIN_TICK)
        .unwrap_or(base);

    let title = diagram.attr("title").map(|_| PixelBox {
        x1: PADDING,
        y1: PADDING,
        x2: PADDING + label_w + base_w + RIGHT,
        y2: PADDING + TITLE_HEIGHT,
    });
    let axis_y = PADDING + title.map_or(0, |_| TITLE_HEIGHT);
    let top = axis_y + AXIS_HEIGHT;

    let mut geoms = Vec::new();
    for (n, &row) in rows.iter().enumerate() {
        let (label, indent) = row_label(diagram, row);
        let room = (label_w - indent - TOGGLE - HIDE - PADDING).max(10) as f32;
        geoms.push(RowGeom {
            row,
            y: top + n as i32 * ROW_HEIGHT,
            label: fit(text, label, room),
            text_x: label_x + indent + TOGGLE,
        });
    }
    let height = top + rows.len() as i32 * ROW_HEIGHT + PADDING;
    Layout {
        width: plot_x + plot_w + RIGHT,
        height,
        title,
        label_x,
        label_w,
        plot_x,
        plot_w,
        axis_y,
        top,
        t0,
        t1,
        rows: geoms,
        levels,
        base,
    }
}

/// The label of a row and how far it is indented.
pub fn row_label(diagram: &Diagram, row: Row) -> (&str, i32) {
    match row {
        Row::Lane(l) => (
            &diagram.lanes[l].name,
            diagram.lanes[l].depth as i32 * INDENT,
        ),
        Row::Item(i) => (
            &diagram.items[i].label,
            diagram.items[i].depth as i32 * INDENT,
        ),
    }
}

/// The polyline of an arrow from the end of one bar to the start of another.
/// The runtime has the same function.
pub fn route(x1: i32, y1: i32, x2: i32, y2: i32) -> Vec<(i32, i32)> {
    if x2 >= x1 + 12 {
        let mid = x1 + 6;
        vec![(x1, y1), (mid, y1), (mid, y2), (x2, y2)]
    } else {
        let edge = if y2 >= y1 {
            y1 + ROW_HEIGHT / 2
        } else {
            y1 - ROW_HEIGHT / 2
        };
        vec![
            (x1, y1),
            (x1 + 6, y1),
            (x1 + 6, edge),
            (x2 - 6, edge),
            (x2 - 6, y2),
            (x2, y2),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::super::{model, parser};
    use super::*;
    use crate::text::FontSpec;

    fn lay(source: &str, interactive: bool) -> (Diagram, Layout) {
        let d = model::build(&parser::parse(source).unwrap())
            .unwrap()
            .diagrams
            .remove(0);
        let mut text = TextMeasurer::from_spec(&FontSpec::default());
        let l = layout(&d, &mut text, interactive);
        (d, l)
    }

    #[test]
    fn times_map_onto_the_plot() {
        let (_, l) = lay("gantt { task a at 0 for 10; task b at 10 for 30; }", false);
        assert_eq!(l.x(l.t0), l.plot_x);
        assert_eq!(l.x(l.t1), l.plot_x + l.plot_w);
        assert!(l.x(10.0) > l.x(0.0));
        assert_eq!(l.rows.len(), 2);
        assert_eq!(l.rows[1].y - l.rows[0].y, ROW_HEIGHT);
    }

    #[test]
    fn ticks_are_spaced_and_a_bundle_has_finer_levels() {
        let src = "gantt { task a at 0 for 100; }";
        let (_, l) = lay(src, true);
        assert!(l.levels.len() > 1);
        let coarse = &l.levels[l.levels.len() - 1];
        assert!(coarse.ticks.len() >= 3);
        let px = coarse.step * l.plot_w as f64 / (l.t1 - l.t0);
        assert!(px >= MIN_TICK - 1.0, "{px}");
        assert!(l.levels[0].step < coarse.step);
    }

    #[test]
    fn a_calendar_labels_its_ticks_with_dates() {
        let (_, l) = lay("gantt { start = 2026-01-05; task a at 0 for 30; }", false);
        let tick = &l.levels[l.base].ticks[0];
        assert!(tick.label.starts_with("2026-01-"), "{tick:?}");
    }

    #[test]
    fn folded_lanes_take_no_rows_and_a_zoom_widens_the_plot() {
        let (_, l) = lay("gantt { lane L [collapsed] { task a at 0 for 1; } }", false);
        assert_eq!(l.rows.len(), 1);
        let (_, all) = lay("gantt { lane L [collapsed] { task a at 0 for 1; } }", true);
        assert_eq!(all.rows.len(), 2);
        let (mut d, one) = lay("gantt { task a at 0 for 1; }", false);
        d.zoom = 4.0;
        let mut text = TextMeasurer::from_spec(&FontSpec::default());
        let four = layout(&d, &mut text, false);
        assert_eq!(four.plot_w, one.plot_w * 4);
    }

    #[test]
    fn arrows_leave_to_the_right_and_enter_from_the_left() {
        assert_eq!(
            route(10, 5, 50, 40),
            vec![(10, 5), (16, 5), (16, 40), (50, 40)]
        );
        let back = route(50, 5, 52, 40);
        assert_eq!(back.first(), Some(&(50, 5)));
        assert_eq!(back.last(), Some(&(52, 40)));
        assert_eq!(back.len(), 6);
    }
}
