// Folds and unfolds the branches of a tree diagram in an HTML bundle.
//
// The SVG carries the geometry of every node in `data-*` attributes, so the
// tree can be laid out again here without the server. `layoutTree` is a port
// of `src/plugin/tree/layout.rs` and must stay in step with it: a test
// (`tests/tree_runtime.js`) compares the two on every example.
(function (global) {
  'use strict';

  var MARGIN = 24;
  var SIBLING_GAP = 20;
  var LEVEL_GAP = 48;

  function half(value) { return Math.trunc(value / 2); }

  // nodes: [{ parent: index or -1, depth, w, h, edgeW, edgeH, collapsed }, ...]
  // with parents before their children. Returns the geometry of the visible
  // part of the tree; a hidden node sits on its parent.
  // The arrowhead at the end of a drop (`arrowHead` in layout.rs): the tip on
  // the last point, the base HEAD_LENGTH back along the last segment.
  var HEAD_LENGTH = 8;
  var HEAD_HALF_WIDTH = 4;
  function arrowHead(points) {
    if (!points || points.length < 2) return [];
    var from = points[points.length - 2];
    var to = points[points.length - 1];
    var dx = Math.sign(to[0] - from[0]);
    var dy = Math.sign(to[1] - from[1]);
    var bx = to[0] - dx * HEAD_LENGTH;
    var by = to[1] - dy * HEAD_LENGTH;
    var px = -dy * HEAD_HALF_WIDTH;
    var py = dx * HEAD_HALF_WIDTH;
    return [[to[0], to[1]], [bx + px, by + py], [bx - px, by - py]];
  }

  // Round half away from zero, like `f64::round` in layout.rs.
  function round(value) { return value < 0 ? -Math.round(-value) : Math.round(value); }

  // Where a ray from the center of a box in direction (dx, dy) leaves it
  // (`exit` in layout.rs).
  function exit(b, dx, dy) {
    var cx = (b.x1 + b.x2) / 2;
    var cy = (b.y1 + b.y2) / 2;
    var tx = dx === 0 ? Infinity : ((b.x2 - b.x1) / 2) / Math.abs(dx);
    var ty = dy === 0 ? Infinity : ((b.y2 - b.y1) / 2) / Math.abs(dy);
    var t = Math.min(tx, ty);
    return [cx + dx * t, cy + dy * t];
  }

  // The sides of a node box (`Side` in layout.rs): the outward normal.
  var NORMALS = { top: [0, -1], bottom: [0, 1], left: [-1, 0], right: [1, 0] };
  var LINK_STUB = 16;

  function sidePoint(side, b) {
    var cx = b.x1 + half(b.x2 - b.x1);
    var cy = b.y1 + half(b.y2 - b.y1);
    if (side === 'top') return [cx, b.y1];
    if (side === 'bottom') return [cx, b.y2];
    if (side === 'left') return [b.x1, cy];
    return [b.x2, cy];
  }

  // The side of `from` that faces `to` (`facing` in layout.rs).
  function facing(from, to) {
    var dx = to.x1 + to.x2 - from.x1 - from.x2;
    var dy = to.y1 + to.y2 - from.y1 - from.y2;
    if (Math.abs(dx) > Math.abs(dy)) return dx > 0 ? 'right' : 'left';
    return dy > 0 ? 'bottom' : 'top';
  }

  function vertical(side) { return side === 'top' || side === 'bottom'; }

  // An orthogonal route (`orthogonal` in layout.rs).
  function orthogonal(s, fs, e, ts) {
    var nf = NORMALS[fs];
    var nt = NORMALS[ts];
    var s1 = [s[0] + nf[0] * LINK_STUB, s[1] + nf[1] * LINK_STUB];
    var e1 = [e[0] + nt[0] * LINK_STUB, e[1] + nt[1] * LINK_STUB];
    var x, y;
    if (vertical(fs) && vertical(ts)) {
      if (fs === ts) {
        y = fs === 'bottom' ? Math.max(s1[1], e1[1]) : Math.min(s1[1], e1[1]);
        return [s, [s[0], y], [e[0], y], e];
      }
      if ((e1[1] - s1[1]) * nf[1] >= 0) {
        y = half(s1[1] + e1[1]);
        return [s, [s[0], y], [e[0], y], e];
      }
      x = half(s[0] + e[0]);
      return [s, s1, [x, s1[1]], [x, e1[1]], e1, e];
    }
    if (!vertical(fs) && !vertical(ts)) {
      if (fs === ts) {
        x = fs === 'right' ? Math.max(s1[0], e1[0]) : Math.min(s1[0], e1[0]);
        return [s, [x, s[1]], [x, e[1]], e];
      }
      if ((e1[0] - s1[0]) * nf[0] >= 0) {
        x = half(s1[0] + e1[0]);
        return [s, [x, s[1]], [x, e[1]], e];
      }
      y = half(s[1] + e[1]);
      return [s, s1, [s1[0], y], [e1[0], y], e1, e];
    }
    if (vertical(fs)) {
      if ((e[1] - s[1]) * nf[1] > 0 && (s[0] - e[0]) * nt[0] > 0) return [s, [s[0], e[1]], e];
      return [s, s1, [e1[0], s1[1]], e1, e];
    }
    if ((e[0] - s[0]) * nf[0] > 0 && (s[1] - e[1]) * nt[1] > 0) return [s, [e[0], s[1]], e];
    return [s, s1, [s1[0], e1[1]], e1, e];
  }

  // Drop repeated points and the middle one of a straight run (`simplify`).
  function simplify(points) {
    var out = [];
    points.forEach(function (p) {
      var n = out.length;
      if (n && out[n - 1][0] === p[0] && out[n - 1][1] === p[1]) return;
      if (n >= 2) {
        var a = out[n - 2];
        var b = out[n - 1];
        var cross = (b[0] - a[0]) * (p[1] - b[1]) - (b[1] - a[1]) * (p[0] - b[0]);
        var forward = (b[0] - a[0]) * (p[0] - b[0]) + (b[1] - a[1]) * (p[1] - b[1]);
        if (cross === 0 && forward > 0) out.pop();
      }
      out.push(p);
    });
    return out;
  }

  // An arrowhead on the last segment, in any direction (`slanted_head`).
  function slantedHead(line) {
    var start = line[line.length - 2];
    var end = line[line.length - 1];
    var lx = end[0] - start[0];
    var ly = end[1] - start[1];
    var length = Math.sqrt(lx * lx + ly * ly);
    if (length < 1) return [];
    var ux = lx / length;
    var uy = ly / length;
    var bx = end[0] - ux * HEAD_LENGTH;
    var by = end[1] - uy * HEAD_LENGTH;
    var px = -uy * HEAD_HALF_WIDTH;
    var py = ux * HEAD_HALF_WIDTH;
    return [end, [round(bx + px), round(by + py)], [round(bx - px), round(by - py)]];
  }

  // The line and arrowhead of an `A -> B` link (`link_geometry` in layout.rs).
  // link: { arrow, fromSide, toSide, bend }.
  function linkGeometry(from, to, link) {
    function center(b) { return [(b.x1 + b.x2) / 2, (b.y1 + b.y2) / 2]; }
    function toward(b, p) {
      var c = center(b);
      var hit = exit(b, p[0] - c[0], p[1] - c[1]);
      return [round(hit[0]), round(hit[1])];
    }
    var line;
    var control = null;
    if (link.angled) {
      var fs = link.fromSide || facing(from, to);
      var ts = link.toSide || facing(to, from);
      line = orthogonal(sidePoint(fs, from), fs, sidePoint(ts, to), ts);
    } else if (link.bend) {
      // The control point sits off the middle of the line between the
      // anchors, at right angles to it (layout.rs).
      var pf = link.fromSide ? sidePoint(link.fromSide, from) : center(from);
      var pt = link.toSide ? sidePoint(link.toSide, to) : center(to);
      var dx = pt[0] - pf[0];
      var dy = pt[1] - pf[1];
      var length = Math.sqrt(dx * dx + dy * dy);
      if (length === 0) return { line: [], control: null, head: [] };
      var amount = link.bend === 'auto' ? length * 0.2 : +link.bend;
      control = [round((pf[0] + pt[0]) / 2 + dy / length * amount),
        round((pf[1] + pt[1]) / 2 - dx / length * amount)];
      line = [link.fromSide ? sidePoint(link.fromSide, from) : toward(from, control),
        link.toSide ? sidePoint(link.toSide, to) : toward(to, control)];
    } else {
      var s = link.fromSide ? sidePoint(link.fromSide, from) : null;
      var e = link.toSide ? sidePoint(link.toSide, to) : null;
      if (s && !e) e = toward(to, s);
      else if (e && !s) s = toward(from, e);
      else if (!s && !e) {
        var cf = center(from);
        var ct = center(to);
        if (cf[0] === ct[0] && cf[1] === ct[1]) return { line: [], control: null, head: [] };
        s = toward(from, ct);
        e = toward(to, cf);
      }
      line = [s, e];
    }
    line = simplify(line);
    if (line.length < 2) return { line: [], control: null, head: [] };
    var head = [];
    if (link.arrow) head = slantedHead(control ? [control, line[1]] : line);
    return { line: line, control: control, head: head };
  }

  // The path data of a link: a quadratic curve or a polyline.
  function linkPathData(path) {
    if (path.control && path.line.length === 2) {
      var s = path.line[0];
      var c = path.control;
      var e = path.line[1];
      return 'M' + s[0] + ',' + s[1] + ' Q' + c[0] + ',' + c[1] + ' ' + e[0] + ',' + e[1];
    }
    return pathData(path.line);
  }

  // The point a label is centered on (`LinkPath::middle` in layout.rs).
  function linkMiddle(path) {
    var line = path.line;
    if (path.control && line.length === 2) {
      return [Math.trunc((line[0][0] + 2 * path.control[0] + line[1][0]) / 4),
        Math.trunc((line[0][1] + 2 * path.control[1] + line[1][1]) / 4)];
    }
    if (line.length >= 2) {
      var k = Math.trunc((line.length - 2) / 2);
      return [Math.trunc((line[k][0] + line[k + 1][0]) / 2),
        Math.trunc((line[k][1] + line[k + 1][1]) / 2)];
    }
    return [0, 0];
  }

  // The box of a link label, centered on the middle of the link
  // (`link_label_box` in layout.rs).
  function linkLabel(path, w, h) {
    var m = linkMiddle(path);
    var x1 = m[0] - Math.trunc(w / 2);
    var y1 = m[1] - Math.trunc(h / 2);
    return { x1: x1, y1: y1, x2: x1 + w, y2: y1 + h };
  }

  // links: [{ from, to, arrow, fromSide, toSide, angled, bend }, ...]. A folded end moves to
  // its nearest shown ancestor and the link is faded; with both ends in the
  // same node there is nothing to draw.
  function layoutLinks(nodes, result, links) {
    function shownOf(index) {
      while (!result.visible[index]) index = nodes[index].parent;
      return index;
    }
    return (links || []).map(function (link) {
      var from = shownOf(link.from);
      var to = shownOf(link.to);
      var faded = from !== link.from || to !== link.to;
      var geometry = from === to
        ? { line: [], control: null, head: [] }
        : linkGeometry(result.boxes[from], result.boxes[to], link);
      return { line: geometry.line, control: geometry.control, head: geometry.head, faded: faded };
    });
  }

  // Grow the canvas to hold the links and their labels (layout.rs, step 7).
  var LINK_MARGIN = 8;
  function growForLinks(result, links) {
    result.links.forEach(function (link, index) {
      var points = link.line.slice();
      if (link.control) points.push(linkMiddle(link));
      var spec = links[index];
      if (spec.labelW || spec.labelH) {
        var box = linkLabel(link, spec.labelW, spec.labelH);
        points.push([box.x2, box.y2]);
      }
      points.forEach(function (p) {
        result.width = Math.max(result.width, p[0] + LINK_MARGIN);
        result.height = Math.max(result.height, p[1] + LINK_MARGIN);
      });
    });
  }

  function layoutTree(nodes, orientation, links) {
    var portrait = orientation !== 'landscape';
    var count = nodes.length;
    var children = [];
    var i;
    for (i = 0; i < count; i++) children.push([]);
    for (i = 1; i < count; i++) children[nodes[i].parent].push(i);

    var visible = [true];
    for (i = 1; i < count; i++) {
      var parent = nodes[i].parent;
      visible.push(visible[parent] && !nodes[parent].collapsed);
    }
    var shown = nodes.map(function (node, index) {
      return visible[index] && !node.collapsed ? children[index] : [];
    });

    function breadthOf(index) { return portrait ? nodes[index].w : nodes[index].h; }
    function depthOf(index) { return portrait ? nodes[index].h : nodes[index].w; }

    var subtree = [];
    for (i = 0; i < count; i++) subtree.push(0);
    function extent(list) {
      if (!list.length) return 0;
      var sum = 0;
      list.forEach(function (child) { sum += subtree[child]; });
      return sum + SIBLING_GAP * (list.length - 1);
    }
    for (i = count - 1; i >= 0; i--) {
      if (!visible[i]) continue;
      subtree[i] = Math.max(breadthOf(i), extent(shown[i]));
    }

    var center = [];
    var start = [];
    for (i = 0; i < count; i++) { center.push(0); start.push(0); }
    start[0] = MARGIN;
    for (i = 0; i < count; i++) {
      if (!visible[i]) continue;
      var total = extent(shown[i]);
      var cursor = start[i] + half(subtree[i] - total);
      shown[i].forEach(function (child) {
        start[child] = cursor;
        cursor += subtree[child] + SIBLING_GAP;
      });
      center[i] = start[i] + half(subtree[i]);
    }
    for (i = count - 1; i >= 0; i--) {
      if (shown[i].length) {
        center[i] = half(center[shown[i][0]] + center[shown[i][shown[i].length - 1]]);
      }
    }

    var levels = 1;
    for (i = 0; i < count; i++) if (visible[i]) levels = Math.max(levels, nodes[i].depth + 1);
    var thickness = [];
    var gap = [];
    for (i = 0; i < levels; i++) { thickness.push(0); gap.push(LEVEL_GAP); }
    for (i = 0; i < count; i++) {
      if (!visible[i]) continue;
      var node = nodes[i];
      thickness[node.depth] = Math.max(thickness[node.depth], depthOf(i));
      if (node.edgeW > 0 || node.edgeH > 0) {
        var needed = portrait ? node.edgeH : node.edgeW;
        var level = Math.max(node.depth - 1, 0);
        gap[level] = Math.max(gap[level], 2 * (needed + 8));
      }
    }
    var offset = [];
    var run = MARGIN;
    for (i = 0; i < levels; i++) {
      offset.push(run);
      run += thickness[i] + gap[i];
    }
    var depthTotal = offset[levels - 1] + thickness[levels - 1] + MARGIN;
    var breadthTotal = subtree[0] + 2 * MARGIN;

    var boxes = [];
    for (i = 0; i < count; i++) {
      var n = nodes[i];
      var box;
      if (visible[i]) {
        var along = offset[n.depth];
        if (portrait) {
          var x1 = center[i] - half(n.w);
          box = { x1: x1, y1: along, x2: x1 + n.w, y2: along + n.h };
        } else {
          var y1 = center[i] - half(n.h);
          box = { x1: along, y1: y1, x2: along + n.w, y2: y1 + n.h };
        }
      } else {
        var p = boxes[n.parent];
        box = { x1: p.x1, y1: p.y1, x2: p.x1 + n.w, y2: p.y1 + n.h };
      }
      boxes.push(box);
    }

    // Split the bus of a trunk into solid and dashed stretches (the port of
    // `bus_stretches` in layout.rs): a stretch carries every child beyond it,
    // so it is dashed only when all of them are; a solid line wins.
    function busStretches(origin, stops) {
      var points = stops.map(function (stop) { return stop[0]; });
      points.push(origin);
      points.sort(function (a, b) { return a - b; });
      points = points.filter(function (value, k) { return k === 0 || value !== points[k - 1]; });
      var solid = [];
      var dashed = [];
      for (var k = 0; k + 1 < points.length; k++) {
        var a = points[k];
        var b = points[k + 1];
        var dash = stops.every(function (stop) {
          var beyond = a >= origin ? stop[0] >= b : stop[0] <= a;
          return !beyond || stop[1];
        });
        var target = dash ? dashed : solid;
        var last = target[target.length - 1];
        if (last && last[1] === a) last[1] = b; else target.push([a, b]);
      }
      return { solid: solid, dashed: dashed };
    }

    var trunks = [];
    for (i = 0; i < count; i++) {
      if (!children[i].length) { trunks.push(null); continue; }
      var trunk = { stem: [], stemDashed: false, bus: [], busDashed: [] };
      if (shown[i].length) {
        var first = boxes[shown[i][0]];
        var last = boxes[shown[i][shown[i].length - 1]];
        var from = boxes[i];
        var level_gap = gap[nodes[i].depth];
        if (portrait) {
          var busY = first.y1 - half(level_gap);
          var px = from.x1 + half(from.x2 - from.x1);
          var lo = first.x1 + half(first.x2 - first.x1);
          var hi = last.x1 + half(last.x2 - last.x1);
          trunk.stem = [[px, from.y2], [px, busY]];
          if (lo !== hi) {
            var cuts = busStretches(px, shown[i].map(function (c) {
              return [boxes[c].x1 + half(boxes[c].x2 - boxes[c].x1), nodes[c].edgeDashed];
            }));
            trunk.bus = cuts.solid.map(function (r) { return [[r[0], busY], [r[1], busY]]; });
            trunk.busDashed = cuts.dashed.map(function (r) { return [[r[0], busY], [r[1], busY]]; });
          }
        } else {
          var busX = first.x1 - half(level_gap);
          var py = from.y1 + half(from.y2 - from.y1);
          var lo2 = first.y1 + half(first.y2 - first.y1);
          var hi2 = last.y1 + half(last.y2 - last.y1);
          trunk.stem = [[from.x2, py], [busX, py]];
          if (lo2 !== hi2) {
            var cuts2 = busStretches(py, shown[i].map(function (c) {
              return [boxes[c].y1 + half(boxes[c].y2 - boxes[c].y1), nodes[c].edgeDashed];
            }));
            trunk.bus = cuts2.solid.map(function (r) { return [[busX, r[0]], [busX, r[1]]]; });
            trunk.busDashed = cuts2.dashed.map(function (r) { return [[busX, r[0]], [busX, r[1]]]; });
          }
        }
      }
      // Folding does not change the look of a connector: every child counts.
      trunk.stemDashed = children[i].every(function (c) { return nodes[c].edgeDashed; });
      trunks.push(trunk);
    }

    var drops = [];
    var labels = [];
    for (i = 0; i < count; i++) {
      drops.push([]);
      labels.push(null);
      if (i === 0) continue;
      var to = boxes[i];
      var anchor = [to.x1, to.y1];
      if (visible[i]) {
        var g = gap[nodes[i].depth - 1];
        if (portrait) {
          var bus = to.y1 - half(g);
          var cx = to.x1 + half(to.x2 - to.x1);
          drops[i] = [[cx, bus], [cx, to.y1]];
          anchor = [cx, half(bus + to.y1)];
        } else {
          var bus2 = to.x1 - half(g);
          var cy = to.y1 + half(to.y2 - to.y1);
          drops[i] = [[bus2, cy], [to.x1, cy]];
          anchor = [half(bus2 + to.x1), cy];
        }
      }
      if (nodes[i].edgeW > 0 || nodes[i].edgeH > 0) {
        var lx = anchor[0] - half(nodes[i].edgeW);
        var ly = anchor[1] - half(nodes[i].edgeH);
        labels[i] = { x1: lx, y1: ly, x2: lx + nodes[i].edgeW, y2: ly + nodes[i].edgeH };
      }
    }

    // The circle that folds a branch sits where the connector leaves the node.
    var toggles = boxes.map(function (box) {
      return portrait
        ? [box.x1 + half(box.x2 - box.x1), box.y2]
        : [box.x2, box.y1 + half(box.y2 - box.y1)];
    });

    var result = {
      heads: drops.map(arrowHead),
      toggles: toggles,
      width: portrait ? breadthTotal : depthTotal,
      height: portrait ? depthTotal : breadthTotal,
      visible: visible,
      boxes: boxes,
      trunks: trunks,
      drops: drops,
      labels: labels
    };
    result.links = layoutLinks(nodes, result, links);
    growForLinks(result, links || []);
    return result;
  }

  global.swimflowTree = { layoutTree: layoutTree, linkLabel: linkLabel, linkPathData: linkPathData };
  if (typeof document === 'undefined') return;

  // ---- the browser part -------------------------------------------------

  function number(element, name) { return parseInt(element.getAttribute('data-' + name), 10) || 0; }

  function pathData(points) {
    if (!points || !points.length) return '';
    return points.map(function (point, index) {
      return (index ? 'L' : 'M') + point[0] + ',' + point[1];
    }).join(' ');
  }

  // The path data of several polylines (the stretches of a bus).
  function pathsData(paths) {
    return (paths || []).map(pathData).join(' ');
  }

  function shift(element, x, y) {
    var dx = x - number(element, 'x');
    var dy = y - number(element, 'y');
    if (dx || dy) element.setAttribute('transform', 'translate(' + dx + ',' + dy + ')');
    else element.removeAttribute('transform');
  }

  function show(element, visible) {
    if (visible) element.removeAttribute('display');
    else element.setAttribute('display', 'none');
  }

  // Lay the tree of one `<g class="swimflow-tree">` out again.
  function relayout(group) {
    var svg = group.ownerSVGElement || group.closest('svg');
    var elements = Array.prototype.slice.call(group.querySelectorAll('.tree-node'));
    var nodes = elements.map(function (element) {
      var parent = element.getAttribute('data-parent');
      return {
        parent: parent ? parseInt(parent.slice(1), 10) : -1,
        depth: number(element, 'depth'),
        w: number(element, 'w'),
        h: number(element, 'h'),
        edgeW: number(element, 'edge-w'),
        edgeH: number(element, 'edge-h'),
        edgeDashed: element.getAttribute('data-edge-dashed') === '1',
        collapsed: element.getAttribute('data-collapsed') === '1'
      };
    });
    var linkElements = Array.prototype.slice.call(group.querySelectorAll('.tree-link'));
    // A link is found by its `data-link` index: the links drawn under the
    // nodes come first in the document.
    var links = [];
    linkElements.forEach(function (element) {
      links[number(element, 'link')] = {
        from: parseInt(element.getAttribute('data-from').slice(1), 10),
        to: parseInt(element.getAttribute('data-to').slice(1), 10),
        arrow: element.getAttribute('data-arrow') === '1',
        fromSide: element.getAttribute('data-from-side'),
        toSide: element.getAttribute('data-to-side'),
        angled: element.getAttribute('data-angled') === '1',
        bend: element.getAttribute('data-bend'),
        labelW: 0,
        labelH: 0
      };
    });
    Array.prototype.slice.call(group.querySelectorAll('.tree-link-label')).forEach(function (label) {
      var link = links[number(label, 'link')];
      if (link) { link.labelW = number(label, 'w'); link.labelH = number(label, 'h'); }
    });
    var result = layoutTree(nodes, group.getAttribute('data-orientation'), links);
    var foldingHidden = group.getAttribute('data-folding-hidden') === '1';

    function find(selector, index) {
      return group.querySelector(selector + '[data-for="n' + index + '"]');
    }

    elements.forEach(function (element, index) {
      var box = result.boxes[index];
      show(element, result.visible[index]);
      shift(element, box.x1, box.y1);

      var stem = find('.tree-stem', index);
      var bus = find('.tree-bus', index);
      var trunk = result.trunks[index];
      if (stem && trunk) {
        stem.setAttribute('d', pathData(trunk.stem));
        bus.setAttribute('d', pathsData(trunk.bus));
        var busDashed = find('.tree-bus-dashed', index);
        if (busDashed) busDashed.setAttribute('d', pathsData(trunk.busDashed));
      }
      var drop = find('.tree-drop', index);
      if (drop) drop.setAttribute('d', pathData(result.drops[index]));
      var head = find('.tree-head', index);
      if (head) {
        var headPoints = result.heads[index];
        head.setAttribute('d', headPoints.length ? pathData(headPoints) + ' Z' : '');
      }

      var label = find('.tree-label', index);
      if (label && result.labels[index]) {
        shift(label, result.labels[index].x1, result.labels[index].y1);
        show(label, result.visible[index]);
      }

      var toggle = find('.tree-toggle', index);
      if (toggle) {
        shift(toggle, result.toggles[index][0], result.toggles[index][1]);
        show(toggle, result.visible[index] && !foldingHidden);
        var collapsed = nodes[index].collapsed;
        var plus = toggle.querySelector('.tree-plus');
        if (plus) show(plus, collapsed);
        toggle.setAttribute('aria-label', collapsed ? 'Expand' : 'Collapse');
      }
    });

    linkElements.forEach(function (element) {
      var link = result.links[number(element, 'link')];
      show(element, link.line.length > 0);
      if (link.faded) element.setAttribute('opacity', '0.4');
      else element.removeAttribute('opacity');
      var line = element.querySelector('.tree-link-line');
      if (line) line.setAttribute('d', linkPathData(link));
      var head = element.querySelector('.tree-link-head');
      if (head) head.setAttribute('d', link.head.length ? pathData(link.head) + ' Z' : '');
    });

    // The labels are drawn above the nodes, apart from their links.
    Array.prototype.slice.call(group.querySelectorAll('.tree-link-label')).forEach(function (label) {
      var link = result.links[number(label, 'link')];
      if (!link) return;
      var box = linkLabel(link, number(label, 'w'), number(label, 'h'));
      shift(label, box.x1, box.y1);
      show(label, link.line.length > 0);
      if (link.faded) label.setAttribute('opacity', '0.4');
      else label.removeAttribute('opacity');
    });

    if (svg) {
      svg.setAttribute('width', result.width);
      svg.setAttribute('height', result.height);
      if (svg.hasAttribute('viewBox')) svg.setAttribute('viewBox', '0 0 ' + result.width + ' ' + result.height);
      for (var child = svg.firstElementChild; child; child = child.nextElementSibling) {
        if (child.tagName.toLowerCase() === 'rect') {
          child.setAttribute('width', result.width);
          child.setAttribute('height', result.height);
          break;
        }
      }
    }
  }

  function toggleNode(toggle) {
    var group = toggle.closest('.swimflow-tree');
    if (!group) return;
    var node = group.querySelector('.tree-node[data-id="' + toggle.getAttribute('data-for') + '"]');
    if (!node) return;
    node.setAttribute('data-collapsed', node.getAttribute('data-collapsed') === '1' ? '0' : '1');
    relayout(group);
  }

  // Folds (or unfolds) every branch, the ones hidden inside another branch
  // too: a node counts when it has a circle, that is when it has children.
  function setAll(group, collapsed) {
    Array.prototype.slice.call(group.querySelectorAll('.tree-toggle')).forEach(function (toggle) {
      var node = group.querySelector('.tree-node[data-id="' + toggle.getAttribute('data-for') + '"]');
      if (node) node.setAttribute('data-collapsed', collapsed ? '1' : '0');
    });
    relayout(group);
  }

  // Hides or shows every fold circle; the layout and the folds are untouched.
  function setFolding(group, visible, button) {
    if (visible) group.removeAttribute('data-folding-hidden');
    else group.setAttribute('data-folding-hidden', '1');
    relayout(group);
    if (button) {
      button.setAttribute('aria-pressed', visible ? 'true' : 'false');
      button.textContent = visible ? 'Hide folding' : 'Show folding';
    }
  }

  // The fold-all buttons live in the page bar, outside the section they act on.
  function sectionOf(element) {
    var section = element && element.closest ? element.closest('.swimflow-diagram') : null;
    if (section) return section;
    var slot = element && element.closest ? element.closest('.swimflow-toolbar-slot') : null;
    if (!slot) return null;
    var key = slot.getAttribute('data-diagram');
    return key && document.getElementById ? document.getElementById(key) : null;
  }

  document.addEventListener('click', function (event) {
    var target = event.target;
    var collapseAll = target && target.closest ? target.closest('.tree-collapse-all') : null;
    var expandAll = target && target.closest ? target.closest('.tree-expand-all') : null;
    if (collapseAll || expandAll) {
      event.preventDefault();
      var button = collapseAll || expandAll;
      var section = sectionOf(button);
      var tree = section ? section.querySelector('.swimflow-tree') : null;
      if (tree) setAll(tree, !!collapseAll);
      return;
    }
    var folding = target && target.closest ? target.closest('.tree-folding-toggle') : null;
    if (folding) {
      event.preventDefault();
      var foldingSection = sectionOf(folding);
      var foldingTree = foldingSection ? foldingSection.querySelector('.swimflow-tree') : null;
      if (foldingTree) {
        setFolding(foldingTree, foldingTree.getAttribute('data-folding-hidden') === '1', folding);
      }
      return;
    }
    var toggle = target && target.closest ? target.closest('.tree-toggle') : null;
    if (!toggle) return;
    event.preventDefault();
    toggleNode(toggle);
  });

  document.addEventListener('keydown', function (event) {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    var target = event.target;
    var toggle = target && target.closest ? target.closest('.tree-toggle') : null;
    if (!toggle) return;
    event.preventDefault();
    toggleNode(toggle);
  });
})(typeof window !== 'undefined' ? window : globalThis);
