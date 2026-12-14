//! The resolved timing model: every signal with its segments on one axis.
//!
//! The model decides what the times mean:
//!
//! * a segment lasts `for N` ticks, or one tick when the duration is left
//!   out; a signal starts at tick 0 and its span is the sum of its segments;
//! * a clock is a square wave that starts low and toggles every `period / 2`
//!   ticks; without `for` it spans the whole diagram, so the diagram is as
//!   long as its longest waveform;
//! * a marker is an annotation at a time; the canvas grows to cover one that
//!   sits past the last waveform.
//!
//! It also resolves the classes: `class = NAME` expands into the attributes
//! of the class definition, and the explicit ones win.

use std::collections::{BTreeMap, BTreeSet};

use super::ast::{self, Attr, Kind, Level, attr_value};

/// The most half periods a clock may draw.
pub const MAX_CLOCK_EDGES: usize = 10_000;

/// One resolved segment of a waveform.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub from: f64,
    pub to: f64,
    pub level: Level,
    /// The fill of an `X` or bus hexagon: the segment's `buscolor`, else the
    /// signal's, else `None` for the default.
    pub fill: Option<String>,
}

/// One resolved signal: a clock or a hand-written waveform.
#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub name: String,
    pub label: String,
    pub kind: Kind,
    pub attrs: Vec<Attr>,
    /// The resolved segments, in order. A clock's are generated from its
    /// period; its `period` attribute stays in `attrs`.
    pub segments: Vec<Segment>,
    /// The validated period of a clock; `None` for a waveform.
    pub period: Option<f64>,
}

/// One resolved marker.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    pub name: String,
    pub at: f64,
    pub attrs: Vec<Attr>,
}

/// One resolved region: a coloured band from `from` to `to`.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub name: String,
    pub from: f64,
    pub to: f64,
    pub attrs: Vec<Attr>,
    /// The indices of the rows it covers, in row order; every row when the
    /// region has no `signals` attribute.
    pub rows: Vec<usize>,
}

/// One resolved timing diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    pub id: Option<String>,
    pub attrs: Vec<Attr>,
    /// The signals, in source order: one row each.
    pub signals: Vec<Signal>,
    pub markers: Vec<Marker>,
    /// The regions, in source order: a later one is drawn on top.
    pub regions: Vec<Region>,
    /// The span of the waveforms, in ticks.
    pub span: f64,
}

impl Diagram {
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The unit written with the diagram (`ns`), if any.
    pub fn unit(&self) -> &str {
        self.attr("unit").unwrap_or("")
    }
}

impl Signal {
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// A parsed file with every diagram resolved.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub diagrams: Vec<Diagram>,
}

/// A number the way the diagram prints it: no trailing zeros.
pub fn format_number(value: f64) -> String {
    let mut text = format!("{:.6}", (value * 1e6).round() / 1e6);
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" { "0".to_string() } else { text }
}

fn number(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Build the resolved model of a parsed document.
pub fn build(document: &ast::Document) -> Result<Document, String> {
    let mut diagrams = Vec::new();
    for timing in &document.timings {
        diagrams.push(build_one(timing)?);
    }
    Ok(Document { diagrams })
}

fn build_one(timing: &ast::Timing) -> Result<Diagram, String> {
    let mut seen = BTreeSet::new();
    let mut classes: BTreeMap<&str, &[Attr]> = BTreeMap::new();
    for class in &timing.classes {
        if !seen.insert(class.name.as_str()) {
            return Err(format!(
                "line {}: class {:?} is defined twice",
                class.line, class.name
            ));
        }
        classes.insert(&class.name, &class.attrs);
    }

    let mut signals = Vec::new();
    // The clocks whose segments are only known once the span is: the row in
    // `signals`, the period and the `for` span (if any).
    let mut clocks: Vec<(usize, f64, Option<f64>)> = Vec::new();
    let mut span = 0.0f64;

    for signal in &timing.body {
        let attrs = resolve_attrs(&signal.attrs, &classes, signal.line)?;
        let label = signal.label.clone().unwrap_or_else(|| signal.name.clone());
        match signal.kind {
            Kind::Clock => {
                let period = match attr_value(&attrs, "period") {
                    None => 2.0,
                    Some(text) => number(text).ok_or_else(|| {
                        format!(
                            "line {}: the period of clock {:?} must be a number, found {text:?}",
                            signal.line, signal.name
                        )
                    })?,
                };
                if !period.is_finite() || period <= 0.0 {
                    return Err(format!(
                        "line {}: the period of clock {:?} must be greater than 0",
                        signal.line, signal.name
                    ));
                }
                if let Some(value) = signal.span {
                    if !value.is_finite() || value <= 0.0 {
                        return Err(format!(
                            "line {}: the span of clock {:?} must be greater than 0",
                            signal.line, signal.name
                        ));
                    }
                    span = span.max(value);
                }
                clocks.push((signals.len(), period, signal.span));
                signals.push(Signal {
                    name: signal.name.clone(),
                    label,
                    kind: Kind::Clock,
                    attrs,
                    segments: Vec::new(),
                    period: Some(period),
                });
            }
            Kind::Wave => {
                if signal.segments.is_empty() {
                    return Err(format!(
                        "line {}: signal {:?} needs at least one segment",
                        signal.line, signal.name
                    ));
                }
                let mut segments = Vec::new();
                let mut at = 0.0f64;
                for segment in &signal.segments {
                    let duration = segment.duration.unwrap_or(1.0);
                    if !duration.is_finite() || duration <= 0.0 {
                        return Err(format!(
                            "line {}: the duration of a segment of signal {:?} must be greater than 0",
                            segment.line, signal.name
                        ));
                    }
                    let own = resolve_attrs(&segment.attrs, &classes, segment.line)?;
                    let fill = attr_value(&own, "buscolor")
                        .or_else(|| attr_value(&attrs, "buscolor"))
                        .map(str::to_string);
                    segments.push(Segment {
                        from: at,
                        to: at + duration,
                        level: segment.level.clone(),
                        fill,
                    });
                    at += duration;
                }
                span = span.max(at);
                signals.push(Signal {
                    name: signal.name.clone(),
                    label,
                    kind: Kind::Wave,
                    attrs,
                    segments,
                    period: None,
                });
            }
        }
    }

    let mut markers = Vec::new();
    for marker in &timing.markers {
        let attrs = resolve_attrs(&marker.attrs, &classes, marker.line)?;
        if !marker.at.is_finite() || marker.at < 0.0 {
            return Err(format!(
                "line {}: marker {:?} must be at a time of 0 or more",
                marker.line, marker.name
            ));
        }
        markers.push(Marker {
            name: marker.name.clone(),
            at: marker.at,
            attrs,
        });
    }

    let mut regions = Vec::new();
    for region in &timing.regions {
        let attrs = resolve_attrs(&region.attrs, &classes, region.line)?;
        if !(region.from.is_finite() && region.to.is_finite())
            || region.from < 0.0
            || region.to <= region.from
        {
            return Err(format!(
                "line {}: region {:?} must run from a time of 0 or more to a later time",
                region.line, region.name
            ));
        }
        let rows = match attr_value(&attrs, "signals") {
            None => (0..signals.len()).collect(),
            Some(list) => {
                let mut rows = BTreeSet::new();
                for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                    let row = signals.iter().position(|s| s.name == name).ok_or_else(|| {
                        format!(
                            "line {}: region {:?} names an unknown signal {name:?}",
                            region.line, region.name
                        )
                    })?;
                    rows.insert(row);
                }
                rows.into_iter().collect()
            }
        };
        regions.push(Region {
            name: region.name.clone(),
            from: region.from,
            to: region.to,
            attrs,
            rows,
        });
    }

    if span <= 0.0 {
        return Err(
            "the timing diagram needs at least one signal with a waveform, \
                 or a clock with `for N`"
                .to_string(),
        );
    }

    // A clock without `for` spans the whole diagram. A tiny period over a
    // long span would make millions of segments, so it is rejected.
    for (row, period, for_span) in clocks {
        let length = for_span.unwrap_or(span);
        if length / (period / 2.0) > MAX_CLOCK_EDGES as f64 {
            return Err(format!(
                "clock {:?} would toggle more than {MAX_CLOCK_EDGES} times; \
                 use a longer period or a shorter span",
                signals[row].name
            ));
        }
        signals[row].segments = clock_segments(period, length);
    }

    Ok(Diagram {
        id: timing.id.clone(),
        attrs: timing.attrs.clone(),
        signals,
        markers,
        regions,
        span,
    })
}

/// The square wave of a clock: it starts low and toggles every half period,
/// truncated at `span`.
fn clock_segments(period: f64, span: f64) -> Vec<Segment> {
    const EPS: f64 = 1e-9;
    let half = period / 2.0;
    let mut segments = Vec::new();
    let mut at = 0.0f64;
    let mut high = false;
    while at < span - EPS {
        let to = (at + half).min(span);
        segments.push(Segment {
            from: at,
            to,
            level: if high { Level::High } else { Level::Low },
            fill: None,
        });
        at = to;
        high = !high;
    }
    segments
}

/// Expand `class = NAME` into the class attributes (the explicit ones win).
fn resolve_attrs(
    attrs: &[Attr],
    classes: &BTreeMap<&str, &[Attr]>,
    line: usize,
) -> Result<Vec<Attr>, String> {
    let mut out = Vec::new();
    for attr in attrs {
        if attr.key == "class" {
            let name = attr.value.as_deref().unwrap_or_default();
            let class = classes
                .get(name)
                .ok_or_else(|| format!("line {line}: unknown class {name:?}"))?;
            out.splice(0..0, class.iter().cloned());
        }
        out.push(attr.clone());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::parser::parse;
    use super::*;

    fn built(source: &str) -> Diagram {
        let ast = parse(source).unwrap();
        build(&ast).unwrap().diagrams.remove(0)
    }

    fn build_err(source: &str) -> String {
        let ast = parse(source).unwrap();
        build(&ast).unwrap_err()
    }

    #[test]
    fn segments_are_resolved_to_times() {
        let d = built("timing { signal A { 0 for 2; 1 for 3; \"0xA5\"; } }");
        assert_eq!(d.span, 6.0);
        assert_eq!(d.signals[0].segments.len(), 3);
        assert_eq!(d.signals[0].segments[0].from, 0.0);
        assert_eq!(d.signals[0].segments[0].to, 2.0);
        assert!(matches!(d.signals[0].segments[1].level, Level::High));
        assert_eq!(d.signals[0].segments[2].to, 6.0);
    }

    #[test]
    fn a_clock_spans_the_diagram_and_starts_low() {
        let d = built("timing { clock C [period = 2]; signal A { 0 for 6; } }");
        assert_eq!(d.span, 6.0);
        let clock = &d.signals[0];
        assert_eq!(clock.kind, Kind::Clock);
        assert_eq!(clock.segments.len(), 6);
        assert!(matches!(clock.segments[0].level, Level::Low));
        assert!(matches!(clock.segments[1].level, Level::High));
        assert_eq!(clock.segments[5].to, 6.0);
    }

    #[test]
    fn a_clock_with_for_stops_early_and_an_odd_period_is_truncated() {
        let d = built("timing { clock C for 5 [period = 3]; signal A { 0 for 8; } }");
        let clock = &d.signals[0];
        assert_eq!(clock.segments.last().unwrap().to, 5.0);
        assert!(clock.segments.len() >= 3);
    }

    #[test]
    fn the_diagram_is_as_long_as_its_longest_waveform() {
        let d = built("timing { signal A { 0 for 4; } signal B { 1 for 9; } }");
        assert_eq!(d.span, 9.0);
    }

    #[test]
    fn a_label_defaults_to_the_name() {
        let d = built("timing { signal CS \"Chip select\" { 0; } clock SCLK; }");
        assert_eq!(d.signals[0].label, "Chip select");
        assert_eq!(d.signals[1].label, "SCLK");
    }

    #[test]
    fn classes_are_expanded_and_the_explicit_ones_win() {
        let d = built(
            "timing { class idle [color = \"#888888\"]; \
             signal A [class = idle, color = red] { 0; } }",
        );
        let attrs = &d.signals[0].attrs;
        assert_eq!(attrs.len(), 3);
        assert_eq!(attrs[0].key, "color");
        assert_eq!(attrs[0].value.as_deref(), Some("#888888"));
        assert_eq!(attrs[2].value.as_deref(), Some("red"));
    }

    #[test]
    fn problems_are_reported_with_the_line() {
        let err = build_err("timing {\n  signal A [class = nope] { 0; }\n}");
        assert!(err.contains("line 2"), "{err}");
        assert!(err.contains("unknown class"), "{err}");

        let err = build_err("timing { signal A { 0 for -1; } }");
        assert!(err.contains("line 1"), "{err}");
        assert!(err.contains("duration"), "{err}");

        let err = build_err("timing { signal A { } }");
        assert!(err.contains("at least one segment"), "{err}");

        let err = build_err("timing { clock C [period = 0]; signal A { 0 for 4; } }");
        assert!(err.contains("period"), "{err}");

        let err = build_err("timing { clock C [period = .001]; signal A { 0 for 100; } }");
        assert!(err.contains("toggle"), "{err}");

        let err = build_err("timing { clock C; }");
        assert!(err.contains("waveform"), "{err}");

        let err = build_err("timing { signal A { 0 for 2; } marker M at -1; }");
        assert!(err.contains("marker"), "{err}");

        let err = build_err("timing { class A; class A; signal B { 0; } }");
        assert!(err.contains("twice"), "{err}");
    }

    #[test]
    fn regions_cover_every_row_or_the_named_ones() {
        let d = built(
            "timing { signal A { 0 for 8; } signal B { 1 for 8; } signal C { 0 for 8; } \
             region all from 2 to 4; region some from 1 to 3 [signals = \"C, A\"]; }",
        );
        assert_eq!(d.regions[0].rows, [0, 1, 2]);
        assert_eq!(d.regions[1].rows, [0, 2]);
        let err = build_err("timing { signal A { 0 for 8; } region R from 4 to 2; }");
        assert!(err.contains("later time"), "{err}");
        let err = build_err("timing { signal A { 0 for 8; } region R from 1 to 2 [signals = B]; }");
        assert!(err.contains("unknown signal \"B\""), "{err}");
    }

    #[test]
    fn a_segment_fill_beats_the_signal_fill() {
        let d = built(
            "timing { class ack [buscolor = green]; \
             signal A [buscolor = yellow] { \"a\"; \"b\" [buscolor = red]; X [class = ack]; } }",
        );
        let fills: Vec<_> = d.signals[0]
            .segments
            .iter()
            .map(|s| s.fill.as_deref())
            .collect();
        assert_eq!(fills, [Some("yellow"), Some("red"), Some("green")]);
    }

    #[test]
    fn format_number_has_no_trailing_zeros() {
        assert_eq!(format_number(2.0), "2");
        assert_eq!(format_number(2.5), "2.5");
        assert_eq!(format_number(0.0000001), "0");
        assert_eq!(format_number(-0.0), "0");
    }
}
