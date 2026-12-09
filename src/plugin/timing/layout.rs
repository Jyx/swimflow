//! Layout: the timing model -> pixel geometry.
//!
//! One row per signal, a label column on the left, and a time axis under the
//! rows. A tick is [`TICK`] pixels wide while the plot fits [`MAX_PLOT`];
//! a longer diagram shrinks its ticks (down to [`MIN_TICK`]) and the
//! `tick = N` diagram attribute sets the width by hand. The faded grid lines
//! and the axis labels step by 1, 2, 5, 10, ... ticks so they stay apart at
//! any scale. The waveform of a signal is a polyline
//! through the rails of its row; `X`, `Z` and bus segments are boxes between
//! the rails. A marker is a vertical line at its time.
//!
//! The result is deterministic: the same diagram and the same font give the
//! same geometry.

use crate::core::geom::PixelBox;
use crate::text::TextMeasurer;

use super::ast::{Attr, Kind, Level};
use super::model::Diagram;

/// Space around the whole drawing.
pub const PADDING: i32 = 16;
/// The height of one signal row.
pub const ROW_HEIGHT: i32 = 52;
/// The distance between the high and the low rail.
pub const AMPLITUDE: i32 = 24;
/// The width of one tick, in pixels, when the plot fits [`MAX_PLOT`].
pub const TICK: f32 = 40.0;
/// The widest automatic plot, and the narrowest automatic tick.
pub const MAX_PLOT: f32 = 1600.0;
pub const MIN_TICK: f32 = 4.0;
/// The range of a `tick = N` attribute.
pub const TICK_RANGE: (f32, f32) = (1.0, 400.0);
/// The least pixels between two grid lines and between two axis labels.
pub const GRID_GAP: f32 = 16.0;
pub const LABEL_STEP_GAP: f32 = 48.0;
/// The smallest and the largest label column.
pub const MIN_LABEL: i32 = 80;
pub const MAX_LABEL: i32 = 240;
/// The gap between the label column and the plot.
pub const LABEL_GAP: i32 = 8;

/// One placed segment of a waveform.
#[derive(Debug, Clone, PartialEq)]
pub struct SegGeom {
    /// The fill of an `X` or bus hexagon, if the source sets one.
    pub fill: Option<String>,
    /// The times the segment starts and ends.
    pub from: f64,
    pub to: f64,
    pub x0: i32,
    pub x1: i32,
    pub level: Level,
}

/// One placed signal row.
#[derive(Debug, Clone, PartialEq)]
pub struct RowGeom {
    /// The label drawn in the gutter.
    pub label: String,
    pub kind: Kind,
    /// The period of a clock.
    pub period: Option<f64>,
    /// The attributes the renderer reads.
    pub attrs: Vec<Attr>,
    /// The top of the row.
    pub y: i32,
    /// The high, low and middle rails.
    pub high: i32,
    pub low: i32,
    pub mid: i32,
    pub segments: Vec<SegGeom>,
}

impl RowGeom {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        super::ast::attr_value(&self.attrs, key)
    }
}

/// One placed marker.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerGeom {
    pub label: String,
    pub attrs: Vec<Attr>,
    /// The time the marker sits at.
    pub at: f64,
    /// The x of the line.
    pub x: i32,
    /// The top and the bottom of the line.
    pub y1: i32,
    pub y2: i32,
    /// Where the label goes in the band on top.
    pub label_box: PixelBox,
}

impl MarkerGeom {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        super::ast::attr_value(&self.attrs, key)
    }
}

/// One placed region: one box per run of adjacent covered rows.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionGeom {
    pub label: String,
    pub attrs: Vec<Attr>,
    pub from: f64,
    pub to: f64,
    pub x0: i32,
    pub x1: i32,
    /// The top and bottom of each run of rows.
    pub runs: Vec<(i32, i32)>,
    /// Where the label goes in the band on top; empty for an empty label.
    pub label_box: PixelBox,
}

impl RegionGeom {
    /// The value of the attribute `key`, if it has one.
    pub fn attr(&self, key: &str) -> Option<&str> {
        super::ast::attr_value(&self.attrs, key)
    }
}

/// One faded grid line at a whole number of ticks.
#[derive(Debug, Clone, PartialEq)]
pub struct GridLine {
    pub at: f64,
    pub x: i32,
    /// Whether the axis prints the time under it.
    pub labelled: bool,
}

/// The geometry of a timing diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The left edge and the width of the label column.
    pub label_x: i32,
    pub label_w: i32,
    /// The x of tick 0, the left edge of the plot.
    pub plot_x: i32,
    /// The pixels of one tick.
    pub tick: f32,
    /// The top of the first row and the bottom of the last one.
    pub top: i32,
    pub bottom: i32,
    /// The right edge of the plot.
    pub plot_end: i32,
    /// The top of the axis labels, under the last row.
    pub axis_y: i32,
    /// The grid lines, empty with `grid = none`.
    pub grid: Vec<GridLine>,
    pub rows: Vec<RowGeom>,
    pub markers: Vec<MarkerGeom>,
    pub regions: Vec<RegionGeom>,
}

impl Layout {
    /// The pixel of a time.
    pub fn x(&self, t: f64) -> i32 {
        to_x(self.plot_x, self.tick, t)
    }
}

fn to_x(plot_x: i32, tick: f32, t: f64) -> i32 {
    (f64::from(plot_x) + t * f64::from(tick)).round() as i32
}

/// The pixels of one tick: the `tick` attribute, or [`TICK`] shrunk so the
/// plot fits [`MAX_PLOT`].
pub fn tick_width(diagram: &Diagram, canvas: f64) -> f32 {
    if let Some(value) = diagram.attr("tick").and_then(|v| v.parse::<f32>().ok())
        && value.is_finite()
    {
        return value.clamp(TICK_RANGE.0, TICK_RANGE.1);
    }
    let fit = MAX_PLOT / canvas.max(1.0) as f32;
    TICK.min(fit).max(MIN_TICK)
}

/// The smallest step of 1, 2, 5, 10, 20, 50, ... ticks that is at least `gap`
/// pixels wide.
pub fn step(tick: f32, gap: f32) -> u64 {
    let mut base = 1u64;
    loop {
        for factor in [1, 2, 5] {
            let step = base * factor;
            if step as f32 * tick >= gap {
                return step;
            }
        }
        base *= 10;
    }
}

/// Shorten `value` with three dots so it fits `max_width`.
pub fn fit(text: &mut TextMeasurer, value: &str, max_width: f32) -> Option<String> {
    if max_width < 1.0 || value.is_empty() {
        return None;
    }
    if text.measure(value, None).width <= max_width {
        return Some(value.to_string());
    }
    let dots = "...";
    if text.measure(dots, None).width > max_width {
        return None;
    }
    let chars: Vec<char> = value.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let middle = (low + high).div_ceil(2);
        let mut candidate: String = chars[..middle].iter().collect();
        candidate.push_str(dots);
        if text.measure(&candidate, None).width <= max_width {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let mut fitted: String = chars[..low].iter().collect();
    fitted.truncate(fitted.trim_end().len());
    fitted.push_str(dots);
    Some(fitted)
}

/// Lay a diagram out with the measured labels.
pub fn layout(diagram: &Diagram, text: &mut TextMeasurer) -> Layout {
    // The label column: the widest label plus the padding on both sides.
    let mut widest = 0.0f32;
    for signal in &diagram.signals {
        widest = widest.max(text.measure(&signal.label, None).width);
    }
    let label_w = (widest.ceil() as i32 + 2 * PADDING).clamp(MIN_LABEL, MAX_LABEL);
    let label_x = PADDING;
    let plot_x = label_x + label_w + LABEL_GAP;

    // The canvas covers the waveforms and any marker or region past them.
    let canvas = diagram
        .markers
        .iter()
        .map(|marker| marker.at)
        .chain(diagram.regions.iter().map(|region| region.to))
        .fold(diagram.span, f64::max);
    let tick = tick_width(diagram, canvas);
    let plot_w = (canvas * f64::from(tick)).round() as i32;

    // The marker and region labels share a band on top. Each is centred on
    // its line or its region and kept on the canvas; a label that would run
    // into one already placed moves down a line.
    let width = plot_x + plot_w + PADDING;
    let x = |t: f64| to_x(plot_x, tick, t);
    let centres = diagram
        .markers
        .iter()
        .map(|marker| (marker.name.as_str(), x(marker.at)))
        .chain(
            diagram
                .regions
                .iter()
                .map(|region| (region.name.as_str(), (x(region.from) + x(region.to)) / 2)),
        );
    let line = text.line_height().ceil() as i32;
    // Measure first, then place from left to right so each label only has to
    // clear the ones before it.
    let mut placed: Vec<(usize, i32, i32)> = centres
        .enumerate()
        .filter(|(_, (label, _))| !label.is_empty())
        .map(|(index, (label, centre))| {
            let w = (text.measure(label, None).width + 4.0).ceil() as i32;
            (index, (centre - w / 2).clamp(0, (width - w).max(0)), w)
        })
        .collect();
    placed.sort_by_key(|&(index, x1, _)| (x1, index));
    let mut label_boxes = vec![PixelBox::default(); diagram.markers.len() + diagram.regions.len()];
    let mut ends: Vec<i32> = Vec::new();
    for (index, x1, w) in placed {
        let level = match ends.iter().position(|&end| end + LABEL_GAP <= x1) {
            Some(level) => level,
            None => {
                ends.push(i32::MIN);
                ends.len() - 1
            }
        };
        ends[level] = x1 + w;
        let y1 = PADDING + level as i32 * line;
        label_boxes[index] = PixelBox {
            x1,
            y1,
            x2: x1 + w,
            y2: y1 + line,
        };
    }
    let band = if diagram.markers.is_empty() && diagram.regions.is_empty() {
        0
    } else {
        ends.len().max(1) as i32 * line + 8
    };
    let mut label_boxes = label_boxes.into_iter();
    let top = PADDING + band;
    let bottom = top + diagram.signals.len() as i32 * ROW_HEIGHT;
    let axis_y = bottom + 4;
    let axis_h = (text.line_height() + 4.0).ceil() as i32;

    let grid = if diagram
        .attr("grid")
        .is_some_and(|v| v.eq_ignore_ascii_case("none"))
    {
        Vec::new()
    } else {
        let line_step = step(tick, GRID_GAP);
        let label_step = step(tick, LABEL_STEP_GAP).max(line_step);
        let last = (canvas + 1e-9).floor() as u64;
        (0..=last)
            .step_by(line_step as usize)
            .map(|at| GridLine {
                at: at as f64,
                x: x(at as f64),
                labelled: at % label_step == 0,
            })
            .collect()
    };

    let rows = diagram
        .signals
        .iter()
        .enumerate()
        .map(|(index, signal)| {
            let y = top + index as i32 * ROW_HEIGHT;
            let mid = y + ROW_HEIGHT / 2;
            RowGeom {
                label: signal.label.clone(),
                kind: signal.kind,
                period: signal.period,
                attrs: signal.attrs.clone(),
                y,
                high: mid - AMPLITUDE / 2,
                low: mid + AMPLITUDE / 2,
                mid,
                segments: signal
                    .segments
                    .iter()
                    .map(|segment| SegGeom {
                        fill: segment.fill.clone(),
                        from: segment.from,
                        to: segment.to,
                        x0: x(segment.from),
                        x1: x(segment.to),
                        level: segment.level.clone(),
                    })
                    .collect(),
            }
        })
        .collect();

    let markers = diagram
        .markers
        .iter()
        .map(|marker| MarkerGeom {
            label: marker.name.clone(),
            attrs: marker.attrs.clone(),
            at: marker.at,
            x: x(marker.at),
            y1: top - 4,
            y2: bottom,
            label_box: label_boxes.next().unwrap_or_default(),
        })
        .collect();

    let regions = diagram
        .regions
        .iter()
        .map(|region| {
            // Adjacent rows merge into one run, so a band over three rows in
            // a row is one box.
            let mut runs: Vec<(i32, i32)> = Vec::new();
            let mut previous: Option<usize> = None;
            for &row in &region.rows {
                let y = top + row as i32 * ROW_HEIGHT;
                match (previous, runs.last_mut()) {
                    (Some(p), Some(run)) if p + 1 == row => run.1 = y + ROW_HEIGHT,
                    _ => runs.push((y, y + ROW_HEIGHT)),
                }
                previous = Some(row);
            }
            RegionGeom {
                label: region.name.clone(),
                attrs: region.attrs.clone(),
                from: region.from,
                to: region.to,
                x0: x(region.from),
                x1: x(region.to),
                runs,
                label_box: label_boxes.next().unwrap_or_default(),
            }
        })
        .collect();

    Layout {
        width,
        height: axis_y + axis_h + PADDING,
        label_x,
        label_w,
        plot_x,
        tick,
        top,
        bottom,
        plot_end: plot_x + plot_w,
        axis_y,
        grid,
        rows,
        markers,
        regions,
    }
}

#[cfg(test)]
mod tests {
    use super::super::model;
    use super::super::parser::parse;
    use super::*;
    use crate::text::FontSpec;

    fn laid_out(source: &str) -> (model::Diagram, Layout) {
        let diagram = model::build(&parse(source).unwrap())
            .unwrap()
            .diagrams
            .remove(0);
        let mut text = TextMeasurer::from_spec(&FontSpec::default());
        let layout = layout(&diagram, &mut text);
        (diagram, layout)
    }

    #[test]
    fn times_map_onto_the_plot() {
        let (_, l) = laid_out("timing { signal A { 0 for 4; } }");
        assert_eq!(l.x(0.0), l.plot_x);
        assert_eq!(l.x(4.0), l.plot_x + 4 * 40);
        assert_eq!(l.rows.len(), 1);
        assert_eq!(l.rows[0].segments[0].x0, l.plot_x);
        assert_eq!(l.rows[0].segments[0].x1, l.plot_x + 160);
    }

    #[test]
    fn rows_are_evenly_spaced_and_the_rails_sit_inside() {
        let (_, l) = laid_out("timing { signal A { 0; } signal B { 1; } }");
        assert_eq!(l.rows[1].y - l.rows[0].y, ROW_HEIGHT);
        for row in &l.rows {
            assert!(row.high < row.mid && row.mid < row.low);
            assert!(row.y < row.high && row.low < row.y + ROW_HEIGHT);
        }
    }

    #[test]
    fn the_label_column_follows_the_widest_label() {
        let (_, short) = laid_out("timing { signal A { 0; } }");
        let (_, long) = laid_out("timing { signal \"A very long signal name\" { 0; } }");
        assert!(
            long.label_w > short.label_w,
            "{:?} {:?}",
            short.label_w,
            long.label_w
        );
        assert!(short.label_w >= MIN_LABEL);
        assert!(long.label_w <= MAX_LABEL);
    }

    #[test]
    fn a_clock_and_a_wave_share_the_axis() {
        let (_, l) = laid_out("timing { clock C [period = 2]; signal A { 0 for 6; } }");
        assert_eq!(l.rows.len(), 2);
        assert_eq!(l.rows[0].segments.len(), 6);
        assert_eq!(l.rows[0].segments[5].x1, l.plot_x + 240);
    }

    #[test]
    fn a_marker_past_the_waveforms_widens_the_canvas() {
        let (_, l) = laid_out("timing { signal A { 0 for 4; } marker M at 8; }");
        assert_eq!(l.x(8.0), l.width - PADDING);
        assert_eq!(l.markers[0].x, l.x(8.0));
    }

    #[test]
    fn a_long_diagram_shrinks_its_ticks_and_tick_sets_them() {
        let (_, l) = laid_out("timing { signal A { 0 for 200; } }");
        assert_eq!(l.tick, MAX_PLOT / 200.0);
        let (_, l) = laid_out("timing { signal A { 0 for 100000; } }");
        assert_eq!(l.tick, MIN_TICK);
        let (_, l) = laid_out("timing { tick = 10; signal A { 0 for 200; } }");
        assert_eq!(l.tick, 10.0);
    }

    #[test]
    fn grid_lines_and_axis_labels_stay_apart() {
        assert_eq!(step(40.0, GRID_GAP), 1);
        assert_eq!(step(40.0, LABEL_STEP_GAP), 2);
        assert_eq!(step(4.0, GRID_GAP), 5);
        assert_eq!(step(4.0, LABEL_STEP_GAP), 20);
        let (_, l) = laid_out("timing { signal A { 0 for 4; } }");
        let at: Vec<f64> = l.grid.iter().map(|g| g.at).collect();
        assert_eq!(at, [0.0, 1.0, 2.0, 3.0, 4.0]);
        assert!(l.grid[0].labelled && !l.grid[1].labelled && l.grid[2].labelled);
        assert!(l.axis_y > l.bottom && l.height > l.axis_y);
        let (_, l) = laid_out("timing { grid = none; signal A { 0 for 4; } }");
        assert!(l.grid.is_empty());
    }

    #[test]
    fn a_region_merges_adjacent_rows_and_widens_the_canvas() {
        let (_, l) = laid_out(
            "timing { signal A { 0 for 4; } signal B { 0 for 4; } signal C { 0 for 4; } \
             region R from 2 to 6 [signals = \"A, B, C\"]; region S from 0 to 1 [signals = \"A, C\"]; }",
        );
        assert_eq!(l.regions[0].runs, [(l.top, l.bottom)]);
        assert_eq!(l.regions[1].runs.len(), 2);
        assert_eq!(l.regions[0].x1, l.width - PADDING);
    }

    #[test]
    fn labels_that_would_collide_move_down_a_line() {
        let (_, l) = laid_out(
            "timing { signal A { 0 for 8; } marker \"First marker\" at 4; \
             region \"A region on top\" from 3 to 5; marker Far at 8; }",
        );
        let boxes: Vec<PixelBox> = l
            .markers
            .iter()
            .map(|m| m.label_box)
            .chain(l.regions.iter().map(|r| r.label_box))
            .collect();
        // The first marker and the region collide, so they take two lines;
        // the far marker fits on the first line.
        assert_ne!(boxes[0].y1, boxes[2].y1);
        assert_eq!(boxes[1].y1, PADDING);
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                assert!(a.y1 != b.y1 || a.x2 <= b.x1 || b.x2 <= a.x1, "{a:?} {b:?}");
            }
            assert!(l.top >= a.y2, "{} {a:?}", l.top);
        }
    }

    #[test]
    fn the_layout_is_deterministic() {
        let source = "timing { clock C; signal A { 0 for 2; 1 for 2; } marker M at 2; }";
        assert_eq!(laid_out(source).1, laid_out(source).1);
    }

    #[test]
    fn fit_shortens_with_three_dots() {
        let mut text = TextMeasurer::from_spec(&FontSpec::default());
        assert_eq!(fit(&mut text, "abc", 1000.0).as_deref(), Some("abc"));
        let short = fit(&mut text, "a very long bus value", 40.0).unwrap();
        assert!(short.ends_with("..."), "{short:?}");
        assert!(!short.contains('…'), "{short:?}");
        assert_eq!(fit(&mut text, "abcdefghij", 4.0), None);
    }
}
