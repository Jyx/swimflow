The sunburst diagram DSL
========================

.. note::

   Other languages: `dsl.rst <dsl.rst>`_ (activity),
   `sequence-dsl.rst <sequence-dsl.rst>`_ (sequence),
   `tree-dsl.rst <tree-dsl.rst>`_ (tree),
   `bst-dsl.rst <bst-dsl.rst>`_ (binary search tree),
   `treemap-dsl.rst <treemap-dsl.rst>`_ (treemap),
   `venn-dsl.rst <venn-dsl.rst>`_ (venn),
   `euler-dsl.rst <euler-dsl.rst>`_ (euler),
   `sankey-dsl.rst <sankey-dsl.rst>`_ (sankey),
   `pie-dsl.rst <pie-dsl.rst>`_ (pie chart) and
   `manifest-dsl.rst <manifest-dsl.rst>`_ (manifest).

A sunburst draws a **hierarchy as rings**: the root is the center circle and
every deeper level is an annular ring. A node's angular span is its share of
its parent, so the picture follows the same numbers as a treemap but keeps the
depth as radius instead of area. It is a *diagram type* of its own (see
`plugin-architecture.rst <plugin-architecture.rst>`_) that lives in ``.sbrst``
files and uses the same fonts, palette and output formats as the other
diagrams. The whole drawing is **one SVG**.

1. Grammar
----------

.. code-block:: text

    document  := sunburst*
    sunburst  := 'sunburst' [name] '{' statement* '}'
    statement := 'root' [name] [attrs] ( ';' | '{' node* '}' )
               | 'class' name [attrs] ';'
               | word '=' value ';'
               | node
    node      := name [ ':' number ] [attrs] ( ';' | '{' node* '}' )
    attrs     := '[' [ attr ( ',' attr )* ] ']'
    attr      := word [ '=' value ]

* ``name`` and ``value`` are a bare word or a quoted string, as in the tree
  and treemap DSLs. A bare name may contain ``-`` and ``.``; quote anything
  else.
* Comments are ``# …``, ``// …`` and ``/* … */``.
* A ``.sbrst`` file may hold several ``sunburst`` blocks; each is rendered as
  its own diagram.
* A node ends in ``;`` when it is a leaf and has a braced body when it has
  children: ``Housing: 1500 { Rent: 1000; Utilities: 500; }``.
* The number follows the name after a **colon**. A leaf without a number
  counts 1; a container without one uses the sum of its children. An explicit
  container value decides its own share among its siblings and is the total
  its children divide up: if they add up to less, the rest of its wedge stays
  empty; if they add up to more, they are scaled down to fill it.
* ``root "…" [attrs];`` sets the label and look of the center circle. A bare
  ``root;``, ``root [..];`` or ``root: 42;`` is an ordinary node called
  ``root``.
* ``class NAME [attrs];`` defines reusable attributes. A node applies them
  with ``[class = NAME]``; attributes written on the node win. Classes may be
  defined before or after their use.

A small example:

.. code-block:: text

    sunburst "Budget" {
      class housing [color = "#cfe8ff"];

      root "Monthly budget";

      Housing: 1500 [class = housing] {
        Rent: 1000 [class = housing];
        Utilities: 500 [class = housing];
      }
      Food: 620;
      Savings: 400;
    }

2. Values and layout
--------------------

The number is a weight, not an angle. A node's angular width is its weight
divided by the sum of its siblings' weights. A parent's own value is the total
its children divide up, so a child can be a fraction of its parent:

.. code-block:: text

    Images: 80 {
      Anime: 10;
    }

``Anime`` takes one eighth of ``Images``; the other seven eighths stay empty.
This is different from a treemap, where the children always fill the parent's
interior. If the children add up to more than the parent, they are scaled down
to fill the parent instead of overflowing into their siblings.

* A leaf without a value counts 1.
* A container without a value uses the sum of its children, so its children
  fill its wedge.
* A node with weight 0 takes no room. Zero-weight children are left out.
* A container without a value whose children all weigh 0 is an **error**
  that names the container and its line (it would otherwise vanish with its
  whole branch). Give it a value, even ``0``, to keep it out on purpose.
* The root is the center circle. Its radius is 18% of the available radius
  (at least 24 pixels), and the remaining radius is divided evenly among the
  deeper levels.
* The first child starts at the top and the siblings follow clockwise in
  source order.

The default canvas is **720 × 720** pixels. ``width = …;`` and
``height = …;`` in the block change it. The drawing always fits the canvas;
there is no scrolling or clipping.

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
     - fill (default: lane-header yellow for the root, a soft palette for the
       rings)
   * - ``fillopacity``
     - fill opacity from ``0`` to ``1`` (default ``1``). ``opacity`` is an
       alias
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

Unknown attributes are preserved. ``ref``, ``shape`` and ``edgestyle`` are not
part of this diagram type.

4. Theme
--------

The palette matches the activity, tree and treemap diagrams:

.. list-table::
   :header-rows: 1

   * - Element
     - Color
   * - root circle
     - ``#ffff99`` (the lane-header / tree-root yellow)
   * - ring segments
     - ``#cfe8ff``, ``#d9f2d9``, ``#fde0d0``, ``#fff3bf``, ``#e8f3ff``,
       ``#f3e8ff``, repeating in depth-first source order
   * - outline
     - ``#000000``
   * - text
     - ``#000000``

5. Rendering
------------

Output is one SVG document, so PNG, PDF and the HTML bundle come for free
through the core:

.. code-block:: text

    <g class="swimflow-sunburst" data-cx="360" data-cy="360"
       data-inner-radius="60" data-radius="336">
      <g class="sunburst-node sunburst-depth-0" data-id="n0" data-depth="0" …>
        <circle …/>
        <title>Monthly budget: 2900</title>
      </g>
      <g class="sunburst-node sunburst-depth-1" data-id="n1" data-parent="n0" …>
        <path d="M… A… Z" …/>
        <title>Housing: 1500</title>
      </g>
      …
      <g class="sunburst-label sunburst-depth-1-label" data-for="n1">…</g>
      …
    </g>

Nodes are numbered ``n0``, ``n1``, … in **depth-first source order**. The
``data-parent``, ``data-depth``, angle and radius attributes make the
hierarchy explicit. The root is drawn as a circle; every deeper segment is an
annular sector, and a segment that fills a whole ring is drawn as a ring.
Labels are horizontal and centred in their segment. A label gets the widest
horizontal box around the middle of its segment that stays inside the
segment, so a label on the left or right of a thin ring is shortened sooner
than one at the top. A segment too small for even a few characters has no
label. Labels that do not fit are
shortened with **``...``** (three ASCII dots, not the Unicode ellipsis); the
full label and value are always available in an SVG ``<title>``. Values in
``data-value`` and the ``<title>`` keep six significant digits (trailing zeros
dropped, no exponent), so ``.0004`` prints as ``0.0004`` rather than ``0``.

In an **HTML bundle** the diagram is interactive. Clicking a segment outside
the center makes it the center and lays its descendants out as rings around
it; clicking the center goes one level up. In the new view a label is shown only
where its text fits its new segment. The **Reset view** button in the top
bar returns to the root. A segment that has an ``href`` keeps its normal link
behaviour instead of drilling in. The runtime keeps the current focus in the
group's ``data-focus`` attribute, so a download from the live preview shows the
same segment as the center. An SVG, PNG or PDF export of a focused view is
drawn with that segment as its center; an HTML export keeps every node and
opens at the focused one.

Labels are refitted to the new size of their segment after a drill-down: a
label shortened in the full view shows more of its text, or all of it, once
its segment is wider, and is hidden when not even ``...`` fits. The browser
never measures text for this. In a bundle every label group carries its whole
text in ``data-text`` and, in ``data-widths``, the measured width of every
truncation the renderer could pick (entry *i* is the first *i* characters plus
``...``, the last entry is the whole label); the group's ``data-label-height``
gives the label height. The runtime picks the longest entry that fits, with the
same room rule as the renderer. A diagram drawn with ``--text-as-paths`` has
outlined glyphs that cannot be retexted, so its labels keep the text of the
full view and are only shown where that text fits.

Every segment is one stop of the **Tab** key (its
label is not a second one); **Enter** or **Space** acts like a click and
**Escape** goes one level up. A focused segment is marked along its arc
instead of with a rectangular box around the chart. The mark is a separate
``sunburst-focus-ring`` path drawn above every segment (and below the
labels), so the neighbouring segments never cover part of it; it follows the
segment through a drill-down and is hidden when the focus leaves.

A standalone SVG, PNG or PDF has **no runtime script and no toolbar**, and the
core zoom works on a sunburst diagram like on every other type.

6. Examples
-----------

``examples/sunburst/budget.sbrst`` nests three spending groups and reuses
``class`` colors. ``examples/sunburst/disk-usage.sbrst`` shows a checkout with
nested code and asset folders:

.. code-block:: console

   swimflow examples/sunburst/budget.sbrst -o budget.svg
   swimflow examples/sunburst/disk-usage.sbrst --bundle disk.html --embed-font
