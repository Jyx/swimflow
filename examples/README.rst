swimflow examples
=================

Small, runnable diagram files that show the language and the output modes,
one directory per diagram type (plugin): ``activity/`` holds ``.diag``
activity/swimlane diagrams, ``sequence/`` holds ``.seq`` sequence diagrams,
``tree/`` holds ``.tree`` tree diagrams, ``bst/`` holds ``.bst`` binary
search trees, ``treemap/`` holds ``.tmap`` treemaps,
``venn/`` holds ``.venn`` venn diagrams, ``euler/`` holds ``.elr`` euler
diagrams, ``sankey/`` holds ``.skey`` sankey diagrams, ``sunburst/`` holds
``.sbrst`` sunburst diagrams, ``manifest/`` holds ``.mfst`` manifest
diagrams, ``gantt/`` holds ``.gantt`` gantt charts, ``timing/`` holds
``.timing`` timing diagrams and ``state/`` holds ``.sm`` state machines.
Every file here is covered by
``tests/examples.rs``, which builds and renders it (SVG and HTML) to catch
syntax or layout regressions.

From the repository root, ``make examples`` builds the release binary and
renders every file here to SVG; ``make examples TYPE=html`` renders HTML
bundles instead (``TYPE=png`` and ``TYPE=pdf`` also work). ``make clean``
removes the generated output.

To run individual examples, build the binary first:

.. code-block:: console

   cargo build --release
   alias swimflow="$PWD/target/release/swimflow"

Then run any example directly. With no ``-o``, the output is written next to
the input with the format's extension:

.. code-block:: console

   swimflow examples/activity/hello.diag                 # writes examples/activity/hello.svg
   swimflow examples/activity/deployment.diag -f png --scale 2 -o deployment.png
   swimflow examples/activity/incident-response.diag -f pdf -o incident-response.pdf

What each example shows
-----------------------

The activity diagrams, in ``activity/``:

.. list-table::
   :header-rows: 1

   * - File
     - Scenario
     - Features
   * - ``hello.diag``
     - the smallest useful flow
     - one diagram, one edge
   * - ``swimlanes.diag``
     - a hand-off across three teams
     - named lanes, cross-lane edges
   * - ``colors.diag``
     - custom palette for lanes and nodes
     - lane header ``color``, node
       ``class``/``color``/``linecolor``/``textcolor``
   * - ``deployment.diag``
     - CI/CD with an approval gate and rollback
     - classes, legend, edge labels, topological numbers
   * - ``incident-response.diag``
     - an on-call runbook with a feedback loop
     - cyclic graph, dashed edges, classes, legend
   * - ``order-processing.diag``
     - order fulfilment with an exception path
     - branching/merging, retry loop, topological numbers
   * - ``numbering-auto.diag``
     - number nodes in file order
     - ``numbering = auto``, scrambled declaration order
   * - ``numbering-topological.diag``
     - number nodes along the arrows
     - ``numbering = topological``, Kahn's algorithm
   * - ``numbering-depth.diag``
     - number nodes by process stage
     - ``numbering = depth``, parallel steps share a stage
   * - ``state-machine.diag``
     - a simple state machine
     - ``->``, ``<-``, ``<->``, ``--``; no explicit lanes
   * - ``dependency-graph.diag``
     - a Graphviz-style dependency DAG
     - styled classes, right-hand legend, topological numbers
   * - ``autolane.diag``
     - deriving lanes from node-name prefixes
     - ``plugin autolane``, ``dev_*`` / ``ops_*`` nodes
   * - ``edge-sides.diag``
     - a review loop and a shortcut around the main flow
     - ``from`` / ``to``, edges spread along a shared side
   * - ``edge-sides-landscape.diag``
     - a retry loop over the top and a hotfix underneath
     - ``from`` / ``to`` in landscape
   * - ``edge-corners.diag``
     - an order flow across three lanes with rounded edge corners
     - ``edgecorner = rounded``, ``corner = square`` on one loop
   * - ``edge-colors.diag``
     - a CI flow with a green happy path and a red failure path
     - edge ``color``, combined with ``style = dashed`` and ``label``
   * - ``unicode.diag``
     - a multilingual workflow
     - unicode names, quoted ids, multiline labels
   * - ``zoom-demo.diag``
     - four-level drill-down / zoom
     - multiple diagrams, ``ref``, bundle navigation, a cycle
   * - ``cross-file/overview.diag``
     - drill-down across files
     - ``ref = "details.diag#details"`` and transitive loading
   * - ``sequence/checkout.seq``
     - an order checkout
     - sequence diagram: participants, aliases, messages, replies, a note, a
       frame
   * - ``sequence/chat.seq``
     - the four message operators
     - ``->``, ``->>``, ``-->``, ``--``, a self message, a note
   * - ``sequence/frames.seq``
     - nested frames
     - ``loop``, ``alt``/``else``, ``par``, frames closed with ``end``
   * - ``sequence/colors.seq``
     - a checkout with colored participants
     - participant ``color``/``textcolor``/``linecolor`` attributes
   * - ``sequence/errors.seq``
     - a login flow with colored messages
     - message ``color``/``textcolor``/``linecolor`` attributes
   * - ``tree/org-chart.tree``
     - a company organization
     - nested children, per-node ``color``, ``id`` and ``a -> b`` helper arrows
   * - ``tree/helper-arrows.tree``
     - releases, customers and tooling joined by helper arrows
     - ``a -> b`` arrows: straight, ``bend``, ``angled``, sides, labels,
       ``arrow = no``, ``layer = under`` and chains
   * - ``tree/file-system.tree``
     - a directory layout
     - ``orientation = landscape;``, ``shape``, ``style``
   * - ``tree/decision-tree.tree``
     - a yes/no decision tree
     - ``edgelabel`` labels and ``arrows = yes;`` heads on the connectors
   * - ``tree/product-map.tree``
     - two trees in one file
     - several ``tree`` blocks, ``href`` and ``ref`` links, ``collapsed``
   * - ``bst/search-tree.bst``
     - a search tree of ten keys
     - keys as node names, two children per node, nested subtrees
   * - ``bst/unbalanced.bst``
     - sorted inserts degenerate into one chain
     - ``orientation = landscape;`` and ``collapsed``
   * - ``bst/delete-a-node.bst``
     - the tree before and after a key is deleted
     - two ``bst`` blocks, ``ref`` drill-down, ``label``
   * - ``treemap/budget.tmap``
     - a monthly budget as nested rectangles
     - values (areas), nested containers, reusable ``class`` colors
   * - ``treemap/disk-usage.tmap``
     - disk usage with decimal values
     - classes, flat and nested entries, custom ``width``/``height``
   * - ``venn/skills.venn``
     - a team's overlapping skills
     - percentages, ``center``, reusable ``class`` colors
   * - ``venn/release-overlap.venn``
     - a large set reaching several neighbours, a small set only the center
     - varying percentages, translucent fills, ``width``/``height``
   * - ``euler/animal-classes.elr``
     - an animal taxonomy as nested sets
     - nested sets, sizes, disjoint branches, reusable ``class`` colors
   * - ``euler/deployment-targets.elr``
     - two independent deployment targets
     - top-level sets side by side, nested children, ``width``/``height``
   * - ``euler/pet-owners.elr``
     - cat and dog owners share a region, bird owners do not
     - ``overlap A, B { Both; }``, an intersection label, a separate sibling
   * - ``euler/team-work.elr``
     - three teams with work in common and a part shared by all three
     - ``overlap A, B, C { All; }`` with every pair declared, ``class`` colors
   * - ``euler/four-skills.elr``
     - four skills where every combination exists
     - ``overlap A, B, C, D { All; }`` drawn as rotated ellipses
   * - ``euler/release-crew.elr``
     - a set that circles cannot draw
     - the layout draws one set as a free-form curve
   * - ``euler/layered-architecture.elr``
     - a system drawn as stacked layers of parts
     - ``shape = rect`` / ``ellipse``, ``arrange = row`` / ``column``, a rect
       overlap
   * - ``sankey/energy-flow.skey``
     - primary energy converted into carriers and uses
     - flows with values, ``class`` colors, several layers
   * - ``sankey/website-funnel.skey``
     - where visitors leave a shop
     - a four-step funnel, a labelled loss flow
   * - ``sankey/budget.skey``
     - a monthly budget through one shared pool
     - per-flow ``[color = ...]``, ``class`` colors, flow colors that
       override the source colour
   * - ``sunburst/budget.sbrst``
     - a monthly budget as rings
     - nested rings, values, reusable ``class`` colors
   * - ``sunburst/disk-usage.sbrst``
     - what takes space in a checkout
     - a root, nested folders and a flat branch
   * - ``sunburst/portfolio.sbrst``
     - an investment portfolio down to single holdings
     - four levels of depth, percentage values
   * - ``sunburst/species.sbrst``
     - two branches of the tree of life
     - five levels of depth, no values at all, ``width``/``height``
   * - ``sunburst/api-traffic.sbrst``
     - where a day of API requests goes
     - four levels of depth: routes, methods and status codes
   * - ``manifest/editions.mfst``
     - features per product edition
     - column ``group`` values, ``extends`` chains,
       ``remove``/``override``, ``rowgroup``, ``class``, ``sort = source``
   * - ``manifest/repositories.mfst``
     - repositories per build target
     - ``extends`` chains across groups, ``remove``/``override`` with notes
   * - ``gantt/boot-sequence.gantt``
     - a cold boot in milliseconds
     - ``unit``, nested ``lane`` blocks, ``after`` with several
       dependencies, milestones, ``critical = true``, ``class`` colors
   * - ``gantt/project-plan.gantt``
     - a product launch on a calendar
     - ``start`` dates, ``2w`` / ``3d`` durations, ``lag``, ``progress``
   * - ``timing/spi-write.timing``
     - an SPI write transfer
     - ``clock`` with a period, ``X`` and ``Z`` segments, one row per
       signal
   * - ``timing/i2c-write.timing``
     - an I2C write of one byte
     - hand-written waveforms, a bus value, ``marker`` lines for the
       START and STOP conditions
   * - ``timing/spi-read-phases.timing``
     - the phases of an SPI register read, in colour
     - ``region`` bands over a time range on all or some rows, ``color``
       on signals and markers, ``buscolor`` on bus values, shared ``class``
       colours
   * - ``state/order-flow.sm``
     - order fulfilment
     - ``start``, ``final``, ``class`` colours, a labelled transition and
       a cycle back to the start
   * - ``state/serial-link.sm``
     - a serial link bring-up
     - a self-loop, a dashed transition, a back edge to an earlier layer
   * - ``state/vending.sm``
     - a vending machine
     - ``direction = vertical``, back edges between layers

Drill-down and zoom
-------------------

``zoom-demo.diag`` is the showcase for the headline feature. It continues the
``tests/fixtures/drilldown.diag`` idea with four levels:

.. code-block:: console

   swimflow examples/activity/zoom-demo.diag \
     --bundle examples/zoom-demo.html --embed-font

Open ``zoom-demo.html`` and click **Review changes → Approve → Deploy → Back
to overview**. The last link is a cycle, which the bundle handles with a
history stack. The same file also works as a normal SVG; the linked nodes
become ``#diagram`` anchors, with their labels underlined to signal that they
are clickable. The diagram opens fitted to the window: zoom with Ctrl or Cmd
and the mouse wheel (or the bar buttons and the ``+ - 0 1`` keys), and press
the middle mouse button to grab the picture and pan it in every direction.

Cross-file references work the same way:

.. code-block:: console

   swimflow examples/activity/cross-file/overview.diag \
     --bundle examples/activity/cross-file/overview.html

The bundle loads ``details.diag``, inlines both diagrams and keeps a single
self-contained HTML file. Use ``--no-external-files`` to skip loading
referenced files, or ``--allow-broken-links`` to render an unresolved
reference as disabled.

Sequence diagrams
-----------------

The ``sequence/`` directory holds sequence diagrams. They use their own file
extension (``.seq``) and their own small language, but the same binary, the
same fonts and the same output formats:

.. code-block:: console

   swimflow examples/sequence/checkout.seq           # writes examples/sequence/checkout.svg
   swimflow examples/sequence/checkout.seq -f png -o checkout.png

The language:

.. include:: sequence/checkout.seq
   :literal:
   :start-line: 5
   :end-line: 25

A frame may also be written with braces (``opt { ... }``). The diagram type is
detected from the extension or from the content; ``--type sequence`` forces
it. The complete grammar is in `../docs/sequence-dsl.rst
<../docs/sequence-dsl.rst>`_.

Tree diagrams
-------------

The ``tree/`` directory holds tree diagrams: a root with nested children,
drawn as one SVG in the same fonts and colors as the other types. They use the
``.tree`` extension:

.. code-block:: console

   swimflow examples/tree/org-chart.tree             # writes examples/tree/org-chart.svg

.. include:: tree/org-chart.tree
   :literal:
   :start-line: 4
   :end-line: 28

Node attributes: ``label``, ``color``, ``textcolor``, ``bold``, ``linecolor``,
``shape = roundedbox``, ``style = dashed``, ``href``, ``target = _blank``
(open the link in a new tab, as in HTML), ``edgelabel`` (a label on the connector
into the node), ``edgestyle = dashed`` (the connector into the node is
dashed until it merges with a solid one), and ``arrow`` (the connector ends
in an arrowhead). ``orientation = landscape;`` grows
the tree from left to right. ``arrows = yes;`` gives every connector an
arrowhead.

Every node with children has a small circle where its connector leaves it:
click it (in the live preview or in an HTML bundle) to fold the branch, and
again to unfold it. The **Collapse all** and **Expand all** buttons in the top
bar fold or unfold every branch at once, and **Hide folding** hides the
circles (**Show folding** brings them back). A minus means the
children are shown, a plus means they are folded away; ``collapsed`` starts a
branch folded. ``ref = "other"`` makes a node open another ``tree`` block of
the same file (the bundle's back button returns).

The targets and releases of cim manifest repositories can be drawn as a tree
with `../scripts/cim-tree.py
<../scripts/cim-tree.py>`_ (PyYAML, set up as for the `manifest
script <#manifest-diagrams>`_). With one source the tree is rooted at the
repository; with several, an artificial root ``manifests`` (``--root NAME``)
gets one subtree per repository. Below a repository, a target hangs under the
target it ``extends:``, and its releases, the git branches named
``<target>-<version>`` (cached ``origin`` refs, ``--live`` asks the remote),
are dashed nodes under a ``releases`` node:

.. code-block:: console

   scripts/cim-tree.py path/to/manifests -o targets   # writes targets.tree
   scripts/cim-tree.py first/ second/ -o all.tree
   scripts/cim-tree.py https://example.com/org/manifests.git -o upstream
   scripts/cim-tree.py https://example.com/org/manifests.git#develop local/ -o both
   scripts/cim-tree.py manifests -m 'base*' -X '*-rc.*' -o some.tree

A source can be a git URL (``https://``, ``ssh://``, ``git@host:path``,
``file://``, optionally ``#BRANCH``): it is shallow-cloned into a temporary
directory and its branches are listed with ``git ls-remote``, so the tree
shows what upstream has rather than what a local copy has.

``-m`` / ``-x`` keep or drop targets and ``-M`` / ``-X`` keep or drop
versions, by comma-separated shell patterns; ``--version-pattern`` (default
``v[0-9]*``) says what a version looks like and ``--no-releases`` leaves them
out.

BST diagrams
------------

The ``bst/`` directory holds binary search trees: the tree language again, with
the block keyword ``bst`` and every node named by a whole number, its *key*.
A node has at most two children, written left first: the left one holds a
smaller key, the right one a larger key, and the whole subtree stays inside
the range its position allows. A source that is not a search tree is an
error naming the line, which is what makes the diagram worth drawing:

.. code-block:: console

   swimflow examples/bst/search-tree.bst             # writes examples/bst/search-tree.svg

.. include:: bst/search-tree.bst
   :literal:
   :start-line: 4

Every rule of the tree diagram applies: ``root 50;`` (or a block named with a
number) sets the root key, ``orientation = landscape;`` grows the tree to the
right, ``collapsed`` starts a branch folded, and in a bundle the same
**Collapse all** / **Expand all** / **Hide folding** buttons fold the
branches; a helper arrow names its ends by their ``id`` attribute, never by a
key, as in a tree. ``bst/delete-a-node.bst`` keeps two ``bst`` blocks in one
file and uses ``ref = "After"`` to open the second one from the node 70 of
the first.

Treemap diagrams
----------------

The ``treemap/`` directory holds treemaps: nested rectangles whose areas
follow a number. They use the ``.tmap`` extension and the same fonts, palette
and output formats as the other types:

.. code-block:: console

   swimflow examples/treemap/budget.tmap            # writes examples/treemap/budget.svg
   swimflow examples/treemap/budget.tmap --bundle budget.html --embed-font

.. include:: treemap/budget.tmap
   :literal:
   :start-line: 0
   :end-line: 20

A leaf without a number counts 1 and a container without one uses the sum of
its children. An explicit container value only decides its own share among its
siblings; its children still fill its interior. ``width = 760;`` and
``height = 460;`` set the canvas (default ``800 × 500``). Values are drawn by
default; ``showvalue = false`` hides one, and an HTML bundle gets a **Hide
values** / **Show values** button in the top bar. In a bundle a click on a
container makes it the whole treemap; **Reset view** goes back.

Node attributes: ``label``, ``color``, ``textcolor``, ``bold``, ``linecolor``,
``href``, ``target = _blank`` and ``showvalue``. ``class NAME [attrs];``
defines reusable attributes; apply them with ``[class = NAME]`` and override
individual values on the node. Labels that do not fit are shortened with
``...``. The complete grammar is in `../docs/treemap-dsl.rst
<../docs/treemap-dsl.rst>`_.

Venn diagrams
-------------

The ``venn/`` directory holds venn diagrams: overlapping circles around an
inner circle. They use the ``.venn`` extension and the same fonts, palette and
output formats as the other types:

.. code-block:: console

   swimflow examples/venn/skills.venn            # writes examples/venn/skills.svg
   swimflow examples/venn/skills.venn --bundle skills.html --embed-font

.. include:: venn/skills.venn
   :literal:
   :start-line: 4
   :end-line: 16

A circle's size follows its name after a colon and is a percentage:
``Frontend: 100%;``. The ``%`` is optional; a bare number is still a
percentage. A circle without a size uses the diagram's ``size = …;`` (or
100%). ``center "…" [attrs];`` declares the inner circle; without it the inner
circle is labelled with the block name. Every outer circle overlaps the inner
one; whether it also reaches its neighbours follows from the sizes, so a small
circle can touch only the center. Fills are translucent so every intersection
stays visible.

Node attributes: ``label``, ``class``, ``size``, ``color``, ``opacity``, ``textcolor``, ``bold``, ``linecolor``, ``style``,
``href`` and ``target = _blank``. ``shape = rect`` draws a set as a rounded
rectangle and ``shape = ellipse`` as an ellipse; such a parent puts its
children in a grid, or in one row or column with ``arrange = row`` /
``arrange = column``. Two rect siblings may overlap side by side; an ellipse
cannot overlap. ``class NAME [attrs];`` defines reusable
attributes; apply them with ``[class = NAME]`` and override individual values
on the circle. Diagram attributes ``size`` (default) and ``width``/``height``
(minimum canvas) are also supported. Labels that do not fit are shortened with
``...``. The complete grammar is in `../docs/venn-dsl.rst
<../docs/venn-dsl.rst>`_.

Euler diagrams
--------------

The ``euler/`` directory holds euler diagrams: nested circles that show which
sets contain which, which groups share a region, and which sets are separate.
They use the ``.elr`` extension and the same fonts, palette and output formats
as the other types:

.. code-block:: console

   swimflow examples/euler/animal-classes.elr            # writes examples/euler/animal-classes.svg
   swimflow examples/euler/animal-classes.elr --bundle animals.html --embed-font
   swimflow examples/euler/pet-owners.elr                # overlapping sets
   swimflow examples/euler/team-work.elr                 # a middle region of three
   swimflow examples/euler/four-skills.elr               # four sets as ellipses
   swimflow examples/euler/release-crew.elr              # one set as a curve
   swimflow examples/euler/layered-architecture.elr      # rect and ellipse sets

.. include:: euler/animal-classes.elr
   :literal:
   :start-line: 4
   :end-line: 22

A set's children are written inside a braced body, so ``Animals { Mammals;
Birds; }`` draws two separate circles inside ``Animals``. A child may nest
further; the parent grows until its children fit. A leaf ends in ``;``. A set's
size follows its name after a colon and is a percentage: ``Mammals: 80%;``.
The ``%`` is optional; a bare number is still a percentage. For an ordinary
set it is a radius relative to the scope's 100%-radius unit, not an area or a
parent- or universe-relative share. In an overlap body it is the nominal
intersection radius relative to the same base unit; it does not create a
curve or change the parent radii. A set without a size uses the diagram's ``size = …;`` (or 100%). The
outermost sets sit next to
each other and do not overlap unless the source says so. Unlike a venn diagram,
an euler diagram does not draw every possible intersection: it draws the
containment, separation and shared regions the source declares. Sibling sets
are made to overlap with ``overlap "Cat owners", "Dog owners" { Both; }``; the
body labels the shared area without adding another set or boundary, so the
intersection is not empty. Every other sibling stays separate. A set may
belong to more than one overlap group, which lets it intersect several
neighbours without making those neighbours intersect. Three sets can share a
middle region with ``overlap A, B, C { All; }`` when each of their pairs is
declared as well, so no region of the drawing is left unnamed. Use
``disjoint A, B;`` to explicitly declare an empty intersection.

Set attributes: ``label``, ``class``, ``size``, ``color``, ``opacity``, ``textcolor``, ``bold``, ``linecolor``, ``style``,
``href`` and ``target = _blank``. ``class NAME [attrs];`` defines reusable
attributes; apply them with ``[class = NAME]`` and override individual values
on the set. Diagram attributes ``size`` (default) and ``width``/``height``
(minimum canvas) are also supported. Labels that do not fit are shortened with
``...``. The complete grammar is in `../docs/euler-dsl.rst
<../docs/euler-dsl.rst>`_.

Sankey diagrams
---------------

The ``sankey/`` directory holds sankey diagrams: flows whose link thickness
follows a value. They use the ``.skey`` extension and the same fonts, palette
and output formats as the other types:

.. code-block:: console

   swimflow examples/sankey/energy-flow.skey            # writes examples/sankey/energy-flow.svg
   swimflow examples/sankey/budget.skey                 # writes examples/sankey/budget.svg
   swimflow examples/sankey/website-funnel.skey --bundle funnel.html --embed-font

.. include:: sankey/energy-flow.skey
   :literal:

A flow is ``source -> target: value``; the value is optional and counts 1 when
it is left out. A node may be declared on its own to give it attributes, or it
can appear only in flows and is created implicitly. Nodes are placed in layers
by the longest path through the flows; within a layer the order keeps most
links from crossing. ``align = justify;`` moves every node without outgoing
flows to the rightmost layer, so all sinks share one final column. A node's
height follows the larger of its incoming and outgoing totals, and every link
in one diagram shares one thickness scale. The
graph must be acyclic: a cycle, including a flow to the same node, is reported
as an error.

Node attributes: ``label``, ``class``, ``color``, ``textcolor``, ``bold``,
``linecolor``, ``style``, ``href`` and ``target = _blank``. Flow attributes:
``label`` (drawn in the middle of the link), ``class``, ``color``,
``opacity``, ``textcolor``, ``bold``, ``href``
and ``target = _blank``. ``class NAME [attrs];`` defines reusable attributes;
apply them with ``[class = NAME]`` and override individual values. The diagram
attributes ``width`` and ``height`` set the canvas (default ``900 × 520``).
Labels that do not fit are shortened with ``...``. The complete grammar is in
`../docs/sankey-dsl.rst <../docs/sankey-dsl.rst>`_.

Sunburst diagrams
-----------------

The ``sunburst/`` directory holds sunbursts: a hierarchy drawn as a center
circle and one ring per depth. They use the ``.sbrst`` extension and the same
fonts, palette and output formats as the other types:

.. code-block:: console

   swimflow examples/sunburst/budget.sbrst              # writes examples/sunburst/budget.svg
   swimflow examples/sunburst/disk-usage.sbrst --bundle disk.html --embed-font

.. include:: sunburst/budget.sbrst
   :literal:

A leaf without a number counts 1 and a container without one uses the sum of
its children. An explicit container value is the total its children divide up:
if they add up to less, the rest of its wedge stays empty; if they add up to
more, they are scaled down to fill it. So ``Images: 80 { Anime: 10; }`` gives
``Anime`` one eighth of ``Images``, not the whole ring. A node's angular width
is its weight divided by the sum of its siblings' weights. ``width = 720;`` and
``height = 720;`` set the canvas (default ``720 × 720``).

In an HTML bundle, clicking a segment makes it the center and shows its
children around it; clicking the center goes one level up, and **Reset view**
returns to the root. The live-preview download reproduces the focused view.

Node attributes: ``label``, ``class``, ``color``, ``opacity``, ``textcolor``, ``bold``, ``linecolor``, ``style``, ``href`` and
``target = _blank``. ``class NAME [attrs];`` defines reusable attributes; apply
them with ``[class = NAME]`` and override individual values on the node. The
``root "…";`` statement sets the label and look of the center circle. Labels
that do not fit are shortened with ``...``. The complete grammar is in
`../docs/sunburst-dsl.rst <../docs/sunburst-dsl.rst>`_.

Pie charts
----------

The ``pie/`` directory holds pie charts: a circle divided into one slice per
item, each spanning its share of the total. They use the ``.pie`` extension
and the same fonts, palette and output formats as the other types:

.. code-block:: console

   swimflow examples/pie/budget.pie                    # writes examples/pie/budget.svg
   swimflow examples/pie/budget-right.pie              # the same, legend beside the circle
   swimflow examples/pie/traffic-mix.pie -f png --scale 2 -o traffic.png

.. include:: pie/budget.pie
   :literal:

A slice without a number weighs 1. Each slice spans its weight divided by the
sum of all weights, drawn clockwise from the top (``start = 30;`` rotates the
first slice). The label in the wedge shows the name and the percentage;
``showvalue = value;`` prints the number instead and ``showvalue = false;``
keeps the name. The legend lists every slice with its colour, value and
percent, so a slice too thin for text stays readable; ``legend = false;``
leaves it out. ``donut = true;`` (or ``donut = 0.35;``) punches a hole and
draws the ``root "…";`` label and the total in the middle.
Slice attributes: ``label``, ``class``, ``color``, ``opacity``, ``textcolor``, ``bold``, ``linecolor``, ``style``,
``href`` and ``target = _blank``; ``class NAME [attrs];`` defines reusable
attributes as in the other types. Labels that do not fit are shortened with
``...``. The complete grammar is in
`../docs/pie-dsl.rst <../docs/pie-dsl.rst>`_.

``budget-right.pie`` places the legend with a statement instead: ``legend
[position = right, title = "…"];`` moves the block beside the circle under a
heading. ``position`` takes ``top``, ``bottom``, ``left`` or ``right`` — the
values the activity diagram's legend takes — and a statement without one goes
to the right, while a pie that says nothing keeps its legend under the circle.

``traffic-mix.pie`` is a donut: ``donut = true;`` punches a hole and draws
the ``root`` label and the total in the middle, classes tint the paid channels,
and a tiny channel (``RSS: 90;``) keeps its percent out of the wedge but in
the legend. ``survey.pie`` rotates the first slice (``start = 30;``), shows
the numbers instead of percents (``showvalue = value;``) and, in its second
block, uses a shallow donut (``donut = 0.35;``) and leaves the legend and the
labels' values out entirely.

Manifest diagrams
-----------------

The ``manifest/`` directory holds manifest diagrams: which *rows* belong to
which *columns*, drawn like a spreadsheet with a dot in every member cell.
They use the ``.mfst`` extension:

.. code-block:: console

   swimflow examples/manifest/editions.mfst                 # writes examples/manifest/editions.svg
   swimflow examples/manifest/editions.mfst --bundle editions.html --embed-font

.. include:: manifest/editions.mfst
   :literal:
   :start-line: 3
   :end-line: 32

A column that ``extends`` another one inherits its rows (hollow dots);
``remove`` drops an inherited row (a grey cross) and ``override`` keeps it but
marks it changed (a ringed dot). Chains of ``extends`` are followed. The count
column on the right shows how many columns each row is in, and rows are sorted
by it (``sort = count``, ``name`` or ``source``). In an HTML bundle hovering
a cell highlights its row and column; the cross next to a row or column hides
it, a legend entry hides every mark of its kind, clicking a column header
shows only that column's rows, clicking a row label shows only that row's
columns, clicking a cell does both, and **Show all** undoes it. A hidden row
or column folds to a thin strip with a ``+`` that brings it back, and a
live-preview download leaves it out. The removed marks start hidden
(``hidemarks = none;`` shows them).

A ``.mfst`` file can be generated from the ``sdk.yml`` files of a cim manifest
repository by `../scripts/cim-mfst.py
<../scripts/cim-mfst.py>`_: swimflow itself knows nothing about
manifests. The script reads YAML with PyYAML, installed once into a virtual
environment:

.. code-block:: console

   python3 -m venv scripts/.venv
   scripts/.venv/bin/pip install -r scripts/requirements.txt
   source scripts/.venv/bin/activate
   scripts/cim-mfst.py path/to/manifests -o gits          # writes gits.mfst
   scripts/cim-mfst.py first/ second/ --title "Gits" -o all.mfst
   scripts/cim-mfst.py manifests -m base,product-a -o some.mfst
   scripts/cim-mfst.py manifests -x 'test-*' -o most.mfst

A git ``name`` with a path (``ws/zephyr``, checked out in a subfolder) becomes
the row after its last ``/`` (``zephyr``), so the same git checked out in
different places is one row; ``--full-names`` keeps the whole name.

``-m`` / ``--match`` keeps only the targets whose name matches one of the
comma-separated shell patterns (``*``, ``?``, ``[...]``; a plain name matches
exactly) and ``-x`` / ``--exclude`` drops them. A kept target that extends a
dropped one shows the dropped target's gits as its own.

Every folder becomes a column group and every ``sdk.yml`` below it a column;
``extends`` and the overlay's ``remove`` / ``modify`` become inherited,
removed and overridden cells. With several folders a column is called
``FOLDER/TARGET``, so targets with the same name do not clash. The complete
grammar is in `../docs/manifest-dsl.rst <../docs/manifest-dsl.rst>`_.

Syntax notes
------------

* Edge operators need surrounding whitespace: ``A -> B``, not ``A->B``.
* A node belongs to the lane it is declared in; edges may cross lanes.
* A lane header takes its colour from the lane's ``color``; put it on the
  block (``lane "CI" [color = "#c8e6c9"] { ... }``), on a separate declaration
  (``lane "CI" [color = "#c8e6c9"];``), or inside the block
  (``color = "...";``).
* Node fills use ``color``; ``linecolor`` sets the outline, ``textcolor``
  the label and ``bold`` draws the label bold. Define reusable ``class NAME [attrs]`` and attach with
  ``[class = NAME]`` (see ``colors.diag``).
* Diagram attributes (``orientation``, ``numbering``, ``nodewidth``, …) are
  statements such as ``orientation = landscape;``.
* ``nodewidth`` / ``nodeheight`` (default 128 × 40) and ``spanwidth`` /
  ``spanheight`` (default 64 × 40) size the boxes and the gaps between them;
  ``width`` / ``height`` on a node (or in a ``class``) resize that node's
  column or row. A wider column widens its lane.
* ``class NAME [attrs]`` defines reusable styling; attach it with
  ``A [class = NAME]``.
* ``ref`` points at another diagram (``#detail``, ``other.diag``,
  ``other.diag#detail``); ``href`` points at an external URL. They are
  mutually exclusive. Treemaps support ``href``; their ``ref`` drill-down is a
  backlog feature.
* Unknown attributes are preserved, so examples can use newer attributes
  without breaking older binaries.

See `../docs/ <../docs/>`_ for the complete grammars and `../README.rst
<../README.rst>`_ for all command-line options.

Gantt charts
------------

The ``gantt/`` directory holds gantt charts: tasks and milestones on a time
axis, grouped in lanes. They use the ``.gantt`` extension:

.. code-block:: console

   swimflow examples/gantt/boot-sequence.gantt            # writes examples/gantt/boot-sequence.svg
   swimflow examples/gantt/project-plan.gantt --bundle plan.html --embed-font

.. include:: gantt/boot-sequence.gantt
   :literal:
   :start-line: 5

``boot-sequence.gantt`` uses a numeric axis with a unit; ``project-plan.gantt``
sets ``start`` and so reads dates and durations such as ``2w``. ``after``
starts an item when the items it names have ended, and ``critical = true``
draws the chain that decides the end in red. In an HTML bundle the circle in
front of a lane folds it, the cross behind a label hides one item, **Time +**
and **Time -** zoom the time axis and **Critical path** switches the
highlight; a live-preview download keeps what you did.

Timing diagrams
---------------

The ``timing/`` directory holds timing diagrams: the waveforms of digital
signals over time, the kind you see in a microcontroller datasheet for SPI
or I2C. They use the ``.timing`` extension:

.. code-block:: console

   swimflow examples/timing/spi-write.timing             # writes examples/timing/spi-write.svg
   swimflow examples/timing/i2c-write.timing -f png -o i2c.png

.. include:: timing/i2c-write.timing
   :literal:
   :start-line: 6

Each signal is a row with its name on the left. A ``clock`` is a periodic
square wave (``period`` in ticks, starting low); a ``signal`` is a
hand-written waveform of levels (``0``, ``1``, ``X``, ``Z`` or a quoted bus
value), each held ``for`` a number of ticks (one by default).
``marker NAME at TIME`` draws a dashed annotation line. The diagram is as
long as its longest waveform. The complete grammar is in
`../docs/timing-dsl.rst <../docs/timing-dsl.rst>`_.

State machines
--------------

The ``state/`` directory holds state machine diagrams: the states of a
system and the events that move it from one state to another, the kind of
diagram UML calls a state chart. They use the ``.sm`` extension:

.. code-block:: console

   swimflow examples/state/order-flow.sm             # writes examples/state/order-flow.svg
   swimflow examples/state/vending.sm -f png -o vending.png

.. include:: state/order-flow.sm
   :literal:
   :start-line: 6

A ``state`` declaration names a state, ``start`` marks the initial state
and ``final`` marks a final state; a transition ``A -> B: "event"`` draws
the arrow. The states are laid out in layers along the transitions and a
cycle is drawn as a return path. The complete grammar is in
`../docs/state-dsl.rst <../docs/state-dsl.rst>`_.
