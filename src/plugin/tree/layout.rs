//! Layout: the tree -> pixel geometry.
//!
//! A tidy-tree layout in two passes. The first pass measures every node and
//! the *breadth* (the extent across the tree) of every subtree; the second
//! one places the leaves side by side, centers every parent over its
//! children and aligns the nodes of a level. In the default (portrait)
//! orientation a level is a row and the root is on top; in landscape the
//! axes are swapped and the root is on the left.
//!
//! Text is measured with the shared text measurer, so the tree diagram uses
//! the same font handling as every other diagram type.

use std::collections::BTreeSet;

use crate::core::geom::PixelBox;
use crate::text::TextMeasurer;

use super::ast::{Attr, Node, Tree, attr_value};

/// Space around the drawing.
pub const MARGIN: i32 = 24;
/// Horizontal padding inside a node.
pub const PADDING_X: i32 = 14;
/// Vertical padding inside a node.
pub const PADDING_Y: i32 = 8;
/// Minimum width of a node.
pub const MIN_WIDTH: i32 = 80;
/// Minimum height of a node.
pub const MIN_HEIGHT: i32 = 34;
/// The widest a node may get; longer labels wrap.
pub const MAX_WIDTH: i32 = 220;
/// Space between two siblings.
pub const SIBLING_GAP: i32 = 20;
/// Space between two levels (before edge labels make it larger).
pub const LEVEL_GAP: i32 = 48;
/// Padding around an edge label.
pub const LABEL_PADDING: i32 = 4;

/// The direction the tree grows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// The root is on top, the children are below it.
    Portrait,
    /// The root is on the left, the children are to its right.
    Landscape,
}

impl Orientation {
    /// The orientation named by the `orientation` attribute of a tree.
    pub fn of(tree: &Tree) -> Orientation {
        match attr_value(&tree.attrs, "orientation") {
            Some(value) if value.eq_ignore_ascii_case("landscape") => Orientation::Landscape,
            _ => Orientation::Portrait,
        }
    }
}

/// Radius of the circle that collapses or expands a branch.
pub const TOGGLE_RADIUS: i32 = 7;

/// The complete geometry of a tree diagram.
#[derive(Debug, Clone)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The nodes; index 0 is the root. Parents come before their children.
    pub nodes: Vec<NodeLayout>,
    /// The trunk of every parent: the stem and the bus its children hang from.
    pub trunks: Vec<TrunkLayout>,
    /// The drops from the bus into the children, one per non-root node.
    pub edges: Vec<EdgeLayout>,
    /// The `A -> B` arrows drawn on top of the tree, in source order.
    pub links: Vec<LinkLayout>,
}

/// An `A -> B` link with its ends found.
#[derive(Debug, Clone)]
pub struct ResolvedLink {
    /// Index of the node the link starts at.
    pub from: usize,
    /// Index of the node the link points to.
    pub to: usize,
    pub attrs: Vec<Attr>,
}

impl ResolvedLink {
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }

    /// The sides, bend and arrowhead of the link.
    pub fn shape(&self) -> LinkShape {
        LinkShape {
            from_side: self.attr("from").and_then(Side::parse),
            to_side: self.attr("to").and_then(Side::parse),
            angled: flag(&self.attrs, "angled"),
            bend: Bend::parse(&self.attrs).unwrap_or(None),
            arrow: self.has_arrow(),
        }
    }

    /// Whether the link is drawn under the nodes (`layer = under`) rather
    /// than over them.
    pub fn under(&self) -> bool {
        self.attr("layer")
            .is_some_and(|value| value.eq_ignore_ascii_case("under"))
    }

    /// Whether the link ends in an arrowhead; it does unless `arrow = no`.
    pub fn has_arrow(&self) -> bool {
        !self.attrs.iter().any(|attr| attr.key == "arrow") || flag(&self.attrs, "arrow")
    }
}

/// A placed link.
#[derive(Debug, Clone)]
pub struct LinkLayout {
    pub link: ResolvedLink,
    /// The line, its control point and its arrowhead (empty when both ends
    /// are folded into the same node).
    pub path: LinkPath,
    /// Whether an end is folded away, so the link is drawn to the nearest
    /// shown ancestor instead and drawn fainter.
    pub faded: bool,
    /// The `label` of the link and its box, centered on the line.
    pub label: Option<(String, PixelBox)>,
}

/// A placed node.
#[derive(Debug, Clone)]
pub struct NodeLayout {
    pub label: String,
    pub attrs: Vec<Attr>,
    /// The box of the node. A hidden node keeps its size and sits on the box
    /// of its parent, so it has somewhere to expand from.
    pub box_: PixelBox,
    /// The distance from the root.
    pub depth: usize,
    /// Index of the parent (`None` for the root).
    pub parent: Option<usize>,
    /// Whether the node is drawn (it is not when an ancestor is collapsed).
    pub visible: bool,
    /// Whether the children of the node are hidden.
    pub collapsed: bool,
    /// Whether the node has children at all.
    pub has_children: bool,
    /// The center of the collapse/expand circle (nodes with children only):
    /// the middle of the bottom edge, or of the right edge in landscape.
    pub toggle: Option<(i32, i32)>,
}

impl NodeLayout {
    pub fn attr(&self, key: &str) -> Option<&str> {
        attr_value(&self.attrs, key)
    }
}

/// The part of the connectors that belongs to a parent.
#[derive(Debug, Clone)]
pub struct TrunkLayout {
    /// Index of the parent.
    pub parent: usize,
    /// The stem from the parent to the bus (empty when nothing is shown).
    pub stem: Vec<(i32, i32)>,
    /// Whether the stem is dashed: every child hangs from it with an
    /// `edgestyle = dashed`, so no solid connector shares it.
    pub stem_dashed: bool,
    /// Whether any child hangs from the bus with a dashed connector (then the
    /// trunk has a dashed bus path, even while it is folded away).
    pub has_dashed: bool,
    /// The solid stretches of the bus across the children (empty when it is
    /// not needed).
    pub bus: Vec<Vec<(i32, i32)>>,
    /// The dashed stretches of the bus. A stretch is dashed only where every
    /// child that uses it has `edgestyle = dashed`; where a solid connector
    /// merges in, the solid line wins.
    pub bus_dashed: Vec<Vec<(i32, i32)>>,
}

/// A connector from a parent to a child.
#[derive(Debug, Clone)]
pub struct EdgeLayout {
    /// Index of the child it leads to.
    pub child: usize,
    /// The drop from the bus (empty when the child is hidden).
    pub polyline: Vec<(i32, i32)>,
    /// Whether the drop is dashed (`edgestyle = dashed`).
    pub dashed: bool,
    /// The label of the connector and the box it is drawn in.
    pub label: Option<(String, PixelBox)>,
}

/// A node while the layout is computed.
struct Flat {
    label: String,
    attrs: Vec<Attr>,
    children: Vec<usize>,
    parent: Option<usize>,
    depth: usize,
    width: i32,
    height: i32,
    /// The size of the connector label of this node, if it has one.
    edge_label: Option<(String, i32, i32)>,
    collapsed: bool,
    visible: bool,
}

/// The nodes of a tree in layout order (root first, then breadth first):
/// their attributes, name and source line (`None` for the root).
fn flattened(tree: &Tree) -> Vec<(&[Attr], &str, Option<usize>)> {
    let root_name = tree.root.name.as_deref().unwrap_or("root");
    let mut out = vec![(tree.root.attrs.as_slice(), root_name, None)];
    let mut queue: Vec<&[Node]> = vec![&tree.children];
    let mut index = 0;
    while index < queue.len() {
        for node in queue[index] {
            out.push((node.attrs.as_slice(), node.name.as_str(), Some(node.line)));
            queue.push(&node.children);
        }
        index += 1;
    }
    out
}

/// Find the nodes the `A -> B` links of a tree point at. Their ends name a
/// node by its `id` attribute; an unknown id, an id two nodes share and a
/// link from a node to itself are errors.
pub fn resolve_links(tree: &Tree) -> Result<Vec<ResolvedLink>, String> {
    if tree.links.is_empty() {
        return Ok(Vec::new());
    }
    let nodes = flattened(tree);
    let place = |line: Option<usize>| match line {
        Some(line) => format!("line {line}"),
        None => "the root".to_string(),
    };
    let mut ids: std::collections::BTreeMap<&str, usize> = Default::default();
    for (index, (attrs, _, line)) in nodes.iter().enumerate() {
        if let Some(id) = attr_value(attrs, "id").filter(|id| !id.is_empty())
            && let Some(&other) = ids.get(id)
        {
            return Err(format!(
                "the id {id:?} is used twice ({} and {})",
                place(nodes[other].2),
                place(*line)
            ));
        } else if let Some(id) = attr_value(attrs, "id").filter(|id| !id.is_empty()) {
            ids.insert(id, index);
        }
    }
    let find = |end: &str, line: usize| -> Result<usize, String> {
        if let Some(&index) = ids.get(end) {
            return Ok(index);
        }
        let hint = if nodes.iter().any(|(_, name, _)| *name == end) {
            format!("; give the node {end:?} an `id` and use that")
        } else {
            String::new()
        };
        Err(format!(
            "line {line}: the link end {end:?} is not the id of a node{hint}"
        ))
    };
    tree.links
        .iter()
        .map(|link| {
            let from = find(&link.from, link.line)?;
            let to = find(&link.to, link.line)?;
            for key in ["from", "to"] {
                if let Some(value) = attr_value(&link.attrs, key)
                    && Side::parse(value).is_none()
                {
                    return Err(format!(
                        "line {}: {key} = {value:?} is not one of top, bottom, left, right",
                        link.line
                    ));
                }
            }
            Bend::parse(&link.attrs).map_err(|e| format!("line {}: {e}", link.line))?;
            if let Some(value) = attr_value(&link.attrs, "layer")
                && !value.eq_ignore_ascii_case("over")
                && !value.eq_ignore_ascii_case("under")
            {
                return Err(format!(
                    "line {}: layer = {value:?} is neither over nor under",
                    link.line
                ));
            }
            if from == to {
                return Err(format!(
                    "line {}: the link from {:?} to itself has nothing to point at",
                    link.line, link.from
                ));
            }
            Ok(ResolvedLink {
                from,
                to,
                attrs: link.attrs.clone(),
            })
        })
        .collect()
}

/// Round half away from zero (`f64::round`; `runtime.js` has the same).
fn round(value: f64) -> i32 {
    value.round() as i32
}

/// The point where a ray from the center of `b` in direction `(dx, dy)`
/// leaves the box.
fn exit(b: &PixelBox, dx: f64, dy: f64) -> (f64, f64) {
    let (cx, cy) = ((b.x1 + b.x2) as f64 / 2.0, (b.y1 + b.y2) as f64 / 2.0);
    let (hw, hh) = ((b.x2 - b.x1) as f64 / 2.0, (b.y2 - b.y1) as f64 / 2.0);
    let tx = if dx == 0.0 {
        f64::INFINITY
    } else {
        hw / dx.abs()
    };
    let ty = if dy == 0.0 {
        f64::INFINITY
    } else {
        hh / dy.abs()
    };
    let t = tx.min(ty);
    (cx + dx * t, cy + dy * t)
}

/// A side of a node box, for `from` / `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    /// Parse a side name (case-insensitive).
    pub fn parse(value: &str) -> Option<Side> {
        match value.to_ascii_lowercase().as_str() {
            "top" => Some(Side::Top),
            "bottom" => Some(Side::Bottom),
            "left" => Some(Side::Left),
            "right" => Some(Side::Right),
            _ => None,
        }
    }

    /// The name used in the SVG and by `runtime.js`.
    pub fn name(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Bottom => "bottom",
            Side::Left => "left",
            Side::Right => "right",
        }
    }

    /// The outward unit normal.
    fn normal(self) -> (i32, i32) {
        match self {
            Side::Top => (0, -1),
            Side::Bottom => (0, 1),
            Side::Left => (-1, 0),
            Side::Right => (1, 0),
        }
    }

    fn vertical(self) -> bool {
        matches!(self, Side::Top | Side::Bottom)
    }

    /// The middle of this side of `b`.
    fn point(self, b: &PixelBox) -> (i32, i32) {
        match self {
            Side::Top => b.top(),
            Side::Bottom => b.bottom(),
            Side::Left => b.left(),
            Side::Right => b.right(),
        }
    }
}

/// The space kept between a link (or its label) and the edge of the canvas.
pub const LINK_MARGIN: i32 = 8;

/// How far a bent link runs straight out of a side before it turns.
pub const LINK_STUB: i32 = 16;

/// The side of `from` that faces `to`: along the axis with the larger
/// distance, vertical on a tie.
fn facing(from: &PixelBox, to: &PixelBox) -> Side {
    let dx = to.x1 + to.x2 - from.x1 - from.x2;
    let dy = to.y1 + to.y2 - from.y1 - from.y2;
    if dx.abs() > dy.abs() {
        if dx > 0 { Side::Right } else { Side::Left }
    } else if dy > 0 {
        Side::Bottom
    } else {
        Side::Top
    }
}

/// The shape of a link: the sides it uses, whether it bends and whether it
/// has an arrowhead.
#[derive(Debug, Clone, Copy, Default)]
pub struct LinkShape {
    pub from_side: Option<Side>,
    pub to_side: Option<Side>,
    /// `angled`: a route of right angles.
    pub angled: bool,
    /// `bend`: a smooth curve instead of a straight line.
    pub bend: Option<Bend>,
    pub arrow: bool,
}

/// How far a curved link bows out of the straight line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bend {
    /// A bare `bend`: a fifth of the distance between the ends.
    Auto,
    /// `bend = N`: N pixels, to the left of the direction of travel for a
    /// positive N (seen on screen), to the right for a negative one.
    By(i32),
}

impl Bend {
    /// The `bend` value: `None` for a straight line, an error message for a
    /// value that is neither a flag nor a whole number.
    pub fn parse(attrs: &[Attr]) -> Result<Option<Bend>, String> {
        let Some(attr) = attrs.iter().rev().find(|attr| attr.key == "bend") else {
            return Ok(None);
        };
        let Some(value) = attr.value.as_deref() else {
            return Ok(Some(Bend::Auto));
        };
        if let Ok(px) = value.parse::<i32>() {
            return Ok((px != 0).then_some(Bend::By(px)));
        }
        match value.to_ascii_lowercase().as_str() {
            "yes" | "true" | "on" => Ok(Some(Bend::Auto)),
            "no" | "false" | "off" => Ok(None),
            _ => Err(format!(
                "bend = {value:?} is neither a whole number of pixels nor yes/no"
            )),
        }
    }

    /// The value written to `data-bend` for `runtime.js`.
    pub fn data(self) -> String {
        match self {
            Bend::Auto => "auto".to_string(),
            Bend::By(px) => px.to_string(),
        }
    }
}

/// The geometry of a placed link.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinkPath {
    /// The points the line runs through (empty when there is nothing to
    /// draw); a curve has only its two ends here.
    pub line: Points,
    /// The control point of a curved link (a quadratic Bézier).
    pub control: Option<(i32, i32)>,
    /// The arrowhead at the end (empty without one).
    pub head: Points,
}

impl LinkPath {
    /// The SVG path data of the line.
    pub fn d(&self) -> String {
        match (self.control, &self.line[..]) {
            (Some((cx, cy)), [(sx, sy), (ex, ey)]) => format!("M{sx},{sy} Q{cx},{cy} {ex},{ey}"),
            _ => crate::core::svg::polyline_path(&self.line),
        }
    }

    /// The point a label is centered on: the middle of the curve, or of the
    /// middle segment of a line (`linkMiddle` in `runtime.js`).
    pub fn middle(&self) -> (i32, i32) {
        match (self.control, &self.line[..]) {
            (Some((cx, cy)), [(sx, sy), (ex, ey)]) => {
                ((sx + 2 * cx + ex) / 4, (sy + 2 * cy + ey) / 4)
            }
            (_, line) if line.len() >= 2 => {
                let k = (line.len() - 2) / 2;
                let ((sx, sy), (ex, ey)) = (line[k], line[k + 1]);
                ((sx + ex) / 2, (sy + ey) / 2)
            }
            _ => (0, 0),
        }
    }
}

/// The line and arrowhead of a link between two boxes (`linkGeometry` in
/// `runtime.js`). A straight link runs from the middle of a named side, or
/// from the border where the line toward the other end leaves the box. A
/// bent link is orthogonal: it leaves and enters at right angles, with a
/// short stub, and takes the fewest turns.
pub fn link_geometry(from: &PixelBox, to: &PixelBox, shape: LinkShape) -> LinkPath {
    let center = |b: &PixelBox| ((b.x1 + b.x2) as f64 / 2.0, (b.y1 + b.y2) as f64 / 2.0);
    let toward = |b: &PixelBox, (px, py): (f64, f64)| {
        let (cx, cy) = center(b);
        let (x, y) = exit(b, px - cx, py - cy);
        (round(x), round(y))
    };
    let fixed = |side: Option<Side>, b: &PixelBox| side.map(|side| side.point(b));
    let as_f = |(x, y): (i32, i32)| (x as f64, y as f64);
    let mut control = None;
    let line = if shape.angled {
        let fs = shape.from_side.unwrap_or_else(|| facing(from, to));
        let ts = shape.to_side.unwrap_or_else(|| facing(to, from));
        orthogonal(fs.point(from), fs, ts.point(to), ts)
    } else if let Some(bend) = shape.bend {
        // The control point sits off the middle of the straight line between
        // the anchors (a named side, or the center), at right angles to it.
        let pf = fixed(shape.from_side, from).map_or_else(|| center(from), as_f);
        let pt = fixed(shape.to_side, to).map_or_else(|| center(to), as_f);
        let (dx, dy) = (pt.0 - pf.0, pt.1 - pf.1);
        let length = (dx * dx + dy * dy).sqrt();
        if length == 0.0 {
            return LinkPath::default();
        }
        let amount = match bend {
            Bend::Auto => length * 0.2,
            Bend::By(px) => px as f64,
        };
        let c = (
            round((pf.0 + pt.0) / 2.0 + dy / length * amount),
            round((pf.1 + pt.1) / 2.0 - dx / length * amount),
        );
        control = Some(c);
        // An end without a side leaves its node toward the control point.
        let start = fixed(shape.from_side, from).unwrap_or_else(|| toward(from, as_f(c)));
        let end = fixed(shape.to_side, to).unwrap_or_else(|| toward(to, as_f(c)));
        vec![start, end]
    } else {
        let (start, end) = match (fixed(shape.from_side, from), fixed(shape.to_side, to)) {
            (Some(s), Some(e)) => (s, e),
            (Some(s), None) => (s, toward(to, as_f(s))),
            (None, Some(e)) => (toward(from, as_f(e)), e),
            (None, None) => {
                if center(from) == center(to) {
                    return LinkPath::default();
                }
                (toward(from, center(to)), toward(to, center(from)))
            }
        };
        vec![start, end]
    };
    let line = simplify(line);
    if line.len() < 2 {
        return LinkPath::default();
    }
    // A curve arrives along the tangent at its end: from the control point.
    let head = match (shape.arrow, control) {
        (false, _) => Vec::new(),
        (true, Some(c)) => slanted_head(&[c, line[1]]),
        (true, None) => slanted_head(&line),
    };
    LinkPath {
        line,
        control,
        head,
    }
}

/// An orthogonal route from `s` (leaving through side `fs`) to `e`
/// (entering through side `ts`).
fn orthogonal(s: (i32, i32), fs: Side, e: (i32, i32), ts: Side) -> Points {
    let (nf, nt) = (fs.normal(), ts.normal());
    let s1 = (s.0 + nf.0 * LINK_STUB, s.1 + nf.1 * LINK_STUB);
    let e1 = (e.0 + nt.0 * LINK_STUB, e.1 + nt.1 * LINK_STUB);
    match (fs.vertical(), ts.vertical()) {
        (true, true) => {
            if fs == ts {
                // Both out of the bottom (or the top): run past the outer one.
                let y = if fs == Side::Bottom {
                    s1.1.max(e1.1)
                } else {
                    s1.1.min(e1.1)
                };
                vec![s, (s.0, y), (e.0, y), e]
            } else if (e1.1 - s1.1) * nf.1 >= 0 {
                let y = (s1.1 + e1.1) / 2;
                vec![s, (s.0, y), (e.0, y), e]
            } else {
                let x = (s.0 + e.0) / 2;
                vec![s, s1, (x, s1.1), (x, e1.1), e1, e]
            }
        }
        (false, false) => {
            if fs == ts {
                let x = if fs == Side::Right {
                    s1.0.max(e1.0)
                } else {
                    s1.0.min(e1.0)
                };
                vec![s, (x, s.1), (x, e.1), e]
            } else if (e1.0 - s1.0) * nf.0 >= 0 {
                let x = (s1.0 + e1.0) / 2;
                vec![s, (x, s.1), (x, e.1), e]
            } else {
                let y = (s.1 + e.1) / 2;
                vec![s, s1, (s1.0, y), (e1.0, y), e1, e]
            }
        }
        (true, false) => {
            if (e.1 - s.1) * nf.1 > 0 && (s.0 - e.0) * nt.0 > 0 {
                vec![s, (s.0, e.1), e]
            } else {
                vec![s, s1, (e1.0, s1.1), e1, e]
            }
        }
        (false, true) => {
            if (e.0 - s.0) * nf.0 > 0 && (s.1 - e.1) * nt.1 > 0 {
                vec![s, (e.0, s.1), e]
            } else {
                vec![s, s1, (s1.0, e1.1), e1, e]
            }
        }
    }
}

/// Drop repeated points and the middle one of three points on a straight
/// run.
fn simplify(points: Points) -> Points {
    let mut out: Points = Vec::with_capacity(points.len());
    for point in points {
        if out.last() == Some(&point) {
            continue;
        }
        if let [.., a, b] = out[..] {
            let cross = (b.0 - a.0) as i64 * (point.1 - b.1) as i64
                - (b.1 - a.1) as i64 * (point.0 - b.0) as i64;
            let forward = (b.0 - a.0) as i64 * (point.0 - b.0) as i64
                + (b.1 - a.1) as i64 * (point.1 - b.1) as i64;
            if cross == 0 && forward > 0 {
                out.pop();
            }
        }
        out.push(point);
    }
    out
}

/// An arrowhead on the last segment of a line, in any direction.
fn slanted_head(line: &[(i32, i32)]) -> Points {
    let [.., start, end] = line else {
        return Vec::new();
    };
    let (lx, ly) = ((end.0 - start.0) as f64, (end.1 - start.1) as f64);
    let length = (lx * lx + ly * ly).sqrt();
    if length < 1.0 {
        return Vec::new();
    }
    let (ux, uy) = (lx / length, ly / length);
    let (bx, by) = (
        end.0 as f64 - ux * HEAD_LENGTH as f64,
        end.1 as f64 - uy * HEAD_LENGTH as f64,
    );
    let (px, py) = (-uy * HEAD_HALF_WIDTH as f64, ux * HEAD_HALF_WIDTH as f64);
    vec![
        *end,
        (round(bx + px), round(by + py)),
        (round(bx - px), round(by - py)),
    ]
}

/// The box of a link label of `w` x `h`, centered on the middle of the
/// link.
pub fn link_label_box(path: &LinkPath, w: i32, h: i32) -> PixelBox {
    let (mx, my) = path.middle();
    let (x1, y1) = (mx - w / 2, my - h / 2);
    PixelBox {
        x1,
        y1,
        x2: x1 + w,
        y2: y1 + h,
    }
}

/// A polyline.
type Points = Vec<(i32, i32)>;

/// The nearest shown node at or above `index`.
fn shown_ancestor(nodes: &[NodeLayout], mut index: usize) -> usize {
    while !nodes[index].visible {
        index = nodes[index].parent.expect("the root is always shown");
    }
    index
}

/// The label a node is drawn with.
fn label_of(node: &Node) -> String {
    node.attr("label").unwrap_or(&node.name).to_string()
}

/// Compute the geometry of a tree in the state its source asks for.
pub fn layout(tree: &Tree, text: &mut TextMeasurer) -> Layout {
    layout_with(tree, text, None)
}

/// Compute the geometry of a tree.
///
/// `folded` is the complete set of nodes (by index) whose children are folded
/// away; `None` keeps the `collapsed` attributes of the source.
pub fn layout_with(
    tree: &Tree,
    text: &mut TextMeasurer,
    folded: Option<&BTreeSet<usize>>,
) -> Layout {
    let orientation = Orientation::of(tree);

    // 1. Flatten the tree (parents before children) and measure the nodes.
    let mut flat: Vec<Flat> = Vec::new();
    let root_label = tree
        .root
        .name
        .clone()
        .or_else(|| tree.id.clone())
        .unwrap_or_else(|| "root".to_string());
    let root_label = attr_value(&tree.root.attrs, "label")
        .map(str::to_string)
        .unwrap_or(root_label);
    flat.push(measured(root_label, tree.root.attrs.clone(), None, 0, text));

    // An explicit stack keeps the order stable without recursion.
    let mut stack: Vec<(usize, &[Node])> = vec![(0, &tree.children)];
    let mut queue_index = 0;
    while queue_index < stack.len() {
        let (parent, nodes) = stack[queue_index];
        queue_index += 1;
        for node in nodes {
            let index = flat.len();
            let depth = flat[parent].depth + 1;
            flat.push(measured(
                label_of(node),
                node.attrs.clone(),
                Some(parent),
                depth,
                text,
            ));
            flat[parent].children.push(index);
            stack.push((index, &node.children));
        }
    }

    if let Some(folded) = folded {
        for (index, node) in flat.iter_mut().enumerate() {
            node.collapsed = folded.contains(&index);
        }
    }

    // Which nodes are drawn, and which children are laid out.
    for index in 1..flat.len() {
        let parent = flat[index].parent.expect("a non-root node has a parent");
        flat[index].visible = flat[parent].visible && !flat[parent].collapsed;
    }
    let shown: Vec<Vec<usize>> = flat
        .iter()
        .map(|node| {
            if node.visible && !node.collapsed {
                node.children.clone()
            } else {
                Vec::new()
            }
        })
        .collect();

    // 2. The breadth of every subtree. Children have larger indexes than their
    //    parents, so walking backwards visits children first.
    let breadth_of = |node: &Flat| match orientation {
        Orientation::Portrait => node.width,
        Orientation::Landscape => node.height,
    };
    let depth_of = |node: &Flat| match orientation {
        Orientation::Portrait => node.height,
        Orientation::Landscape => node.width,
    };

    let mut subtree = vec![0i32; flat.len()];
    for index in (0..flat.len()).rev() {
        if !flat[index].visible {
            continue;
        }
        let total = children_extent(&shown[index], &subtree);
        subtree[index] = breadth_of(&flat[index]).max(total);
    }

    // 3. The position of every node across the tree (the center).
    let mut center = vec![0i32; flat.len()];
    let mut start = vec![0i32; flat.len()];
    start[0] = MARGIN;
    for index in 0..flat.len() {
        if !flat[index].visible {
            continue;
        }
        let total = children_extent(&shown[index], &subtree);
        let mut cursor = start[index] + (subtree[index] - total) / 2;
        for &child in &shown[index] {
            start[child] = cursor;
            cursor += subtree[child] + SIBLING_GAP;
        }
        center[index] = start[index] + subtree[index] / 2;
    }
    // A parent is centered over the span of its first and last child.
    for index in (0..flat.len()).rev() {
        if let (Some(&first), Some(&last)) = (shown[index].first(), shown[index].last()) {
            center[index] = (center[first] + center[last]) / 2;
        }
    }

    // 4. The levels: their thickness and the gaps between them.
    let levels = flat
        .iter()
        .filter(|node| node.visible)
        .map(|node| node.depth)
        .max()
        .unwrap_or(0)
        + 1;
    let mut thickness = vec![0i32; levels];
    let mut gap = vec![LEVEL_GAP; levels];
    for node in flat.iter().filter(|node| node.visible) {
        thickness[node.depth] = thickness[node.depth].max(depth_of(node));
        if let Some((_, label_width, label_height)) = &node.edge_label {
            // The label sits on the last half of the connector into the node.
            let needed = match orientation {
                Orientation::Portrait => *label_height,
                Orientation::Landscape => *label_width,
            };
            let level = node.depth.saturating_sub(1);
            gap[level] = gap[level].max(2 * (needed + 8));
        }
    }
    let mut offset = vec![0i32; levels];
    let mut cursor = MARGIN;
    for level in 0..levels {
        offset[level] = cursor;
        cursor += thickness[level] + gap[level];
    }
    let depth_total = offset[levels - 1] + thickness[levels - 1] + MARGIN;
    let breadth_total = subtree[0] + 2 * MARGIN;

    // 5. Boxes. The nodes of a level start on the same line, so the bus of a
    //    parent touches all of its children. A hidden node sits on its parent.
    let mut nodes: Vec<NodeLayout> = Vec::with_capacity(flat.len());
    for (index, node) in flat.iter().enumerate() {
        let box_ = if node.visible {
            let along = offset[node.depth];
            match orientation {
                Orientation::Portrait => {
                    let x1 = center[index] - node.width / 2;
                    PixelBox {
                        x1,
                        y1: along,
                        x2: x1 + node.width,
                        y2: along + node.height,
                    }
                }
                Orientation::Landscape => {
                    let y1 = center[index] - node.height / 2;
                    PixelBox {
                        x1: along,
                        y1,
                        x2: along + node.width,
                        y2: y1 + node.height,
                    }
                }
            }
        } else {
            let parent = nodes[node.parent.expect("a hidden node has a parent")].box_;
            PixelBox {
                x1: parent.x1,
                y1: parent.y1,
                x2: parent.x1 + node.width,
                y2: parent.y1 + node.height,
            }
        };
        let has_children = !node.children.is_empty();
        nodes.push(NodeLayout {
            label: node.label.clone(),
            attrs: node.attrs.clone(),
            box_,
            depth: node.depth,
            parent: node.parent,
            visible: node.visible,
            collapsed: node.collapsed,
            has_children,
            toggle: has_children.then(|| match orientation {
                // The circle sits where the connector leaves the node.
                Orientation::Portrait => box_.bottom(),
                Orientation::Landscape => box_.right(),
            }),
        });
    }

    // 6. Connectors. A parent has one trunk (the stem down to the bus and the
    //    bus across its children) and every child has a drop from the bus; this
    //    way no segment is drawn twice.
    let mut trunks = Vec::new();
    for (index, node) in flat.iter().enumerate() {
        if node.children.is_empty() {
            continue;
        }
        let mut trunk = TrunkLayout {
            parent: index,
            stem: Vec::new(),
            stem_dashed: false,
            has_dashed: false,
            bus: Vec::new(),
            bus_dashed: Vec::new(),
        };
        if let (Some(&first), Some(&last)) = (shown[index].first(), shown[index].last()) {
            let from = nodes[index].box_;
            let level_gap = gap[node.depth];
            match orientation {
                Orientation::Portrait => {
                    let bus = nodes[first].box_.y1 - level_gap / 2;
                    let (px, py) = from.bottom();
                    let (lo, hi) = (nodes[first].box_.top().0, nodes[last].box_.top().0);
                    trunk.stem = vec![(px, py), (px, bus)];
                    if lo != hi {
                        let stops = stops_of(&shown[index], &nodes, |b| b.top().0);
                        let (solid, dashed) = bus_stretches(px, &stops);
                        let at = |&(a, b): &(i32, i32)| vec![(a, bus), (b, bus)];
                        trunk.bus = solid.iter().map(at).collect();
                        trunk.bus_dashed = dashed.iter().map(at).collect();
                    }
                }
                Orientation::Landscape => {
                    let bus = nodes[first].box_.x1 - level_gap / 2;
                    let (px, py) = from.right();
                    let (lo, hi) = (nodes[first].box_.left().1, nodes[last].box_.left().1);
                    trunk.stem = vec![(px, py), (bus, py)];
                    if lo != hi {
                        let stops = stops_of(&shown[index], &nodes, |b| b.left().1);
                        let (solid, dashed) = bus_stretches(py, &stops);
                        let at = |&(a, b): &(i32, i32)| vec![(bus, a), (bus, b)];
                        trunk.bus = solid.iter().map(at).collect();
                        trunk.bus_dashed = dashed.iter().map(at).collect();
                    }
                }
            }
        }
        // Folding must not change the look of a connector, so this looks at
        // every child, shown or not.
        trunk.stem_dashed = node
            .children
            .iter()
            .all(|&child| has_dashed_edge(&nodes[child]));
        trunk.has_dashed = node
            .children
            .iter()
            .any(|&child| has_dashed_edge(&nodes[child]));
        trunks.push(trunk);
    }

    let mut edges = Vec::new();
    for (index, node) in flat.iter().enumerate() {
        if node.parent.is_none() {
            continue;
        }
        let to = nodes[index].box_;
        let (polyline, anchor) = if node.visible {
            let level_gap = gap[node.depth - 1];
            match orientation {
                Orientation::Portrait => {
                    let bus = to.y1 - level_gap / 2;
                    let (cx, cy) = to.top();
                    (vec![(cx, bus), (cx, cy)], (cx, (bus + cy) / 2))
                }
                Orientation::Landscape => {
                    let bus = to.x1 - level_gap / 2;
                    let (cx, cy) = to.left();
                    (vec![(bus, cy), (cx, cy)], ((bus + cx) / 2, cy))
                }
            }
        } else {
            (Vec::new(), (to.x1, to.y1))
        };
        let label = node.edge_label.as_ref().map(|(text, width, height)| {
            (
                text.clone(),
                PixelBox {
                    x1: anchor.0 - width / 2,
                    y1: anchor.1 - height / 2,
                    x2: anchor.0 - width / 2 + width,
                    y2: anchor.1 - height / 2 + height,
                },
            )
        });
        edges.push(EdgeLayout {
            child: index,
            polyline,
            dashed: has_dashed_edge(&nodes[index]),
            label,
        });
    }

    let (mut width, mut height) = match orientation {
        Orientation::Portrait => (breadth_total, depth_total),
        Orientation::Landscape => (depth_total, breadth_total),
    };

    // 7. The links, drawn to the nearest shown node of each end. The errors
    //    are reported by the caller; a broken link is left out here.
    let links = resolve_links(tree)
        .unwrap_or_default()
        .into_iter()
        .map(|link| {
            let (from, to) = (
                shown_ancestor(&nodes, link.from),
                shown_ancestor(&nodes, link.to),
            );
            let faded = from != link.from || to != link.to;
            let path = if from == to {
                LinkPath::default()
            } else {
                link_geometry(&nodes[from].box_, &nodes[to].box_, link.shape())
            };
            let label = link
                .attr("label")
                .filter(|label| !label.is_empty())
                .map(|label| {
                    let size = text.measure(label, Some((MAX_WIDTH - 2 * PADDING_X) as f32));
                    let (w, h) = (
                        size.width.ceil() as i32 + 2 * LABEL_PADDING,
                        size.height.ceil() as i32 + 2 * LABEL_PADDING,
                    );
                    (label.to_string(), link_label_box(&path, w, h))
                });
            LinkLayout {
                link,
                path,
                faded,
                label,
            }
        })
        .collect::<Vec<LinkLayout>>();
    // The canvas grows to hold a link that runs past the nodes, and its label.
    for link in &links {
        let label = link.label.iter().map(|(_, b)| (b.x2, b.y2));
        let middle = link.path.control.map(|_| link.path.middle());
        for (x, y) in link.path.line.iter().copied().chain(middle).chain(label) {
            width = width.max(x + LINK_MARGIN);
            height = height.max(y + LINK_MARGIN);
        }
    }

    Layout {
        width,
        height,
        nodes,
        trunks,
        edges,
        links,
    }
}

/// Whether the connector into a node is dashed: `edgestyle` names any dash
/// pattern (`dashed`, `dotted` or a digit pattern); only `solid` (or no
/// attribute) keeps the connector solid. The connector itself is always
/// drawn with the standard dashed pattern — the shared stems and buses
/// carry one pattern for every child.
///
/// (`style` is taken: it dashes the outline of the node itself.)
pub fn has_dashed_edge(node: &NodeLayout) -> bool {
    node.attr("edgestyle").is_some_and(|value| {
        let value = value.trim();
        !value.is_empty() && !value.eq_ignore_ascii_case("solid")
    })
}

/// The positions along the bus of the shown children, with whether the
/// connector into each one is dashed.
fn stops_of(
    shown: &[usize],
    nodes: &[NodeLayout],
    along: impl Fn(&PixelBox) -> i32,
) -> Vec<(i32, bool)> {
    shown
        .iter()
        .map(|&child| (along(&nodes[child].box_), has_dashed_edge(&nodes[child])))
        .collect()
}

/// Split the bus of a trunk into solid and dashed stretches.
///
/// `origin` is where the stem meets the bus and `stops` the children along it.
/// A stretch of the bus carries every child beyond it (seen from the stem), so
/// it is dashed only when all of those children are dashed; a solid line that
/// merges in takes precedence. Neighbouring stretches of one kind are joined.
/// Stretches of a bus as `(from, to)` positions along it.
type Stretches = Vec<(i32, i32)>;

fn bus_stretches(origin: i32, stops: &[(i32, bool)]) -> (Stretches, Stretches) {
    let mut points: Vec<i32> = stops.iter().map(|&(at, _)| at).collect();
    points.push(origin);
    points.sort_unstable();
    points.dedup();

    let mut solid: Vec<(i32, i32)> = Vec::new();
    let mut dashed: Vec<(i32, i32)> = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let beyond = |&&(at, _): &&(i32, bool)| if a >= origin { at >= b } else { at <= a };
        let dash = stops.iter().filter(beyond).all(|&(_, dash)| dash);
        let target = if dash { &mut dashed } else { &mut solid };
        match target.last_mut() {
            Some(last) if last.1 == a => last.1 = b,
            _ => target.push((a, b)),
        }
    }
    (solid, dashed)
}

/// The breadth the children of a node need side by side.
fn children_extent(children: &[usize], subtree: &[i32]) -> i32 {
    if children.is_empty() {
        return 0;
    }
    let sum: i32 = children.iter().map(|&child| subtree[child]).sum();
    sum + SIBLING_GAP * (children.len() as i32 - 1)
}

/// Measure a node and the label of its connector.
fn measured(
    label: String,
    attrs: Vec<Attr>,
    parent: Option<usize>,
    depth: usize,
    text: &mut TextMeasurer,
) -> Flat {
    let size = text.measure(&label, Some((MAX_WIDTH - 2 * PADDING_X) as f32));
    let width = ((size.width.ceil() as i32) + 2 * PADDING_X).max(MIN_WIDTH);
    let height = ((size.height.ceil() as i32) + 2 * PADDING_Y).max(MIN_HEIGHT);

    let edge_label = attr_value(&attrs, "edgelabel")
        .filter(|label| !label.is_empty() && parent.is_some())
        .map(|label| {
            let size = text.measure(label, None);
            (
                label.to_string(),
                size.width.ceil() as i32 + 2 * LABEL_PADDING,
                size.height.ceil() as i32 + 2 * LABEL_PADDING,
            )
        });

    let collapsed = is_collapsed(&attrs);
    Flat {
        label,
        attrs,
        children: Vec::new(),
        parent,
        depth,
        width,
        height,
        edge_label,
        collapsed,
        visible: true,
    }
}

/// Whether the attributes ask for the children to be hidden: a bare
/// `collapsed`, or `collapsed = true`.
pub fn is_collapsed(attrs: &[Attr]) -> bool {
    flag(attrs, "collapsed")
}

/// Whether the connectors of a tree end in an arrowhead unless a node says
/// otherwise: the diagram attribute `arrows = yes;`.
pub fn arrows_by_default(tree: &Tree) -> bool {
    flag(&tree.attrs, "arrows")
}

/// Whether the connector into a node ends in an arrowhead: a bare `arrow`, or
/// `arrow = true`; a node without `arrow` follows the tree's `default`.
pub fn has_arrow(node: &NodeLayout, default: bool) -> bool {
    if node.attrs.iter().any(|attr| attr.key == "arrow") {
        flag(&node.attrs, "arrow")
    } else {
        default
    }
}

/// Whether a node's text is drawn bold: a bare `bold`, or `bold = true`.
pub fn is_bold(node: &NodeLayout) -> bool {
    flag(&node.attrs, "bold")
}

/// A boolean attribute (see [`crate::core::flag`]); the last one wins.
fn flag(attrs: &[Attr], key: &str) -> bool {
    attrs
        .iter()
        .rev()
        .find(|attr| attr.key == key)
        .is_some_and(|attr| crate::core::flag(attr.value.as_deref()))
}

/// Length of an arrowhead along its connector.
pub const HEAD_LENGTH: i32 = 8;
/// Half the width of an arrowhead across its connector.
pub const HEAD_HALF_WIDTH: i32 = 4;

/// The arrowhead at the end of a connector: the tip on the last point, the
/// base `HEAD_LENGTH` back along the last (axis-aligned) segment. A hidden
/// connector (fewer than two points) has none.
pub fn arrow_head(polyline: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let [.., (fx, fy), (tx, ty)] = polyline else {
        return Vec::new();
    };
    let (dx, dy) = ((tx - fx).signum(), (ty - fy).signum());
    let (bx, by) = (tx - dx * HEAD_LENGTH, ty - dy * HEAD_LENGTH);
    let (px, py) = (-dy * HEAD_HALF_WIDTH, dx * HEAD_HALF_WIDTH);
    vec![(*tx, *ty), (bx + px, by + py), (bx - px, by - py)]
}

#[cfg(test)]
mod tests {
    use super::super::parser::parse;
    use super::*;

    fn laid_out(source: &str) -> Layout {
        let document = parse(source).unwrap();
        let mut text = TextMeasurer::default_size();
        layout(&document.trees[0], &mut text)
    }

    #[test]
    fn a_parent_is_centered_over_its_children() {
        let layout = laid_out("tree { root R; A; B; C; }");
        let root = layout.nodes[0].box_;
        let first = layout.nodes[1].box_;
        let last = layout.nodes[3].box_;
        let span_center = (first.x1 + last.x2) / 2;
        assert!((root.x1 + root.x2) / 2 - span_center <= 1);
        assert!(root.y2 < first.y1, "children are below the root");
        assert_eq!(first.y1, last.y1, "siblings share a level");
    }

    #[test]
    fn siblings_never_overlap() {
        let layout = laid_out("tree { A { A1; A2; A3; } B { B1; B2; } C; }");
        let mut boxes: Vec<PixelBox> = layout.nodes.iter().map(|n| n.box_).collect();
        boxes.sort_by_key(|b| (b.y1, b.x1));
        for pair in boxes.windows(2) {
            if pair[0].y1 == pair[1].y1 {
                assert!(pair[0].x2 + SIBLING_GAP <= pair[1].x1, "{pair:?}");
            }
        }
        for node in &layout.nodes {
            assert!(node.box_.x1 >= MARGIN && node.box_.x2 <= layout.width - MARGIN);
            assert!(node.box_.y2 <= layout.height - MARGIN);
        }
    }

    #[test]
    fn landscape_grows_to_the_right() {
        let layout = laid_out("tree { orientation = landscape; A; B; }");
        assert!(layout.nodes[0].box_.x2 < layout.nodes[1].box_.x1);
        assert_eq!(layout.nodes[1].box_.x1, layout.nodes[2].box_.x1);
        assert!(layout.nodes[1].box_.y2 < layout.nodes[2].box_.y1);
    }

    #[test]
    fn an_arrowhead_points_along_the_last_segment() {
        assert_eq!(
            arrow_head(&[(10, 0), (10, 20)]),
            vec![(10, 20), (6, 12), (14, 12)]
        );
        assert_eq!(
            arrow_head(&[(0, 5), (30, 5)]),
            vec![(30, 5), (22, 9), (22, 1)]
        );
        assert!(arrow_head(&[]).is_empty());
    }

    #[test]
    fn the_toggle_sits_where_the_connector_leaves_the_node() {
        let portrait = laid_out("tree { A { B; } }");
        let a = &portrait.nodes[1];
        assert_eq!(a.toggle, Some(a.box_.bottom()));
        assert_eq!(portrait.nodes[2].toggle, None, "a leaf has no toggle");

        let landscape = laid_out("tree { orientation = landscape; A { B; } }");
        let root = &landscape.nodes[0];
        assert_eq!(root.toggle, Some(root.box_.right()));
        let a = &landscape.nodes[1];
        assert_eq!(a.toggle, Some(a.box_.right()));
        // The stem starts on the circle.
        assert_eq!(landscape.trunks[0].stem[0], root.box_.right());
    }

    #[test]
    fn every_node_but_the_root_has_a_connector() {
        let layout = laid_out("tree { A { B; C; } D; }");
        assert_eq!(layout.nodes.len(), 5);
        assert_eq!(layout.edges.len(), 4);
        assert!(layout.nodes[0].parent.is_none());
    }

    #[test]
    fn edge_labels_widen_the_gap() {
        let plain = laid_out("tree { A; }");
        let labelled = laid_out("tree { A [edgelabel = yes]; }");
        assert!(labelled.height > plain.height);
        let label = labelled.edges[0].label.as_ref().expect("a label").1;
        let node = labelled.nodes[1].box_;
        assert!(label.y2 <= node.y1, "the label is above the node");
    }

    #[test]
    fn the_root_label_comes_from_root_then_the_tree_name() {
        assert_eq!(laid_out("tree { root X; }").nodes[0].label, "X");
        assert_eq!(laid_out("tree T { }").nodes[0].label, "T");
        assert_eq!(laid_out("tree { }").nodes[0].label, "root");
    }

    #[test]
    fn a_dashed_stretch_ends_where_a_solid_connector_merges() {
        // Stem at 0; stops at -10 (solid), 10 (dashed), 30 (dashed).
        let (solid, dashed) = bus_stretches(0, &[(-10, false), (10, true), (30, true)]);
        assert_eq!(solid, vec![(-10, 0)]);
        assert_eq!(dashed, vec![(0, 30)]);
        // A solid child beyond a dashed one makes the shared stretch solid.
        let (solid, dashed) = bus_stretches(0, &[(10, true), (30, false)]);
        assert_eq!(solid, vec![(0, 30)]);
        assert!(dashed.is_empty());
        // The dashed child at the far end keeps its own stretch.
        let (solid, dashed) = bus_stretches(0, &[(10, false), (30, true)]);
        assert_eq!(solid, vec![(0, 10)]);
        assert_eq!(dashed, vec![(10, 30)]);
    }

    #[test]
    fn the_stem_is_dashed_only_when_every_child_is() {
        let all = laid_out("tree { A [edgestyle = dashed]; B [edgestyle = dashed]; }");
        assert!(all.trunks[0].stem_dashed);
        let some = laid_out("tree { A [edgestyle = dashed]; B; }");
        assert!(!some.trunks[0].stem_dashed);
        assert!(some.edges[0].dashed && !some.edges[1].dashed);
    }

    #[test]
    fn any_dash_pattern_counts_as_dashed() {
        let dotted = laid_out("tree { A [edgestyle = dotted]; B [edgestyle = 2,4]; }");
        assert!(dotted.trunks[0].stem_dashed);
        assert!(dotted.edges[0].dashed && dotted.edges[1].dashed);
        let solid = laid_out("tree { A [edgestyle = solid]; B; }");
        assert!(!solid.trunks[0].stem_dashed);
        assert!(!solid.edges[0].dashed);
    }

    #[test]
    fn a_link_runs_from_border_to_border() {
        let layout = laid_out("tree { root R; A [id = a] { A1 [id = a1]; } B [id = b]; a1 -> b; }");
        let link = &layout.links[0];
        let (a1, b) = (layout.nodes[3].box_, layout.nodes[2].box_);
        let [(sx, sy), (ex, ey)] = link.path.line[..] else {
            panic!("a line has two points");
        };
        assert!(sx >= a1.x1 && sx <= a1.x2 && (sy == a1.y1 || sx == a1.x2));
        assert!(ex >= b.x1 && ex <= b.x2 && (ey == b.y2 || ex == b.x1));
        assert_eq!(link.path.head[0], (ex, ey));
        assert!(!link.faded);
    }

    #[test]
    fn a_folded_end_moves_to_its_shown_ancestor() {
        let layout = laid_out(
            "tree { root R; A [id = a, collapsed] { A1 [id = a1]; } B [id = b]; \
             a1 -> b [arrow = no]; a1 -> a; }",
        );
        assert!(layout.links[0].faded);
        assert!(layout.links[0].path.head.is_empty());
        assert_eq!(layout.links[0].path.line[0].0, layout.nodes[1].box_.x2);
        // Both ends inside one folded node: nothing to draw.
        assert!(layout.links[1].path.line.is_empty());
    }

    #[test]
    fn named_sides_and_bends() {
        let layout = laid_out(
            "tree { root R; A [id = a] { A1 [id = a1]; } B [id = b]; \
             a1 -> b [from = bottom, to = bottom, angled]; \
             a1 -> b [from = right]; a1 -> b [angled]; a1 -> b [bend = 30]; }",
        );
        let (a1, b) = (layout.nodes[3].box_, layout.nodes[2].box_);
        let line = &layout.links[0].path.line;
        assert_eq!(line.first(), Some(&a1.bottom()));
        assert_eq!(line.last(), Some(&b.bottom()));
        assert_eq!(line.len(), 4);
        assert!(line[1].1 >= a1.y2 + LINK_STUB);
        // The arrowhead points up into the bottom of B.
        assert!(layout.links[0].path.head[1].1 > b.y2);
        assert_eq!(layout.links[1].path.line[0], a1.right());
        // Every bent segment is horizontal or vertical.
        for pair in layout.links[2].path.line.windows(2) {
            assert!(pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1);
        }
        // A curve keeps its two ends and gets a control point off the line.
        let curve = &layout.links[3].path;
        assert_eq!(curve.line.len(), 2);
        assert!(curve.control.is_some());
        assert!(curve.d().contains(" Q"));
    }

    #[test]
    fn bend_values() {
        let attrs = |source: &str| parse(source).unwrap().trees.remove(0).links.remove(0).attrs;
        let bend = |value: &str| Bend::parse(&attrs(&format!("tree {{ a -> b [{value}]; }}")));
        assert_eq!(bend("bend"), Ok(Some(Bend::Auto)));
        assert_eq!(bend("bend = -25"), Ok(Some(Bend::By(-25))));
        assert_eq!(bend("bend = no"), Ok(None));
        assert_eq!(bend("bend = 0"), Ok(None));
        assert!(bend("bend = lots").is_err());
        assert_eq!(bend("color = red"), Ok(None));
    }

    #[test]
    fn simplify_drops_straight_and_repeated_points() {
        assert_eq!(
            simplify(vec![(0, 0), (0, 5), (0, 5), (0, 9), (4, 9)]),
            vec![(0, 0), (0, 9), (4, 9)]
        );
    }

    #[test]
    fn link_ends_must_be_ids() {
        let tree = |source: &str| parse(source).unwrap().trees.remove(0);
        let error = resolve_links(&tree("tree { A; B [id = b]; A -> b; }")).unwrap_err();
        assert!(error.contains("give the node \"A\" an `id`"), "{error}");
        let error = resolve_links(&tree("tree { A [id = x]; B [id = x]; A -> x; }")).unwrap_err();
        assert!(error.contains("used twice"), "{error}");
        let error = resolve_links(&tree("tree { A [id = a]; a -> a; }")).unwrap_err();
        assert!(error.contains("itself"), "{error}");
        let source = "tree { A [id = a]; B [id = b]; a -> b [to = up]; }";
        let error = resolve_links(&tree(source)).unwrap_err();
        assert!(error.contains("not one of top"), "{error}");
        assert!(resolve_links(&tree("tree { A; B; }")).unwrap().is_empty());
    }

    #[test]
    fn the_layout_is_deterministic() {
        let source = "tree { A { B; C { D; } } E; }";
        let a = laid_out(source);
        let b = laid_out(source);
        let boxes = |l: &Layout| l.nodes.iter().map(|n| n.box_).collect::<Vec<_>>();
        assert_eq!(boxes(&a), boxes(&b));
    }
}
