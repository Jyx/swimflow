# AGENTS.md — working guide for swimflow

Read this first when starting a session from scratch. It explains the project,
the working rules, and the reference-based testing setup.

## 1. What swimflow is

`swimflow` turns a small text DSL into diagrams. One **single static binary**
(no Python/runtime dependencies) reads a diagram source, lays it out
deterministically, and emits **standalone files**: self-contained SVG by
default, PNG/PDF derived from the same SVG, and an interactive HTML bundle for
drill-down navigation.

Fourteen built-in **diagram types** — activity/swimlane, sequence, tree, bst,
treemap, venn, euler, sankey, sunburst, pie, manifest, gantt, timing and state
machine (`.diag`,
`.seq`, `.tree`, `.bst`, `.tmap`, `.venn`, `.elr`, `.skey`, `.sbrst`, `.pie`, `.mfst`,
`.gantt`, `.timing`, `.sm`) — each a plugin that owns parsing and drawing; fonts, PNG/PDF
conversion and the HTML bundle are shared (see
[`docs/plugin-architecture.rst`](docs/plugin-architecture.rst)). The
live-preview server (`swimflow --serve`) edits sources in the browser, with
session buffers, and downloads reproduce the view on screen.

The activity diagram began as a port of the original Python implementation
and still reads the same `.diag` files, with layout/metrics parity frozen in
the committed corpora. On top of that grammar it adds edge labels, legends,
node sequence numbers, per-edge exit/entry sides (`from`/`to`) and
drill-down (`ref`) across diagrams and files. The
language references live in [`docs/`](docs/): `dsl.rst` (activity),
`sequence-dsl.rst`, `tree-dsl.rst`, `bst-dsl.rst`, `treemap-dsl.rst`, `venn-dsl.rst`,
`euler-dsl.rst`, `manifest-dsl.rst`, `gantt-dsl.rst`, `timing-dsl.rst` and
`state-dsl.rst`, plus
`architecture.rst`.

## 2. Diagram types

The plugins live under `src/plugin/`; `src/core/` holds what they share.

* **Activity / swimlane** (`.diag`, `src/plugin/activity.rs` over `build/` and
  `render/`): the compatibility-grammar type, with edge labels, legends, sequence
  numbers, edge sides (`from` / `to`, routed in `metrics/sides.rs`) and
  drill-down (`ref`) across diagrams and files.
* **Sequence** (`.seq`, `src/plugin/sequence/`): participants, messages,
  replies, notes and frames.
* **Tree** (`.tree`, `src/plugin/tree/`): every node with children has a
  plus/minus circle that folds the branch in an HTML bundle (`runtime.js`, a
  port of the Rust layout that the Node harnesses keep in step with it); `ref`
  opens another `tree` block; `collapsed` starts a branch folded; a tree with
  branches has **Collapse all** / **Expand all** buttons in a bundle.
* **BST** (`.bst`, `src/plugin/bst/`): a binary search tree, the tree grammar
  read under the block keyword `bst` (`tree::parser::parse_with`) with every
  node named by its whole-number *key*; `src/plugin/bst/check.rs` rejects
  anything that is not ordered (a name that is not a key, a third child, a
  key outside the range its position allows, two children written the wrong
  way round, a key used twice) with the line it happened on. The layout,
  the SVG, the fold circles, the folding toolbar and `runtime.js` are the
  tree's, unchanged.
* **Treemap** (`.tmap`, `src/plugin/treemap/`): nested rectangles sized by a
  number after a colon (`Rent: 1200;`), laid out with a deterministic
  squarified treemap; a bundle gets a **Hide values / Show values** toggle and a
  click on a container drills in (the renderer lays out one hidden view per
  container, `runtime.js` only shows it; **Reset view** goes back).
  `class NAME [attrs];` and `[class = NAME]` work like the activity diagram's
  classes.
* **Venn** (`.venn`, `src/plugin/venn/`): overlapping circles around an inner
  circle, each with an optional size in percent (`Frontend: 80%;`). The inner
  circle is always overlapped; a small outer circle only reaches it, while a
  large one also overlaps its neighbours. Fills are translucent so the
  intersections stay visible. `class NAME [attrs];` and `[class = NAME]` work
  like the activity diagram's classes. Static: no runtime or toolbar.
* **Euler** (`.elr`, `src/plugin/euler/`): nested sets drawn as circles. A
  set's children are inside its circle; siblings stay separate unless an
  `overlap A, B { Region }` statement gives sibling sets a real shared
  region; the body is only an intersection label and adds no curve.
  `shape = rect` / `shape = ellipse` draw a set as a rounded rectangle or an
  ellipse whose children sit in a grid (`arrange = row | column`); two rect
  siblings may overlap, other non-circle overlaps are rejected.
  A set may belong to several two-set overlap groups. A three-set
  overlap is accepted when every pair of it has its own overlap statement;
  four sets in one overlap (with every smaller combination declared) are
  drawn as rotated ellipses, and five or more are rejected. When circles
  cannot show exactly the declared regions, one leaf set is routed as a
  free-form curve (`curve.rs`) and the others stay circles; scopes with
  ellipses or curves are checked by sampling the drawing. `disjoint A, B;` declares an empty intersection. The
  outermost sets sit next to each other. A parent grows until its children fit. `class
  NAME [attrs];` and `[class = NAME]` work like the venn diagram's classes.
  Static: no runtime or toolbar.
* **Sankey** (`.skey`, `src/plugin/sankey/`): flows `source -> target: value`
  drawn left to right. Link thickness and node height share one scale; nodes
  are layered by the longest path and the graph must be acyclic. Nodes may be
  declared for styling or created implicitly by a flow. `class NAME [attrs];`
  and `[class = NAME]` work like the other types. Static: no runtime or
  toolbar.
* **Sunburst** (`.sbrst`, `src/plugin/sunburst/`): a hierarchy drawn as a
  center circle and one annular ring per depth. A node's angular span is its
  share of its parent; leaves default to 1 and containers to the sum of their
  children. `class NAME [attrs];` and `[class = NAME]` work like the treemap's
  classes. In an HTML bundle, clicking a segment makes it the center and
  **Reset view** returns to the root.
* **Pie** (`.pie`, `src/plugin/pie/`): a circle divided into one slice per
  item (`Rent: 1200;`), each spanning its share of the total, drawn clockwise
  from the top (`start = 90;` rotates it). The label in the wedge shows the
  name and the percent (`showvalue = value` shows the number, `false` the bare
  name); a legend under the circle lists every slice with its colour, value and
  percent, so a slice too thin for text stays readable (`legend = false` drops
  it). `donut = true` (or a fraction) punches a hole and draws the `root` label
  and the total in the middle. `class NAME [attrs];` and `[class = NAME]` work
  like the other types. Static: no runtime or toolbar.
* **Manifest** (`.mfst`, `src/plugin/manifest/`): rows × columns with a mark
  per member cell; columns can be grouped and can `extends` another column
  (`remove` / `override` edit the inherited rows). A bundle highlights the
  hovered row/column and filters by a clicked column. It is generic: domain
  data is converted to `.mfst` outside the binary, e.g. by
  `scripts/cim-mfst.py` for cim manifests (PyYAML from
  `scripts/requirements.txt`, in the git-ignored venv `scripts/.venv`), tested
  by `tests/scripts.rs`. `scripts/cim-tree.py` draws the targets
  (`extends:`) and release branches of manifest repositories as a `.tree`.

* **Gantt** (`.gantt`, `src/plugin/gantt/`): tasks and milestones on a generic
  time axis (a number with a unit, or a calendar with `start = YYYY-MM-DD`),
  one row per item under nestable lanes. An item starts `at` a time or `after`
  other items (`lag`), and the critical path is the chain of `after`
  dependencies that decides the end. In a bundle lanes fold, items hide, the
  time axis zooms (`runtime.js` moves elements; the renderer draws every row
  and every tick level) and the critical path switches on and off.
* **Timing** (`.timing`, `src/plugin/timing/`): the waveforms of digital
  signals over time, as in a microcontroller datasheet. A `clock` is a
  periodic square wave, a `signal` a hand-written waveform of levels (`0`,
  `1`, `X`, `Z` or a quoted bus value) held `for` a number of ticks, and a
  `marker` a dashed annotation line at a time. A `region` tints a time
  range over every row or the rows named in `signals`, and `fill` colours
  bus values per signal or per segment. Static: no runtime or toolbar.
* **State** (`.sm`, `src/plugin/state/`): a state machine — the states of a
  system and the events that move it from one state to another. A `state`
  declaration names a state, `start` marks the initial state, `final` marks a
  final state, and a transition `A -> B: "event"` draws the arrow. The states
  are laid out in layers along the transitions (cycles become return paths);
  `direction = vertical` turns the layers into rows. Static: no runtime or
  toolbar.

The live-preview server (`swimflow --serve`, `make serve`) serves one tab per
diagram type, with session buffers; a download reproduces the view on screen
(the open diagram, the folded branches) through a `ViewState` in
`RenderOptions`.

## 3. Repository layout

```
Makefile, .env.example  targets (debug/release/install/examples); --serve defaults
src/
  main.rs, cli.rs     CLI entry + clap definitions (introspectable in tests)
  lexer.rs, parser.rs,
  ast.rs, error.rs    the activity diagram's front end (still at the crate root)
  core/               diagram-agnostic services: geometry, SVG primitives,
                      SVG->PNG/PDF, HTML shell, zoom.js, ViewState
  plugin/             the diagram types (activity.rs, sequence/, tree/, bst/,
                      treemap/, venn/, euler/, sankey/, sunburst/, pie/, manifest/,
                      gantt/, timing/);
                      each owns ast/parser, and most add
                      model/layout/render plus a runtime.js for the bundle
  plugins/            activity *feature* plugins, e.g. autolane.rs
  build/              activity AST -> arena IR, link resolution, lane/grid layout
  render/             activity SVG writer, label/legend geometry, bundle, PNG/PDF
  metrics.rs, text.rs grid -> pixel boxes; cosmic-text measurement
  metrics/sides.rs    edges with from/to: orthogonal route, slots, heads
  server/             `--serve`: HTTP routing, config, file scan, embedded editor
  assets/             the pinned font and its licences
tests/
  *.rs                one integration test per area; *_compat.rs are the frozen
                      upstream-parity corpora
  *_runtime.js        Node harnesses for the embedded JS (tree, treemap,
                      manifest, bundle, zoom, server sessions/highlighter),
                      with a few shared fake-DOM/body helpers
  fixtures/, golden/  inputs and usvg-normalized SVG snapshots
docs/                 language references (dsl.rst, *-dsl.rst) + architecture
examples/             one directory per diagram type (activity/, sequence/, …)
                      + Makefile + README
man/                  swimflow.1 (checked against the CLI)
editors/nvim/         ftdetect/syntax/ftplugin
scripts/              cim .mfst/.tree converters + requirements.txt
.github/workflows/    ci.yml (gate + MSRV + static musl build), release.yml (tagged releases)
```

## 4. Reference compatibility

The differential work against the original Python implementation is frozen into
the committed corpora under `tests/` (`parser_compat.rs`, `model_compat.rs`,
`geometry_compat.rs`, `metrics_compat.rs`), which `cargo test` runs without
Python. Do not vendor the reference implementation or re-add a Python
toolchain: if a corpus ever needs a new case, capture the behaviour in a Rust
test instead.

## 5. Definition of done (gate)

Every change must pass, with **no warnings**:

```console
$ cargo fmt --check
$ cargo clippy --all-targets -- -D warnings
$ cargo test
```

Rules:

- Commit **only** when the gate is green.
- **`cargo test` is the final gate only.** The whole suite takes minutes, so
  while working use the narrow thing that checks what you changed:
  `cargo build`, a targeted `cargo test -q --test <area>` or `--lib <path>`
  (for example `cargo test -q --lib plugin::pie`), or the binary itself
  (`swimflow file.diag --dump-geometry`) to see the result. Run the full
  suite once, before committing, and again only when it reports an error.
- One commit per logical change, with a short `area: summary` message.
- Keep `Cargo.lock` committed.
- When running the gate by hand, keep the terminal output small: `cargo test`
  prints every passing test, which burns context/tokens. Add `-q` / `--quiet`
  so each test is one character instead of one line, and pipe the output to a
  file and grep for the interesting lines if a run fails, or capture it in a
  variable and print only errors, for example:

  ```console
  $ cargo test -q >/tmp/swimflow-test.log 2>&1; \
      grep -nE 'error|warning|FAILED|panicked|failures:' /tmp/swimflow-test.log
  ```

  ```console
  $ out=$(cargo test -q 2>&1); \
      printf '%s\n' "$out" | grep -nE 'error|warning|FAILED|panicked|failures:'
  ```

  The same applies to `clippy` and the other gate commands (`-q`).

## 6. How we test

- **Unit tests** live next to the code in `#[cfg(test)]` modules.
- **Compatibility corpora** generated from the reference are committed so
  `cargo test` needs no Python:
  - `tests/parser_compat.rs` — accept/reject parity;
  - `tests/model_compat.rs` — lane assignment, labels, edges.
- **Differential testing** against Python is a one-off step used to capture
  goldens; the result is committed as a Rust test. The reference environment is
  not part of the repo (see section 4).
- **Example corpus** — `tests/examples.rs` loads every `examples/activity/*.diag`,
  renders it as SVG and HTML, validates the SVG with `usvg` and checks the
  drill-down `data-target`s. Keep the examples readable; they are the public
  showcase as well as a regression test.
- **Scratch files** — tests must use the self-cleaning `TempDir` helper
  (`src/test_support.rs`, `tests/common/mod.rs`), never hand-rolled PID-named
  directories under `/tmp`. `tests/repository.rs` enforces this.
- **Determinism** matters: embedded/pinned font, fixed number formatting, stable
  ordering. Same input ⇒ same bytes.
- Grid geometry is compared **strictly** on integer grid coordinates.
  Pixel/SVG comparisons use explicit, documented tolerances.

## 7. Compatibility quirks — match, don't "fix"

These are faithful to the reference implementation. Changing them changes
which files we accept:

- `Name` is greedy and may contain `-` and `.`, so `A->B` is a **lex error**
  and `A--B` is a single name. Edges need whitespace (`A -> B`).
- `Number` only matches `-?\.digits`. `-1` and `-1.5` are lex errors; `.5` is a
  number; `42` is a name.
- Ordered choice with backtracking: `class;`, `plugin;`, `class = red;`,
  `class -> B;` parse as a node/attribute/edge, not as extensions.
- `A, B [attrs]` creates two nodes sharing the attributes.
- `A -> B -> C [attrs]` creates two edges sharing the attributes.
- `lane id [attrs];` stores the attributes as `Attr` statements on the lane.
- `lane foo [attrs] { ... }` is a **syntax error**.
- `sort_tree` moves `Attr`/`Extension`/`Legend` before other statements
  (stable order).
- Node ids are **unquoted** (`Element.get` unquotes), so `"A"` and `A` are the
  same node.
- Duplicate edges for the same node pair are **merged**.
- Nodes without a lane inherit it from a parent; empty lanes are removed.
- The default orientation is **portrait**.

## 8. How to add a feature

1. Implement behind the existing module boundaries (front end → `build/` →
   render). Keep layout/rendering pure and deterministic.
2. Add tests, including reference-derived goldens where applicable.
3. Update `docs/`, the README, `examples/README.rst` and the man page when user-visible
   behaviour changes.
4. Run the gate (section 5) and commit.

## 8b. Things that must stay in step

* `src/plugin/tree/layout.rs` and `src/plugin/tree/runtime.js` are two
  implementations of the same layout. Change one and the other, then run
  `cargo test --test tree`: `tests/tree_runtime.js` compares them to the
  pixel and `tests/tree_dom_runtime.js` clicks through a fake DOM.
* The dashed connectors of a tree (`edgestyle = dashed`, `bus_stretches` in
  `layout.rs`) are ported in `runtime.js` too; `tests/tree_runtime.js`
  compares the stem and both bus paths, and the fixture in `tests/tree.rs`
  carries `edgestyle` attributes for that.
* `src/plugin/bst/` owns only its parser call (`tree::parser::parse_with("bst", …)`)
  and `check.rs`; the grammar, the layout, the SVG classes, the folding toolbar
  and `runtime.js` are the tree plugin's, so a change to any of them moves the
  BST diagram too. Run `cargo test --test tree --test bst`.
* `src/plugin/sunburst/layout.rs` and `src/plugin/sunburst/runtime.js` both
  draw the re-rooted rings. Change one and the other, then run
  `cargo test --test sunburst`: `tests/sunburst_runtime.js` clicks through a
  fake DOM and checks the drill-down and the reset.
* The node ids of a tree (`n0`, `n1`, …) follow the breadth-first source
  order; the live preview sends them back with a download (`viewBody()` in
  `src/server/web.rs`, read by `parse_payload` in `src/server/mod.rs`).
* The automatic edge routes in `src/metrics.rs` are a frozen port; an edge
  with `from` / `to` is routed in `src/metrics/sides.rs` and an edge
  without them must keep going through the old code unchanged. `sides.rs` reads
  the automatic route back (`auto_sides`) to learn the side an edge uses when
  only one end is named, so a change to an automatic route also moves that.
  `tests/edge_sides.rs` and the `examples/activity/edge-sides*.diag` pair cover it in
  portrait and landscape.
* `src/plugin/gantt/layout.rs` and `runtime.js` share the time-to-pixel formula
  (`Layout::x`), the arrow route (`route`) and the tick-level choice. Change
  one and the other, then run `cargo test --test gantt`: `tests/gantt_runtime.js`
  folds, hides and zooms a fake DOM. The ids of a gantt (`t0` for items, `l0`
  for lanes) follow the depth-first source order; the live preview sends them
  back with a download (`viewBody()` in `src/server/web.rs`).
* A new diagram type needs an entry in `Registry::builtin`, a highlighter
  grammar in `src/server/web.rs`, an example directory, Neovim support in
  `editors/nvim` (ftdetect/syntax/ftplugin plus an entry in
  `lua/swimflow/init.lua`, the `TYPES` table in `tests/editor.rs` and a
  `tests/fixtures/syntax_highlight.<ext>` fixture), and updates to the
  man page and `examples/README.rst` (the drift tests will tell you).

## 9. How to add a DSL feature

- **Additive only**: never change how an existing file parses.
- Preserve unknown attributes (they are stored in `AttrMap`).
- Update the language reference in `docs/`, parser tests, and — if the reference
  also supports it — the compat corpus.
- If the feature changes the IR, update `src/build/model.rs` and the builder.

## 10. Environment

- Rust edition 2024 (so let-chains and the 2024 style edition are available);
  recent `rustc`/`cargo`.
- `rust-version` in `Cargo.toml` is the MSRV floor and tracks the dependencies:
  `cosmic-text` currently sets it (1.89). Bump it when a dependency bump
  raises it — it must never be lower than what the locked graph needs, or
  `cargo build` fails on the toolchain it claims to support. The `msrv` CI job
  reads `rust-version` from `Cargo.toml` and runs `cargo test --locked` on
  exactly that toolchain.
- Static binary: `rustup target add x86_64-unknown-linux-musl` and install
  `musl-tools`. Wired in CI; not built locally by default.
- Releases: pushing a `vX.Y.Z` tag (matching `Cargo.toml`) runs
  `.github/workflows/release.yml`, which publishes Linux (x86_64/aarch64 musl),
  macOS (x86_64/aarch64) and Windows (x86_64) archives plus `SHA256SUMS`;
  `install.sh` is the curl installer for the Linux/macOS ones.
- If `nvim` is available, open any `examples/activity/*.diag` file to
  review the highlighting whenever the syntax file changes.
- `tests/editor.rs` checks `editors/nvim` structurally and, when `nvim` is on
  `PATH`, headlessly: filetype detection for every example and syntax groups
  from the `TYPES` table against `tests/fixtures/syntax_highlight.<ext>`.
  Vimscript traps that cost real time: `:syn keyword` eats modifier words
  (`transparent`, `contained`, ...) from anywhere in its argument list and
  turns the group transparent -- define such words with `syntax match`
  instead; later-defined matches win at a shared start position, so order
  number/date/duration matches accordingly; and nvim sources `ftdetect/`
  after user config but before the first file, so headless checks must use
  `+edit`/`+lua` -- a file opened with `--cmd edit` never gets its syntax
  file loaded.
- Installing into a lazy.nvim-based config (NvChad): use the `dir =` plugin
  spec from `editors/nvim/README.rst`. `lazy.setup()` replaces the
  runtimepath (`performance.rtp.reset`) and narrows the packpath
  (`reset_packpath`), both on by default, so an `init.lua` `rtp:append` or a
  `~/.local/share/nvim/site/pack` package directory is silently dropped.
  On this machine the support is installed that way, in
  `~/.config/nvim/lua/plugins/init.lua` (NvChad-based config); verify editor
  changes against the real config headlessly before calling them done.

## 11. git commits
- Always create subject / title and descríption
- git title never longer than 80 chars
- git descríption should linewrap at 72 characters
- Use plain english, not complicated engineering language
- The commit message should answer the what and why
- Don't repeat code that the is in the git diff
- Always use a Signed-off-by tag
- Make git commits when a feature is complete

## 12. Do not

- Do not commit `target/` or any generated `examples/**/*.svg|png|pdf|html`.
- Do not introduce global mutable state (upstream's registries are replaced by
  arenas on purpose).
- Do not change parser/lexer behaviour without regenerating and updating the
  compat corpus.
- Do not commit with `fmt`/`clippy` warnings.
