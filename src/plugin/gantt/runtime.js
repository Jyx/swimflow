// Folds lanes, hides items and zooms the time axis of a gantt chart in an
// HTML bundle.
//
// The chart is drawn complete, and `apply()` only moves things: every row
// (`.gantt-row`) carries its first `data-y`, every bar its `data-t0` /
// `data-t1`, every tick and milestone its `data-t` and `data-x`. The vertical
// layout is "the visible rows, one below the other"; the horizontal one is the
// same formula as `Layout::x` in `layout.rs`. Nothing is laid out again, so
// applying a state twice gives the same chart and undoing it restores the
// original.
//
// * The circle in front of a lane (`.gantt-fold`) folds the lane: what is
//   inside it leaves the chart and the rows below move up. The state is
//   `data-collapsed="1"` on the lane row.
// * The cross behind a label (`.gantt-hide`) hides one item.
// * **Time -**, **Time +** and **Time 1x** (and Shift + wheel over the chart)
//   zoom the axis by doubling or halving the width of the plot; the axis shows
//   the tick level whose step is wide enough.
// * **Critical path** marks the chain of dependencies that decides the end.
//
// The state of the view lives on the section as the tokens
// `data-gantt-hidden`: `t3` (item 3 is hidden), `crit:on`, `zoom:4`. The live
// preview sends it with a download (`Diagram::apply_view`), together with the
// folded lanes.
(function (global) {
  'use strict';

  function all(scope, selector) {
    return Array.prototype.slice.call(scope.querySelectorAll(selector));
  }

  function num(element, name) {
    return parseFloat(element.getAttribute(name)) || 0;
  }

  function show(element, visible) {
    element.setAttribute('display', visible ? 'inline' : 'none');
  }

  function rootOf(section) {
    return section.querySelector('.swimflow-gantt');
  }

  function tokensOf(section) {
    var value = section.getAttribute('data-gantt-hidden');
    if (value === null) {
      var root = rootOf(section);
      value = root ? root.getAttribute('data-hidden-default') || '' : '';
    }
    return value.split(' ').filter(Boolean);
  }

  function setTokens(section, tokens) {
    section.setAttribute('data-gantt-hidden', tokens.join(' '));
  }

  function zoomOf(tokens) {
    for (var i = 0; i < tokens.length; i++) {
      if (tokens[i].indexOf('zoom:') === 0) return parseFloat(tokens[i].slice(5)) || 1;
    }
    return 1;
  }

  function withZoom(tokens, zoom) {
    var out = tokens.filter(function (t) { return t.indexOf('zoom:') !== 0; });
    if (zoom > 1) out.push('zoom:' + zoom);
    return out;
  }

  function sign(n) { return n > 0 ? 1 : n < 0 ? -1 : 0; }

  // The route of an arrow; the same as `route` in layout.rs.
  function route(x1, y1, x2, y2, rowH) {
    if (x2 >= x1 + 12) {
      var mid = x1 + 6;
      return [[x1, y1], [mid, y1], [mid, y2], [x2, y2]];
    }
    var edge = y2 >= y1 ? y1 + Math.floor(rowH / 2) : y1 - Math.floor(rowH / 2);
    return [[x1, y1], [x1 + 6, y1], [x1 + 6, edge], [x2 - 6, edge], [x2 - 6, y2], [x2, y2]];
  }

  // The path of a polyline with rounded turns; `rounded_path` in svg.rs.
  function rounded(points, radius) {
    var len = function (a, b) { return Math.max(Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1])); };
    var d = 'M' + points[0][0] + ',' + points[0][1];
    for (var i = 1; i < points.length; i++) {
      var c = points[i], p = points[i - 1], n = points[i + 1];
      var turns = false, r = 0;
      if (n) {
        var a = [sign(c[0] - p[0]), sign(c[1] - p[1])];
        var b = [sign(n[0] - c[0]), sign(n[1] - c[1])];
        turns = !(a[0] === 0 && a[1] === 0) && !(b[0] === 0 && b[1] === 0) && (a[0] !== b[0] || a[1] !== b[1]);
        r = Math.min(radius, Math.floor(len(p, c) / 2), Math.floor(len(c, n) / 2));
      }
      if (n && turns && r > 0) {
        d += ' L' + (c[0] + sign(p[0] - c[0]) * r) + ',' + (c[1] + sign(p[1] - c[1]) * r) +
          ' Q' + c[0] + ',' + c[1] + ' ' + (c[0] + sign(n[0] - c[0]) * r) + ',' + (c[1] + sign(n[1] - c[1]) * r);
      } else {
        d += ' L' + c[0] + ',' + c[1];
      }
    }
    return d;
  }

  function move(element, dx, dy) {
    element.setAttribute('transform', dx || dy ? 'translate(' + dx + ' ' + dy + ')' : '');
  }

  function apply(section) {
    var root = rootOf(section);
    if (!root) return;
    var tokens = tokensOf(section);
    var has = function (token) { return tokens.indexOf(token) >= 0; };
    var zoom = zoomOf(tokens);
    var plotX = num(root, 'data-plot-x');
    var plotW = num(root, 'data-plot-w') * zoom;
    var t0 = num(root, 'data-t0'), t1 = num(root, 'data-t1');
    var top = num(root, 'data-top'), rowH = num(root, 'data-row-h');
    var pad = num(root, 'data-pad'), right = num(root, 'data-right');
    var diamond = num(root, 'data-diamond');
    var X = function (t) { return Math.round(plotX + (t - t0) / (t1 - t0) * plotW); };

    // Which rows are drawn, and where.
    var rows = all(section, '.gantt-row');
    var folded = {};
    for (var i = 0; i < rows.length; i++) {
      if (rows[i].getAttribute('data-kind') === 'lane' && rows[i].getAttribute('data-collapsed') === '1') {
        folded[rows[i].getAttribute('data-id')] = true;
      }
    }
    var lanesOf = function (row) { return (row.getAttribute('data-lanes') || '').split(' ').filter(Boolean); };
    var live = {};
    var extent = {};
    var shown = {};
    for (var j = 0; j < rows.length; j++) {
      var id = rows[j].getAttribute('data-id');
      var chain = lanesOf(rows[j]);
      var inside = chain.some(function (lane) { return folded[lane]; });
      var item = rows[j].getAttribute('data-kind') !== 'lane';
      shown[id] = !inside && !(item && has(id));
      // A lane stays while it holds an item that is not hidden, folded or not.
      if (item && !has(id)) {
        var a0 = num(rows[j], 'data-t0'), a1 = num(rows[j], 'data-t1');
        chain.forEach(function (lane) {
          live[lane] = true;
          var e = extent[lane];
          if (!e) extent[lane] = [a0, a1];
          else { e[0] = Math.min(e[0], a0); e[1] = Math.max(e[1], a1); }
        });
      }
    }
    var y = {};
    var count = 0;
    for (var k = 0; k < rows.length; k++) {
      var rid = rows[k].getAttribute('data-id');
      var isLane = rows[k].getAttribute('data-kind') === 'lane';
      var visible = shown[rid] && (!isLane || live[rid]);
      shown[rid] = visible;
      show(rows[k], visible);
      if (!visible) continue;
      y[rid] = top + count * rowH;
      move(rows[k], 0, y[rid] - num(rows[k], 'data-y'));
      count++;
      // The circle of a folded lane shows a `+`.
      var plus = rows[k].querySelector('line.gantt-plus');
      if (plus) show(plus, !!folded[rid]);
    }
    var fullW = plotX + plotW - pad;
    var stripes = all(section, '.gantt-stripe');
    for (var s = 0; s < stripes.length; s++) {
      var sid = stripes[s].getAttribute('data-row');
      show(stripes[s], !!shown[sid]);
      if (shown[sid]) move(stripes[s], 0, y[sid] - num(stripes[s], 'data-y'));
      stripes[s].setAttribute('width', fullW);
    }
    var bottom = top + count * rowH;

    // Along the axis.
    var bars2 = all(section, '.gantt-bar');
    var info = {};
    for (var b = 0; b < bars2.length; b++) {
      var bar = bars2[b];
      var bid = bar.getAttribute('data-id');
      if (bar.getAttribute('data-t0') !== null) {
        var x1 = X(num(bar, 'data-t0')), x2 = Math.max(X(num(bar, 'data-t1')), x1 + 2);
        var rect = bar.querySelector('rect.gantt-rect');
        if (rect) { rect.setAttribute('x', x1); rect.setAttribute('width', x2 - x1); }
        var progress = bar.querySelector('rect.gantt-progress');
        if (progress) {
          progress.setAttribute('x', x1);
          progress.setAttribute('width', Math.round((x2 - x1) * num(progress, 'data-p') / 100));
        }
        info[bid] = { start: x1, end: x2, reachStart: 0, reachEnd: 0 };
      } else {
        var mx = X(num(bar, 'data-t'));
        move(bar, mx - num(bar, 'data-x'), 0);
        info[bid] = { start: mx, end: mx, reachStart: diamond, reachEnd: diamond };
      }
    }
    var spans = all(section, '.gantt-span');
    for (var p = 0; p < spans.length; p++) {
      // The bar of a lane covers the items that are still there.
      var ext = extent[spans[p].getAttribute('data-lane')];
      var sx1 = X(ext ? ext[0] : num(spans[p], 'data-t0'));
      var sx2 = Math.max(X(ext ? ext[1] : num(spans[p], 'data-t1')), sx1 + 2);
      spans[p].setAttribute('x', sx1);
      spans[p].setAttribute('width', sx2 - sx1);
    }

    // The ticks: the first level whose step is wide enough.
    var levels = all(section, '.gantt-level');
    var chosen = levels.length - 1;
    for (var q = 0; q < levels.length; q++) {
      if (num(levels[q], 'data-step') * plotW / (t1 - t0) >= num(root, 'data-tick')) { chosen = q; break; }
    }
    for (var m = 0; m < levels.length; m++) {
      show(levels[m], m === chosen);
      if (m !== chosen) continue;
      var ticks = levels[m].querySelectorAll('.gantt-tick');
      for (var n = 0; n < ticks.length; n++) {
        move(ticks[n], X(num(ticks[n], 'data-t')) - num(ticks[n], 'data-x'), 0);
        var grid = ticks[n].querySelector('line');
        if (grid) grid.setAttribute('y2', bottom);
      }
    }

    // The arrows follow their bars.
    var links = all(section, '.gantt-link');
    for (var l = 0; l < links.length; l++) {
      var from = links[l].getAttribute('data-from'), to = links[l].getAttribute('data-to');
      var ok = shown[from] && shown[to] && info[from] && info[to];
      show(links[l], !!ok);
      if (!ok) continue;
      var ax = info[from].end + info[from].reachEnd, bx = info[to].start - info[to].reachStart;
      var points = route(ax, y[from] + rowH / 2, bx, y[to] + rowH / 2, rowH);
      var path = links[l].querySelector('path');
      if (path) path.setAttribute('d', rounded(points, 4));
      var head = links[l].querySelector('polygon');
      var ey = y[to] + rowH / 2;
      if (head) head.setAttribute('points', bx + ',' + ey + ' ' + (bx - 6) + ',' + (ey - 3) + ' ' + (bx - 6) + ',' + (ey + 3));
    }

    // The frame and the canvas.
    var band = section.querySelector('.gantt-axis-bg');
    if (band) band.setAttribute('width', fullW);
    var outline = section.querySelector('.gantt-outline');
    if (outline) {
      outline.setAttribute('width', fullW);
      outline.setAttribute('height', bottom - num(root, 'data-axis-y'));
    }
    var divider = section.querySelector('.gantt-divider');
    if (divider) divider.setAttribute('y2', bottom);
    var width = plotX + plotW + right, height = bottom + pad;
    var svg = root.closest ? root.closest('svg') : null;
    if (svg) {
      var background = null;
      var rects = svg.querySelectorAll('rect');
      for (var r = 0; r < rects.length; r++) {
        if (rects[r].getAttribute('data-bg') === '1' ||
            (num(rects[r], 'x') === 0 && num(rects[r], 'y') === 0 && num(rects[r], 'width') === num(root, 'data-width') &&
             rects[r].getAttribute('fill') === '#ffffff')) { background = rects[r]; break; }
      }
      if (background) {
        background.setAttribute('data-bg', '1');
        background.setAttribute('width', width);
        background.setAttribute('height', height);
      }
      svg.setAttribute('viewBox', '0 0 ' + width + ' ' + height);
      svg.setAttribute('width', width);
      svg.setAttribute('height', height);
    }

    if (has('crit:on')) section.setAttribute('data-gantt-critical', '1');
    else section.removeAttribute('data-gantt-critical');
    var slot = toolbarOf(section);
    var critical = slot ? slot.querySelector('.gantt-critical') : null;
    if (critical) {
      if (has('crit:on')) critical.setAttribute('data-on', '1');
      else critical.removeAttribute('data-on');
    }
  }

  function toolbarOf(section) {
    var key = section.getAttribute('data-diagram');
    if (!key || typeof document === 'undefined' || !document.querySelectorAll) return null;
    var slots = all(document, '.swimflow-toolbar-slot');
    for (var i = 0; i < slots.length; i++) if (slots[i].getAttribute('data-diagram') === key) return slots[i];
    return null;
  }

  function toggleToken(section, token) {
    var tokens = tokensOf(section);
    var at = tokens.indexOf(token);
    if (at >= 0) tokens.splice(at, 1);
    else tokens.push(token);
    setTokens(section, tokens);
    apply(section);
  }

  function setAllFolded(section, folded) {
    var lanes = all(section, '.gantt-lane');
    for (var i = 0; i < lanes.length; i++) {
      if (folded) lanes[i].setAttribute('data-collapsed', '1');
      else lanes[i].removeAttribute('data-collapsed');
    }
    apply(section);
  }

  function showAll(section) {
    var tokens = tokensOf(section).filter(function (t) { return !/^t\d+$/.test(t); });
    setTokens(section, tokens);
    apply(section);
  }

  // Zoom the time axis to `zoom` (1 shows the whole range). Past 1 the chart is
  // wider than the window, so the page zoom leaves "fit" for 100%.
  function setZoom(section, zoom) {
    var root = rootOf(section);
    if (!root) return;
    var max = num(root, 'data-max-zoom') || 32;
    zoom = Math.max(1, Math.min(max, zoom));
    var before = zoomOf(tokensOf(section));
    setTokens(section, withZoom(tokensOf(section), zoom));
    apply(section);
    // Only leaving or reaching 1 changes the page zoom.
    if ((zoom > 1) === (before > 1) || typeof document === 'undefined' || !document.querySelector) return;
    var button = document.querySelector('.swimflow-zoom button[data-zoom="' + (zoom > 1 ? 'reset' : 'fit') + '"]');
    if (button && button.click) button.click();
  }

  function zoomBy(section, factor) {
    setZoom(section, zoomOf(tokensOf(section)) * factor);
  }

  // The controls live in the page bar, outside the section they act on.
  function sectionOf(element) {
    var section = element && element.closest ? element.closest('.swimflow-diagram') : null;
    if (section) return section;
    var slot = element && element.closest ? element.closest('.swimflow-toolbar-slot') : null;
    if (!slot) return null;
    var key = slot.getAttribute('data-diagram');
    return key && document.getElementById ? document.getElementById(key) : null;
  }

  if (typeof document !== 'undefined' && document.addEventListener) {
    document.addEventListener('click', function (event) {
      var target = event.target;
      if (!target || !target.closest) return;
      var section = sectionOf(target);
      if (!section) return;
      var handled = true;
      var fold = target.closest('.gantt-fold');
      var hide = target.closest('.gantt-hide');
      if (fold) {
        var row = fold.closest('.gantt-row');
        if (row.getAttribute('data-collapsed') === '1') row.removeAttribute('data-collapsed');
        else row.setAttribute('data-collapsed', '1');
        apply(section);
      } else if (hide) {
        toggleToken(section, hide.getAttribute('data-toggle'));
      } else if (target.closest('.gantt-collapse-all')) {
        setAllFolded(section, true);
      } else if (target.closest('.gantt-expand-all')) {
        setAllFolded(section, false);
      } else if (target.closest('.gantt-show-all')) {
        showAll(section);
      } else if (target.closest('.gantt-time-in')) {
        zoomBy(section, 2);
      } else if (target.closest('.gantt-time-out')) {
        zoomBy(section, 0.5);
      } else if (target.closest('.gantt-time-reset')) {
        setZoom(section, 1);
      } else if (target.closest('.gantt-critical')) {
        toggleToken(section, 'crit:on');
      } else {
        handled = false;
      }
      if (handled && event.preventDefault) event.preventDefault();
    });

    // Fold the lanes the source starts folded, and wire Shift + wheel.
    if (document.querySelectorAll) {
      var sections = all(document, '.swimflow-diagram');
      for (var i = 0; i < sections.length; i++) {
        if (!rootOf(sections[i])) continue;
        apply(sections[i]);
        if (sections[i].addEventListener) {
          sections[i].addEventListener('wheel', (function (section) {
            return function (event) {
              if (!event.shiftKey) return;
              event.preventDefault();
              if (event.stopPropagation) event.stopPropagation();
              var delta = event.deltaY || event.deltaX || 0;
              if (delta) zoomBy(section, delta < 0 ? 2 : 0.5);
            };
          })(sections[i]), { passive: false });
        }
      }
    }
  }

  global.swimflowGanttApply = apply;
  global.swimflowGanttZoom = setZoom;
})(typeof window !== 'undefined' ? window : globalThis);
