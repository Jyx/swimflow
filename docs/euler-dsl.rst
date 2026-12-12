The euler diagram DSL
=====================

.. note::

   Other languages: `dsl.rst <dsl.rst>`_ (activity),
   `sequence-dsl.rst <sequence-dsl.rst>`_ (sequence),
   `tree-dsl.rst <tree-dsl.rst>`_ (tree),
   `bst-dsl.rst <bst-dsl.rst>`_ (binary search tree),
   `treemap-dsl.rst <treemap-dsl.rst>`_ (treemap),
   `venn-dsl.rst <venn-dsl.rst>`_ (venn),
   `sankey-dsl.rst <sankey-dsl.rst>`_ (sankey),
   `sunburst-dsl.rst <sunburst-dsl.rst>`_ (sunburst) and
   `manifest-dsl.rst <manifest-dsl.rst>`_ (manifest).

An euler diagram draws **sets as circles** (or, per set, as rounded
rectangles and ellipses). A set's children are drawn inside
its circle; siblings stay separate unless an ``overlap`` statement says they
share a region (two sets, or three around a shared middle), while the outermost sets sit next to each other. It is a
*diagram type* of its own (see
`plugin-architecture.rst <plugin-architecture.rst>`_) that lives in ``.elr``
files and uses the same fonts, palette and output formats as the other
diagrams. The whole drawing is **one SVG**.

The difference from a venn diagram is the meaning of the picture: a venn
diagram shows every possible intersection of its sets, while an euler diagram
shows only the relationships the source declares: this set contains that one,
these two share a region, and these sets are separate. A venn diagram can have
regions with no members; an euler diagram never adds an empty relation. That
makes it the natural picture for a taxonomy or a collection of groups with a
few real intersections.

1. Grammar
----------

.. code-block:: text

    document  := euler*
    euler     := 'euler' [name] '{' statement* '}'
    statement := 'class' name [attrs] ';'
               | word '=' value ';'
               | 'overlap' name ( ',' name )+ '{' set '}' [ ';' ]
               | 'disjoint' name ( ',' name )+ ';'
               | set
    set       := name [ ':' number [ '%' ] ] [attrs] ( ';' | '{' scope* '}' )
    scope     := set | 'overlap' name ( ',' name )+ '{' set '}' [ ';' ]
               | 'disjoint' name ( ',' name )+ ';'
    attrs     := '[' [ attr ( ',' attr )* ] ']'
    attr      := word [ '=' value ]

* ``name`` and ``value`` are a bare word or a quoted string, as in the tree,
  treemap and venn DSLs. A bare name may contain ``-`` and ``.``; quote
  anything else.
* Comments are ``# …``, ``// …`` and ``/* … */``.
* A ``.elr`` file may hold several ``euler`` blocks; each is rendered as its
  own diagram.
* A set with a braced body contains the sets inside it:
  ``Animals { Mammals { Dogs; Cats; } Birds; }``. A set that ends in ``;`` is
  a leaf.
* Inside a block, ``overlap A, B { Label }`` makes two **direct siblings**
  share a region and labels that region:
  ``overlap "Cat owners", "Dog owners" { Both; }``. Three siblings may share
  one region, ``overlap A, B, C { All; }``, when each of their pairs is
  declared too (see section 3). Four siblings may share one region when every
  smaller combination is declared too; they are then drawn as ellipses.
  Five or more are rejected. ``overlaps`` is accepted as an alias. The names must
  be distinct direct children of that block. A set may belong to more than one
  overlap group in a scope, so it can have several distinct intersections.
  The body describes an intersection label; it does not create another set.
* ``disjoint A, B;`` explicitly declares that two direct siblings have an
  empty intersection. Several names may be listed. A pair named in neither an
  ``overlap`` nor a ``disjoint`` statement has no declared relationship; the
  layout keeps it apart by default but does not treat that placement as a
  mathematical claim.
* Sizes follow the name after a **colon** and are percentages:
  ``Mammals: 80%;``, ``Birds: 45;``, ``Fish;``. The ``%`` is optional; a bare
  number is still a percentage. It is the only value separator; ``=`` stays
  the assignment operator of attributes and diagram settings
  (``size = 70;``).
* ``class NAME [attrs];`` defines reusable attributes. A set applies them with
  ``[class = NAME]``; attributes written on the set win. Classes may be
  defined before or after their use. ``class;``, ``class [..];`` and
  ``class: 2%;`` are ordinary sets called ``class``.

A small example:

.. code-block:: text

    euler "Animal classes" {
      class warm [color = "#fff3bf", linecolor = "#8a6d00"];

      Animals {
        Vertebrates {
          Mammals { Dogs: 55%; Cats: 55%; }
          Birds: 45%;
        }
        Invertebrates {
          Insects: 40% [class = warm];
          Molluscs: 35%;
        }
      }
    }

2. Sizes
--------

For an ordinary set, the percentage after its name is a **set-radius size**.
``100%`` is the base radius of the current scope; the number is not an area,
not a parent-relative percentage and not a percentage of the canvas or an
implicit universe. Nested sets use the same base unit, although their parent
may grow to contain them. A set without a size uses the diagram's ``size``
(or ``100``):

.. list-table::
   :header-rows: 1

   * - Form
     - Size
   * - ``Mammals: 80%;``
     - ``80``
   * - ``Birds: 45;``
     - ``45`` (the ``%`` is optional)
   * - ``Fish;``
     - the diagram's ``size``, or ``100``
   * - ``size = 60;`` in the block
     - the default for every set without its own size
   * - ``Mammals [size = 80];``
     - the size attribute form

The percentage in an overlap body is an **intersection-radius size** relative
to the same scope base unit. It gives the intersection label a nominal
radius and is clamped to the common area available between the parent
curves. It does not create a curve, change the parent radii or mean that the
intersection is 100% of either parent.

All numeric percentages therefore use one reference: the scope's 100%-radius
unit. What differs is the object being measured: a set curve or an
intersection label. The DSL does not currently have parent-relative or
universe-relative size forms. Those meanings are never inferred from a
plain percentage. A future syntax would have to name its reference
explicitly.

Sizes must be finite and greater than zero. Negative sizes, zero and malformed
numbers are rejected with a line/column error.

A **parent's size is a minimum**. Its children are measured first and the
parent grows until they fit, so a parent never cuts off the sets inside it.
The layout is deterministic:

* A leaf keeps its requested radius.
* A parent places its children on a ring. With several children the ring is
  chosen so that the closest pair (two neighbours on the ring) has at least
  the two radii plus a gap between them. The first child sits half a step
  left of the top, so the children read clockwise in source order and the
  top stays free for the parent's label. The ring is then centered
  horizontally, so children of different sizes do not leave empty space
  on one side.
* A single child is offset a little below the parent's center. That keeps the
  parent's label at the top and shows that the child is inside it.
* The parent's radius is the requested radius or the distance from its center
  to the farthest child extent plus a padding, whichever is larger.
* Two sets named by ``overlap A, B { ... }`` are treated as one unit in that
  ring: their circles are placed side by side with a **lens**. The lens is
  60% of the smaller radius, and the intersection label is scaled to fit
  inside it. Units that do not overlap stay separate.
* The outermost sets are placed in a row, left to right. An outermost pair
  follows the same overlap rule; otherwise the sets do not overlap.

Shapes
~~~~~~

A set is a circle unless it says ``shape = rect`` (a rectangle with rounded
corners) or ``shape = ellipse``. Any other value is kept as an unknown
attribute and draws a circle, as before shapes existed. A rect or an ellipse
leaf is as wide as a circle of the same size and a little flatter (60% and
65% of its width in height).

A rect or ellipse **parent** puts its children in a grid instead of on a
ring: as many columns as the square root of the number of children, rounded
up. ``arrange = row`` puts them in one row and ``arrange = column`` in one
column, which is handy for layers. The parent grows until the grid fits with
a padding and a band at the top for its label; an ellipse grows until its
curve passes the corners of that box. Children of any shape can be mixed in
any parent:

.. code-block:: text

    euler "Layers" {
      class layer [shape = rect, arrange = row];
      System [shape = rect, arrange = column] {
        Presentation [class = layer] { Web; Mobile; }
        Storage [class = layer] { Database [shape = rect]; Cache [shape = rect]; }
      }
    }

Two **rect** siblings may overlap: they are placed side by side and share a
strip 60% as wide as the narrower one, with the intersection label scaled to
fit the strip. An ellipse cannot overlap, a rect can overlap only a rect, and
a rect set can be in only one overlap group; these cases are rejected with
the line of the ``overlap`` statement because the layout cannot draw them
reliably.

The exact placement is described, module by module, in
`plugin-architecture.rst <plugin-architecture.rst>`_.

3. Overlaps
-----------

Nesting says that one set is contained in another. ``overlap A, B { Label }``
says that two sibling sets have members in common without either containing
the other. The body is a label for that shared area, not another set. That is
the relation a venn diagram always draws and an euler
diagram draws only when the source asks for it:

.. code-block:: text

    euler "Pet owners" {
      "Cat owners": 70%;
      "Dog owners": 70%;
      overlap "Cat owners", "Dog owners" {
        Both;
      }
      "Bird owners": 45%;
    }

The statement belongs to the block whose children it names. It can appear
before or after the declarations, and a parent grows if the group needs more
room. The body describes the intersection label and may use text attributes.
It does not add a closed curve or another set to the diagram.

A set may take part in several overlap groups per scope. Groups that share a
set are laid out together, while unrelated groups remain separate. An unknown
name, a self-overlap, a repeated member, an ambiguous name and a group that
is declared twice are reported as errors with the line of the statement. An
unknown class or an invalid size attribute names the line of its set.
Declaring the same pair as both overlapping and disjoint is also an error.

For two sets, the pair is drawn at ``r_a + r_b - 0.6 * min(r_a, r_b)``
center distance; the shared width is at least 4 px while the smaller circle
is big enough for that. A circle of a few pixels next to a huge one cannot
show a visible shared area: the geometry check then says which set is too
small and suggests making it larger or the other set smaller. When groups share a set, a deterministic constraint layout
keeps the declared intersections partial and keeps undeclared pairs apart
without declaring them mathematically disjoint. Each pair has a range of
acceptable distances rather than one fixed distance, so a set can overlap
several others that stay apart from each other. Three sets that overlap
pairwise do not get an accidental region shared by all three. The solver
tries a fixed list of starting arrangements and keeps the first that meets
every constraint. The intersection label is scaled to at most 85% of the
free common radius, so it stays inside the shared area and outside every
other set of the group.

Three sets can share a **middle region**. Three circles that meet in the
middle always meet two at a time as well, so the drawing would show regions
the source did not name. To keep every region declared, a three-set overlap
needs an ``overlap`` statement for each of its pairs; a missing pair is an
error that names it:

.. code-block:: text

    euler "Team work" {
      Design; Code; Test;
      overlap Design, Code { Prototypes; }
      overlap Code, Test { "Unit tests"; }
      overlap Design, Test { Specs; }
      overlap Design, Code, Test { Reviews; }
    }

The three circles are then drawn closer together, as in a three-set venn
diagram (``r_a + r_b - 1.0 * min(r_a, r_b)``), and every label sits in its
own area: the middle label inside all three circles, a pair's label outside
the third circle, and a set's own label in the part that only it covers.

Circles cannot show every region of four sets, so a four-set overlap is
drawn with four rotated ellipses instead. The layout picks the shape; the
source does not ask for it. The ellipses show all fifteen regions, so the
source must declare every one of them: the six pairs, the four triples and
the region of all four. The four sets may not overlap any other set and may
not contain sets of their own. A missing combination is reported with the
statement that declares it:

.. code-block:: text

    euler "Team skills" {
      Rust; Python; Web; Embedded;
      overlap Rust, Python { Tooling; }
      // ... the other five pairs and the four triples ...
      overlap Rust, Python, Web, Embedded { Platform; }
    }

Each label goes on the widest line of its region. A label that does not fit
there is broken onto two lines, at a space if it has one, else after a
hyphen, between a lower-case and an upper-case letter, or anywhere with an
added hyphen (``Dash-`` / ``boards``). Only when two lines do not fit either is
it shortened with three dots.

Some combinations of overlaps cannot be drawn with circles at all: four sets
that overlap two at a time but never three, a set that touches a ring of sets
without entering the regions they share, or two chained three-set regions.
When the circles fail, the layout draws one set as a free-form curve and
keeps the others as circles. It tries the leaf sets with the most overlaps
first: the others are laid out as circles without it, and the curve is
routed as a rounded tube that passes through every region the set shares
and keeps clear of every region it does not. The source does not ask for a
curve, and a diagram that circles can draw never gets one.

To give the labels room, the circles around a curve are spread out. The
layout tries a few arrangements: wider gaps between circles that do not
overlap, so the curve has room to pass, and deeper overlaps, so the
regions stay large. It keeps the arrangement in which the most labels
are readable, and the most compact one of those. Some patterns still
leave little room: a set touching a ring of four sets, for example, can
have deep overlaps in the ring or a wide hole in the middle, not both.
Short labels read best in the regions a curve cuts out. When no set can
be drawn as a curve, the geometry check reports what is missing, as before.

A single overlap naming five or more sets is rejected. No shape the layout
knows can draw such a region without adding regions the source does not
declare, and reporting an error is safer than drawing a different
relationship.

Shapes other than circles cannot share a three-set region (see *Shapes*).

Before rendering, the geometry is checked against the relationship model.
Declared intersections must be present as partial overlaps, declared
disjoint pairs and unspecified pairs must not overlap accidentally, three
pairwise overlapping sets must not share an undeclared region, every overlap
label must lie in the area it names, and nested sets must remain inside
their parents. A geometry that fails any of
these checks is reported as an error.

``disjoint A, B;`` records an explicitly empty intersection. It is useful in
models that distinguish “known to be empty” from “not specified”. Unspecified
pairs are kept apart by the default layout so the drawing does not invent an
intersection, but only an explicit ``disjoint`` statement establishes that
their mathematical intersection is empty.

4. Attributes
-------------

Set attributes are the ones that make sense for a translucent shape:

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
   * - ``shape``
     - ``rect`` (rounded rectangle) or ``ellipse``; anything else is a circle
       (see *Shapes* above)
   * - ``arrange``
     - how a rect or ellipse parent places its children: ``row``,
       ``column``, or a grid when absent
   * - ``color``
     - fill (default: lane-header yellow for outermost sets, a soft palette
       for nested sets)
   * - ``fillopacity``
     - fill opacity from ``0`` to ``1`` (default: ``0.5`` for outermost sets,
       ``0.45`` for nested sets). ``opacity`` is an alias
   * - ``textcolor``
     - text color (default black)
   * - ``bold``
     - draw the label bold (``bold = false`` turns it off, for instance on a
       set whose class sets it). The label is measured with the bold
       outline, so it is shortened when the wider text does not fit
   * - ``linecolor``
     - outline (default black)
   * - ``style``
     - outline style: ``dashed``, ``dotted``, ``none`` or a dash pattern
   * - ``href``
     - external link (dropped with ``--no-external``)
   * - ``target``
     - where an ``href`` opens, as in HTML: ``_blank``, ``_self``, or a window
       name

The label in an overlap body uses the text attributes ``label``,
``textcolor``, ``bold`` and ``href``. Shape attributes such as ``color``,
``linecolor`` and ``fillopacity`` have nothing to paint because the label
has no curve.

Unknown attributes are preserved. ``ref`` and ``edgestyle`` are not part of
this diagram type.

Diagram attributes:

.. list-table::
   :header-rows: 1

   * - Attribute
     - Meaning
   * - ``size``
     - default size in percent for sets without their own (default ``100``)
   * - ``width`` / ``height``
     - minimum canvas size in pixels. The canvas grows automatically to fit
       the circles; these values only add space around them

5. Theme
--------

The palette matches the venn, activity and tree diagrams:

.. list-table::
   :header-rows: 1

   * - Element
     - Color
   * - outermost sets
     - ``#ffff99`` (the lane-header / tree-root yellow)
   * - nested sets
     - ``#cfe8ff``, ``#d9f2d9``, ``#fde0d0``, ``#fff3bf``, ``#e8f3ff``,
       ``#f3e8ff``, by depth and repeating
   * - outline
     - ``#000000``
   * - label text
     - ``#000000``

Fills are translucent by default so a child stays visible inside its parent.
A ``color`` attribute overrides the fill of that set only; a shared look comes
from a ``class``. The outline and the label are drawn after all fills, so text
stays readable where circles meet.

6. Rendering
------------

Output is one SVG document, so PNG, PDF and the HTML bundle come for free
through the core:

.. code-block:: text

    <g class="swimflow-euler">
      <g class="euler-set euler-depth-0" data-id="n0" data-parent=""
         data-depth="0" data-size="100" …>
        <circle …/>
        <title>Animals (100%)</title>
      </g>
      <g class="euler-set euler-depth-1" data-id="n1" data-parent="n0" …>
        <circle …/>
        <title>Vertebrates (100%)</title>
      </g>
      …
      <g class="euler-set euler-depth-1 euler-region" data-id="n2"
         data-region="true" …>
        <title>Both</title>
      </g>
      …
      <g class="euler-label euler-depth-0-label" data-for="n0">…</g>
      <g class="euler-label euler-depth-1-label" data-for="n1">…</g>
      <g class="euler-label euler-depth-1-label" data-for="n2">…</g>
      …
    </g>

Sets are numbered ``n0``, ``n1``, … in **depth-first source order**. The
``data-parent``, ``data-depth`` and geometry attributes make the hierarchy
explicit. A rect is drawn as a ``<rect>`` with ``rx``/``ry`` and an ellipse
as an ``<ellipse>``; both carry ``data-shape``, ``data-w`` and ``data-h``
(half the width and height). A set with children draws its label at the top
of its shape; a leaf draws its label in the middle. An overlap region has ``data-region="true"``
and no ``<circle>`` of its own: its label marks the shared area between its
parents.

The euler diagram is static: it has **no runtime script and no toolbar**, and
an HTML bundle shows it like any other section. The core zoom works on an euler
diagram like on every other type. Labels that do not fit are shortened with
**``...``** (three ASCII dots, not the Unicode ellipsis); the full label and
size are always available in an SVG ``<title>``.

7. Examples
-----------

``examples/euler/animal-classes.elr`` nests a taxonomy with several sizes and
reusable ``class`` colors. ``examples/euler/deployment-targets.elr`` shows two
top-level sets that do not overlap, each with its own nested sets, and grows
the canvas with ``width``/``height``. ``examples/euler/pet-owners.elr`` has two
sets with one real shared region next to a third that stays separate.
``examples/euler/team-work.elr`` has three sets with a labelled middle
region. ``examples/euler/four-skills.elr`` has four sets drawn as ellipses
with every region labelled. ``examples/euler/release-crew.elr`` has a set
the layout draws as a free-form curve. ``examples/euler/layered-architecture.elr`` nests rect layers in a
column, with two overlapping rect parts and an ellipse group:

.. code-block:: console

   swimflow examples/euler/animal-classes.elr -o animal-classes.svg
   swimflow examples/euler/deployment-targets.elr --bundle targets.html --embed-font
   swimflow examples/euler/pet-owners.elr -o pet-owners.svg
   swimflow examples/euler/team-work.elr -o team-work.svg
   swimflow examples/euler/four-skills.elr -o four-skills.svg
   swimflow examples/euler/release-crew.elr -o release-crew.svg
   swimflow examples/euler/layered-architecture.elr -o layers.svg
