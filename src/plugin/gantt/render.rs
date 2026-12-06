//! Rendering: the gantt layout -> SVG.
//!
//! The palette is the one of the other diagram types: the axis band and the
//! lane rows get the lane-header yellow, outlines and text are black, bars
//! have pastel fills. A task is a rounded bar, a milestone a diamond, a lane
//! a thin span over everything inside it. An `after` dependency is an arrow
//! from the end of one bar to the start of the next.
//!
//! In a bundle (`interactive`) every row, tick level and control is drawn and
//! carries the data `runtime.js` needs to fold lanes, hide items and zoom the
//! axis by moving elements around: `data-t0`/`data-t1` on a bar, `data-y` on a
//! row, `data-x`/`data-t` on a tick or a milestone.

use crate::core::geom::PixelBox;
use crate::core::svg::{self, TextAlign, TextStyle};
use crate::render::RenderOptions;
use crate::text::TextMeasurer;

use super::ast::Kind;
use super::layout::{
    self, AXIS_HEIGHT, BAR_HEIGHT, DIAMOND, HIDE, Layout, MAX_ZOOM, MIN_TICK, PADDING, RIGHT,
    ROW_HEIGHT, TOGGLE,
};
use super::model::{self, Diagram, Row, format_number};

const HEADER_FILL: &str = "#ffff99";
const LANE_FILL: &str = "#ffffcc";
const STRIPE: &str = "#f4f4f4";
const LINE: &str = "#000000";
const GRID: &str = "#dddddd";
const TEXT_COLOR: &str = "#000000";
const CONTROL: &str = "#999999";
const SPAN: &str = "#555555";
const ARROW: &str = "#555555";
const CRITICAL: &str = "#cc0000";
const PALETTE: [&str; 6] = [
    "#cfe8ff", "#d9f2d9", "#fde0d0", "#fff3bf", "#e8f3ff", "#f3e8ff",
];

/// Render a gantt chart as an SVG document.
///
/// `interactive` adds the controls and the data of an HTML bundle; `initial`
/// are the tokens the page starts with (see [`Diagram::apply_view`]).
pub fn render(
    diagram: &Diagram,
    options: &RenderOptions,
    interactive: bool,
    initial: &[String],
) -> String {
    let mut text = TextMeasurer::from_spec(&options.font);
    let layout = layout::layout(diagram, &mut text, interactive);
    let mut out = String::new();
    svg::open_document(
        &mut out,
        &svg::DocumentOptions {
            width: layout.width,
            height: layout.height,
            font: &options.font,
            embed_font: options.embed_font,
            text_as_paths: options.text_as_paths,
            nodoctype: options.nodoctype,
            noviewbox: options.noviewbox,
            transparent: options.transparent,
        },
    );
    let mut d = Drawer {
        out: &mut out,
        text: &mut text,
        options,
        diagram,
        layout: &layout,
        interactive,
    };
    d.out.push_str(&format!(
        "<g class=\"swimflow-gantt\" data-plot-x=\"{}\" data-plot-w=\"{}\" data-zoom=\"{}\" \
         data-t0=\"{}\" data-t1=\"{}\" data-top=\"{}\" data-axis-y=\"{}\" data-row-h=\"{ROW_HEIGHT}\" \
         data-diamond=\"{DIAMOND}\" data-tick=\"{MIN_TICK}\" data-max-zoom=\"{MAX_ZOOM}\" \
         data-width=\"{}\" data-height=\"{}\" data-pad=\"{PADDING}\" data-right=\"{RIGHT}\" data-hidden-default=\"{}\">\n",
        layout.plot_x,
        (layout.plot_w as f64 / diagram.zoom).round() as i32,
        format_number(diagram.zoom),
        format_number(layout.t0),
        format_number(layout.t1),
        layout.top,
        layout.axis_y,
        layout.width,
        layout.height,
        svg::escape_xml(&initial.join(" "))
    ));
    d.title();
    d.stripes();
    d.axis();
    d.rows();
    d.links();
    d.frame();
    d.out.push_str("</g>\n");
    svg::close_document(&mut out);
    out
}

fn item_id(i: usize) -> String {
    format!("t{i}")
}

fn lane_id(l: usize) -> String {
    format!("l{l}")
}

fn row_id(row: Row) -> String {
    match row {
        Row::Lane(l) => lane_id(l),
        Row::Item(i) => item_id(i),
    }
}

/// A color attribute, with `none`/`transparent` meaning no paint.
fn paint(value: Option<&str>, default: &str) -> String {
    match value {
        Some(v) if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") => {
            "none".to_string()
        }
        Some(v) if !v.is_empty() => v.to_string(),
        _ => default.to_string(),
    }
}

struct Drawer<'a> {
    out: &'a mut String,
    text: &'a mut TextMeasurer,
    options: &'a RenderOptions,
    diagram: &'a Diagram,
    layout: &'a Layout,
    interactive: bool,
}

impl Drawer<'_> {
    fn label(&mut self, box_: &PixelBox, value: &str, align: TextAlign, bold: bool) {
        let style = TextStyle {
            color: TEXT_COLOR,
            text_as_paths: self.options.text_as_paths,
            align,
            underline: false,
            bold,
        };
        // A single line: a label never wraps.
        let box_ = PixelBox {
            x2: box_
                .x2
                .max(box_.x1 + self.text.measure(value, None).width.ceil() as i32),
            ..*box_
        };
        svg::draw_text(self.out, self.text, &box_, value, &style);
    }

    fn title(&mut self) {
        if let (Some(b), Some(title)) = (self.layout.title, self.diagram.attr("title")) {
            self.out.push_str("<g class=\"gantt-title\">\n");
            self.label(&b, title, TextAlign::Left, true);
            self.out.push_str("</g>\n");
        }
    }

    fn full_width(&self) -> i32 {
        self.layout.plot_x + self.layout.plot_w - self.layout.label_x
    }

    /// The row backgrounds, below the grid.
    fn stripes(&mut self) {
        self.out.push_str("<g class=\"gantt-stripes\">\n");
        for (n, geom) in self.layout.rows.iter().enumerate() {
            let fill = match geom.row {
                Row::Lane(_) => LANE_FILL,
                Row::Item(_) if n % 2 == 1 => STRIPE,
                Row::Item(_) => "#ffffff",
            };
            let b = PixelBox {
                x1: self.layout.label_x,
                y1: geom.y,
                x2: self.layout.label_x + self.full_width(),
                y2: geom.y + ROW_HEIGHT,
            };
            let extra = if self.interactive {
                format!(
                    " class=\"gantt-stripe\" data-row=\"{}\" data-y=\"{}\" data-w=\"{}\"",
                    row_id(geom.row),
                    geom.y,
                    self.full_width()
                )
            } else {
                String::new()
            };
            svg::rect(self.out, &b, fill, "none", &extra);
        }
        self.out.push_str("</g>\n");
    }

    /// The axis band and the grid, one group per tick level.
    fn axis(&mut self) {
        let l = self.layout;
        let band = PixelBox {
            x1: l.label_x,
            y1: l.axis_y,
            x2: l.label_x + self.full_width(),
            y2: l.axis_y + AXIS_HEIGHT,
        };
        svg::rect(
            self.out,
            &band,
            HEADER_FILL,
            LINE,
            " class=\"gantt-axis-bg\"",
        );
        let unit = self.diagram.unit();
        if !unit.is_empty() {
            let b = PixelBox {
                x1: l.label_x + PADDING / 2,
                y1: l.axis_y,
                x2: l.plot_x - PADDING / 2,
                y2: l.axis_y + AXIS_HEIGHT,
            };
            self.label(&b, unit, TextAlign::Left, false);
        }
        let bottom = l.bottom();
        for (n, level) in l.levels.iter().enumerate() {
            if !self.interactive && n != l.base {
                continue;
            }
            let shown = if n == l.base { "inline" } else { "none" };
            self.out.push_str(&format!(
                "<g class=\"gantt-level\" data-step=\"{}\" display=\"{shown}\">\n",
                format_number(level.step)
            ));
            for tick in &level.ticks {
                let x = l.x(tick.t);
                self.out.push_str(&format!(
                    "<g class=\"gantt-tick\" data-t=\"{}\" data-x=\"{x}\">\n",
                    format_number(tick.t)
                ));
                svg::line(
                    self.out,
                    x,
                    l.axis_y + AXIS_HEIGHT,
                    x,
                    bottom,
                    GRID,
                    " class=\"gantt-grid\"",
                );
                // The first and the last tick sit on the edge of the plot:
                // their label stays inside it, next to the line.
                let (x1, x2, align) = if x <= l.plot_x {
                    (x + 3, x + 93, TextAlign::Left)
                } else if x >= l.plot_x + l.plot_w {
                    (x - 93, x - 3, TextAlign::Right)
                } else {
                    (x - 45, x + 45, TextAlign::Center)
                };
                let b = PixelBox {
                    x1,
                    y1: l.axis_y,
                    x2,
                    y2: l.axis_y + AXIS_HEIGHT,
                };
                self.label(&b, &tick.label, align, false);
                self.out.push_str("</g>\n");
            }
            self.out.push_str("</g>\n");
        }
    }

    fn lane_fill(&self, lane: Option<usize>) -> String {
        let top = self.diagram.lane_chain(lane).first().copied();
        let index = top
            .map(|t| {
                self.diagram.lanes[..t]
                    .iter()
                    .filter(|l| l.parent.is_none())
                    .count()
            })
            .unwrap_or(0);
        PALETTE[index % PALETTE.len()].to_string()
    }

    fn describe(&self, i: usize) -> String {
        let item = &self.diagram.items[i];
        let time = |t: f64| match self.diagram.calendar {
            Some(origin) => {
                let (y, m, d) = model::civil_from_days(origin + t.round() as i64);
                format!("{y:04}-{m:02}-{d:02}")
            }
            None => format!("{}{}", format_number(t), self.diagram.unit()),
        };
        let mut text = if item.kind == Kind::Milestone {
            format!("{}: {}", item.label, time(item.start))
        } else {
            format!("{}: {} to {}", item.label, time(item.start), time(item.end))
        };
        if let Some(note) = item.attr("note") {
            text.push_str(" - ");
            text.push_str(note);
        }
        text
    }

    fn toggle(&mut self, class: &str, token: &str, cx: i32, cy: i32, plus: bool, minus_only: bool) {
        let k = TOGGLE / 2 - 4;
        self.out
            .push_str(&format!("<g class=\"{class}\" data-toggle=\"{token}\">\n"));
        svg::ellipse(
            self.out,
            cx,
            cy,
            TOGGLE / 2 - 1,
            TOGGLE / 2 - 1,
            "#ffffff",
            CONTROL,
        );
        let style = " stroke-width=\"1.5\"";
        if minus_only {
            svg::line(self.out, cx - k, cy - k, cx + k, cy + k, CONTROL, style);
            svg::line(self.out, cx - k, cy + k, cx + k, cy - k, CONTROL, style);
        } else {
            svg::line(self.out, cx - k, cy, cx + k, cy, CONTROL, style);
            // The runtime shows the vertical bar while the lane is folded.
            let shown = if plus { "inline" } else { "none" };
            svg::line(
                self.out,
                cx,
                cy - k,
                cx,
                cy + k,
                CONTROL,
                &format!("{style} class=\"gantt-plus\" display=\"{shown}\""),
            );
        }
        self.out.push_str("</g>\n");
    }

    fn rows(&mut self) {
        let l = self.layout;
        self.out.push_str("<g class=\"gantt-rows\">\n");
        for geom in &l.rows {
            let id = row_id(geom.row);
            let cy = geom.y + ROW_HEIGHT / 2;
            let lanes = match geom.row {
                Row::Lane(n) => self.diagram.lane_chain(self.diagram.lanes[n].parent),
                Row::Item(i) => self.diagram.lane_chain(self.diagram.items[i].lane),
            };
            let chain: Vec<String> = lanes.iter().map(|&n| lane_id(n)).collect();
            match geom.row {
                Row::Lane(n) => {
                    let lane = &self.diagram.lanes[n];
                    let folded = if lane.collapsed && self.interactive {
                        " data-collapsed=\"1\""
                    } else {
                        ""
                    };
                    self.out.push_str(&format!(
                        "<g class=\"gantt-row gantt-lane\" data-id=\"{id}\" data-kind=\"lane\" \
                         data-y=\"{}\" data-lanes=\"{}\"{folded}>\n",
                        geom.y,
                        chain.join(" ")
                    ));
                    let b = PixelBox {
                        x1: geom.text_x,
                        y1: geom.y,
                        x2: l.plot_x - HIDE,
                        y2: geom.y + ROW_HEIGHT,
                    };
                    self.label(&b, &geom.label, TextAlign::Left, true);
                    if self.interactive {
                        let cx = geom.text_x - TOGGLE / 2;
                        self.toggle("gantt-fold", &id, cx, cy, lane.collapsed, false);
                    }
                    if let Some((s, e)) = lane.span {
                        let (x1, x2) = (l.x(s), l.x(e).max(l.x(s) + 2));
                        let span = PixelBox {
                            x1,
                            y1: cy - 3,
                            x2,
                            y2: cy + 3,
                        };
                        let extra = format!(
                            " class=\"gantt-span\" data-lane=\"{id}\" data-t0=\"{}\" data-t1=\"{}\"",
                            format_number(s),
                            format_number(e)
                        );
                        svg::rect(self.out, &span, SPAN, LINE, &extra);
                    }
                    self.out.push_str("</g>\n");
                }
                Row::Item(i) => {
                    self.item(i, geom, &id, &chain);
                }
            }
        }
        self.out.push_str("</g>\n");
    }

    fn item(&mut self, i: usize, geom: &layout::RowGeom, id: &str, chain: &[String]) {
        let l = self.layout;
        let item = &self.diagram.items[i];
        let cy = geom.y + ROW_HEIGHT / 2;
        let kind = if item.kind == Kind::Milestone {
            "milestone"
        } else {
            "task"
        };
        let critical = item.critical;
        let critical_attr = if critical { " data-critical=\"1\"" } else { "" };
        self.out.push_str(&format!(
            "<g class=\"gantt-row gantt-item\" data-id=\"{id}\" data-kind=\"{kind}\" \
             data-y=\"{}\" data-lanes=\"{}\" data-t0=\"{}\" data-t1=\"{}\"{critical_attr}>\n",
            geom.y,
            chain.join(" "),
            format_number(item.start),
            format_number(item.end),
        ));
        let b = PixelBox {
            x1: geom.text_x,
            y1: geom.y,
            x2: l.plot_x - HIDE,
            y2: geom.y + ROW_HEIGHT,
        };
        self.label(&b, &geom.label, TextAlign::Left, false);
        if self.interactive {
            self.toggle("gantt-hide", id, l.plot_x - HIDE / 2 - 2, cy, false, true);
        }

        let fill = paint(item.attr("color"), &self.lane_fill(item.lane));
        // The critical path is red in a plain chart; a bundle colors it with
        // the toolbar switch (see `mod.rs`).
        let red = critical && self.diagram.critical_on && !self.interactive;
        let (stroke, width) = if red { (CRITICAL, "2") } else { (LINE, "1") };
        let title = format!("<title>{}</title>\n", svg::escape_xml(&self.describe(i)));
        if item.kind == Kind::Milestone {
            let x = l.x(item.start);
            self.out.push_str(&format!(
                "<g class=\"gantt-milestone gantt-bar\" data-id=\"{id}\" data-t=\"{}\" data-x=\"{x}\"{critical_attr}>\n",
                format_number(item.start)
            ));
            let points = [
                (x, cy - DIAMOND),
                (x + DIAMOND, cy),
                (x, cy + DIAMOND),
                (x - DIAMOND, cy),
            ];
            let fill = paint(item.attr("color"), "#000000");
            self.out.push_str(&format!(
                "<polygon class=\"gantt-rect\" points=\"{}\" fill=\"{fill}\" stroke=\"{stroke}\" \
                 stroke-width=\"{width}\"/>\n",
                points
                    .iter()
                    .map(|(px, py)| format!("{px},{py}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
            self.out.push_str(&title);
            self.out.push_str("</g>\n");
        } else {
            let (x1, x2) = (l.x(item.start), l.x(item.end));
            let x2 = x2.max(x1 + 2);
            self.out.push_str(&format!(
                "<g class=\"gantt-bar\" data-id=\"{id}\" data-t0=\"{}\" data-t1=\"{}\"{critical_attr}>\n",
                format_number(item.start),
                format_number(item.end)
            ));
            let bar = PixelBox {
                x1,
                y1: cy - BAR_HEIGHT / 2,
                x2,
                y2: cy + BAR_HEIGHT / 2,
            };
            self.out.push_str(&format!(
                "<rect class=\"gantt-rect\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"3\" \
                 ry=\"3\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{width}\"/>\n",
                bar.x1,
                bar.y1,
                bar.width(),
                bar.height()
            ));
            let progress = item
                .attr("progress")
                .and_then(|p| p.parse::<f64>().ok())
                .map(|p| p.clamp(0.0, 100.0));
            if let Some(p) = progress {
                self.out.push_str(&format!(
                    "<rect class=\"gantt-progress\" data-p=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" \
                     height=\"{}\" rx=\"3\" ry=\"3\" fill=\"#000000\" fill-opacity=\"0.25\"/>\n",
                    format_number(p),
                    bar.x1,
                    bar.y1,
                    (bar.width() as f64 * p / 100.0).round() as i32,
                    bar.height()
                ));
            }
            self.out.push_str(&title);
            self.out.push_str("</g>\n");
        }
        self.out.push_str("</g>\n");
    }

    fn links(&mut self) {
        let l = self.layout;
        if self
            .diagram
            .attr("arrows")
            .is_some_and(|v| !crate::core::flag(Some(v)))
        {
            return;
        }
        self.out.push_str("<g class=\"gantt-links\">\n");
        for link in &self.diagram.links {
            let (from, to) = (&self.diagram.items[link.from], &self.diagram.items[link.to]);
            let (Some(fy), Some(ty)) = (l.row_y(Row::Item(link.from)), l.row_y(Row::Item(link.to)))
            else {
                continue;
            };
            let reach = |item: &model::Item| {
                if item.kind == Kind::Milestone {
                    DIAMOND
                } else {
                    0
                }
            };
            let x1 = l.x(from.end) + reach(from);
            let x2 = l.x(to.start) - reach(to);
            let (y1, y2) = (fy + ROW_HEIGHT / 2, ty + ROW_HEIGHT / 2);
            let route = layout::route(x1, y1, x2, y2);
            let red = link.critical && self.diagram.critical_on && !self.interactive;
            let color = if red { CRITICAL } else { ARROW };
            let critical_attr = if link.critical {
                " data-critical=\"1\""
            } else {
                ""
            };
            self.out.push_str(&format!(
                "<g class=\"gantt-link\" data-from=\"{}\" data-to=\"{}\"{critical_attr}>\n",
                item_id(link.from),
                item_id(link.to)
            ));
            svg::rounded(self.out, &route, 4, color, "");
            svg::polygon(
                self.out,
                &[(x2, y2), (x2 - 6, y2 - 3), (x2 - 6, y2 + 3)],
                color,
                color,
            );
            if let Some(label) = &link.label {
                self.out
                    .push_str(&format!("<title>{}</title>\n", svg::escape_xml(label)));
            }
            self.out.push_str("</g>\n");
        }
        self.out.push_str("</g>\n");
    }

    /// The outline of the chart and the line between labels and plot.
    fn frame(&mut self) {
        let l = self.layout;
        let b = PixelBox {
            x1: l.label_x,
            y1: l.axis_y,
            x2: l.label_x + self.full_width(),
            y2: l.bottom().max(l.top),
        };
        svg::rect(self.out, &b, "none", LINE, " class=\"gantt-outline\"");
        svg::line(
            self.out,
            l.plot_x,
            l.axis_y,
            l.plot_x,
            l.bottom().max(l.top),
            LINE,
            " class=\"gantt-divider\"",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::{model, parser};
    use super::*;

    fn svg_of(source: &str, interactive: bool) -> String {
        let d = model::build(&parser::parse(source).unwrap())
            .unwrap()
            .diagrams
            .remove(0);
        render(&d, &RenderOptions::default(), interactive, &[])
    }

    const SOURCE: &str = "gantt \"Boot\" { unit = ms; critical = true; \
        lane \"ROM\" { task a at 0 for 10 [progress = 50]; task b after a for 5; } \
        milestone m after b; }";

    #[test]
    fn a_chart_has_bars_a_milestone_arrows_and_a_span() {
        let svg = svg_of(SOURCE, false);
        assert!(svg.contains("class=\"gantt-bar\""), "{svg}");
        assert!(svg.contains("gantt-milestone"), "{svg}");
        assert!(svg.contains("gantt-span"), "{svg}");
        assert_eq!(svg.matches("class=\"gantt-link\"").count(), 2);
        assert!(svg.contains("gantt-progress"), "{svg}");
        assert!(svg.contains(CRITICAL), "critical path is red: {svg}");
        assert!(!svg.contains("gantt-fold"), "no controls: {svg}");
        assert_eq!(svg.matches("class=\"gantt-level\"").count(), 1);
        usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid svg");
    }

    #[test]
    fn a_bundle_draws_controls_and_every_tick_level() {
        let svg = svg_of(SOURCE, true);
        assert!(svg.contains("class=\"gantt-fold\""), "{svg}");
        assert!(
            svg.contains("class=\"gantt-hide\" data-toggle=\"t0\""),
            "{svg}"
        );
        assert!(svg.matches("class=\"gantt-level\"").count() > 1);
        assert!(!svg.contains(CRITICAL), "the toolbar paints it: {svg}");
        assert!(svg.contains("data-critical=\"1\""), "{svg}");
    }

    #[test]
    fn arrows_can_be_turned_off() {
        let svg = svg_of(&SOURCE.replace("unit = ms;", "arrows = false;"), false);
        assert!(!svg.contains("gantt-link"), "{svg}");
    }
}
