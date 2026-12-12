The pie chart DSL
=================

.. note::

   Other languages: `dsl.rst <dsl.rst>`_ (activity),
   `sequence-dsl.rst <sequence-dsl.rst>`_ (sequence),
   `tree-dsl.rst <tree-dsl.rst>`_ (tree),
   `bst-dsl.rst <bst-dsl.rst>`_ (binary search tree),
   `treemap-dsl.rst <treemap-dsl.rst>`_ (treemap),
   `venn-dsl.rst <venn-dsl.rst>`_ (venn),
   `euler-dsl.rst <euler-dsl.rst>`_ (euler),
   `sankey-dsl.rst <sankey-dsl.rst>`_ (sankey),
   `sunburst-dsl.rst <sunburst-dsl.rst>`_ (sunburst) and
   `manifest-dsl.rst <manifest-dsl.rst>`_ (manifest).

A pie divides a **circle into one slice per item**: each slice spans its
share of the total, so the picture answers "how much of the whole?". It is a
*diagram type* of its own (see
`plugin-architecture.rst <plugin-architecture.rst>`_) that lives in ``.pie``
files and uses the same fonts, palette and output formats as the other
diagrams. The whole drawing is **one SVG**, static like the venn and the
sankey: no runtime, no toolbar.

1. Grammar
----------

.. code-block:: text

    document := pie*
    pie      := 'pie' [name] '{' statement* '}'
    statement := 'root' [name] [attrs] ';'
               | 'legend' [attrs] ';'
               | 'class' name [attrs] ';'
               | word '=' value ';'
               | slice
    slice    := name [ ':' number ] [attrs] ';'
    attrs    := '[' [ attr ( ',' attr )* ] ']'
    attr     := word [ '=' value ]

* ``name`` and ``value`` are a bare word or a quoted string, as in the tree
  and treemap DSLs. A bare name may contain ``-`` and ``.``; quote anything
  else.
* Comments are ``# …``, ``// …`` and ``/* … */``.
* A ``.pie`` file may hold several ``pie`` blocks; each is rendered as its
  own diagram.
* A slice always ends in ``;`` — a pie has exactly **one level**. A braced
  body is rejected with a hint to the sunburst, which draws hierarchies as
  rings.
* The number follows the name after a **colon**. A slice without a number
  weighs 1. A slice weighing 0 takes no room.
* ``root "…" [attrs];`` sets the label drawn in the center of a donut (the
  block name is used when there is no ``root`` statement, and ``total`` when
  the block has no name either). A bare ``root;``, ``root [..];`` or
  ``root: 42;`` is an ordinary slice called ``root``.
* ``legend [position = …, title = …];`` places the legend block (section 3.1).
  It is only a statement when its attribute list names a ``position`` or a
  ``title``; ``legend;``, ``legend [color = red];`` and ``legend: 42;`` are
  ordinary slices called ``legend``, the same way a lone ``root`` or ``class``
  stays a slice.
* ``class NAME [attrs];`` defines reusable attributes. A slice applies them
  with ``[class = NAME]``; attributes written on the slice win. Classes may be
  defined before or after their use.
* A pie needs at least one slice with a value above 0; a file whose slices
  all weigh 0 is an error.

A small example:

.. code-block:: text

    pie "Monthly budget" {
      class essentials [color = "#cfe8ff"];

      Rent: 1200 [class = essentials];
      Groceries: 600 [class = essentials];
      Utilities: 350;
      Transport: 250;
      Savings: 600;
    }

2. Values and layout
--------------------

The number is a weight, not an angle. A slice's angular width is its weight
divided by the sum of all weights, and the slices fill the full circle in
source order, drawn **clockwise from the top**. ``start = 90;`` rotates the
whole diagram so the first slice starts at 3 o'clock; the angle is degrees.

The circle takes the canvas that is left once the legend block is cut off the
side it sits on, and its radius is what is left of that after the margins. A
slice whose wedge is too thin for its label keeps the label out of the picture
— the legend lists it anyway, so nothing is lost.

Percentages are shares of that same total. A value of ``3`` among weights
``3 + 1`` reads ``75%``.

3. Diagram attributes
---------------------

Write them as ``name = value;`` statements directly in the block:

.. list-table::
   :header-rows: 1

   * - Attribute
     - Meaning
   * - ``width``, ``height``
     - canvas size in pixels (default 720 by 720)
   * - ``donut``
     - ``true`` punches a hole (half the radius); a fraction such as ``0.35``
       sets its size; ``false`` (the default) keeps the full circle. The
       ``root`` label and the total are drawn in the hole.
   * - ``start``
     - rotation in degrees, clockwise from the top (default 0)
   * - ``showvalue``
     - what the label in the wedge shows after the name: the percent
       (default), the number (``value``) or nothing (``false``). A slice can
       override it with its own ``showvalue`` attribute.
   * - ``legend``
     - ``false`` leaves the legend out (default: drawn under the circle).
       ``top``, ``bottom``, ``left`` or ``right`` draws it on that side, the
       same way as the ``legend`` statement of section 3.1.

3.1 The legend block
--------------------

``legend [title = "…", position = right];`` says which side of the circle the
legend block sits on and gives it a heading. The block lists one row per
slice, so the statement carries no entries.

.. code-block:: text

    pie "Monthly budget" {
      legend [title = "Where the month goes", position = right];

      Rent: 1200;
      Groceries: 600;
      Utilities: 350;
    }

* ``position`` is one of ``top | bottom | left | right`` (default ``bottom``),
  the values the activity diagram's legend takes.
* ``title`` draws a heading above the rows.
* **A statement defaults to the right.** A pie that says ``legend [..];``
  without a ``position`` puts its block beside the circle, while a pie that
  says nothing at all keeps the block under the circle it always had. A
  ``legend = …;`` attribute places the block the same way and ``legend =
  false;`` still leaves the whole canvas to the circle.
* A block on the left or the right is a column of 190 pixels beside the
  circle; a block above or below is as wide as the circle's box. Rows that do
  not fit are shortened with ``...``, as the wedge labels are.

4. Slice attributes and classes
-------------------------------

.. list-table::
   :header-rows: 1

   * - Attribute
     - Meaning
   * - ``label``
     - the text to draw instead of the name
   * - ``class``
     - the name of a ``class`` definition to apply
   * - ``color``
     - slice fill (default: the palette, cycling per slice)
   * - ``linecolor``
     - slice outline (default black)
   * - ``fillopacity``
     - fill opacity 0..1 (``opacity`` is an alias)
   * - ``textcolor``
     - label colour (default black)
   * - ``bold``
     - draw the label heavier
   * - ``style``
     - ``dashed`` outline
   * - ``showvalue``
     - override the diagram's setting for this slice
   * - ``href``, ``target``
     - a link on the slice (``--no-external`` drops it)

Labels that do not fit inside the wedge are shortened with ``...``. The
legend rows repeat the slice colour, name, value and percent, and are
shortened the same way.

5. Output
---------

Every slice carries a ``<title>`` (``name: value (percent%)``) so hovering
explains it. In an HTML bundle the pie behaves like the venn and the sankey:
one section, the core zoom, and no plugin runtime.

The complete grammar is the one at the top of this document; the behaviour is
fixed by the tests in ``tests/pie.rs`` and the plugin's unit tests.
