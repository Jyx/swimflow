'use strict';
// DOM harness for the sunburst drill-down (src/plugin/sunburst/runtime.js).
//
// The section is parsed into the small fake DOM shared with the tree
// harnesses and the real runtime is run against it. Clicking a segment makes
// it the center, clicking the center goes up, and the Reset view button
// returns to the root.
//
// Usage: node tests/sunburst_runtime.js <section.html>

const fs = require('fs');
const path = require('path');
const vm = require('vm');
const { parseMarkup } = require('./tree_fake_dom.js');

const sectionPath = process.argv[2];
if (!sectionPath) {
  console.error('usage: node sunburst_runtime.js <section.html>');
  process.exit(2);
}

const documentRoot = parseMarkup(fs.readFileSync(sectionPath, 'utf8'));
const section = documentRoot.querySelectorAll('.swimflow-diagram')[0];
if (!section) {
  console.error('the fixture has no .swimflow-diagram section');
  process.exit(2);
}
const group = section.querySelector('.swimflow-sunburst');
if (!group) {
  console.error('the fixture has no .swimflow-sunburst group');
  process.exit(2);
}

const listeners = {};
const document = {
  readyState: 'complete',
  addEventListener: (type, fn) => { listeners[type] = fn; },
  querySelectorAll: (selector) => documentRoot.querySelectorAll(selector),
  getElementById: (id) => documentRoot.querySelectorAll('.swimflow-diagram')
    .find((element) => element.getAttribute('id') === id) || null,
};
const sandbox = { document, console };
sandbox.globalThis = sandbox;
sandbox.window = sandbox;
vm.createContext(sandbox);
vm.runInContext(
  fs.readFileSync(path.join(__dirname, '..', 'src', 'plugin', 'sunburst', 'runtime.js'), 'utf8'),
  sandbox
);

let failures = 0;
function same(what, actual, expected) {
  if (String(actual) !== String(expected)) {
    failures++;
    console.error(`MISMATCH ${what}: ${actual} != ${expected}`);
  }
}
function node(label) {
  return section.querySelectorAll('.sunburst-node')
    .find((element) => element.getAttribute('data-label') === label);
}
function click(target) {
  let prevented = false;
  listeners.click({ target, preventDefault() { prevented = true; } });
  if (!prevented) {
    failures++;
    console.error('the click was not handled');
  }
}
const hidden = (element) => element.getAttribute('display') === 'none';
const label = (element) => section.querySelectorAll('.sunburst-label')
  .find((entry) => entry.getAttribute('data-for') === element.getAttribute('data-id'));
const reset = documentRoot.querySelector('.sunburst-reset');

const code = node('Code');
const assets = node('Assets');
const rust = node('Rust');
const images = node('Images');
const tiny = node('Tiny');
if (!code || !assets || !rust || !images || !tiny) {
  console.error('the fixture is missing one of the test nodes');
  process.exit(2);
}

// The runtime's fit test agrees with the renderer: every label the renderer
// drew in the full view passes `boxFits` at its own segment.
{
  const api = sandbox.swimflowSunburst;
  const num = (element, name) => parseFloat(element.getAttribute('data-' + name)) || 0;
  const cx = num(group, 'cx');
  const cy = num(group, 'cy');
  const height = num(group, 'label-height');
  same('label height is set', height > 0, true);
  let checked = 0;
  for (const entry of section.querySelectorAll('.sunburst-node')) {
    if (entry.getAttribute('data-depth') === '0') continue;
    const text = label(entry);
    if (!text || text.getAttribute('data-hidden') === 'true') continue;
    const start = num(entry, 'angle-start');
    const end = num(entry, 'angle-end');
    const r0 = num(entry, 'r0');
    const r1 = num(entry, 'r1');
    const middle = (start + end) / 2;
    const radius = (r0 + r1) / 2;
    const x = cx + radius * Math.sin(middle);
    const y = cy - radius * Math.cos(middle);
    same(`label of ${entry.getAttribute('data-label')} fits`,
      api.boxFits(cx, cy, r0, r1, start, end, x, y, num(text, 'text-width'), height), true);
    checked++;
  }
  same('labels were checked', checked > 0, true);
  // A box wider than the whole chart never fits.
  same('a huge box does not fit', api.boxFits(cx, cy, 10, 20, 0, 1, cx, cy - 15, 1000, 4), false);
}

// The initial view is the whole diagram and the button is disabled.
same('initial focus', group.getAttribute('data-focus'), null);
same('initial reset disabled', reset.getAttribute('disabled'), '');
same('initial Code visible', hidden(code), false);
// A segment too small for a label keeps a hidden label. Focusing it makes
// that label visible, and leaving the focus hides it again.
same('Tiny label is hidden', hidden(label(tiny)), true);
click(tiny);
same('focused on Tiny', group.getAttribute('data-focus'), tiny.getAttribute('data-id'));
same('Tiny label is visible when focused', hidden(label(tiny)), false);
same('Tiny label says what it is', label(tiny).getAttribute('data-for'), tiny.getAttribute('data-id'));
click(label(tiny).querySelector('text'));
same('back at the root from Tiny', group.getAttribute('data-focus'), null);
same('Tiny label is hidden again', hidden(label(tiny)), true);

// Clicking Code makes it the center and shows its child; the other branch is
// hidden.
click(code);
same('focused on Code', group.getAttribute('data-focus'), code.getAttribute('data-id'));
same('Code stays visible', hidden(code), false);
same('Rust stays visible', hidden(rust), false);
same('Assets is hidden', hidden(assets), true);
same('Images is hidden', hidden(images), true);
same('reset is enabled', reset.getAttribute('disabled'), null);
same('Code is a circle', code.querySelector('path').getAttribute('d').startsWith('M'), true);

// Clicking the center goes back to the parent (the root).
click(code);
same('back at the root', group.getAttribute('data-focus'), null);
same('Assets is visible again', hidden(assets), false);
same('reset is disabled again', reset.getAttribute('disabled'), '');

// The label is part of the chart: clicking its text drills in exactly like
// clicking the segment, and clicking the centered label goes back up.
const codeLabel = label(code);
if (!codeLabel || !codeLabel.querySelector('text')) {
  console.error('the fixture is missing the Code label');
  process.exit(2);
}
same('label style', codeLabel.getAttribute('style'), 'cursor:pointer');
same('label is not a tab stop', codeLabel.getAttribute('tabindex'), null);
same('label is hidden from screen readers', codeLabel.getAttribute('aria-hidden'), 'true');
same('segment is a tab stop', code.getAttribute('tabindex'), '0');
same('segment is a button', code.getAttribute('role'), 'button');
click(codeLabel.querySelector('text'));
same('label click focuses Code', group.getAttribute('data-focus'), code.getAttribute('data-id'));
click(label(code).querySelector('text'));
same('label click on the center goes up', group.getAttribute('data-focus'), null);

// The keyboard: Enter drills in, Escape goes one level up per press.
function key(name, target) {
  let prevented = false;
  listeners.keydown({ key: name, target, preventDefault() { prevented = true; } });
  return prevented;
}
same('Enter is handled', key('Enter', images), true);
same('Enter focuses Images', group.getAttribute('data-focus'), images.getAttribute('data-id'));
same('Escape is handled', key('Escape', images), true);
same('Escape goes up to Assets', group.getAttribute('data-focus'), assets.getAttribute('data-id'));
key('Escape', assets);
same('Escape goes up to the root', group.getAttribute('data-focus'), null);
same('Escape at the root is ignored', key('Escape', assets), false);

// Drill into Images and use the toolbar button to return to the initial view.
click(images);
same('focused on Images', group.getAttribute('data-focus'), images.getAttribute('data-id'));
same('Code is hidden', hidden(code), true);
same('Assets is hidden', hidden(assets), true);
let prevented = false;
listeners.click({ target: reset, preventDefault() { prevented = true; } });
same('reset click handled', prevented, true);
same('reset returns to the root', group.getAttribute('data-focus'), null);
same('Code is visible again', hidden(code), false);
same('reset is disabled after reset', reset.getAttribute('disabled'), '');

// A label shortened in the full view gets its whole text back when a
// drill-down gives its segment the whole ring, and the full view restores
// the shortened text.
const docs = node('Docs');
const config = node('Configuration reference');
if (!docs || !config) {
  console.error('the fixture is missing the Docs branch');
  process.exit(2);
}
const configText = () => label(config).querySelector('text').textContent;
const shortened = configText();
same('Configuration is shortened at first', shortened.endsWith('...'), true);
click(docs);
same('Configuration is visible in Docs', hidden(label(config)), false);
same('Configuration has its whole text in Docs', configText(), 'Configuration reference');
click(reset);
same('Configuration is shortened again', configText(), shortened);

// The focus outline is a separate path above every segment that copies the
// focused segment's outline, follows it through a drill-down and goes away
// with the focus.
const ring = group.querySelector('.sunburst-focus-ring');
if (!ring) {
  console.error('the fixture has no focus ring');
  process.exit(2);
}
const shapeD = (element) => element.querySelector('path').getAttribute('d');
same('the ring starts hidden', hidden(ring), true);
const nodes = group.children.filter((child) => (child.getAttribute('class') || '').includes('sunburst-node'));
same('the ring is drawn after every segment',
  group.children.indexOf(ring) > group.children.indexOf(nodes[nodes.length - 1]), true);
listeners.focusin({ target: docs });
same('the ring is shown on focus', hidden(ring), false);
same('the ring follows the segment', ring.getAttribute('d'), shapeD(docs));
click(docs);
same('the ring follows a drill-down', ring.getAttribute('d'), shapeD(docs));
click(reset);
same('the ring follows a reset', ring.getAttribute('d'), shapeD(docs));
listeners.focusout({ target: docs });
same('the ring is hidden on blur', hidden(ring), true);

// The choice uses the widths the renderer measured, never the browser.
const api = sandbox.swimflowSunburst;
same('whole text fits', api.chooseText('abc', [3, 4, 5, 6], 6).text, 'abc');
same('a prefix fits', api.chooseText('abc', [3, 4, 5, 6], 5.5).text, 'ab...');
same('only dots fit', api.chooseText('abc', [3, 4, 5, 6], 3).text, '...');
same('nothing fits', api.chooseText('abc', [3, 4, 5, 6], 2), null);
same('a space before the dots is dropped', api.chooseText('a bc', [3, 4, 5, 6, 9], 5.5).text, 'a...');

if (failures > 0) process.exit(1);
console.log('sunburst runtime OK');
