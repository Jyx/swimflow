The venn diagram DSL
====================

.. note::

   Other languages: `dsl.rst <dsl.rst>`_ (activity),
   `sequence-dsl.rst <sequence-dsl.rst>`_ (sequence),
   `tree-dsl.rst <tree-dsl.rst>`_ (tree),
   `bst-dsl.rst <bst-dsl.rst>`_ (binary search tree),
   `treemap-dsl.rst <treemap-dsl.rst>`_ (treemap),
   `euler-dsl.rst <euler-dsl.rst>`_ (euler),
   `sankey-dsl.rst <sankey-dsl.rst>`_ (sankey),
   `sunburst-dsl.rst <sunburst-dsl.rst>`_ (sunburst) and
   `manifest-dsl.rst <manifest-dsl.rst>`_ (manifest).

A venn diagram draws **overlapping circles around an inner circle**. It is a
*diagram type* of its own (see `plugin-architecture.rst
<plugin-architecture.rst>`_) that lives in ``.venn`` files and uses the same
fonts, palette and output formats as the other diagrams. The whole drawing is
**one SVG**.

The circles are not labels on a picture: the parser keeps every size, and the
layout uses it to decide how far an outer circle reaches. A small outer circle
overlaps only the inner circle; a large one also overlaps its neighbours.

1. Grammar
----------

.. code-block:: text

    document  := venn*
    venn      := 'venn' [name] '{' statement* '}'
    statement := 'center' [name] [attrs] ';'
               | 'class' name [attrs] ';'
               | word '=' value ';'
               | circle
    circle    := name [ ':' number [ '%' ] ] [attrs] ';'
    attrs     := '[' [ attr ( ',' attr )* ] ']'
    attr      := word [ '=' value ]

* ``name`` and ``value`` are a bare word or a quoted string, as in the tree
  and treemap DSLs. A bare name may contain ``-`` and ``.``; quote anything
  else.
* Comments are ``# …``, ``// …`` and ``/* … */``.
* A ``.venn`` file may hold several ``venn`` blocks; each is rendered as its
  own diagram.
* Sizes follow the name after a **colon** and are percentages:
  ``Frontend: 100%;``, ``Backend: 80;``, ``Data;``. The ``%`` is optional;
  a bare number is still a percentage. It is the only value separator; ``=``
  stays the assignment operator of attributes and diagram settings
  (``size = 80;``).
* ``center`` declares the inner circle. It may have a name and attributes:
  ``center "Shared platform" [color = "#fff3bf"];``. Without a ``center``
  statement the inner circle is still drawn and is labelled with the block
  name (or nothing when the block is unnamed).
* ``center;``, ``center [color = red];`` and ``center "All";`` are the center
  statement. A circle that happens to be called ``center`` is written with a
  size (``center: 80%;``) or quoted (``"center": 80%;``).
* ``class NAME [attrs];`` defines reusable attributes. A circle applies them
  with ``[class = NAME]``; attributes written on the circle win. Classes may
  be defined before or after their use. Defining the same class twice in one
  block is an error that names both lines.``class;``, ``class [..];`` and
  ``class: 2%;`` are ordinary circles called ``class``.

A small example:

.. code-block:: text

    venn "Team skills" {
      class frontend [color = "#cfe8ff", linecolor = "#33415c"];

      center "Product team";

      Frontend: 100% [class = frontend];
      Backend: 90%;
      Data: 60%;
    }

2. Sizes
--------

Every circle has a **size in percent**. ``100%`` is the base radius; the
number is not an area and not a share of the canvas. The inner circle is
``100%`` unless its attributes set ``size``:

.. list-table::
   :header-rows: 1

   * - Form
     - Size
   * - ``Frontend: 100%;``
     - ``100``
   * - ``Backend: 80;``
     - ``80`` (the ``%`` is optional)
   * - ``Data;``
     - the diagram's ``size``, or ``100``
   * - ``size = 60;`` in the block
     - the default for every circle without its own size
   * - ``center "All" [size = 130];``
     - the inner circle's size

A ``size`` attribute or diagram setting may carry the sign too:
``size = 60%;``, ``[size = 130%]``.

Sizes must be finite and greater than zero. Negative sizes, zero and
malformed numbers are rejected with a line/column error; an invalid ``size``
attribute or an unknown ``class`` names the line it is written on. A size may
be at most **1000%**, wherever it is written (after the colon, as a ``size``
attribute on a circle, the center or a class, or as the diagram default);
anything larger is rejected with a line/column error, because the canvas
would grow too large to convert to PNG or PDF. Up to that cap a large circle
grows the canvas instead of being cut off.

The inner circle is always overlapped by every outer circle. The overlap is a
fixed fraction (85%) of the smaller of the two radii, so the inner circle is
never swallowed by a large outer one. An outer circle is placed on its own
radial line, at an angle of ``2π / n`` from its neighbours, starting at the
top. Its distance is:

.. code-block:: text

    distance = r_center + r_circle - 0.85 * min(r_center, r_circle)

The neighbours then decide the rest: equal circles overlap when the chord
between their centers is shorter than the sum of their radii. Small circles
stay apart and touch only the inner circle, which is exactly the behaviour the
size is there to express. The layout is described in more detail in
`plugin-architecture.rst <plugin-architecture.rst>`_.

3. Attributes
-------------

Circle attributes are the ones that make sense for a translucent circle:

.. list-table::
   :header-rows: 1

   * - Attribute
     - Meaning
   * - ``label``
     - text to draw instead of the name
   * - ``class``
     - apply the attributes of a ``class NAME [attrs];`` definition
   * - ``size``
     - size in percent (the colon form is shorter; a class may set a default)
   * - ``color``
     - fill (default: the lane-header yellow for the center, a soft palette
       for the outer circles)
   * - ``fillopacity``
     - fill opacity from ``0`` to ``1`` (default: ``0.55`` for the center,
       ``0.5`` for outer circles). ``opacity`` is an alias
   * - ``textcolor``
     - text color (default black)
   * - ``bold``
     - draw the label bold (``bold = false`` turns it off, for instance on a
       circle whose class sets it)
   * - ``linecolor``
     - outline (default black)
   * - ``style``
     - outline style: ``dashed``, ``dotted``, ``none`` or a dash pattern
   * - ``href``
     - external link (dropped with ``--no-external``)
   * - ``target``
     - where an ``href`` opens, as in HTML: ``_blank``, ``_self``, or a window
       name

Unknown attributes are preserved. ``ref``, ``shape`` and ``edgestyle`` are
not part of this diagram type.

Diagram attributes:

.. list-table::
   :header-rows: 1

   * - Attribute
     - Meaning
   * - ``size``
     - default size in percent for circles without their own (default ``100``)
   * - ``width`` / ``height``
     - minimum canvas size in pixels. The canvas grows automatically to fit
       the circles; these values only add space around them. Values above
       10000 are clamped to 10000

4. Theme
--------

The palette matches the activity, tree and treemap diagrams:

.. list-table::
   :header-rows: 1

   * - Element
     - Color
   * - inner circle
     - ``#ffff99`` (the lane-header / tree-root yellow)
   * - outer circles
     - ``#cfe8ff``, ``#d9f2d9``, ``#fde0d0``, ``#fff3bf``, ``#e8f3ff``,
       ``#f3e8ff``, repeating in source order
   * - outline
     - ``#000000``
   * - label text
     - ``#000000``

Fills are translucent by default so the intersections stay visible. A
``color`` attribute overrides the fill of that circle only; children do not
exist here, so nothing is inherited except through a ``class``. The outline
and the label are drawn after the fills, so text stays readable in an
intersection.

5. Rendering
------------

Output is one SVG document, so PNG, PDF and the HTML bundle come for free
through the core:

.. code-block:: text

    <g class="swimflow-venn">
      <g class="venn-circle venn-center" data-id="n0" data-size="100" …>
        <circle …/>
        <title>Shared platform (100%)</title>
      </g>
      <g class="venn-circle venn-circle" data-id="n1" data-size="100" …>
        <circle …/>
        <title>Frontend (100%)</title>
      </g>
      …
      <g class="venn-label venn-center-label" data-for="n0">…</g>
      <g class="venn-label venn-circle-label" data-for="n1">…</g>
      …
    </g>

The ``<svg>`` element starts with a ``<title>`` (the block name, else the
center label, else ``Venn diagram``) and a ``<desc>`` that lists the inner
circle and every outer circle with its size, for screen readers.

The center is ``n0``; outer circles are ``n1``, ``n2``, … in source order.
The ``data-*`` attributes carry the geometry, so a future runtime can change
the view without a re-render. The venn diagram is static: it has **no
runtime script and no toolbar**, and an HTML bundle shows it like any other
section. The core zoom works on a venn diagram like on every other type.

Labels are placed in the part of a circle that the inner circle does not
cover: the center label at the center, an outer label pushed outwards along
its radius. Labels that do not fit are shortened with **``...``** (three ASCII
dots, not the Unicode ellipsis); the full label and size are always available
in an SVG ``<title>``.

The outer circles reach far into the inner one, so the center label rarely
has the inner circle to itself. When it fits in the part no outer circle
covers it is drawn as is. Otherwise it may be up to 1.5 times the inner
radius wide (shortened beyond that) and is drawn on a translucent white plate
(``class="venn-label-plate"``) so it stays readable over the overlaps.

Labels are placed in order: the center first, then the outer circles in
source order. An outer label that would overlap a label placed before it,
which happens with many large neighbours, is moved further out along its
radius in fixed steps, staying inside its own circle. If it still collides it
is shortened step by step, and as a last resort it gets a plate too. The
steps are fixed, so the same input always gives the same placement.

6. Examples
-----------

``examples/venn/skills.venn`` shows four differently sized sets and reusable
``class`` colors. ``examples/venn/release-overlap.venn`` uses a large set that
reaches several neighbours next to a small one that only reaches the center,
and grows the canvas with ``width``/``height``:

.. code-block:: console

   swimflow examples/venn/skills.venn -o skills.svg
   swimflow examples/venn/release-overlap.venn --bundle overlap.html --embed-font
