// Hides and shows the values of a treemap in an HTML bundle, and drills into
// its containers.
//
// Drill-down: the SVG holds the whole treemap as the view `s0` and, hidden,
// one more view per container (`s<N>`, N being the container's position in
// the source tree), each laid out by the renderer on the full canvas. Clicking
// a container shows its view; clicking a leaf shows the view of the container
// the leaf sits in; clicking the top rectangle of a drilled-down view goes one
// level up. The **Reset view** button returns to `s0`.
//
// The values: the SVG contains one `.treemap-value` group per value (a `<text>` or, with
// `--text-as-paths`, one or more paths). The toolbar above the diagram has a
// `treemap-values-toggle` button. Toggling only changes the `display`
// attribute of those groups; the geometry and the zoom are untouched.
(function (global) {
  'use strict';

  // The toggle lives in the page bar, outside the section it acts on.
  function buttonOf(section, selector) {
    selector = selector || '.treemap-values-toggle';
    if (!section) return null;
    var button = section.querySelector(selector);
    if (button) return button;
    if (typeof document === 'undefined' || !document.querySelectorAll) return null;
    var slots = document.querySelectorAll('.swimflow-toolbar-slot');
    var key = section.getAttribute('data-diagram');
    for (var i = 0; i < slots.length; i++) {
      if (slots[i].getAttribute('data-diagram') === key) {
        return slots[i].querySelector(selector);
      }
    }
    return null;
  }

  function setValues(section, visible, button) {
    if (!section) return;
    var values = section.querySelectorAll('.treemap-value');
    for (var i = 0; i < values.length; i++) {
      values[i].setAttribute('display', visible ? 'inline' : 'none');
    }
    button = button || buttonOf(section);
    if (button) {
      button.setAttribute('aria-pressed', visible ? 'true' : 'false');
      button.textContent = visible ? 'Hide values' : 'Show values';
    }
  }

  function valuesVisible(section, button) {
    button = button || buttonOf(section);
    return !button || button.getAttribute('aria-pressed') !== 'false';
  }

  function toggle(section, button) {
    var visible = !valuesVisible(section, button);
    setValues(section, visible, button);
    return visible;
  }

  // The toggle lives in the page bar, outside the section it acts on.
  function sectionOf(element) {
    var section = element && element.closest ? element.closest('.swimflow-diagram') : null;
    if (section) return section;
    var slot = element && element.closest ? element.closest('.swimflow-toolbar-slot') : null;
    if (!slot) return null;
    var key = slot.getAttribute('data-diagram');
    return key && document.getElementById ? document.getElementById(key) : null;
  }

  function viewGroup(section, id) {
    return section.querySelector('.swimflow-treemap[data-view="' + id + '"]');
  }

  function currentView(section) {
    return section.swimflowView || 's0';
  }

  // Show the view `id` and hide the others. Returns whether the view exists.
  function showView(section, id, reset) {
    if (!section || !viewGroup(section, id)) return false;
    var groups = section.querySelectorAll('.swimflow-treemap');
    for (var i = 0; i < groups.length; i++) {
      var shown = groups[i].getAttribute('data-view') === id;
      if (shown) groups[i].removeAttribute('display');
      else groups[i].setAttribute('display', 'none');
    }
    section.swimflowView = id;
    reset = reset || buttonOf(section, '.treemap-reset');
    if (reset) {
      if (id === 's0') reset.setAttribute('disabled', '');
      else reset.removeAttribute('disabled');
    }
    return true;
  }

  // The view a click on `node` leads to, or `null` when there is none.
  function targetView(node) {
    var depth = node.getAttribute('data-depth');
    var source = node.getAttribute('data-source');
    var parentSource = node.getAttribute('data-parent-source');
    if (source === null) return null;
    // The top rectangle of a view: one level up.
    if (depth === '0') return parentSource ? 's' + parentSource : null;
    if (node.getAttribute('data-children') === '1') return 's' + source;
    // A leaf opens the container it sits in, unless that is the view itself.
    return depth === '1' ? null : 's' + parentSource;
  }

  function drill(section, node) {
    var id = targetView(node);
    return id !== null && showView(section, id);
  }

  if (typeof document !== 'undefined' && document.addEventListener) {
    document.addEventListener('click', function (event) {
      var target = event.target;
      if (!target || !target.closest) return;
      var reset = target.closest('.treemap-reset');
      if (reset) {
        event.preventDefault();
        showView(sectionOf(reset), 's0', reset);
        return;
      }
      var button = target.closest('.treemap-values-toggle');
      if (button) {
        event.preventDefault();
        var section = sectionOf(button);
        if (section) toggle(section, button);
        return;
      }
      // A link keeps its own behavior.
      if (target.closest('a')) return;
      var node = target.closest('.treemap-node');
      if (!node) return;
      if (drill(node.closest('.swimflow-diagram'), node) && event.preventDefault) {
        event.preventDefault();
      }
    });
  }

  global.swimflowTreemapToggle = toggle;
  global.swimflowTreemapValues = setValues;
  global.swimflowTreemapView = showView;
  global.swimflowTreemapCurrentView = currentView;
})(typeof window !== 'undefined' ? window : globalThis);
