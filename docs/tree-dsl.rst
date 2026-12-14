The tree diagram DSL
====================

.. note::

   Other languages: `dsl.rst <dsl.rst>`_ (activity),
   `sequence-dsl.rst <sequence-dsl.rst>`_ (sequence),
   `bst-dsl.rst <bst-dsl.rst>`_ (binary search tree),
   `treemap-dsl.rst <treemap-dsl.rst>`_ (treemap),
   `venn-dsl.rst <venn-dsl.rst>`_ (venn),
   `euler-dsl.rst <euler-dsl.rst>`_ (euler),
   `sankey-dsl.rst <sankey-dsl.rst>`_ (sankey),
   `sunburst-dsl.rst <sunburst-dsl.rst>`_ (sunburst) and
   `manifest-dsl.rst <manifest-dsl.rst>`_ (manifest).

A tree diagram draws a hierarchy: a root, its children, their children and so
on. It is a *diagram type* of its own (see
`plugin-architecture.rst <plugin-architecture.rst>`_) that lives in ``.tree``
files (``.treediag`` works too) and uses the same fonts, colors and output
formats as the other types. The whole tree is drawn as **one SVG**.

1. Grammar
----------

.. code-block:: text

    document  := tree*
    tree      := 'tree' [name] '{' statement* '}'
    statement := 'root' [name] [attrs] ( ';' | '{' node* '}' )
               | word '=' value ';'              # a diagram attribute
               | name '->' name ('->' name)* [attrs] ';'   # a link
               | node
    node      := name [attrs] ( ';' | '{' node* '}' )
    attrs     := '[' [ attr ( ',' attr )* ] ']'
    attr      := word [ '=' value ]

* ``name`` and ``value`` are a bare word (``Core``, ``#``-free, may contain
  ``-`` and ``.``) or a quoted string (``"Build & CI"``).
* Comments are ``# …``, ``// …`` and ``/* … */``.
* A ``tree`` file may hold several ``tree`` blocks; each is rendered as its
  own diagram.
* ``root;``, ``root [..]`` and ``"root"`` are ordinary nodes called "root";
  only ``root`` followed by a name or ``{`` is the root statement. At most one
  per tree.
* Nodes may nest 200 levels deep.

2. Statements
-------------

The root
~~~~~~~~

``root "Acme Corp" [color = "#ffff99"];`` sets the label and look of the root.
Without it the root is labelled with the tree name, or ``root``.
``root X { … }`` is the same, with the children inline.

Nodes
~~~~~

A node is a name, optional attributes, and either ``;`` (a leaf) or a block of
children (a branch). Attributes before the brace are legal here.

.. list-table::
   :header-rows: 1

   * - Attribute
     - Meaning
   * - ``label``
     - text to draw instead of the name
   * - ``color``
     - fill (default white; the root is ``#ffff99``, the lane header yellow)
   * - ``textcolor``
     - text color (default black)
   * - ``bold``
     - draw the text bold (``bold = false`` turns it off). The glyphs are
       outlined in their own color, so it works with any font, the built-in
       one included, and looks the same in SVG, PNG and PDF; box sizes do not
       change
   * - ``linecolor``
     - outline (default black)
   * - ``shape``
     - ``roundedbox`` for rounded corners
   * - ``style``
     - ``dotted``, ``dashed`` or a dash pattern, as in activity diagrams
   * - ``href``
     - external link (dropped with ``--no-external``)
   * - ``target``
     - where an ``href`` opens, as in HTML: ``_blank`` for a new tab (with
       ``rel="noopener noreferrer"``), ``_self``, or a window name. Without it
       the live preview loads the page in its own frame, which many sites
       refuse
   * - ``edgelabel``
     - a label on the connector into the node
   * - ``edgestyle``
     - ``dashed``, ``dotted`` or a dash pattern draws the connector into the
       node dashed, always with the standard dashed pattern (the shared stems
       and buses carry one pattern for every child); ``style`` is the node's
       own outline. Where the connector merges with a solid one, the solid
       line wins: a shared stretch of the bus is dashed only if every child
       that uses it is dashed
   * - ``arrow``
     - end the connector into the node in an arrowhead on the node's edge (off
       by default, unless the tree says ``arrows = yes;``; ``arrow = false`` turns
       it off)
   * - ``id``
     - a name for the node that links (``a -> b``) refer to; optional,
       and must be unique within the tree
   * - ``collapsed``
     - start with the children folded away (``collapsed = false`` unfolds)
   * - ``ref``
     - open another ``tree`` block of the same file (``ref = "#id"`` or
       ``ref = id``)

Unknown attributes are preserved. A ``ref`` to an unknown tree or to another
file (``other.tree#id``, not supported yet) is reported as a warning and drawn
as a disabled link.

Links
~~~~~

``a -> b [attrs];`` inside a ``tree`` block draws a helper arrow from the
node with ``id = a`` to the node with ``id = b``. The nodes need not be
related: the arrow annotates the tree and takes no part in the layout. It
starts and ends on the border of its nodes, never inside them, and is drawn
over any node it crosses (``layer = under`` draws it under the nodes
instead); a label is always drawn on top. ``a -> b -> c`` draws one
arrow per ``->``, all with the same attributes. ``->`` needs no spaces
around it.

The ends are always ``id`` values, never node names, since names may repeat.
An unknown id, an id used by two nodes and a link from a node to itself are
errors.

.. list-table::
   :header-rows: 1

   * - Attribute
     - Meaning
   * - ``edgestyle``
     - ``dotted``, ``dashed`` or a dash pattern (default solid)
   * - ``color``
     - the color of the line and the arrowhead (default black)
   * - ``arrow``
     - the arrowhead at ``b``; on by default, ``arrow = no`` turns it off
   * - ``from``, ``to``
     - ``top``, ``bottom``, ``left`` or ``right`` (case-insensitive): the end
       sits in the middle of that side of its node. Any other value is an
       error
   * - ``bend``
     - draw a smooth curve instead of a straight line. A bare ``bend`` bows
       out by a fifth of the distance between the ends; ``bend = 40`` bows
       out 40 pixels to the left of the direction of travel and
       ``bend = -40`` to the right. ``bend = no`` (or ``0``) is straight;
       any other value is an error
   * - ``angled``
     - route the arrow with right angles instead (it wins over ``bend``)
   * - ``layer``
     - ``over`` (default) or ``under``: whether the arrow is drawn over or
       under the nodes it crosses
   * - ``label``
     - text on a white box in the middle of the arrow (of its middle
       segment when it is angled)
   * - ``textcolor``
     - the color of the label (default black)

A straight arrow without sides runs along the line between the centers of the
two nodes, cut at their borders; with one side named, the other end is where
the line toward that point leaves its node. A curve is a quadratic Bézier
whose control point sits off the middle of the line between the two anchors
(a named side, or the center), and an end without a side leaves its node
toward that control point; the arrowhead follows the curve. An angled arrow
leaves and enters its nodes at a right angle, with a short stub, and takes
the fewest turns; an end without a side uses the side that faces the other
node. Like the
activity diagram's sides, the route does not steer around other nodes.
The canvas grows to the right and at the bottom to hold an arrow that runs
past the nodes, and its label. When a fold hides an end, the arrow goes to the nearest
shown ancestor instead and is drawn faded; when both ends fold into the same
node, it is not drawn.

Folding branches
~~~~~~~~~~~~~~~~

Every node with children has a circle drawn where the connector leaves the
node — the middle of its bottom edge, or of its right edge in landscape: a
**minus** while the children are shown, a **plus** while they are folded away.
In an HTML bundle (the live preview and ``--bundle``) clicking the circle (or
pressing Enter/Space on it) folds or unfolds the branch and the tree is laid
out again, so the canvas shrinks and grows. In the top bar of a bundle, next
to the zoom controls, two buttons, **Collapse all** and **Expand all**, fold
every branch (the ones inside a folded branch too) or unfold them all, and a
third, **Hide folding** / **Show folding**, hides or shows the circles without
changing the folds or the layout. They are HTML
controls, so an SVG, PNG or PDF has none. ``swimflow`` on the command line
writes the initial state (``collapsed`` branches folded). The **Download**
button of the live preview writes what is on screen: the folds the user made
are sent along, so a PNG, PDF, SVG or HTML shows the same branches folded (and
no circles if they were hidden), and
an export of a file with several trees contains the tree that is open.

How it works: the SVG carries the geometry of every node in ``data-*``
attributes and the bundle includes ``src/plugin/tree/runtime.js``, a port of
the Rust layout. ``tests/tree_runtime.js`` compares the two on every state and
``tests/tree_dom_runtime.js`` clicks through a fake DOM, so a click always
gives the picture the renderer would have drawn for that state.

Diagram attributes
~~~~~~~~~~~~~~~~~~

``orientation = portrait;`` (default, root on top) or
``orientation = landscape;`` (root on the left).

``arrows = yes;`` ends every connector in an arrowhead, as if each node had
``arrow``; a node with ``arrow = false`` keeps a plain connector. The default
is ``arrows = no;``.

3. Layout
---------

A tidy-tree layout (folded subtrees take no room): leaves sit side by side,
every parent is centered over its children, nodes of one level start on the
same line and connectors are orthogonal (a trunk from the parent, a bus across
the children, a drop into each child, drawn once). Node width follows the
measured label (min 80, max 220 px, longer labels wrap); levels are 48 px
apart, or more when an ``edgelabel`` needs the room. Everything is integer
and deterministic.
