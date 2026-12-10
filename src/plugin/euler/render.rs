//! Rendering: the euler layout -> SVG.
//!
//! The drawing uses the shared core primitives (`crate::core::svg`) and the
//! palette of the venn/activity/tree diagrams. The outermost sets are the
//! lane-header yellow, deeper sets cycle through the soft lane colours. Fills
//! are translucent so a child stays visible inside its parent. Outlines and
//! text are black.

use crate::core::attr::paint;
use crate::core::geom::PixelBox;
use crate::core::svg::{self, TextAlign, TextStyle};
use crate::render::RenderOptions;
use crate::text::TextMeasurer;

use super::layout::{SetLayout, inside, irregular};
use super::model::{Diagram, Shape};

/// Fill of the outermost sets.
const ROOT_FILL: &str = "#ffff99";
/// Default fills of the nested sets, by depth; the list repeats.
const NESTED_FILLS: &[&str] = &[
    "#cfe8ff", "#d9f2d9", "#fde0d0", "#fff3bf", "#e8f3ff", "#f3e8ff",
];
/// Default outline.
const CIRCLE_LINE: &str = "#000000";
/// Default text color.
const TEXT_COLOR: &str = "#000000";
/// The fill opacity of the outermost and the nested sets.
const ROOT_OPACITY: f64 = 0.5;
const NESTED_OPACITY: f64 = 0.45;

/// Render an euler diagram as an SVG document.
pub fn render(diagram: &Diagram, options: &RenderOptions) -> Result<String, String> {
    let mut text = TextMeasurer::from_spec(&options.font);
    let layout = super::layout::layout(diagram);
    super::layout::validate(diagram, &layout)?;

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

    out.push_str("<g class=\"swimflow-euler\">\n");
    for (index, set) in layout.sets.iter().enumerate() {
        draw_shape(&mut out, set, index, options);
    }
    for (index, set) in layout.sets.iter().enumerate() {
        draw_label(&mut out, &mut text, set, index, &layout.sets, options);
    }
    out.push_str("</g>\n");

    svg::close_document(&mut out);
    Ok(out)
}

/// The id of a set in the SVG (`n0`, `n1`, …).
fn node_id(index: usize) -> String {
    format!("n{index}")
}

fn default_fill(depth: usize) -> &'static str {
    if depth == 0 {
        ROOT_FILL
    } else {
        NESTED_FILLS[(depth - 1) % NESTED_FILLS.len()]
    }
}

fn draw_shape(out: &mut String, set: &SetLayout, index: usize, options: &RenderOptions) {
    let id = node_id(index);
    let parent = set.parent.map(node_id).unwrap_or_default();
    let kind = if set.region { " euler-region" } else { "" };
    let region = if set.region {
        " data-region=\"true\""
    } else {
        ""
    };
    out.push_str(&format!(
        "<g class=\"euler-set euler-depth-{}{kind}\" data-id=\"{id}\" data-parent=\"{parent}\" \
         data-depth=\"{}\" data-size=\"{}\" data-x=\"{}\" data-y=\"{}\" data-r=\"{}\"{}{region}>\n",
        set.depth,
        set.depth,
        svg::fmt(set.size as f32),
        set.cx,
        set.cy,
        set.radius,
        shape_data(set),
    ));

    // An overlap body labels the shared area. It does not introduce another
    // closed curve or another set boundary.
    if !set.region {
        let fill = paint(set.attr("color"), default_fill(set.depth));
        let stroke = paint(set.attr("linecolor"), CIRCLE_LINE);
        let opacity = fill_opacity(set);
        let mut extra = format!(" fill-opacity=\"{}\"", svg::fmt(opacity as f32));
        extra.push_str(&svg::dash_style(set.attr("style")));

        let href = link_of(set, options);
        if let Some(href) = href {
            out.push_str(&format!(
                "<a href=\"{}\"{}>\n",
                svg::escape_xml(href),
                link_target(set)
            ));
        }
        draw_outline(out, set, fill, stroke, &extra);
        if href.is_some() {
            out.push_str("</a>\n");
        }
    }

    out.push_str(&format!(
        "<title>{}</title>\n",
        svg::escape_xml(&title(set))
    ));
    out.push_str("</g>\n");
}

/// The shape and its size for a set that is not a circle; nothing for a
/// circle, whose `data-r` says it all.
fn shape_data(set: &SetLayout) -> String {
    if set.shape == Shape::Circle || set.region {
        return String::new();
    }
    let angle = if set.angle != 0 {
        format!(" data-angle=\"{}\"", set.angle)
    } else {
        String::new()
    };
    format!(
        " data-shape=\"{}\" data-w=\"{}\" data-h=\"{}\"{angle}",
        set.shape.name(),
        set.half_width,
        set.half_height
    )
}

fn draw_outline(out: &mut String, set: &SetLayout, fill: &str, stroke: &str, extra: &str) {
    match set.shape {
        Shape::Circle => svg::circle(out, set.cx, set.cy, set.radius, fill, stroke, extra),
        Shape::Rect => {
            let box_ = PixelBox {
                x1: set.cx - set.half_width,
                y1: set.cy - set.half_height,
                x2: set.cx + set.half_width,
                y2: set.cy + set.half_height,
            };
            svg::rounded_rect(out, &box_, set.corner(), fill, stroke, extra);
        }
        Shape::Ellipse => {
            let rotate = if set.angle != 0 {
                format!(" transform=\"rotate({} {} {})\"", set.angle, set.cx, set.cy)
            } else {
                String::new()
            };
            out.push_str(&format!(
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"{rotate} fill=\"{fill}\" \
                 stroke=\"{stroke}\"{extra}/>\n",
                set.cx, set.cy, set.half_width, set.half_height
            ));
        }
        Shape::Curve => {
            let mut data = String::new();
            for (at, point) in set.path.iter().enumerate() {
                let command = if at == 0 { 'M' } else { 'L' };
                data.push_str(&format!("{command}{} {} ", point[0], point[1]));
            }
            data.push('Z');
            out.push_str(&format!(
                "<path d=\"{data}\" fill=\"{fill}\" stroke=\"{stroke}\" \
                 stroke-linejoin=\"round\"{extra}/>\n"
            ));
        }
    }
}

fn draw_label(
    out: &mut String,
    text: &mut TextMeasurer,
    set: &SetLayout,
    index: usize,
    sets: &[SetLayout],
    options: &RenderOptions,
) {
    let line_height = text.line_height();
    let half_w = set.half_width as f32;
    let half_h = set.half_height as f32;
    let (anchor_x, anchor_y, max_width) = if set.has_children {
        // A parent's label sits at the top, in the gap the layout leaves
        // free; children keep the middle of the shape.
        match set.shape {
            Shape::Circle => {
                let (top, width) = parent_label_band(text, set, index, sets, line_height);
                (set.cx as f32, top + line_height / 2.0, width)
            }
            Shape::Rect | Shape::Ellipse | Shape::Curve => {
                let top = line_height / 2.0 + 8.0;
                let width = if set.shape == Shape::Rect {
                    (half_w - top.min(half_w)) * 2.0
                } else {
                    let dy = ((half_h - top) / half_h.max(1.0)).clamp(0.0, 1.0);
                    half_w * 2.0 * (1.0 - dy * dy).sqrt() * 0.9
                };
                (set.cx as f32, set.cy as f32 - half_h + top, width.max(1.0))
            }
        }
    } else {
        // A shared region's label may use the whole width of the shared
        // area at its line; an ordinary leaf keeps a margin to its outline.
        let (x, y) = set.label_at.unwrap_or((set.cx, set.cy));
        let (x, width) = if let Some(probe) = label_probe(set, index) {
            region_span(&probe, sets, line_height)
        } else {
            let width = match set.shape {
                Shape::Circle => set.radius as f32 * 1.4,
                Shape::Rect => (half_w - 6.0).max(1.0) * 2.0,
                Shape::Ellipse | Shape::Curve => half_w * 1.4,
            };
            (x as f32, width)
        };
        (x, y as f32, width.max(1.0))
    };

    let bold = is_bold(set);
    let wrapped = if set.has_children {
        None
    } else {
        wrap_label(text, set, index, sets, max_width, bold)
    };
    let (anchor_x, anchor_y, max_width, rows, label) = match wrapped {
        Some((x, y, width, label)) => (x, y, width, 2.0, label),
        None => {
            let Some(label) = fit(text, &set.label, max_width, bold) else {
                return;
            };
            (anchor_x, anchor_y, max_width, 1.0, label)
        }
    };
    let half_height = (rows * line_height / 2.0).ceil() as i32;
    let half_width = (max_width / 2.0).ceil() as i32;
    let box_ = PixelBox {
        x1: anchor_x as i32 - half_width,
        y1: anchor_y as i32 - half_height,
        x2: anchor_x as i32 + half_width,
        y2: anchor_y as i32 + half_height,
    };

    let color = paint(set.attr("textcolor"), TEXT_COLOR);
    let href = link_of(set, options);
    let style = TextStyle {
        color,
        text_as_paths: options.text_as_paths,
        align: TextAlign::Center,
        underline: href.is_some(),
        bold,
    };
    out.push_str(&format!(
        "<g class=\"euler-label euler-depth-{}-label\" data-for=\"{}\">\n",
        set.depth,
        node_id(index)
    ));
    if let Some(href) = href {
        out.push_str(&format!(
            "<a href=\"{}\"{}>\n",
            svg::escape_xml(href),
            link_target(set)
        ));
    }
    svg::draw_text(out, text, &box_, &label, &style);
    if href.is_some() {
        out.push_str("</a>\n");
    }
    out.push_str("</g>\n");
}

/// The set that stands for the area a leaf label names: the region itself,
/// or for a set in a group of overlaps the part only it covers. `None` for
/// a label that is simply centered in its shape.
fn label_probe(set: &SetLayout, index: usize) -> Option<SetLayout> {
    if set.region {
        return Some(set.clone());
    }
    let (x, y) = set.label_at?;
    let mut own = set.clone();
    own.region = true;
    own.cx = x;
    own.cy = y;
    own.radius = set.label_room;
    own.members = vec![index];
    Some(own)
}

/// A label that does not fit on one line of a narrow region, broken onto
/// two lines: its center (x and y), the width both lines may use, and the text with
/// a line break. Only the regions of rotated shapes wrap, as their widths
/// are found by walking along the lines; elsewhere a long label is
/// shortened as before.
///
/// A break at a space is preferred, then one after a hyphen, then one
/// between a lower-case and an upper-case letter, and last one anywhere
/// in a word, which adds a hyphen. Within the best kind that fits, the
/// break that makes the longer line shortest wins.
fn wrap_label(
    text: &mut TextMeasurer,
    set: &SetLayout,
    index: usize,
    sets: &[SetLayout],
    one_line: f32,
    bold: bool,
) -> Option<(f32, f32, f32, String)> {
    let extra = bold_extra(bold);
    if text.measure(&set.label, None).width + extra <= one_line {
        return None;
    }
    let probe = label_probe(set, index)?;
    let owner = *probe.members.first()?;
    let scope = sets[owner].parent;
    let in_scope = |set: &SetLayout| !set.region && set.parent == scope;
    if !sets.iter().any(|set| in_scope(set) && irregular(set)) {
        return None;
    }
    // Two lines need a taller band than the point the layout chose for
    // one, so look around it for the widest place that holds both.
    let line_height = text.line_height();
    let reach = (2.0 * line_height).ceil() as i32;
    let target = scope_mask(sets, in_scope, probe.cx as f32, probe.cy as f32);
    let mut span: Option<(f32, f32, i32)> = None;
    for dy in (-reach..=reach).step_by(2) {
        for dx in (-reach..=reach).step_by(4) {
            let mut moved = probe.clone();
            moved.cx += dx;
            moved.cy += dy;
            if scope_mask(sets, in_scope, moved.cx as f32, moved.cy as f32) != target {
                continue;
            }
            let y = moved.cy as f32;
            let lines = [y - WRAP_BAND * line_height, y + WRAP_BAND * line_height];
            if let Some((x, width)) = walked_span(&moved, sets, &lines, in_scope)
                && span.is_none_or(|(_, best, _)| width > best)
            {
                span = Some((x, width, moved.cy));
            }
        }
    }
    let (x, width, y) = span?;

    let chars: Vec<char> = set.label.chars().collect();
    let mut best: Option<(u8, f32, String)> = None;
    for at in 1..chars.len() {
        let (before, after) = (&chars[..at], &chars[at..]);
        let (kind, first, second): (u8, String, String) = if after[0] == ' ' {
            (0, before.iter().collect(), after[1..].iter().collect())
        } else if before[at - 1] == ' ' {
            continue;
        } else if before[at - 1] == '-' {
            (1, before.iter().collect(), after.iter().collect())
        } else if before[at - 1].is_lowercase() && after[0].is_uppercase() {
            let mut first: String = before.iter().collect();
            first.push('-');
            (2, first, after.iter().collect())
        } else {
            let mut first: String = before.iter().collect();
            first.push('-');
            (3, first, after.iter().collect())
        };
        let (first, second) = (first.trim().to_string(), second.trim().to_string());
        if first.is_empty() || second.is_empty() {
            continue;
        }
        // A word is only broken when both parts keep a few letters.
        if kind >= 2 && (at < MIN_PART || chars.len() - at < MIN_PART) {
            continue;
        }
        let longest = text
            .measure(&first, None)
            .width
            .max(text.measure(&second, None).width)
            + extra;
        if longest > width {
            continue;
        }
        let better = best.as_ref().is_none_or(|(best_kind, best_width, _)| {
            kind < *best_kind || kind == *best_kind && longest < *best_width
        });
        if better {
            best = Some((kind, longest, format!("{first}\n{second}")));
        }
    }
    best.map(|(_, _, label)| (x, y as f32, width, label))
}

/// The center and width a region label can use: the part of its text line
/// that is inside every set sharing the region and outside the other sets
/// of the scope.
fn region_span(region: &SetLayout, sets: &[SetLayout], line_height: f32) -> (f32, f32) {
    let fallback = (region.cx as f32, region.radius as f32 * 2.0);
    let Some(&owner) = region.members.first() else {
        return fallback;
    };
    let scope = sets[owner].parent;
    let (x, y) = (region.cx as f32, region.cy as f32);
    let lines = [y - line_height / 2.0, y + line_height / 2.0];
    let in_scope = |set: &SetLayout| !set.region && set.parent == scope;
    if sets.iter().any(|set| in_scope(set) && irregular(set)) {
        return walked_span(region, sets, &lines, in_scope).unwrap_or(fallback);
    }
    // The half-width of a shape at both edges of the text line, if it
    // covers both.
    let half = |set: &SetLayout| {
        let r = set.radius as f32;
        let (w, h) = (set.half_width as f32, set.half_height as f32);
        lines
            .iter()
            .map(|line| {
                let dy = line - set.cy as f32;
                match set.shape {
                    Shape::Circle => (r * r - dy * dy).max(0.0).sqrt(),
                    // The corners are ignored: the label keeps an inset.
                    Shape::Rect if dy.abs() <= h => w,
                    Shape::Rect => 0.0,
                    Shape::Ellipse => w * (1.0 - (dy / h.max(1.0)).powi(2)).max(0.0).sqrt(),
                    // Only reached outside the scopes that are walked.
                    Shape::Curve => 0.0,
                }
            })
            .fold(f32::INFINITY, f32::min)
    };
    let (mut left, mut right) = (f32::NEG_INFINITY, f32::INFINITY);
    for (index, set) in sets.iter().enumerate() {
        if set.region || set.parent != scope {
            continue;
        }
        let w = half(set);
        let (from, to) = (set.cx as f32 - w, set.cx as f32 + w);
        if region.members.contains(&index) {
            left = left.max(from);
            right = right.min(to);
        } else if w > 0.0 && from >= x {
            // Another set crosses the line: the label stops before it.
            right = right.min(from);
        } else if w > 0.0 && to <= x {
            left = left.max(to);
        }
    }
    let width = right - left - 2.0 * LABEL_INSET;
    if width.is_finite() && width > fallback.1 {
        ((left + right) / 2.0, width)
    } else {
        fallback
    }
}

/// The span of a label line in a scope with rotated shapes: walk left and
/// right from the label point while both edges of the line stay in the
/// same region.
fn walked_span(
    region: &SetLayout,
    sets: &[SetLayout],
    lines: &[f32; 2],
    in_scope: impl Fn(&SetLayout) -> bool,
) -> Option<(f32, f32)> {
    let mask = |x: f32, y: f32| scope_mask(sets, &in_scope, x, y);
    let x = region.cx as f32;
    let target = mask(x, region.cy as f32);
    let same = |x: f32| lines.iter().all(|&y| mask(x, y) == target);
    if !same(x) {
        return None;
    }
    let walk = |sign: f32| {
        let mut offset = 0.0;
        while offset < 2_000.0 && same(x + sign * (offset + 1.0)) {
            offset += 1.0;
        }
        offset
    };
    let (left, right) = (x - walk(-1.0), x + walk(1.0));
    let width = right - left - 2.0 * WALK_INSET;
    (width > 1.0).then_some(((left + right) / 2.0, width))
}

/// The fewest letters on each side of a break inside a word.
const MIN_PART: usize = 3;

/// How far above and below its center a two-line label must stay in its
/// region, in line heights. Less than one, since a line height includes
/// the space between lines and the letters do not fill it.
const WRAP_BAND: f32 = 0.6;

/// Which sets of the scope hold the point, one bit each.
fn scope_mask(sets: &[SetLayout], in_scope: impl Fn(&SetLayout) -> bool, x: f32, y: f32) -> u64 {
    sets.iter()
        .enumerate()
        .filter(|(_, set)| in_scope(set) && inside(set, x as f64, y as f64))
        .fold(0u64, |mask, (bit, _)| mask | 1 << (bit % 64))
}

/// Space kept to the outlines of a label walked along its line; small, as
/// the regions of rotated ellipses are narrow.
const WALK_INSET: f32 = 2.0;

/// Space between a parent's outline and its label.
const LABEL_INSET: f32 = 6.0;

/// The width of the circle `set` across a text line from `top` to
/// `top + height`: the shorter of the two chords at the line's edges.
fn chord_width(set: &SetLayout, top: f32, height: f32) -> f32 {
    let r = set.radius as f32 - LABEL_INSET;
    let cy = set.cy as f32;
    let far = (top - cy).abs().max((top + height - cy).abs());
    if far >= r {
        0.0
    } else {
        2.0 * (r * r - far * far).sqrt()
    }
}

/// Where a parent's label goes: the top of its text line and the width
/// available there.
///
/// Near the top of a circle the chord is short, so a label written there
/// is cut. The label moves down in small steps until it fits, but never
/// below the top of the highest child, so it does not cover a nested set.
/// When it does not fit anywhere, the widest position is used and the
/// label is shortened.
fn parent_label_band(
    text: &mut TextMeasurer,
    set: &SetLayout,
    index: usize,
    sets: &[SetLayout],
    line_height: f32,
) -> (f32, f32) {
    let first = set.cy as f32 - set.radius as f32 + LABEL_INSET;
    let child_top = sets
        .iter()
        .filter(|child| child.parent == Some(index))
        .map(|child| (child.cy - child.radius) as f32)
        .fold(f32::INFINITY, f32::min);
    // Never go past the center: the chord only shrinks again below it.
    let last = (child_top - LABEL_INSET - line_height)
        .min(set.cy as f32 - line_height / 2.0)
        .max(first);
    let wanted = text.measure(&set.label, None).width + bold_extra(is_bold(set));
    let mut top = first;
    loop {
        let width = chord_width(set, top, line_height);
        if width >= wanted || top >= last {
            return (top, width.max(1.0));
        }
        top = (top + 2.0).min(last);
    }
}

fn title(set: &SetLayout) -> String {
    if set.region {
        return set.label.clone();
    }
    let size = svg::fmt(set.size as f32);
    if set.label.is_empty() {
        format!("{size}%")
    } else {
        format!("{} ({size}%)", set.label)
    }
}

/// The extra width of a bold label: the outline drawn around its glyphs.
fn bold_extra(bold: bool) -> f32 {
    if bold {
        svg::BOLD_STROKE.parse::<f32>().unwrap_or(0.0)
    } else {
        0.0
    }
}

/// Truncate `value` with three ASCII dots so it fits `max_width`.
///
/// A bold label is drawn with an outline around the regular glyphs, which
/// makes it wider by the outline width; that is measured too.
fn fit(text: &mut TextMeasurer, value: &str, max_width: f32, bold: bool) -> Option<String> {
    if max_width < 1.0 || value.is_empty() {
        return None;
    }
    let extra = bold_extra(bold);
    let mut width = |value: &str| text.measure(value, None).width + extra;
    if width(value) <= max_width {
        return Some(value.to_string());
    }
    let dots = "...";
    if width(dots) > max_width {
        return None;
    }
    let chars: Vec<char> = value.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let middle = (low + high).div_ceil(2);
        let mut candidate: String = chars[..middle].iter().collect();
        candidate.push_str(dots);
        if width(&candidate) <= max_width {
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

/// The `fillopacity` attribute (or its alias `opacity`), clamped to 0..1.
fn fill_opacity(set: &SetLayout) -> f64 {
    set.attr("fillopacity")
        .or_else(|| set.attr("opacity"))
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(if set.depth == 0 {
            ROOT_OPACITY
        } else {
            NESTED_OPACITY
        })
}

/// Whether a set's label is drawn bold: a bare `bold`, or `bold = true`.
fn is_bold(set: &SetLayout) -> bool {
    set.attrs
        .iter()
        .rev()
        .find(|attr| attr.key == "bold")
        .is_some_and(|attr| crate::core::flag(attr.value.as_deref()))
}

fn link_of<'a>(set: &'a SetLayout, options: &RenderOptions) -> Option<&'a str> {
    set.attr("href")
        .filter(|href| !href.is_empty() && !options.no_external)
}

/// The `target` of an external link, as in HTML.
fn link_target(set: &SetLayout) -> String {
    match set.attr("target") {
        Some(target) if !target.is_empty() => {
            let rel = if target.eq_ignore_ascii_case("_self") {
                ""
            } else {
                " rel=\"noopener noreferrer\""
            };
            format!(" target=\"{}\"{rel}", svg::escape_xml(target))
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::model;
    use super::super::parser::parse;
    use super::*;

    fn svg_of(source: &str) -> String {
        let ast = parse(source).unwrap();
        let document = model::build(&ast).unwrap();
        render(&document.diagrams[0], &RenderOptions::default()).unwrap()
    }

    fn fitted(source: &str, width: f32) -> Option<String> {
        let mut text = TextMeasurer::default_size();
        fit(&mut text, source, width, false)
    }

    #[test]
    fn the_roots_are_yellow_and_the_nested_sets_cycle_the_palette() {
        let svg = svg_of("euler { Root { Child { Grand { A; B; } } } }");
        assert!(svg.contains(ROOT_FILL), "{svg}");
        for fill in &NESTED_FILLS[..3] {
            assert!(svg.contains(fill), "{fill} missing from {svg}");
        }
        assert!(svg.contains("fill-opacity=\"0.45\""), "{svg}");
    }

    #[test]
    fn every_set_has_a_label_and_the_size_is_in_the_title() {
        let svg = svg_of("euler { Animals: 100% { Mammals: 80%; Birds: 50%; } }");
        for label in ["Animals", "Mammals", "Birds"] {
            assert!(svg.contains(&format!(">{label}</text>")), "{label}: {svg}");
        }
        assert!(svg.contains("<title>Mammals (80%)</title>"), "{svg}");
    }

    #[test]
    fn colors_labels_links_and_targets_are_applied() {
        let svg = svg_of(
            "euler { A: 80% [label = Alpha, color = \"#cfe8ff\", textcolor = red, \
             linecolor = blue, fillopacity = 0.3, href = \"https://example.com\", \
             target = _blank, bold]; }",
        );
        assert!(svg.contains("fill=\"#cfe8ff\""), "{svg}");
        assert!(svg.contains("fill=\"red\""), "{svg}");
        assert!(svg.contains("stroke=\"blue\""), "{svg}");
        assert!(svg.contains("fill-opacity=\"0.3\""), "{svg}");
        assert!(svg.contains(">Alpha</text>"), "{svg}");
        assert!(
            svg.contains(
                "<a href=\"https://example.com\" target=\"_blank\" rel=\"noopener noreferrer\">"
            ),
            "{svg}"
        );
        assert!(svg.contains("stroke-width=\"0.6\""), "{svg}");
    }

    #[test]
    fn no_external_drops_the_link() {
        let ast = parse("euler { A [href = \"https://example.com\"]; }").unwrap();
        let document = model::build(&ast).unwrap();
        let options = RenderOptions {
            no_external: true,
            ..RenderOptions::default()
        };
        assert!(
            !render(&document.diagrams[0], &options)
                .unwrap()
                .contains("<a ")
        );
    }

    #[test]
    fn a_long_label_is_truncated_with_three_dots() {
        assert_eq!(fitted("abcdefghij", 1_000.0).as_deref(), Some("abcdefghij"));
        let short = fitted("a very long label", 35.0).unwrap();
        assert!(short.ends_with("..."), "{short:?}");
        assert!(!short.contains('…'), "{short:?}");
    }

    #[test]
    fn a_parent_label_stays_inside_its_circle() {
        let source = "euler { \"Vertebrate animals\" { A: 40%; B: 40%; } }";
        let ast = parse(source).unwrap();
        let document = model::build(&ast).unwrap();
        let layout = super::super::layout::layout(&document.diagrams[0]);
        let mut text = TextMeasurer::default_size();
        let line_height = text.line_height();
        let parent = &layout.sets[0];
        let (top, width) = parent_label_band(&mut text, parent, 0, &layout.sets, line_height);
        let child_top = layout.sets[1..]
            .iter()
            .map(|child| (child.cy - child.radius) as f32)
            .fold(f32::INFINITY, f32::min);
        assert!(top + line_height <= child_top, "{top} {child_top}");
        assert!(width <= chord_width(parent, top, line_height) + 0.01);
        assert!(
            text.measure("Vertebrate animals", None).width <= width,
            "{width}"
        );
    }

    #[test]
    fn a_bold_label_is_measured_with_its_outline() {
        let mut text = TextMeasurer::default_size();
        let width = text.measure("Bold label", None).width;
        assert_eq!(
            fit(&mut text, "Bold label", width, false).as_deref(),
            Some("Bold label")
        );
        let bold = fit(&mut text, "Bold label", width, true).unwrap();
        assert!(bold.ends_with("..."), "{bold:?}");
    }

    #[test]
    fn rect_and_ellipse_sets_are_drawn_with_their_shape() {
        let svg =
            svg_of("euler { A [shape = rect] { B [shape = ellipse]; C; } D [shape = ellipse]; }");
        assert_eq!(
            svg.matches("<rect").count() - svg_of("euler { A; }").matches("<rect").count(),
            1,
            "{svg}"
        );
        assert_eq!(svg.matches("<ellipse").count(), 2, "{svg}");
        assert_eq!(svg.matches("<circle").count(), 1, "{svg}");
        assert!(svg.contains("data-shape=\"rect\""), "{svg}");
        assert!(svg.contains("rx=\"12\""), "{svg}");
        for label in ["A", "B", "C", "D"] {
            assert!(svg.contains(&format!(">{label}</text>")), "{label}: {svg}");
        }
    }

    #[test]
    fn four_overlapping_sets_are_drawn_as_rotated_ellipses() {
        let svg = svg_of(
            "euler { A; B; C; D; \
             overlap A, B {x;} overlap A, C {x;} overlap A, D {x;} overlap B, C {x;} \
             overlap B, D {x;} overlap C, D {x;} overlap A, B, C {x;} overlap A, B, D {x;} \
             overlap A, C, D {x;} overlap B, C, D {x;} overlap A, B, C, D { All; } }",
        );
        assert_eq!(svg.matches("<ellipse").count(), 4, "{svg}");
        assert_eq!(svg.matches("transform=\"rotate(").count(), 4, "{svg}");
        assert_eq!(svg.matches("data-angle=").count(), 4, "{svg}");
        assert!(!svg.contains("<circle"), "{svg}");
    }

    #[test]
    fn a_long_label_in_a_narrow_ellipse_region_wraps_onto_two_lines() {
        let svg = svg_of(
            "euler { A; B; C; D; \
             overlap A, B {x;} overlap A, C {x;} overlap A, D {x;} overlap B, C {x;} \
             overlap B, D {x;} overlap C, D {x;} overlap A, B, C {x;} overlap A, B, D {x;} \
             overlap A, C, D { Dashboards; } overlap B, C, D { MicroPython; } \
             overlap A, B, C, D { All; } }",
        );
        // The region of A, C and D is narrow; the one of B, C and D is not.
        assert!(svg.contains(">Dash-<"), "{svg}");
        assert!(svg.contains(">boards<"), "{svg}");
        assert!(svg.contains(">MicroPython<"), "{svg}");
        assert!(!svg.contains("..."), "{svg}");
    }

    #[test]
    fn an_overlap_region_is_a_label_not_another_circle() {
        let svg = svg_of("euler { A: 70%; B: 70%; overlap A, B { Both; } }");
        assert_eq!(svg.matches("<circle").count(), 2, "{svg}");
        assert!(svg.contains("euler-region"), "{svg}");
        assert!(svg.contains("data-region=\"true\""), "{svg}");
        assert!(svg.contains(">Both</text>"), "{svg}");
    }

    #[test]
    fn sets_carry_the_geometry_for_a_runtime() {
        let svg = svg_of("euler { Parent { Child: 80%; } }");
        assert!(
            svg.contains("class=\"euler-set euler-depth-0\" data-id=\"n0\""),
            "{svg}"
        );
        assert!(svg.contains("data-parent=\"n0\""), "{svg}");
        assert!(svg.contains("data-size=\"80\""), "{svg}");
        assert!(svg.contains("data-r=\""), "{svg}");
    }
}
