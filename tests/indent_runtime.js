'use strict';
// Regression harness for the editor's auto-indentation.
//
// The indent logic is inlined in the app shell (see `src/server/web.rs`) and
// exposed on `window.swimflowIndent`. This harness extracts that script and
// checks Enter, closing brackets, Tab / Shift+Tab and the whole-file
// re-indent without a DOM. A `|` in a case marks the cursor; `<` and `>`
// mark a selection.
//
// Usage: node tests/indent_runtime.js <shell.html>

const fs = require('fs');
const vm = require('vm');

const { bodyOf } = require('./shell_body.js');

const path = process.argv[2];
if (!path) {
  console.error('usage: node indent_runtime.js <shell.html>');
  process.exit(2);
}

const html = bodyOf(fs.readFileSync(path, 'utf8'));
const scripts = Array.from(html.matchAll(/<script>([\s\S]*?)<\/script>/g), (m) => m[1]);
const source = scripts.find((script) => script.includes('swimflowIndent'));
if (!source) {
  console.error('could not find the indent script');
  process.exit(2);
}

const sandbox = { window: {} };
vm.runInNewContext(source, sandbox);
const indent = sandbox.window.swimflowIndent;
if (!indent || typeof indent.reindent !== 'function') {
  console.error('window.swimflowIndent is not available');
  process.exit(2);
}

let failures = 0;
function check(condition, message) {
  if (!condition) {
    failures += 1;
    console.error('FAIL: ' + message);
  }
}

// Split a marked case into its text and selection.
function parse(marked) {
  if (marked.includes('|')) {
    const at = marked.indexOf('|');
    return { text: marked.replace('|', ''), start: at, end: at };
  }
  const start = marked.indexOf('<');
  const end = marked.indexOf('>') - 1;
  return { text: marked.replace('<', '').replace('>', ''), start, end };
}

function mark(result) {
  if (!result) return null;
  const { text, start, end } = result;
  if (start === end) return text.slice(0, start) + '|' + text.slice(start);
  return text.slice(0, start) + '<' + text.slice(start, end) + '>' + text.slice(end);
}

function expect(name, run, before, after) {
  const input = parse(before);
  const got = mark(run(input.text, input.start, input.end));
  check(got === after, name + ':\n  want ' + JSON.stringify(after) + '\n  got  ' + JSON.stringify(got));
}

const enter = (type) => (text, start, end) => indent.enter(text, start, end, type);

// --- Enter -----------------------------------------------------------------
expect('Enter keeps the indentation', enter('activity'),
  'diagram {\n  A -> B;|\n}', 'diagram {\n  A -> B;\n  |\n}');
expect('Enter after { adds a level', enter('activity'),
  'diagram {|', 'diagram {\n  |');
expect('Enter between {} splits the block', enter('activity'),
  '  lane x {|}', '  lane x {\n    |\n  }');
expect('Enter after [ adds a level', enter('activity'),
  'A [|', 'A [\n  |');
expect('Enter ignores a { in a comment', enter('activity'),
  'A; // {|', 'A; // {\n|');
expect('Enter ignores a { in a string', enter('activity'),
  'A [label = "{"];|', 'A [label = "{"];\n|');
expect('Enter drops spaces after the cursor', enter('activity'),
  '  A;|   B;', '  A;\n  |B;');
expect('Enter replaces a selection', enter('activity'),
  '  A<xyz>', '  A\n  |');
expect('Enter after a sequence frame keyword adds a level', enter('sequence'),
  '  loop "retry"|', '  loop "retry"\n    |');
expect('Enter after else adds a level', enter('sequence'),
  '  else "no"|', '  else "no"\n    |');
expect('a frame keyword means nothing outside a sequence', enter('activity'),
  'loop|', 'loop\n|');

// --- closing brackets ------------------------------------------------------
expect('} at the start of a line moves out a level', (t, s, e) => indent.close(t, s, e, '}'),
  'a {\n  b;\n  |', 'a {\n  b;\n}|');
check(indent.close('  x |', 4, 4, '}') === null, '} after text is typed as usual');
expect('] moves out a level too', (t, s, e) => indent.close(t, s, e, ']'),
  'A [\n    |', 'A [\n  ]|');

// --- Tab / Shift+Tab -------------------------------------------------------
expect('Tab inserts two spaces', indent.tab, 'a|b', 'a  |b');
expect('Tab on a multi-line selection indents every line', indent.tab,
  '<a;\nb;>\nc;', '<  a;\n  b;>\nc;');
expect('Tab skips blank lines', indent.tab,
  '<a;\n\nb;>', '<  a;\n\n  b;>');
expect('a selection ending at a line start leaves that line', indent.tab,
  'x<a;\nb;\n>c;', '  x<a;\n  b;\n>c;');
expect('Shift+Tab outdents the cursor line', indent.untab,
  '    a|;', '  a|;');
expect('Shift+Tab outdents every selected line', indent.untab,
  '<  a;\n    b;>', '<a;\n  b;>');
expect('Shift+Tab with nothing to remove changes nothing', indent.untab,
  'a|;', 'a|;');
expect('Shift+Tab keeps a cursor in the indentation on its line', indent.untab,
  'x\n | a;', 'x\n|a;');

// --- re-indent -------------------------------------------------------------
function same(name, type, input, want) {
  const got = indent.reindent(input, type);
  check(got === want, name + ':\n  want ' + JSON.stringify(want) + '\n  got  ' + JSON.stringify(got));
}

same('nested blocks', 'activity',
  'diagram {\nlane a {\n      A -> B;\n}\n    }\n',
  'diagram {\n  lane a {\n    A -> B;\n  }\n}\n');
same('attribute lists over lines', 'activity',
  'A [\nlabel = "x",\ncolor = red\n];',
  'A [\n  label = "x",\n  color = red\n];');
same('brackets in strings and comments are ignored', 'activity',
  'a {\nB [label = "}"]; // }\n# {\nC;\n}',
  'a {\n  B [label = "}"]; // }\n  # {\n  C;\n}');
same('block comments and triple-quoted strings are kept', 'activity',
  'a {\n/* {\n   keep\n*/\nB [label = """\n   {raw\n"""];\n}',
  'a {\n  /* {\n   keep\n*/\n  B [label = """\n   {raw\n"""];\n}');
same('blank lines lose their spaces', 'activity', 'a {\n   \nB;\n}', 'a {\n\n  B;\n}');
same('a stray closer does not go below zero', 'activity', '}\n}\nA;', '}\n}\nA;');
same('sequence keyword frames', 'sequence',
  'sequence {\nopt "x"\na -> b;\nalt "y"\nb -> a;\nelse "z"\nc -> a;\nend\nend\nloop "w" {\nd -> a;\n}\n}',
  'sequence {\n  opt "x"\n    a -> b;\n    alt "y"\n      b -> a;\n    else "z"\n      c -> a;\n    end\n  end\n  loop "w" {\n    d -> a;\n  }\n}');
same('re-indenting twice changes nothing', 'activity',
  'diagram {\n  lane a {\n    A;\n  }\n}', 'diagram {\n  lane a {\n    A;\n  }\n}');

// Every example re-indents to something whose brackets still balance and
// that is stable when re-indented again.
const examples = require('path').join(__dirname, '..', 'examples');
const TYPES = { diag: 'activity', seq: 'sequence', tree: 'tree', tmap: 'treemap', venn: 'venn',
  elr: 'euler', skey: 'sankey', sbrst: 'sunburst', pie: 'pie', mfst: 'manifest', gantt: 'gantt',
  timing: 'timing', sm: 'state' };
for (const dir of fs.readdirSync(examples, { withFileTypes: true })) {
  if (!dir.isDirectory()) continue;
  for (const file of fs.readdirSync(require('path').join(examples, dir.name))) {
    const type = TYPES[file.split('.').pop()];
    if (!type) continue;
    const text = fs.readFileSync(require('path').join(examples, dir.name, file), 'utf8');
    const once = indent.reindent(text, type);
    check(indent.reindent(once, type) === once, file + ' re-indents stably');
    check(once.replace(/\s+/g, '') === text.replace(/\s+/g, ''), file + ' keeps its text');
  }
}

if (failures > 0) {
  process.exit(1);
}
console.log('indent runtime OK');
