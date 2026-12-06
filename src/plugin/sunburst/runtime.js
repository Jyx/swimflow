// Drills into a sunburst in an HTML bundle.
//
// The SVG carries every node in depth-first order with its original angles and
// radii in `data-*` attributes. Clicking a segment makes it the center and
// lays its descendants out as rings around it; clicking the center goes one
// level up. The **Reset view** button in the page bar returns to the root.
//
// The geometry helpers are the same arcs `render.rs` emits, so a segment keeps
// its shape when the view changes. Exposed on `window` for the Node harness
// (`tests/sunburst_runtime.js`).
(function (global) {
  'use strict';

  var TAU = Math.PI * 2;

  function number(element, name) {
    return parseFloat(element.getAttribute('data-' + name)) || 0;
  }

  function fmt(value) {
    if (Math.abs(value) < 0.005) return '0';
    var text = value.toFixed(2);
    while (text.endsWith('0')) text = text.slice(0, -1);
    if (text.endsWith('.')) text = text.slice(0, -1);
    return text === '-0' ? '0' : text;
  }

  // Angles are measured clockwise from the top (12 o'clock), as in render.rs.
  function point(cx, cy, radius, angle) {
    return [cx + radius * Math.sin(angle), cy - radius * Math.cos(angle)];
  }

  function pair(value) {
    return fmt(value[0]) + ',' + fmt(value[1]);
  }

  function arcPath(cx, cy, r0, r1, start, end) {
    var full = end - start >= TAU - 1e-6;
    var p0 = point(cx, cy, r1, start);
    var p1 = point(cx, cy, r1, end);
    var i1 = point(cx, cy, r0, end);
    var i0 = point(cx, cy, r0, start);
    if (full) {
      var pm = point(cx, cy, r1, start + Math.PI);
      var im = point(cx, cy, r0, start + Math.PI);
      return 'M' + pair(p0) + ' A' + fmt(r1) + ',' + fmt(r1) + ' 0 1 1 ' + pair(pm) +
        ' A' + fmt(r1) + ',' + fmt(r1) + ' 0 1 1 ' + pair(p0) + ' Z ' +
        'M' + pair(i0) + ' A' + fmt(r0) + ',' + fmt(r0) + ' 0 1 0 ' + pair(im) +
        ' A' + fmt(r0) + ',' + fmt(r0) + ' 0 1 0 ' + pair(i0) + ' Z';
    }
    var large = end - start > Math.PI ? 1 : 0;
    return 'M' + pair(p0) + ' A' + fmt(r1) + ',' + fmt(r1) + ' 0 ' + large + ' 1 ' + pair(p1) +
      ' L' + pair(i1) + ' A' + fmt(r0) + ',' + fmt(r0) + ' 0 ' + large + ' 0 ' + pair(i0) + ' Z';
  }

  // Whether a width x height box centred on (x, y) lies inside the annular
  // sector r0..r1, start..end. A port of `box_fits` in render.rs: the same
  // three rows of nine samples.
  function boxFits(cx, cy, r0, r1, start, end, x, y, width, height) {
    var span = end - start;
    var full = span >= TAU - 1e-6;
    var steps = 8;
    var rows = [y - height / 2, y, y + height / 2];
    for (var i = 0; i < rows.length; i++) {
      for (var step = 0; step <= steps; step++) {
        var dx = x - width / 2 + width * step / steps - cx;
        var dy = rows[i] - cy;
        var r = Math.sqrt(dx * dx + dy * dy);
        if (r < r0 || r > r1) return false;
        if (!full) {
          var angle = Math.atan2(dx, -dy) - start;
          angle = ((angle % TAU) + TAU) % TAU;
          if (angle > span) return false;
        }
      }
    }
    return true;
  }

  function circlePath(cx, cy, radius) {
    var right = [cx + radius, cy];
    var left = [cx - radius, cy];
    return 'M' + pair(right) + ' A' + fmt(radius) + ',' + fmt(radius) + ' 0 1 1 ' + pair(left) +
      ' A' + fmt(radius) + ',' + fmt(radius) + ' 0 1 1 ' + pair(right) + ' Z';
  }

  function nodeData(element) {
    var parent = element.getAttribute('data-parent') || '';
    return {
      el: element,
      id: element.getAttribute('data-id') || '',
      parent: parent || 'n0',
      depth: number(element, 'depth'),
      value: number(element, 'value'),
      label: element.getAttribute('data-label') || '',
      angleStart: number(element, 'angle-start'),
      angleEnd: number(element, 'angle-end'),
      r0: number(element, 'r0'),
      r1: number(element, 'r1')
    };
  }

  function shapeOf(element) {
    return element.querySelector('path') || element.querySelector('circle');
  }

  function setDisplay(element, visible) {
    if (!element) return;
    if (visible) element.removeAttribute('display');
    else element.setAttribute('display', 'none');
  }

  function labelOf(group, id) {
    return group.querySelector('.sunburst-label[data-for="' + id + '"]');
  }

  function originalCenter(node, cx, cy) {
    if (node.depth === 0) return [cx, cy];
    var radius = (node.r0 + node.r1) / 2;
    var angle = (node.angleStart + node.angleEnd) / 2;
    return point(cx, cy, radius, angle);
  }

  function moveLabel(label, x, y, node, cx, cy) {
    if (!label) return;
    var origin = originalCenter(node, cx, cy);
    var dx = x - origin[0];
    var dy = y - origin[1];
    if (Math.abs(dx) < 0.01 && Math.abs(dy) < 0.01) {
      label.removeAttribute('transform');
    } else {
      label.setAttribute('transform', 'translate(' + fmt(dx) + ',' + fmt(dy) + ')');
    }
  }

  // The width a label may take in a segment, the same rule as `draw_label`
  // in render.rs: the center gets 1.6 times its radius; a ring segment gets
  // 95% of the widest box of the label height around the label point that
  // stays inside the segment (`fit_box_width`), and only when that is at
  // least 6 pixels.
  function centerRoom(radius) {
    return { width: Math.max(radius * 1.6, 1), visible: true };
  }

  function fitBoxWidth(cx, cy, r0, r1, start, end, x, y, height) {
    if (!boxFits(cx, cy, r0, r1, start, end, x, y, 1, height)) return 0;
    var low = 1;
    var high = 2 * r1;
    for (var i = 0; i < 30; i++) {
      var middle = (low + high) / 2;
      if (boxFits(cx, cy, r0, r1, start, end, x, y, middle, height)) low = middle;
      else high = middle;
    }
    return low;
  }

  function ringRoom(cx, cy, r0, r1, start, end, x, y, height) {
    var width = fitBoxWidth(cx, cy, r0, r1, start, end, x, y, height) * 0.95;
    return { width: width, visible: width >= 6 };
  }

  // The longest truncation of the label that fits `width`, from the widths
  // the renderer measured (`data-widths`): entry i is the first i characters
  // plus "...", the last entry the whole text. `null` when not even "..."
  // fits. The browser never measures text, so the choice matches render.rs.
  function chooseText(full, widths, width) {
    var chars = Array.from(full);
    if (!chars.length || widths.length !== chars.length + 1) return null;
    if (widths[chars.length] <= width) return { text: full, width: widths[chars.length] };
    if (!(widths[0] <= width)) return null;
    var count = 0;
    for (var i = 1; i < chars.length; i++) if (widths[i] <= width) count = i;
    return {
      text: chars.slice(0, count).join('').replace(/\s+$/, '') + '...',
      width: widths[count]
    };
  }

  function widthsOf(label) {
    var raw = label.getAttribute('data-widths');
    if (!raw) return null;
    return raw.split(' ').map(parseFloat);
  }

  // Remember the text the renderer drew, so the full view gets it back.
  function remember(label, text) {
    if (label.swimflowText !== undefined) return;
    label.swimflowText = text.textContent;
    var line = label.querySelector('line');
    if (line) label.swimflowLine = [line.getAttribute('x1'), line.getAttribute('x2')];
  }

  function setText(label, text, value, width) {
    text.textContent = value;
    var line = label.querySelector('line');
    if (!line) return;
    var x = parseFloat(text.getAttribute('x')) || 0;
    line.setAttribute('x1', fmt(x - width / 2));
    line.setAttribute('x2', fmt(x + width / 2));
  }

  // Refit a label to its segment's new room. Returns whether it is shown.
  function refit(label, room) {
    var text = label.querySelector('text');
    var widths = widthsOf(label);
    var full = label.getAttribute('data-text');
    if (!text || !widths || full === null) return true;
    remember(label, text);
    if (!room.visible) return false;
    var chosen = chooseText(full, widths, room.width);
    if (chosen === null) return false;
    setText(label, text, chosen.text, chosen.width);
    return true;
  }

  function unfit(label) {
    if (!label || label.swimflowText === undefined) return;
    var text = label.querySelector('text');
    if (text) text.textContent = label.swimflowText;
    var line = label.querySelector('line');
    if (line && label.swimflowLine) {
      line.setAttribute('x1', label.swimflowLine[0]);
      line.setAttribute('x2', label.swimflowLine[1]);
    }
  }

  // The focus outline is a separate path drawn above every segment, so the
  // neighbours of a focused segment cannot cover part of it. It copies the
  // outline of the segment that has keyboard focus.
  function ringOf(group) {
    return group.querySelector('.sunburst-focus-ring');
  }

  function outlineOf(shape) {
    if (shape.tagName.toLowerCase() !== 'circle') {
      return { d: shape.getAttribute('d') || '', rule: shape.getAttribute('fill-rule') };
    }
    return {
      d: circlePath(parseFloat(shape.getAttribute('cx')) || 0,
        parseFloat(shape.getAttribute('cy')) || 0,
        parseFloat(shape.getAttribute('r')) || 0),
      rule: null
    };
  }

  function showRing(group, element) {
    var ring = ringOf(group);
    if (!ring) return;
    var shape = element ? shapeOf(element) : null;
    if (!shape || element.getAttribute('display') === 'none') {
      hideRing(group);
      return;
    }
    var outline = outlineOf(shape);
    applyPath(ring, outline.d, outline.rule === 'evenodd');
    ring.removeAttribute('display');
    group.swimflowRingFor = element;
  }

  function hideRing(group) {
    var ring = ringOf(group);
    if (ring) ring.setAttribute('display', 'none');
    group.swimflowRingFor = null;
  }

  // Keep the outline on its segment when a drill-down reshapes it.
  function syncRing(group) {
    if (group.swimflowRingFor) showRing(group, group.swimflowRingFor);
  }

  function applyPath(shape, d, full) {
    shape.setAttribute('d', d);
    if (full) shape.setAttribute('fill-rule', 'evenodd');
    else shape.removeAttribute('fill-rule');
  }

  function sectionOf(element) {
    if (!element || !element.closest) return null;
    var section = element.closest('.swimflow-diagram');
    if (section) return section;
    var slot = element.closest('.swimflow-toolbar-slot');
    if (!slot) return null;
    var key = slot.getAttribute('data-diagram');
    return key && typeof document !== 'undefined' && document.getElementById
      ? document.getElementById(key)
      : null;
  }

  function buttonOf(group) {
    var section = group.closest ? group.closest('.swimflow-diagram') : null;
    if (!section) return null;
    var button = section.querySelector('.sunburst-reset');
    if (button) return button;
    if (typeof document === 'undefined' || !document.querySelectorAll) return null;
    var key = section.getAttribute('data-diagram') || section.getAttribute('id');
    var slots = document.querySelectorAll('.swimflow-toolbar-slot');
    for (var i = 0; i < slots.length; i++) {
      if (slots[i].getAttribute('data-diagram') === key) {
        return slots[i].querySelector('.sunburst-reset');
      }
    }
    return null;
  }

  function updateButton(group, active) {
    var button = buttonOf(group);
    if (!button) return;
    if (active) button.removeAttribute('disabled');
    else button.setAttribute('disabled', '');
  }

  function restore(group, nodes, cx, cy) {
    nodes.forEach(function (node) {
      setDisplay(node.el, true);
      var label = labelOf(group, node.id);
      // A label the renderer hid as too small stays hidden until its node is
      // the center of a drilled-down view.
      if (label) {
        unfit(label);
        setDisplay(label, label.getAttribute('data-hidden') !== 'true');
      }
      var shape = shapeOf(node.el);
      if (shape) {
        if (shape.tagName.toLowerCase() === 'circle') {
          shape.setAttribute('cx', cx);
          shape.setAttribute('cy', cy);
          shape.setAttribute('r', node.r1);
        } else {
          var full = node.angleEnd - node.angleStart >= TAU - 1e-6;
          applyPath(shape, arcPath(cx, cy, node.r0, node.r1, node.angleStart, node.angleEnd), full);
        }
      }
      var center = originalCenter(node, cx, cy);
      moveLabel(label, center[0], center[1], node, cx, cy);
    });
    group.removeAttribute('data-focus');
    updateButton(group, false);
    syncRing(group);
  }

  function setFocus(group, id) {
    if (!group) return;
    var elements = Array.prototype.slice.call(group.querySelectorAll('.sunburst-node'));
    var nodes = elements.map(nodeData);
    var byId = {};
    nodes.forEach(function (node) { byId[node.id] = node; });
    var focus = byId[id] || byId.n0;
    if (!focus) return;

    var cx = number(group, 'cx');
    var cy = number(group, 'cy');
    if (focus.id === 'n0') {
      restore(group, nodes, cx, cy);
      return;
    }

    var children = {};
    nodes.forEach(function (node) {
      if (!children[node.parent]) children[node.parent] = [];
      children[node.parent].push(node);
    });
    var included = {};
    var maxRelative = 0;
    function include(node) {
      included[node.id] = true;
      maxRelative = Math.max(maxRelative, node.depth - focus.depth);
      (children[node.id] || []).forEach(include);
    }
    include(focus);

    var inner = number(group, 'inner-radius');
    var radius = number(group, 'radius');
    var ring = maxRelative > 0 ? (radius - inner) / maxRelative : 0;
    var span = focus.angleEnd - focus.angleStart;
    if (span <= 0) return;
    var labelHeight = number(group, 'label-height');

    nodes.forEach(function (node) {
      var label = labelOf(group, node.id);
      if (!included[node.id]) {
        setDisplay(node.el, false);
        setDisplay(label, false);
        return;
      }
      setDisplay(node.el, true);

      var shape = shapeOf(node.el);
      if (!shape) return;
      if (node.id === focus.id) {
        if (shape.tagName.toLowerCase() === 'circle') {
          shape.setAttribute('cx', cx);
          shape.setAttribute('cy', cy);
          shape.setAttribute('r', inner);
        } else {
          applyPath(shape, circlePath(cx, cy, inner), false);
        }
        if (label) setDisplay(label, refit(label, centerRoom(inner)));
        moveLabel(label, cx, cy, node, cx, cy);
        return;
      }

      var relative = node.depth - focus.depth;
      var start = (node.angleStart - focus.angleStart) / span * TAU;
      var end = (node.angleEnd - focus.angleStart) / span * TAU;
      var r0 = inner + (relative - 1) * ring;
      var r1 = inner + relative * ring;
      var full = end - start >= TAU - 1e-6;
      applyPath(shape, arcPath(cx, cy, r0, r1, start, end), full);
      var middle = (start + end) / 2;
      var center = point(cx, cy, (r0 + r1) / 2, middle);
      // Refit the label to the new segment with the widths the renderer
      // measured. Without them (text drawn as paths) show it only where its
      // drawn text fits, the same test the renderer used for the full view.
      if (label && label.getAttribute('data-widths')) {
        setDisplay(label, refit(label, ringRoom(cx, cy, r0, r1, start, end,
          center[0], center[1], labelHeight)));
      } else {
        var width = label ? number(label, 'text-width') : 0;
        setDisplay(label, boxFits(cx, cy, r0, r1, start, end, center[0], center[1],
          width, labelHeight));
      }
      moveLabel(label, center[0], center[1], node, cx, cy);
    });

    group.setAttribute('data-focus', focus.id);
    updateButton(group, true);
    syncRing(group);
  }

  global.swimflowSunburst = {
    setFocus: setFocus,
    arcPath: arcPath,
    boxFits: boxFits,
    circlePath: circlePath,
    chooseText: chooseText,
    showRing: showRing,
    hideRing: hideRing
  };
  if (typeof document === 'undefined') return;

  function groupOf(element) {
    return element && element.closest ? element.closest('.swimflow-sunburst') : null;
  }

  function init(group) {
    var nodes = Array.prototype.slice.call(group.querySelectorAll('.sunburst-node'));
    nodes.forEach(function (node) {
      if (node.getAttribute('data-depth') === '0') return;
      node.setAttribute('style', 'cursor:pointer');
      node.setAttribute('tabindex', '0');
      node.setAttribute('role', 'button');
      var label = labelOf(group, node.getAttribute('data-id'));
      if (!label) return;
      // A click on the text drills in like a click on the segment, but the
      // label is not a second tab stop: the segment's <title> already names
      // it for a screen reader.
      label.setAttribute('style', 'cursor:pointer');
      label.setAttribute('aria-hidden', 'true');
    });
    var focus = group.getAttribute('data-focus');
    setFocus(group, focus && focus !== 'n0' ? focus : 'n0');
  }

  function initAll() {
    if (!document.querySelectorAll) return;
    var groups = document.querySelectorAll('.swimflow-sunburst');
    for (var i = 0; i < groups.length; i++) init(groups[i]);
  }

  // Labels are drawn on top of the segments in their own groups, so a click
  // on the text has no `.sunburst-node` ancestor. Resolve it through the
  // `data-for` the renderer puts on every label group.
  function nodeOf(element) {
    if (!element || !element.closest) return null;
    var node = element.closest('.sunburst-node');
    if (node) return node;
    var label = element.closest('.sunburst-label');
    if (!label) return null;
    var group = groupOf(label);
    var id = label.getAttribute('data-for');
    if (!group || !id) return null;
    return group.querySelector('.sunburst-node[data-id="' + id + '"]');
  }

  function activate(element) {
    var node = nodeOf(element);
    if (!node) return false;
    var group = groupOf(node);
    if (!group) return false;
    var id = node.getAttribute('data-id') || '';
    var current = group.getAttribute('data-focus') || 'n0';
    if (id === current) setFocus(group, node.getAttribute('data-parent') || 'n0');
    else setFocus(group, id);
    return true;
  }

  if (document.addEventListener) {
    document.addEventListener('click', function (event) {
      var target = event.target;
      if (!target || !target.closest) return;
      var reset = target.closest('.sunburst-reset');
      if (reset) {
        event.preventDefault();
        var section = sectionOf(reset);
        var group = section ? section.querySelector('.swimflow-sunburst') : null;
        if (group) setFocus(group, 'n0');
        return;
      }
      if (target.closest('a')) return;
      if (activate(target) && event.preventDefault) event.preventDefault();
    });

    // Only keyboard focus gets the outline, like :focus-visible would.
    document.addEventListener('focusin', function (event) {
      var target = event.target;
      if (!target || !target.closest) return;
      var node = target.closest('.sunburst-node');
      var group = groupOf(node);
      if (!node || !group) return;
      var keyboard = true;
      try { keyboard = target.matches(':focus-visible'); } catch (error) { keyboard = true; }
      if (keyboard) showRing(group, node);
      else hideRing(group);
    });

    document.addEventListener('focusout', function (event) {
      var target = event.target;
      var group = target && target.closest ? groupOf(target) : null;
      if (group) hideRing(group);
    });

    document.addEventListener('keydown', function (event) {
      var target = event.target;
      if (!target || !target.closest) return;
      // Escape goes one level up from a drilled-down view.
      if (event.key === 'Escape') {
        var group = groupOf(target);
        var current = group ? group.getAttribute('data-focus') : null;
        if (!current || current === 'n0') return;
        var focused = group.querySelector('.sunburst-node[data-id="' + current + '"]');
        setFocus(group, (focused && focused.getAttribute('data-parent')) || 'n0');
        if (event.preventDefault) event.preventDefault();
        return;
      }
      if (event.key !== 'Enter' && event.key !== ' ') return;
      if (target.closest('.sunburst-reset') || target.closest('a')) return;
      if (activate(target) && event.preventDefault) event.preventDefault();
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initAll);
  } else {
    initAll();
  }
})(typeof window !== 'undefined' ? window : globalThis);
