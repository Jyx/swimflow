The diagram-type plugin architecture
====================================

.. note::

   Built-in types: activity, sequence, tree, bst, treemap, venn, euler, sankey,
   sunburst, pie, manifest, gantt, timing and state.

1. The problem
--------------

``swimflow`` began around one diagram type: the activity/swimlane diagram.
Every part of the program knew about it — the lexer and the parser implement
the reference grammar, the IR models lanes, nodes and edges, the grid layout
computes lane assignment, the metrics port the reference code, and the SVG
writer draws lanes, frames and arrowheads.

Adding a second diagram type (a sequence diagram) to that code would have
meant either

* duplicating the front end, the font handling, the SVG writer, the PNG/PDF
  conversion and the HTML bundle, or
* threading "is this a sequence diagram?" through every stage.

Neither is acceptable. This document describes the split that was made
instead: **a core of diagram-agnostic services** and **a plugin per diagram
type**.

2. The shape of the solution
----------------------------

.. code-block:: text

                        ┌──────────────────────────────────────────┐
                        │                core                       │
       .diag ──┐       │  fonts · text measurement · pixel boxes    │
               │       │  SVG primitives · PNG/PDF · HTML bundle    │
       .seq  ──┼──▶ plugin registry ──▶ plugin.render() ──▶ Section │
               │       │                                          │
               └───────┘  activity plugin   sequence plugin        │
                        └──────────────────────────────────────────┘

* A **plugin** owns the reading of a source file and the drawing of the
  result. It knows nothing about output formats.
* The **core** owns everything that is not about a diagram vocabulary: the
  font, the text measurement, the SVG primitives, the raster/PDF conversion
  and the interactive HTML bundle.
* The **registry** decides which plugin handles an input.

The contract is deliberately small (``src/plugin/mod.rs``):

.. code-block:: rust

    pub trait DiagramPlugin: Send + Sync {
        fn name(&self) -> &'static str;              // "activity", "sequence"
        fn description(&self) -> &'static str;       // shown by --list-types
        fn extensions(&self) -> &'static [&'static str];
        fn detect(&self, source: &str) -> bool;      // content sniffing
        fn render(&self, context: &RenderContext<'_>) -> Result<Rendered, PluginError>;
        fn dump(&self, kind: DumpKind, context: &RenderContext<'_>) -> Result<String, PluginError>;
    }

``render`` returns *sections*: a key, a label and an SVG document. The core
turns those into the requested format:

.. list-table::
   :header-rows: 1

   * - Format
     - Produced by
   * - SVG
     - the section's SVG, unchanged
   * - PNG
     - ``core::formats::svg_to_png`` (resvg)
   * - PDF
     - ``core::formats::svg_to_pdf`` (svg2pdf)
   * - HTML
     - ``core::html::bundle`` (one ``<section>`` per diagram plus the runtime)

A new diagram type therefore only has to produce SVG; PNG, PDF and the HTML
bundle come for free.

3. What moved into the core
---------------------------

.. list-table::
   :header-rows: 1

   * - Module
     - Contents
     - Why
   * - ``core/attr.rs``
     - ``Attr``, ``attr_value``, ``paint``
     - every diagram type reads ``[key = value]`` lists and colors the same way
   * - ``core/geom.rs``
     - ``PixelBox``
     - a rectangle is not a swimlane concept
   * - ``core/svg.rs``
     - ``rect``, ``line``, ``path``, ``polygon``, ``ellipse``, ``draw_text``,
       ``open_document``, ``escape_xml``, ``base64``, ``dash_style``, ``fmt``
     - one drawing vocabulary, one number format, one escaping rule, one font
       handling
   * - ``core/formats.rs``
     - ``svg_to_png``, ``svg_to_pdf``, ``parse_svg``
     - the raster/PDF backends work on an SVG *string*, not on a document set
   * - ``core/html.rs``
     - ``Section``, ``bundle``, ``font_face_css``
     - the bundle shell is a page, not a diagram

The activity renderer (``src/render/``) was **not** rewritten: it now calls
the core helpers instead of its own private copies, and its output is
byte-for-byte identical to the previous release (verified by comparing every
example before and after).

4. The plugins
--------------

4.1 ``activity`` — ``src/plugin/activity.rs``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

A thin adapter over the existing pipeline: ``build::load_str`` (which resolves
``ref`` links across files) → the arena IR → the SVG renderer. It exists to
prove that the *old* diagram type could be expressed through the *new*
contract without changing a byte of its output.

4.2 ``sequence`` — ``src/plugin/sequence/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

A complete second implementation, written from scratch:

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``
     - the syntax tree of the sequence DSL
   * - ``parser.rs``
     - a hand-written scanner and a recursive-descent parser (line/column
       errors)
   * - ``model.rs``
     - the AST with participants resolved to indices
   * - ``layout.rs``
     - the model → pixel geometry (participants, lifelines, messages, notes,
       frames)
   * - ``render.rs``
     - the geometry → SVG, using only ``core::svg``

The sequence language is documented in `sequence-dsl.rst
<sequence-dsl.rst>`_.

4.3 ``tree`` — ``src/plugin/tree/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The third plugin: a hierarchy drawn as one SVG (``.tree`` files).

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a scanner + recursive-descent parser (line/column
       errors)
   * - ``layout.rs``
     - a tidy-tree layout over measured nodes, portrait or landscape; folded
       branches take no room
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; ``ref`` links, fold circles,
       ``data-*`` geometry for the runtime
   * - ``runtime.js``
     - folds and unfolds branches in an HTML bundle; a port of ``layout.rs``

It is the first plugin with *interactive* behaviour of its own. It does not
touch the bundle runtime: the section carries its script
(``Section::with_script``) and the bundle includes each script once. The
language is documented in `tree-dsl.rst <tree-dsl.rst>`_.

4.4 ``bst`` — ``src/plugin/bst/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The fourth plugin: a binary search tree, the tree language again under the
block keyword ``bst`` (``.bst`` files). It adds no layout and no renderer:
the tree syntax tree, the tidy-tree layout, the SVG writer, the fold circles
and the browser runtime are reused as they are. What the plugin adds is the
rule that a node is a *key* and the check that what was written really is
ordered.

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``mod.rs``
     - ``DiagramPlugin`` over the tree front end (``tree::parser::parse_with``),
       the tree layout and the tree renderer; the same ``runtime.js`` and the
       same folding toolbar as a tree diagram
   * - ``check.rs``
     - the BST rules: a key is a whole number, a node has at most two children,
       every subtree stays inside the range its position allows; the first
       violation names the line it happened on

Reusing the tree plugin means the two types move together: a change to the
tree grammar, the tree layout or ``runtime.js`` also changes every BST
diagram. The language is documented in `bst-dsl.rst <bst-dsl.rst>`_.

4.5 ``treemap`` — ``src/plugin/treemap/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The fifth plugin: a hierarchy drawn as nested rectangles whose areas follow a
number (``.tmap`` files).

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a scanner + recursive-descent parser (``Name: 42;``)
   * - ``model.rs``
     - values resolved: a leaf defaults to 1, a container to the sum of its
       children
   * - ``layout.rs``
     - a deterministic squarified treemap over a fixed canvas
       (``width``/``height``, default 800 × 500)
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; labels truncated with ``...``,
       values on by default
   * - ``runtime.js``
     - hides/shows the values in an HTML bundle (``Hide values`` /
       ``Show values``) and shows the pre-laid-out view of a clicked
       container (**Reset view** goes back)

There is no ``ref`` or folding. The language is
documented in `treemap-dsl.rst <treemap-dsl.rst>`_.

4.6 ``venn`` — ``src/plugin/venn/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The sixth plugin: overlapping circles around an inner circle (``.venn``
files), each with a size in percent.

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a recursive-descent parser over the treemap scanner
       (``center "…";``, ``Name: 80%;``)
   * - ``model.rs``
     - labels, classes and sizes resolved; the diagram sets a default size
   * - ``layout.rs``
     - a hub-and-ring layout: the inner circle in the middle, every outer
       circle on its own radial line, overlapping the inner one by a fixed
       fraction of the smaller radius
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; translucent fills, labels and
       links

It is static: there is no runtime, no toolbar and no folding. The language is
documented in `venn-dsl.rst <venn-dsl.rst>`_.

4.7 ``euler`` — ``src/plugin/euler/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The seventh plugin: nested sets drawn as circles (``.elr`` files). A set's
children are inside its circle; siblings are separate unless an
``overlap A, B, ... { Region }`` statement gives a group of sets a real shared
region. The body is an intersection label and adds no curve. A set may
belong to several groups; three sets may share a middle region when each of
their pairs is declared too, and four or more are rejected by the circle
backend. ``disjoint A, B;`` explicitly records an
empty intersection. The outermost sets sit next to each other.

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a recursive-descent parser over the treemap scanner
       (``Animals { Mammals; }``, ``Name: 80%;``, ``class``)
   * - ``model.rs``
     - labels, classes and sizes resolved; overlap, disjoint and unspecified
       relationships distinguished; the diagram sets a default size
   * - ``layout.rs``
     - a nested-circle layout: sibling units on a ring inside their parent,
       overlap groups with shared regions, deterministic constraint layout
       for groups that share a set, the parent grown until they fit, and
       outermost sets in a row
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; translucent fills, top labels
       for parents, labels and links

It is static: there is no runtime, no toolbar and no folding. The language is
documented in `euler-dsl.rst <euler-dsl.rst>`_.

4.8 ``sankey`` — ``src/plugin/sankey/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The eighth plugin: flows whose thickness follows a value (``.skey`` files).
Nodes are placed in layers by the longest path through the flows; the graph
must be acyclic.

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a recursive-descent parser over the treemap
       scanner (``source -> target: value``)
   * - ``model.rs``
     - flows resolved to node indices, implicit nodes created, in/out totals
   * - ``layout.rs``
     - layer assignment, barycenter ordering, one shared scale for node
       heights and link thicknesses
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; translucent link curves, bars,
       labels and links

It is static: there is no runtime, no toolbar and no folding. The language is
documented in `sankey-dsl.rst <sankey-dsl.rst>`_.

4.9 ``sunburst`` — ``src/plugin/sunburst/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The ninth plugin: a hierarchy drawn as rings (``.sbrst`` files). The root is
the center circle; every deeper level is an annular ring.

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a recursive-descent parser over the treemap
       scanner (``Housing: 1500 { Rent: 1000; }``)
   * - ``model.rs``
     - values resolved: a leaf defaults to 1, a container to the sum of its
       children
   * - ``layout.rs``
     - rings from the center out, angular spans proportional to the weights
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; circles, annular sectors,
       labels and links
   * - ``runtime.js``
     - clicks a segment to make it the center, goes up on a center click and
       returns to the root with **Reset view**

The language is documented in `sunburst-dsl.rst <sunburst-dsl.rst>`_.

4.10 ``pie`` — ``src/plugin/pie/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The tenth plugin: a circle divided into one slice per item (``.pie`` files),
each spanning its share of the total, with a legend listing every slice.

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a recursive-descent parser over the treemap
       scanner (``Rent: 1200;``)
   * - ``model.rs``
     - values resolved: a slice without a number weighs 1, and the total is
       the sum of the slices
   * - ``layout.rs``
     - angular spans proportional to the weights, the donut hole and the
       legend rows
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; wedges, in-slice labels, the
       donut center and the legend; it reuses the sunburst's label fitting

It is static: there is no runtime, no toolbar and no folding. The language is
documented in `pie-dsl.rst <pie-dsl.rst>`_.

4.11 ``manifest`` — ``src/plugin/manifest/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The eleventh plugin: which rows belong to which columns (``.mfst`` files), with
column groups and column inheritance (``extends``, ``remove``, ``override``).

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a recursive-descent parser over the treemap scanner
   * - ``model.rs``
     - membership resolved per cell (direct, inherited, overridden, removed),
       parents first
   * - ``layout.rs``
     - one cell per column, one line per row, inheritance brackets on tracks
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; rotated column labels, marks,
       count bars, legend
   * - ``runtime.js``
     - hover highlight and column filter in an HTML bundle

The language is documented in `manifest-dsl.rst <manifest-dsl.rst>`_.

4.12 ``gantt`` — ``src/plugin/gantt/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The twelfth plugin: tasks and milestones on a generic time axis, in lanes that
fold (``.gantt`` files).

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a recursive-descent parser over the treemap scanner
   * - ``model.rs``
     - times resolved (numbers, dates, ``after`` and ``lag``), lanes, rows,
       arrows and the critical path
   * - ``layout.rs``
     - one row per item, the label column, the axis ticks in several levels
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; bars, diamonds, arrows, controls
   * - ``runtime.js``
     - folds lanes, hides items, zooms the time axis and switches the critical
       path in an HTML bundle; it moves elements and does not lay out again

The language is documented in `gantt-dsl.rst <gantt-dsl.rst>`_.

4.13 ``timing`` — ``src/plugin/timing/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The thirteenth plugin: the waveforms of digital signals over time (``.timing``
files), the kind seen in a microcontroller datasheet for SPI or I2C. A
``clock`` is a periodic square wave, a ``signal`` a hand-written waveform of
levels (``0``, ``1``, ``X``, ``Z`` or a quoted bus value), and a ``marker``
a dashed annotation line.

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a recursive-descent parser over the treemap
       scanner (``signal CS { 1 for 2; 0 for 8; }``)
   * - ``model.rs``
     - segments resolved to times, the clock's square wave generated, the
       span of the diagram
   * - ``layout.rs``
     - one row per signal, the label gutter, one tick at a fixed width
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; the waveform polyline, the
       ``X``/``Z``/bus boxes, the marker lines

It is static: there is no runtime, no toolbar and no folding. The language is
documented in `timing-dsl.rst <timing-dsl.rst>`_.

4.14 ``state`` — ``src/plugin/state/``
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The fourteenth plugin: a state machine, the states of a system and the
events that move it from one state to another (``.sm`` files).

.. list-table::
   :header-rows: 1

   * - Module
     - Role
   * - ``ast.rs``, ``parser.rs``
     - the syntax tree and a recursive-descent parser over the treemap
       scanner (``state NAME "label";``, ``start NAME;``, ``A -> B: "event";``)
   * - ``model.rs``
     - states resolved: a declaration or the first appearance in a
       transition or a ``start`` creates a state; ``final`` marks a final
       state; the classes expand
   * - ``layout.rs``
     - layers by the longest path through the transitions (cycles become
       return paths), the barycenter order within a layer, and the routing
       of forward, same-layer, back and self transitions; ``direction =
       vertical`` turns the layers into rows
   * - ``render.rs``
     - the geometry → SVG with ``core::svg``; rounded boxes, the initial
       dot, the final bullseye, the curved transitions with their arrow
       heads and haloed event labels

It is static: there is no runtime, no toolbar and no folding. The language is
documented in `state-dsl.rst <state-dsl.rst>`_.

5. Choosing a plugin
--------------------

``Registry::resolve`` tries, in order:

1. the type given with ``--type`` (an error lists the known types);
2. the file extension (``.diag`` and its legacy alias → activity; ``.seq``,
   ``.seqdiag``, ``.sdiag`` → sequence; ``.tree``, ``.treediag`` → tree;
   ``.bst``, ``.bstdiag`` → bst; ``.tmap``, ``.treemap`` → treemap; ``.venn``
   → venn; ``.elr`` → euler; ``.skey``, ``.sankey`` → sankey; ``.sbrst``,
   ``.sunburst`` → sunburst; ``.pie``, ``.piechart`` → pie; ``.mfst``, ``.manifest`` → manifest; ``.gantt``
   → gantt; ``.timing`` → timing; ``.sm``, ``.state`` → state);
3. the content of the file (``sequence {`` or a ``participant`` declaration
   → sequence; a ``tree … {`` block header → tree; a ``bst … {`` block header
   → bst; a ``treemap … {`` block header → treemap; a ``venn … {`` block
   header → venn; an ``euler … {``
   block header → euler; a ``sankey … {`` block header → sankey; a
   ``sunburst … {`` block header → sunburst; a ``pie … {`` block header → pie;
   a ``manifest … {`` block header
   → manifest; a ``gantt … {`` block header → gantt; a ``timing … {`` block
   header → timing; a ``state … {`` block header → state; otherwise
   activity).

``--list-types`` prints the known types and their descriptions.

6. The live-preview server
--------------------------

The server is plugin-aware: it asks the registry which plugin owns the
requested file (by the ``type`` query parameter, or by the file extension) and
renders it with that plugin. The browser gets one **tab per diagram type**:

* the tab selects the file tree (the server builds one tree per type),
* the syntax highlighting follows the type (the highlighter takes the type
  name),
* a new file starts from the template of the type (the plugin provides it),
* the import accepts the files of the type, and
* the export formats follow the type (the source format of a sequence diagram
  is ``.seq``, not ``.diag``).

The rendered preview can be expanded to fill the window below the toolbar
(the file list and editor are hidden) and restored again; the choice is
remembered in the browser.

A **download** reproduces the preview. The page reads the state of the
preview frame — the diagram that is open, the folded nodes of every tree, the
hidden rows of a manifest and the focused segment of a sunburst — and sends it
with the export request (``view:active``, ``view:collapsed:<key>``,
``view:hidden:<key>``, ``view:focus:<key>``). The server turns it into a
``ViewState`` (``core/view.rs``) in the render options; a plugin reads the
parts it understands (the tree and the BST plugin apply the folds, the sunburst
plugin re-roots the drawing, the server puts the open diagram first). The treemap
value toggle is not part of ``ViewState``, so an export follows
``showvalue``. The source is never changed.

The server resolves the same HTML bundle as the command line, through the
shared ``plugin::render_output_with_font_url``, so the preview and the
exported file are identical. PNG downloads use ``SWIMFLOW_SCALE`` for their
raster scale (default 1.0), the server-side counterpart of ``--scale``.

Two things made this possible:

* the plugin context carries an **overlay** — the files that live in memory
  only (the browser session). The activity plugin resolves a ``ref`` to such
  a file through it, exactly like a file on disk.
* the plugin interface exposes the **type catalog** (name, description,
  extensions, source extension, template), so the user interface does not
  have to know about the types either.

7. What is *not* plugin-aware
-----------------------------

* **The Neovim syntax file** highlights the activity DSL. Sequence, tree,
  bst, treemap, venn, euler, sankey, sunburst, pie, manifest, gantt, timing and state
  syntax files would be separate ``ft`` groups
  (the live preview's editor does highlight all of them).
* **Cross-file ``ref`` values** are an activity feature. A plugin that wants
  them needs a way to load other files; the interface passes the source, the
  path and the overlay, and the plugin decides what to do with them.

8. The shared attribute vocabulary
----------------------------------

Every type spells the common styling attributes the same way: one
lowercase word, no separators (``textcolor``, never ``text_color`` or
``text-color``). A plugin may add type-specific attributes, but the ones
below keep their name and meaning everywhere they are supported:

* ``color`` — the fill; ``linecolor`` — the outline; ``textcolor`` — the
  label. In a sequence message ``color`` also stands in for the line and
  the label unless ``linecolor`` / ``textcolor`` override it.
* ``style`` — the dash pattern of an outline or of an edge: ``dashed``,
  ``dotted``, ``none`` or a comma-separated pattern of digit groups
  (the tree puts the same attribute on a connector under ``edgestyle``,
  because ``style`` on a tree node means the node's own outline).
* ``opacity`` — how strong the fill is, 0 to 1.
* ``bold`` — the label in bold.
* ``shape`` — a geometry variant of the item (``roundedbox``, ``rect``,
  ``ellipse``, …; each type documents its values).
* ``class`` / ``[class = NAME]`` — reusable attribute sets; an explicit
  attribute always wins over the class.
* ``label`` — the display text of an item; ``title`` — the heading of a
  diagram or of a legend.
* ``href`` with ``target`` — a link; ``ref`` — a drill-down.

Booleans accept ``true`` / ``false``, ``yes`` / ``no``, ``on`` / ``off``
and ``1`` / ``0``, and a bare attribute means ``true``. Things that
*show* or *hide* an optional part are named after the part and turned off
with ``= false`` (``legend = false``, ``showvalue = false``), never after
the hiding (no ``hidethings``).

9. Lessons / decisions
----------------------

* **SVG is the only contract between a plugin and the core.** Everything else
  (PNG, PDF, HTML) is derived from it, so a plugin cannot get the formats
  "half right".
* **The plugin does not see the output format.** The core decides whether a
  diagram is rendered as a standalone document or as a bundle section; the
  plugin is told which via ``RenderMode``.
* **The type catalog is part of the interface.** The user interface (the
  live preview) needs the name, the extensions, the source extension and a
  starter template of every type; asking the plugin for them keeps the
  browser side free of hard-coded knowledge.
* **Detection is a fallback, not a promise.** An explicit ``--type`` always
  wins, so a user is never stuck with a bad guess.
* **The activity output stayed byte-identical.** The refactor was accepted
  only because the existing golden corpora and the example corpus still
  produce the same bytes; that is the strongest available regression test
  for a refactor of this size.
* **A second implementation is the real test of an abstraction.** The
  sequence diagram could not be written without the split, and it needed
  *less* code than expected precisely because the core already provided the
  fonts, the SVG primitives and the formats.

10. How to add another diagram type
-----------------------------------

1. Add ``src/plugin/<name>/`` with an ``ast.rs``, a ``parser.rs``, a
   ``model.rs``, a ``layout.rs`` and a ``render.rs`` (the split is a
   convention, not a rule — a plugin only has to implement
   ``DiagramPlugin``, and it may reuse another plugin outright, the way
   ``bst`` reuses the tree front end, layout, renderer and runtime).
2. Implement ``DiagramPlugin`` for ``<Name>Plugin``.
3. Register it in ``Registry::builtin``.
4. Add an example under ``examples/``, a grammar for the editor highlighter in
   ``src/server/web.rs``, and tests in ``tests/plugin.rs``.
5. If the diagram is interactive, ship the script with the section
   (``Section::with_script``) and test it against the Rust side the way
   ``tests/tree.rs`` does.

No change to the core, the CLI or the formats is required.
