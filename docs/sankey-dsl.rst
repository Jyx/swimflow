The sankey diagram DSL
======================

.. note::

   Other languages: `dsl.rst <dsl.rst>`_ (activity),
   `sequence-dsl.rst <sequence-dsl.rst>`_ (sequence),
   `tree-dsl.rst <tree-dsl.rst>`_ (tree),
   `bst-dsl.rst <bst-dsl.rst>`_ (binary search tree),
   `treemap-dsl.rst <treemap-dsl.rst>`_ (treemap),
   `venn-dsl.rst <venn-dsl.rst>`_ (venn),
   `euler-dsl.rst <euler-dsl.rst>`_ (euler),
   `sunburst-dsl.rst <sunburst-dsl.rst>`_ (sunburst) and
   `manifest-dsl.rst <manifest-dsl.rst>`_ (manifest).

A sankey diagram shows how a quantity splits and merges as it moves from left
to right. Every **flow** has a value; the thickness of its link follows that
value. A **node** is a bar whose height follows the larger of what enters and
what leaves it. It is a *diagram type* of its own (see
`plugin-architecture.rst <plugin-architecture.rst>`_) that lives in ``.skey``
files and uses the same fonts, palette and output formats as the other
diagrams. The whole drawing is **one SVG**.

1. Grammar
----------

.. code-block:: text

    document  := sankey*
    sankey    := 'sankey' [name] '{' statement* '}'
    statement := 'class' name [attrs] ';'
               | word '=' value ';'
               | node
               | flow
    node      := name [attrs] ';'
    flow      := name '->' name [ ':' number ] [attrs] ';'
    attrs     := '[' [ attr ( ',' attr )* ] ']'
    attr      := word [ '=' value ]

* ``name`` and ``value`` are a bare word or a quoted string, as in the tree
  and treemap DSLs. A bare name may contain ``-`` and ``.``; quote anything
  else. ``"Product page" -> "Cart"`` is a flow between two quoted names.
* Comments are ``# …``, ``// …`` and ``/* … */``.
* A ``.skey`` file may hold several ``sankey`` blocks; each is rendered as its
  own diagram.
* A flow is ``source -> target: value``. The colon and the value are
  optional; a flow without a value counts **1**.
* A node may be declared on its own (``Coal [color = "#fff3bf"];``) or appear
  only in a flow. A name that is only used by a flow is created implicitly.
* The graph must be **acyclic**. A cycle, including a flow from a node to
  itself, is reported as an error instead of being broken silently. The
  message names the nodes of one cycle and the lines of its flows, for
  example ``"A" -> "B" -> "A" (flows on lines 2, 3)``.
* A value is a non-negative decimal (``12``, ``0.5``, ``1e3``). A flow of
  ``0`` is kept in the model but drawn without a ribbon, and a node whose
  flows are all ``0`` is left out. Values whose sum is too large to draw
  are an error.
* Two flows between the same pair of nodes are drawn as two ribbons side by
  side; they are not merged.
* Within a column the nodes are ordered by the value-weighted position of
  their neighbours, so thick ribbons cross as little as possible.
* ``class NAME [attrs];`` defines reusable attributes. A node or flow applies
  them with ``[class = NAME]``; attributes written on the node or flow win.
  Classes may be defined before or after their use.

A small example:

.. code-block:: text

    sankey "Energy" {
      class source [color = "#fff3bf"];

      Coal [class = source];
      Gas [class = source];

      Coal -> Power: 30;
      Gas -> Power: 20;
      Power -> Homes: 35;
      Power -> Industry: 15;
    }

2. Values and layout
--------------------

The value is a non-negative finite number. A leaf flow without a value counts
1. The sum of a node's incoming flows and the sum of its outgoing flows are
both computed:

* A node's height follows ``max(in, out)``. This keeps the bar large enough
  for the busier side even when a source or sink does not conserve its value.
* A link's thickness follows its own value. All nodes and links in one
  diagram share one scale, so a flow with twice the value is twice as thick.
* Nodes are assigned to **layers** by the longest path through the flows.
  Every source starts in the leftmost layer. Within a layer, nodes are ordered
  by the average position of their neighbours, which keeps most links from
  crossing. A link that skips layers counts as a chain through every layer
  it passes, so it is ordered like the short links around it. The ordering
  repeats left-to-right and right-to-left passes, each followed by swaps of
  neighbouring nodes, until the number of crossings stops falling. Every
  ordering found this way, and the plain weighted ordering, is drawn, and
  the one with the fewest drawn crossings wins (heavier crossings count
  more on a tie). Ties keep the source order, so the same file always gives
  the same picture.
* ``align = left;`` (the default, spelled out) keeps those longest-path
  layers. ``align = justify;`` pushes every node without outgoing flows to
  the rightmost layer, so all sinks share one final column.
* A node that has no positive flow takes no room. A flow with value 0 is not
  drawn.

The default canvas is **900 × 520** pixels. ``width = …;`` and
``height = …;`` in the block change it. ``align`` picks the column
alignment (``left`` or ``justify``); anything else is an error. The drawing
always fits the canvas; there is no scrolling or clipping.

3. Attributes
-------------

Node attributes:

.. list-table::
   :header-rows: 1

   * - Attribute
     - Meaning
   * - ``label``
     - text to draw instead of the name
   * - ``class``
     - apply the attributes of a ``class NAME [attrs];`` definition
   * - ``color``
     - fill of the bar, and the default fill of its outgoing links (default:
       the lane-header yellow, then a soft palette)
   * - ``textcolor``
     - label color (default black)
   * - ``bold``
     - draw the label bold
   * - ``linecolor``
     - outline (default black)
   * - ``style``
     - outline style: ``dashed``, ``dotted``, ``none`` or a dash pattern
   * - ``href``
     - external link (dropped with ``--no-external``)
   * - ``target``
     - where an ``href`` opens, as in HTML: ``_blank``, ``_self``, or a window
       name

Flow attributes:

.. list-table::
   :header-rows: 1

   * - Attribute
     - Meaning
   * - ``label``
     - text drawn in the middle of the link
   * - ``class``
     - apply the attributes of a class definition
   * - ``color``
     - fill of the link (default: the source node's fill)
   * - ``fillopacity``
     - fill opacity from ``0`` to ``1`` (default ``0.45``). ``opacity`` is an
       alias
   * - ``textcolor``
     - label color (default black)
   * - ``bold``
     - draw the flow label bold
   * - ``href``
     - external link on the link (dropped with ``--no-external``)
   * - ``target``
     - where an ``href`` opens

Unknown attributes are preserved. ``ref``, ``shape`` and ``edgestyle`` are not
part of this diagram type.

4. Theme
--------

The palette matches the activity, tree and treemap diagrams:

.. list-table::
   :header-rows: 1

   * - Element
     - Color
   * - first node
     - ``#ffff99`` (the lane-header / tree-root yellow)
   * - further nodes
     - ``#cfe8ff``, ``#d9f2d9``, ``#fde0d0``, ``#fff3bf``, ``#e8f3ff``,
       ``#f3e8ff``, repeating in source order
   * - links
     - the source node's fill at 45% opacity, unless ``color`` or
       ``fillopacity`` says otherwise, plus a hairline outline in the same
       colour (twice the fill opacity, at most 1) so ribbons that touch or
       cross stay readable
   * - outline
     - ``#000000``
   * - text
     - ``#000000``

5. Rendering
------------

Output is one SVG document, so PNG, PDF and the HTML bundle come for free
through the core:

.. code-block:: text

    <title>Energy</title>
    <desc>Sankey diagram with 6 nodes and 5 flows, 100 in total.</desc>
    <g class="swimflow-sankey">
      <g class="sankey-flow" data-id="f0" data-source="n0" data-target="n1" …>
        <path d="M… C…" fill="…" fill-opacity="0.45" stroke="…"
              stroke-opacity="0.9" stroke-width="1"/>
        <title>Coal -&gt; Power: 30</title>
      </g>
      …
      <g class="sankey-node" data-id="n0" data-layer="0" …>
        <rect …/>
        <title>Coal: 30</title>
      </g>
      …
      <g class="sankey-label" data-for="n0">…</g>
      …
    </g>

Nodes are numbered ``n0``, ``n1``, … in source order; flows are ``f0``,
``f1``, …. The first layer's labels sit to the left of the bars, the last
layer's to the right, and a middle layer's above (or below) its bar. The
left and right label gutters are sized from the widest measured label in
the first and last layer, so those labels are shown in full; a gutter is at
least 36 pixels and at most 30% of the canvas width. A middle layer's label
and a flow label sit over the ribbons, so they are drawn over a white
outline (a ``<g class="sankey-halo">`` copy of the text) that keeps them
readable on any link colour. Labels that still do not fit are shortened
with **``...``** (three ASCII dots, not the Unicode ellipsis); the full
label and value are always available in an SVG ``<title>``.

Values in ``data-value``, ``data-value-in``, ``data-value-out``, the
``<title>`` texts and the ``--dump`` output keep the full precision of the
source: up to six decimals, trailing zeros dropped, never an exponent, so
``123456789`` stays ``123456789``.

The sankey diagram is static: it has **no runtime script and no toolbar**, and
an HTML bundle shows it like any other section. The core zoom works on a
sankey diagram like on every other type.

6. Examples
-----------

``examples/sankey/energy-flow.skey`` shows two carriers and three uses with
reusable ``class`` colors. ``examples/sankey/budget.skey`` runs a monthly
budget through one shared pool: a link inherits the source node's colour
unless it sets ``[color = ...]``, so the pool's outgoing flows name their own
colours to stay traceable. ``examples/sankey/website-funnel.skey`` is a
four-step funnel with a labelled loss flow and ``align = justify;``, so the
two ways to leave the funnel share the last column:

.. code-block:: console

   swimflow examples/sankey/energy-flow.skey -o energy-flow.svg
   swimflow examples/sankey/budget.skey -o budget.svg
   swimflow examples/sankey/website-funnel.skey --bundle funnel.html --embed-font
