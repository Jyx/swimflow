//! The resolved gantt model: every item with a start and an end.
//!
//! The model decides what the times mean:
//!
//! * a number is a point on the axis; with `start = YYYY-MM-DD` the axis is a
//!   calendar, numbers are days after the start, a date is written as such,
//!   and durations may carry `d` (days) or `w` (weeks);
//! * `after A, B [lag N]` starts an item when the last of A and B has ended
//!   (plus the lag, which may be negative);
//! * the items are laid out one per row, in source order, under their lanes.
//!
//! It also finds the critical path: the chain of `after` dependencies that
//! decides when the project ends.

use std::collections::{BTreeMap, BTreeSet};

use super::ast::{self, Attr, End, Kind, Member, Start, attr_value};

/// One resolved item (a task or a milestone).
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub label: String,
    pub kind: Kind,
    pub start: f64,
    pub end: f64,
    /// The innermost lane the item is in.
    pub lane: Option<usize>,
    /// How many lanes the item is inside.
    pub depth: usize,
    /// The items it comes after, with the lag.
    pub deps: Vec<usize>,
    pub lag: f64,
    pub attrs: Vec<Attr>,
    /// Left out by the view (see [`Diagram::apply_view`]).
    pub hidden: bool,
    /// On the critical path.
    pub critical: bool,
}

impl Item {
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// One resolved lane.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub name: String,
    pub attrs: Vec<Attr>,
    pub parent: Option<usize>,
    pub depth: usize,
    /// Folded: its contents are not drawn.
    pub collapsed: bool,
    /// The span of the items inside, if there are any.
    pub span: Option<(f64, f64)>,
}

impl Lane {
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// A row of the chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Lane(usize),
    Item(usize),
}

/// An arrow between two items.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    pub label: Option<String>,
    pub attrs: Vec<Attr>,
    /// Made by `after` (and so a constraint) rather than by `->`.
    pub implicit: bool,
    pub critical: bool,
}

/// One resolved gantt diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    pub id: Option<String>,
    pub attrs: Vec<Attr>,
    /// Days since 1970-01-01 of `start`, in a calendar diagram.
    pub calendar: Option<i64>,
    pub items: Vec<Item>,
    pub lanes: Vec<Lane>,
    /// Every row, in order: a lane, then what is inside it.
    pub rows: Vec<Row>,
    pub links: Vec<Link>,
    /// Whether the critical path is highlighted.
    pub critical_on: bool,
    /// The time zoom the view asks for (1 = the whole span fits).
    pub zoom: f64,
}

impl Diagram {
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The unit written after a numeric axis (`ms`), empty in a calendar.
    pub fn unit(&self) -> &str {
        if self.calendar.is_some() {
            ""
        } else {
            self.attr("unit").unwrap_or("")
        }
    }

    /// The lanes an item or lane is in, outermost first.
    pub fn lane_chain(&self, mut lane: Option<usize>) -> Vec<usize> {
        let mut chain = Vec::new();
        while let Some(l) = lane {
            chain.push(l);
            lane = self.lanes[l].parent;
        }
        chain.reverse();
        chain
    }

    fn row_lane(&self, row: Row) -> Option<usize> {
        match row {
            Row::Lane(l) => self.lanes[l].parent,
            Row::Item(i) => self.items[i].lane,
        }
    }

    /// The rows that are drawn. With `all` every row is returned (the bundle
    /// draws everything and lets the runtime fold); otherwise the rows inside
    /// a folded lane, hidden items and lanes left empty by that are left out.
    pub fn visible_rows(&self, all: bool) -> Vec<Row> {
        if all {
            return self.rows.clone();
        }
        self.rows
            .iter()
            .copied()
            .filter(|&row| {
                if self
                    .lane_chain(self.row_lane(row))
                    .iter()
                    .any(|&l| self.lanes[l].collapsed)
                {
                    return false;
                }
                match row {
                    Row::Item(i) => !self.items[i].hidden,
                    Row::Lane(l) => self
                        .items
                        .iter()
                        .any(|item| !item.hidden && self.lane_chain(item.lane).contains(&l)),
                }
            })
            .collect()
    }

    /// The time range the chart covers: the earliest start and the latest end
    /// of every item, whatever the view hides.
    pub fn extent(&self) -> (f64, f64) {
        self.items
            .iter()
            .map(|item| (item.start, item.end))
            .reduce(|(a, b), (s, e)| (a.min(s), b.max(e)))
            .unwrap_or((0.0, 1.0))
    }

    /// The span of every lane: what the items inside it that are not hidden
    /// cover.
    fn update_spans(&mut self) {
        for lane in &mut self.lanes {
            lane.span = None;
        }
        for i in 0..self.items.len() {
            let item = &self.items[i];
            if item.hidden {
                continue;
            }
            let (start, end) = (item.start, item.end);
            for l in self.lane_chain(item.lane) {
                let span = &mut self.lanes[l].span;
                *span = Some(match *span {
                    None => (start, end),
                    Some((a, b)) => (a.min(start), b.max(end)),
                });
            }
        }
    }

    /// The tokens of a view that hide items: `tN`. `crit:on|off` and
    /// `zoom:N` are the other tokens. Unknown tokens are ignored.
    pub fn apply_view<'a>(&mut self, tokens: impl IntoIterator<Item = &'a str>) {
        // A view describes the chart completely: what it does not name is
        // shown, and the critical path is off.
        for item in &mut self.items {
            item.hidden = false;
        }
        self.critical_on = false;
        for token in tokens {
            if let Some(n) = token
                .strip_prefix('t')
                .and_then(|n| n.parse::<usize>().ok())
            {
                if let Some(item) = self.items.get_mut(n) {
                    item.hidden = true;
                }
            } else if token == "crit:on" {
                self.critical_on = true;
            } else if token == "crit:off" {
                self.critical_on = false;
            } else if let Some(z) = token
                .strip_prefix("zoom:")
                .and_then(|z| z.parse::<f64>().ok())
            {
                self.zoom = z.clamp(1.0, 64.0);
            }
        }
        self.update_spans();
    }

    /// Fold exactly the lanes in `collapsed`.
    pub fn apply_collapsed(&mut self, collapsed: &BTreeSet<usize>) {
        for (i, lane) in self.lanes.iter_mut().enumerate() {
            lane.collapsed = collapsed.contains(&i);
        }
    }

    /// The tokens the diagram starts with (for the runtime).
    pub fn initial_tokens(&self) -> Vec<String> {
        let mut tokens = Vec::new();
        if self.critical_on {
            tokens.push("crit:on".to_string());
        }
        tokens
    }
}

/// A document of resolved diagrams.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub diagrams: Vec<Diagram>,
}

/// Resolve every diagram of a parsed file.
pub fn build(document: &ast::Document) -> Result<Document, String> {
    let mut out = Document::default();
    for gantt in &document.gantts {
        out.diagrams.push(build_one(gantt)?);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Dates
// ---------------------------------------------------------------------------

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day count (the inverse of [`days_from_civil`]).
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `YYYY-MM-DD` as a day count, or `None` when the text is not a date.
pub fn parse_date(text: &str) -> Option<i64> {
    let parts: Vec<&str> = text.split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: i64 = parts[1].parse().ok()?;
    let d: i64 = parts[2].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let days = days_from_civil(y, m, d);
    (civil_from_days(days) == (y, m, d)).then_some(days)
}

/// A number the way the axis prints it: no trailing zeros.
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

// ---------------------------------------------------------------------------
// Building
// ---------------------------------------------------------------------------

struct Flat<'a> {
    item: &'a ast::Item,
    lane: Option<usize>,
    depth: usize,
}

fn flatten<'a>(
    members: &'a [Member],
    parent: Option<usize>,
    depth: usize,
    lanes: &mut Vec<Lane>,
    flat: &mut Vec<Flat<'a>>,
    rows: &mut Vec<Row>,
    lane_attrs: &mut Vec<(&'a [Attr], usize)>,
) {
    for member in members {
        match member {
            Member::Lane(lane) => {
                let index = lanes.len();
                lanes.push(Lane {
                    name: lane.name.clone(),
                    attrs: Vec::new(),
                    parent,
                    depth,
                    collapsed: false,
                    span: None,
                });
                lane_attrs.push((&lane.attrs, lane.line));
                rows.push(Row::Lane(index));
                flatten(
                    &lane.body,
                    Some(index),
                    depth + 1,
                    lanes,
                    flat,
                    rows,
                    lane_attrs,
                );
            }
            Member::Item(item) => {
                rows.push(Row::Item(flat.len()));
                flat.push(Flat {
                    item,
                    lane: parent,
                    depth,
                });
            }
        }
    }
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

struct Times<'a> {
    calendar: Option<i64>,
    flat: &'a [Flat<'a>],
    ids: BTreeMap<&'a str, usize>,
    /// 0 = not visited, 1 = being resolved, 2 = done.
    state: Vec<u8>,
    start: Vec<f64>,
    end: Vec<f64>,
    lag: Vec<f64>,
    deps: Vec<Vec<usize>>,
}

impl Times<'_> {
    fn time(&self, text: &str, line: usize) -> Result<f64, String> {
        if let Some(days) = parse_date(text) {
            let origin = self.calendar.ok_or_else(|| {
                format!("line {line}: the date {text:?} needs `start = YYYY-MM-DD;` in the diagram")
            })?;
            return Ok((days - origin) as f64);
        }
        number(text).ok_or_else(|| format!("line {line}: {text:?} is not a time"))
    }

    /// A duration or a lag: a number, in a calendar also `3d` or `2w`.
    fn duration(&self, text: &str, line: usize) -> Result<f64, String> {
        if let Some(v) = number(text) {
            return Ok(v);
        }
        if self.calendar.is_some() {
            for (suffix, factor) in [('d', 1.0), ('w', 7.0)] {
                if let Some(v) = text.strip_suffix(suffix).and_then(number) {
                    return Ok(v * factor);
                }
            }
        }
        Err(format!("line {line}: {text:?} is not a duration"))
    }

    fn resolve(&mut self, i: usize, path: &mut Vec<usize>) -> Result<(), String> {
        match self.state[i] {
            2 => return Ok(()),
            1 => {
                let at = path.iter().position(|&p| p == i).unwrap_or(0);
                let mut cycle: Vec<&str> = path[at..]
                    .iter()
                    .map(|&p| self.flat[p].item.name.as_str())
                    .collect();
                cycle.push(self.flat[i].item.name.as_str());
                return Err(format!(
                    "line {}: dependency cycle: {}",
                    self.flat[i].item.line,
                    cycle.join(" -> ")
                ));
            }
            _ => {}
        }
        self.state[i] = 1;
        path.push(i);
        let item = self.flat[i].item;
        let line = item.line;
        let start = match &item.start {
            Start::At(t) => self.time(&t.text, line)?,
            Start::After { names, lag } => {
                let mut latest = f64::MIN;
                let mut deps = Vec::new();
                for name in names {
                    let &d = self
                        .ids
                        .get(name.as_str())
                        .ok_or_else(|| format!("line {line}: unknown item {name:?}"))?;
                    self.resolve(d, path)?;
                    latest = latest.max(self.end[d]);
                    deps.push(d);
                }
                let lag = match lag {
                    Some(t) => self.duration(&t.text, line)?,
                    None => 0.0,
                };
                self.deps[i] = deps;
                self.lag[i] = lag;
                latest + lag
            }
        };
        let end = match &item.end {
            None => start,
            Some(End::For(d)) => {
                let d = self.duration(&d.text, line)?;
                if d < 0.0 {
                    return Err(format!(
                        "line {line}: the duration of {:?} is negative",
                        item.name
                    ));
                }
                start + d
            }
            Some(End::To(t)) => {
                let end = self.time(&t.text, line)?;
                if end < start {
                    return Err(format!(
                        "line {line}: {:?} ends before it starts",
                        item.name
                    ));
                }
                end
            }
        };
        self.start[i] = start;
        self.end[i] = end;
        self.state[i] = 2;
        path.pop();
        Ok(())
    }
}

fn build_one(gantt: &ast::Gantt) -> Result<Diagram, String> {
    let mut seen = BTreeSet::new();
    let mut classes: BTreeMap<&str, &[Attr]> = BTreeMap::new();
    for class in &gantt.classes {
        if !seen.insert(class.name.as_str()) {
            return Err(format!(
                "line {}: class {:?} is defined twice",
                class.line, class.name
            ));
        }
        classes.insert(&class.name, &class.attrs);
    }

    let calendar = match attr_value(&gantt.attrs, "start") {
        None => None,
        Some(text) => Some(
            parse_date(text).ok_or_else(|| format!("start {text:?} is not a date (YYYY-MM-DD)"))?,
        ),
    };

    let mut lanes = Vec::new();
    let mut flat = Vec::new();
    let mut rows = Vec::new();
    let mut lane_attrs = Vec::new();
    flatten(
        &gantt.body,
        None,
        0,
        &mut lanes,
        &mut flat,
        &mut rows,
        &mut lane_attrs,
    );
    for (lane, (attrs, line)) in lanes.iter_mut().zip(&lane_attrs) {
        lane.attrs = resolve_attrs(attrs, &classes, *line)?;
        lane.collapsed = lane
            .attrs
            .iter()
            .rev()
            .find(|a| a.key == "collapsed")
            .is_some_and(|a| crate::core::flag(a.value.as_deref()));
    }

    let mut ids = BTreeMap::new();
    for (i, f) in flat.iter().enumerate() {
        if ids.insert(f.item.name.as_str(), i).is_some() {
            return Err(format!(
                "line {}: item {:?} is defined twice",
                f.item.line, f.item.name
            ));
        }
    }
    let n = flat.len();
    let mut times = Times {
        calendar,
        flat: &flat,
        ids,
        state: vec![0; n],
        start: vec![0.0; n],
        end: vec![0.0; n],
        lag: vec![0.0; n],
        deps: vec![Vec::new(); n],
    };
    for i in 0..n {
        times.resolve(i, &mut Vec::new())?;
    }

    let mut items = Vec::new();
    for (i, f) in flat.iter().enumerate() {
        items.push(Item {
            name: f.item.name.clone(),
            label: f.item.label.clone().unwrap_or_else(|| f.item.name.clone()),
            kind: f.item.kind,
            start: times.start[i],
            end: times.end[i],
            lane: f.lane,
            depth: f.depth,
            deps: times.deps[i].clone(),
            lag: times.lag[i],
            attrs: resolve_attrs(&f.item.attrs, &classes, f.item.line)?,
            hidden: false,
            critical: false,
        });
    }

    // The arrows: one per `after` dependency, then the explicit ones.
    let mut links = Vec::new();
    for (i, item) in items.iter().enumerate() {
        for &d in &item.deps {
            links.push(Link {
                from: d,
                to: i,
                label: None,
                attrs: Vec::new(),
                implicit: true,
                critical: false,
            });
        }
    }
    for link in &gantt.links {
        let find = |name: &str| {
            times
                .ids
                .get(name)
                .copied()
                .ok_or_else(|| format!("line {}: unknown item {name:?}", link.line))
        };
        let attrs = resolve_attrs(&link.attrs, &classes, link.line)?;
        links.push(Link {
            from: find(&link.from)?,
            to: find(&link.to)?,
            label: attr_value(&attrs, "label").map(str::to_string),
            attrs,
            implicit: false,
            critical: false,
        });
    }

    mark_critical(&mut items, &mut links);

    let critical_on =
        attr_value(&gantt.attrs, "critical").is_some_and(|value| crate::core::flag(Some(value)));
    let mut diagram = Diagram {
        id: gantt.id.clone(),
        attrs: gantt.attrs.clone(),
        calendar,
        items,
        lanes,
        rows,
        links,
        critical_on,
        zoom: 1.0,
    };
    diagram.update_spans();
    Ok(diagram)
}

/// Mark the chain of `after` dependencies that decides the end of the
/// project: from the item that ends last back through the dependency that
/// set each start.
fn mark_critical(items: &mut [Item], links: &mut [Link]) {
    const EPS: f64 = 1e-9;
    let last = items.iter().map(|i| i.end).fold(f64::MIN, f64::max);
    let mut reached: BTreeSet<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, i)| (i.end - last).abs() < EPS)
        .map(|(n, _)| n)
        .collect();
    let mut queue: Vec<usize> = reached.iter().copied().collect();
    while let Some(i) = queue.pop() {
        for link in links.iter_mut().filter(|l| l.implicit && l.to == i) {
            let drives = (items[link.from].end + items[i].lag - items[i].start).abs() < EPS;
            if drives {
                link.critical = true;
                if reached.insert(link.from) {
                    queue.push(link.from);
                }
            }
        }
    }
    for link in links.iter().filter(|l| l.critical) {
        items[link.from].critical = true;
        items[link.to].critical = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::gantt::parser::parse;

    fn build_one_src(source: &str) -> Result<Diagram, String> {
        build(&parse(source).map_err(|e| e.to_string())?).map(|mut d| d.diagrams.remove(0))
    }

    #[test]
    fn after_starts_when_the_last_dependency_ends() {
        let d = build_one_src(
            "gantt { task a at 0 for 10; task b at 2 for 3; task c after a, b lag 4 for 1; }",
        )
        .unwrap();
        assert_eq!((d.items[2].start, d.items[2].end), (14.0, 15.0));
        assert_eq!(d.items[2].deps, vec![0, 1]);
    }

    #[test]
    fn a_calendar_reads_dates_and_units() {
        let d = build_one_src(
            "gantt { start = 2026-01-05; task a at 2026-01-07 for 2w; milestone m after a lag 1d; }",
        )
        .unwrap();
        assert_eq!((d.items[0].start, d.items[0].end), (2.0, 16.0));
        assert_eq!(d.items[1].start, 17.0);
        assert_eq!(
            civil_from_days(parse_date("2026-01-05").unwrap()),
            (2026, 1, 5)
        );
        assert!(parse_date("2026-02-30").is_none());
    }

    #[test]
    fn dates_need_a_start_and_units_need_a_calendar() {
        let err = build_one_src("gantt { task a at 2026-01-07 for 1; }").unwrap_err();
        assert!(err.contains("needs `start"), "{err}");
        let err = build_one_src("gantt { task a at 0 for 2d; }").unwrap_err();
        assert!(err.contains("not a duration"), "{err}");
    }

    #[test]
    fn errors_name_the_line() {
        let err = build_one_src("gantt {\n task a after b for 1;\n}").unwrap_err();
        assert!(
            err.contains("line 2") && err.contains("unknown item"),
            "{err}"
        );
        let err =
            build_one_src("gantt { task a after b for 1; task b after a for 1; }").unwrap_err();
        assert!(err.contains("cycle: a -> b -> a"), "{err}");
        let err = build_one_src("gantt { task a at 5 to 2; }").unwrap_err();
        assert!(err.contains("ends before"), "{err}");
        let err = build_one_src("gantt { task a at 0 for 1; milestone a at 0; }").unwrap_err();
        assert!(err.contains("defined twice"), "{err}");
        let err = build_one_src("gantt { task a at 0 for 1 [class = x]; }").unwrap_err();
        assert!(err.contains("unknown class"), "{err}");
        let err = build_one_src("gantt { task a at 0 for -1; }").unwrap_err();
        assert!(err.contains("negative"), "{err}");
    }

    #[test]
    fn the_critical_path_follows_the_driving_dependencies() {
        let d = build_one_src(
            "gantt { task a at 0 for 4; task b at 0 for 2; task c after a, b for 3; \
             task d at 0 for 1; }",
        )
        .unwrap();
        let critical: Vec<bool> = d.items.iter().map(|i| i.critical).collect();
        assert_eq!(critical, vec![true, false, true, false]);
        assert!(d.links.iter().any(|l| l.from == 0 && l.critical));
        assert!(d.links.iter().any(|l| l.from == 1 && !l.critical));
    }

    #[test]
    fn lanes_fold_and_hidden_items_leave_the_rows() {
        let mut d = build_one_src(
            "gantt { lane L [collapsed] { task a at 0 for 1; lane M { task b at 1 for 1; } } \
             task c at 2 for 1; }",
        )
        .unwrap();
        assert_eq!(d.rows.len(), 5);
        assert_eq!(d.visible_rows(false), vec![Row::Lane(0), Row::Item(2)]);
        assert_eq!(d.visible_rows(true).len(), 5);
        assert_eq!(d.lanes[0].span, Some((0.0, 2.0)));
        d.apply_collapsed(&BTreeSet::new());
        d.apply_view(["t0", "t1", "zoom:4", "crit:on"]);
        assert_eq!(d.visible_rows(false), vec![Row::Item(2)]);
        assert_eq!(d.zoom, 4.0);
        assert!(d.critical_on);
    }

    #[test]
    fn a_lane_spans_only_the_items_that_are_not_hidden() {
        let mut d =
            build_one_src("gantt { lane L { task a at 0 for 2; task b at 1 for 9; } }").unwrap();
        assert_eq!(d.lanes[0].span, Some((0.0, 10.0)));
        d.apply_view(["t1"]);
        assert_eq!(d.lanes[0].span, Some((0.0, 2.0)));
        d.apply_view([]);
        assert_eq!(d.lanes[0].span, Some((0.0, 10.0)));
    }

    #[test]
    fn numbers_print_without_trailing_zeros() {
        assert_eq!(format_number(2.0), "2");
        assert_eq!(format_number(0.25), "0.25");
        assert_eq!(format_number(-0.0), "0");
    }
}
