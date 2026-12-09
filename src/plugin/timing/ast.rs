//! The syntax tree of the timing diagram DSL.

/// An attribute: `key = value` or a bare `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub key: String,
    pub value: Option<String>,
}

/// The value of the attribute `key` in `attrs`, if it has one. The last
/// occurrence wins.
pub fn attr_value<'a>(attrs: &'a [Attr], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .rev()
        .find(|attr| attr.key == key)
        .and_then(|attr| attr.value.as_deref())
}

/// What a signal does during a segment of its waveform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Level {
    /// `0`: the low rail.
    Low,
    /// `1`: the high rail.
    High,
    /// `X`: unknown.
    Unknown,
    /// `Z`: high impedance.
    HiZ,
    /// `"0xA5"`: a bus value, drawn as a box with the text in it.
    Bus(String),
}

/// One piece of a waveform: a level held for a duration.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub level: Level,
    /// `for N`; `None` means one tick.
    pub duration: Option<f64>,
    /// `[fill = ...]` after the segment.
    pub attrs: Vec<Attr>,
    /// The line the segment starts on (for diagnostics).
    pub line: usize,
}

/// Whether a row is a periodic clock or a hand-written waveform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Clock,
    Wave,
}

/// `clock NAME [string] [for time] [attrs];` or
/// `signal NAME [string] [attrs] { segment* }`.
#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub kind: Kind,
    pub name: String,
    pub label: Option<String>,
    /// `for` on a clock: the span of the square wave. A wave signal has
    /// none; its span is the sum of its segments.
    pub span: Option<f64>,
    pub attrs: Vec<Attr>,
    /// Always empty for a clock.
    pub segments: Vec<Segment>,
    /// The line the signal starts on (for diagnostics).
    pub line: usize,
}

/// `marker NAME at TIME [attrs];`: an annotation line across the diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    pub name: String,
    pub at: f64,
    pub attrs: Vec<Attr>,
    /// The line the marker starts on (for diagnostics).
    pub line: usize,
}

/// `region NAME from T to T [attrs];`: a coloured band over a time range,
/// across every row or the rows named in `signals`.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub name: String,
    pub from: f64,
    pub to: f64,
    pub attrs: Vec<Attr>,
    /// The line the region starts on (for diagnostics).
    pub line: usize,
}

/// A reusable `class NAME [attrs];` definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDef {
    pub name: String,
    pub attrs: Vec<Attr>,
    /// The line the class starts on (for diagnostics).
    pub line: usize,
}

/// One `timing { ... }` block.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Timing {
    pub id: Option<String>,
    /// Diagram attributes (`unit = ns;`).
    pub attrs: Vec<Attr>,
    pub classes: Vec<ClassDef>,
    pub body: Vec<Signal>,
    pub markers: Vec<Marker>,
    pub regions: Vec<Region>,
}

/// A parsed file: one or more timing diagrams.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub timings: Vec<Timing>,
}
