'use strict';
// DOM harness for the gantt runtime (src/plugin/gantt/runtime.js).
//
// The section is parsed into the small fake DOM shared with the tree
// harnesses and the real runtime is run against it: a lane that starts folded,
// the fold circle, the hide cross, the time zoom and the critical path.
//
// Usage: node tests/gantt_runtime.js <section.html>

const fs = require('fs');
const path = require('path');
const vm = require('vm');
const { parseMarkup } = require('./tree_fake_dom.js');

const sectionPath = process.argv[2];
if (!sectionPath) {
  console.error('usage: node gantt_runtime.js <section.html>');
  process.exit(2);
}

const documentRoot = parseMarkup(fs.readFileSync(sectionPath, 'utf8'));
const section = documentRoot.querySelectorAll('.swimflow-diagram')[0];
const slot = documentRoot.querySelector('.swimflow-toolbar-slot');
if (!section || !slot) {
  console.error('the fixture needs a section and a toolbar slot');
  process.exit(2);
}
const svg = section.querySelector('svg');
const root = section.querySelector('.swimflow-gantt');
const original = svg.getAttribute('viewBox').split(' ').map(Number);

const listeners = {};
const zoomClicks = [];
const sandbox = {
  document: {
    addEventListener: (type, fn) => { listeners[type] = fn; },
    getElementById: (id) => (id === section.getAttribute('id') ? section : null),
    querySelectorAll: (selector) => documentRoot.querySelectorAll(selector),
    // The page zoom buttons are not part of the fixture: record the clicks.
    querySelector: (selector) => {
      const m = selector.match(/data-zoom="(\w+)"/);
      return m ? { click: () => zoomClicks.push(m[1]) } : null;
    },
  },
  console,
};
sandbox.globalThis = sandbox;
sandbox.window = sandbox;
vm.createContext(sandbox);
vm.runInContext(
  fs.readFileSync(path.join(__dirname, '..', 'src', 'plugin', 'gantt', 'runtime.js'), 'utf8'),
  sandbox
);

let failures = 0;
function same(what, actual, expected) {
  if (String(actual) !== String(expected)) {
    failures++;
    console.error(`MISMATCH ${what}: ${actual} != ${expected}`);
  }
}
const num = (el, name) => parseFloat(el.getAttribute(name)) || 0;
const one = (selector) => {
  const found = section.querySelector(selector);
  if (!found) { console.error('missing ' + selector); process.exit(2); }
  return found;
};
const row = (id) => one(`.gantt-row[data-id="${id}"]`);
const dy = (el) => {
  const m = (el.getAttribute('transform') || '').match(/translate\(-?[\d.]+ (-?[\d.]+)\)/);
  return m ? Number(m[1]) : 0;
};
const click = (target) => {
  let handled = false;
  listeners.click({ target, preventDefault() { handled = true; } });
  return handled;
};
const rowH = num(root, 'data-row-h');
const plotX = num(root, 'data-plot-x');
const plotW = num(root, 'data-plot-w');
const t0 = num(root, 'data-t0');
const t1 = num(root, 'data-t1');
const right = num(root, 'data-right');
const X = (t, zoom) => Math.round(plotX + (t - t0) / (t1 - t0) * plotW * zoom);
const viewBox = () => svg.getAttribute('viewBox').split(' ').map(Number);

// The lane that starts folded (l1) loses its item, and what is below moves up.
same('folded item hidden', row('t2').getAttribute('display'), 'none');
same('folded lane shown', row('l1').getAttribute('display'), 'inline');
same('row below moves up', dy(row('t3')), -rowH);
same('rows above stay', dy(row('t1')), 0);
same('canvas shorter', viewBox()[3], original[3] - rowH);
same('plus shown on the folded lane', row('l1').querySelector('line.gantt-plus').getAttribute('display'), 'inline');
same('plus hidden on an open lane', row('l0').querySelector('line.gantt-plus').getAttribute('display'), 'none');

// The circle of l1 unfolds it.
if (!click(one('.gantt-fold[data-toggle="l1"]'))) { console.error('the fold click was not handled'); process.exit(1); }
same('unfolded item shown', row('t2').getAttribute('display'), 'inline');
same('row back', dy(row('t3')), 0);
same('canvas restored', viewBox().join(' '), original.join(' '));
same('lane state cleared', row('l1').getAttribute('data-collapsed'), null);

// Hiding t1 removes its row and its arrow; the rows below move up.
click(one('.gantt-hide[data-toggle="t1"]'));
same('hidden tokens', section.getAttribute('data-gantt-hidden'), 't1');
same('t1 hidden', row('t1').getAttribute('display'), 'none');
same('t2 moves up', dy(row('l1')), -rowH);
same('arrow into t1 hidden', one('.gantt-link[data-to="t1"]').getAttribute('display'), 'none');
same('arrow from t1 hidden', one('.gantt-link[data-from="t1"]').getAttribute('display'), 'none');
same('other arrows stay', one('.gantt-link[data-from="t0"]') === null, false);
// The bar of the lane only reaches what is left in it.
const spanOf = (lane) => one('.gantt-span[data-lane="' + lane + '"]');
const narrow = num(spanOf('l0'), 'width');
click(slot.querySelector('.gantt-show-all'));
same('lane bar grows back', num(spanOf('l0'), 'width'), narrow * 2);
same('show all', section.getAttribute('data-gantt-hidden'), '');
same('t1 back', row('t1').getAttribute('display'), 'inline');

// The time zoom doubles the plot: bars, ticks and the canvas follow.
click(slot.querySelector('.gantt-time-in'));
same('zoom token', section.getAttribute('data-gantt-hidden'), 'zoom:2');
const bar = one('.gantt-bar[data-id="t1"]');
same('bar x at 2x', num(bar.querySelector('rect.gantt-rect'), 'x'), X(num(bar, 'data-t0'), 2));
same('canvas wider', viewBox()[2], plotX + plotW * 2 + right);
same('page zoom leaves fit', zoomClicks.join(), 'reset');
click(slot.querySelector('.gantt-time-in'));
same('zoom token 4x', section.getAttribute('data-gantt-hidden'), 'zoom:4');
const levels = section.querySelectorAll('.gantt-level');
const shown = levels.filter((l) => l.getAttribute('display') === 'inline');
same('one tick level shown', shown.length, 1);
const chosen = shown[0];
same('the step is wide enough', num(chosen, 'data-step') * plotW * 4 / (t1 - t0) >= num(root, 'data-tick'), true);
const tick = chosen.querySelectorAll('.gantt-tick')[1];
const tickMove = (tick.getAttribute('transform') || '').match(/translate\((-?[\d.]+) 0\)/);
same('tick follows the axis', Number(tickMove ? tickMove[1] : 0), X(num(tick, 'data-t'), 4) - num(tick, 'data-x'));
click(slot.querySelector('.gantt-time-out'));
same('zoom token 2x again', section.getAttribute('data-gantt-hidden'), 'zoom:2');
click(slot.querySelector('.gantt-time-reset'));
same('zoom reset', section.getAttribute('data-gantt-hidden'), '');
same('page zoom back to fit', zoomClicks.join(), 'reset,fit');
same('canvas back', viewBox()[2], original[2]);

// The critical path.
click(slot.querySelector('.gantt-critical'));
same('critical token', section.getAttribute('data-gantt-hidden'), 'crit:on');
same('critical marker', section.getAttribute('data-gantt-critical'), '1');
same('button pressed', slot.querySelector('.gantt-critical').getAttribute('data-on'), '1');
click(slot.querySelector('.gantt-critical'));
same('critical marker cleared', section.getAttribute('data-gantt-critical'), null);

// Collapse all and expand all.
click(slot.querySelector('.gantt-collapse-all'));
same('l0 folded', row('l0').getAttribute('data-collapsed'), '1');
same('t0 gone', row('t0').getAttribute('display'), 'none');
same('milestone moved up to the lanes', dy(row('t3')), -3 * rowH);
click(slot.querySelector('.gantt-expand-all'));
same('t0 back', row('t0').getAttribute('display'), 'inline');
same('canvas after expand all', viewBox().join(' '), original.join(' '));

if (failures) { console.error(failures + ' mismatches'); process.exit(1); }
console.log('ok');
