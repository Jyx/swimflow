The euler diagram DSL
=====================

.. note::

   Other languages: `dsl.rst <dsl.rst>`_ (activity),
   `sequence-dsl.rst <sequence-dsl.rst>`_ (sequence),
   `tree-dsl.rst <tree-dsl.rst>`_ (tree),
   `treemap-dsl.rst <treemap-dsl.rst>`_ (treemap),
   `venn-dsl.rst <venn-dsl.rst>`_ (venn),
   `sankey-dsl.rst <sankey-dsl.rst>`_ (sankey),
   `sunburst-dsl.rst <sunburst-dsl.rst>`_ (sunburst) and
   `manifest-dsl.rst <manifest-dsl.rst>`_ (manifest).

An euler diagram draws **sets as circles**. A set's children are drawn inside
its circle; siblings stay separate unless an ``overlap`` statement says they
share a region, while the outermost sets sit next to each other. It is a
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
               | 'overlap' name ',' name '{' set '}' [ ';' ]
               | set
    set       := name [ ':' number [ '%' ] ] [attrs] ( ';' | '{' scope* '}' )
    scope     := set | 'overlap' name ',' name '{' set '}' [ ';' ]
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
* Inside a block, ``overlap A, B { Region }`` makes two **direct siblings**
  share a region and puts the set ``Region`` in that lens:
  ``overlap "Cat owners", "Dog owners" { Both; }``. ``overlaps`` is accepted
  as an alias. The names must be distinct direct children of that block; a
  set may overlap only one sibling in a scope. The body is required: an
  overlap without a set in it would be an empty relation.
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

Every set has a **size in percent**. ``100%`` is the base radius; the number is
not an area and not a share of the canvas. A set without a size uses the
diagram's ``size`` (or ``100``):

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

Sizes must be finite and greater than zero. Negative sizes, zero and malformed
numbers are rejected with a line/column error.

A **parent's size is a minimum**. Its children are measured first and the
parent grows until they fit, so a parent never cuts off the sets inside it.
The layout is deterministic:

* A leaf keeps its requested radius.
* A parent places its children on a ring. With several children the ring is
  chosen so that the closest pair (two neighbours on the ring) has at least
  the two radii plus a gap between them. The ring starts half a step before
  the top, which leaves room for the parent's label.
* A single child is offset a little below the parent's center. That keeps the
  parent's label at the top and shows that the child is inside it.
* The parent's radius is the requested radius or the distance from its center
  to the farthest child extent plus a padding, whichever is larger.
* Two sets named by ``overlap A, B { ... }`` are treated as one unit in that
  ring: their circles are placed side by side with a **lens**. The lens is
  60% of the smaller radius, and the region set is scaled to fit inside it.
  Units that do not overlap stay separate.
* The outermost sets are placed in a row, left to right. An outermost pair
  follows the same overlap rule; otherwise the sets do not overlap.

The exact placement is described, module by module, in
`plugin-architecture.rst <plugin-architecture.rst>`_.

3. Overlaps
-----------

Nesting says that one set is contained in another. ``overlap A, B { Region }``
says that two sibling sets have members in common without either containing
the other, and that ``Region`` is the set of those common members. That is the
relation a venn diagram always draws and an euler diagram draws only when the
source asks for it:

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
before or after the declarations, and a parent grows if the pair needs more
room. The body is a normal set: its label is drawn in the lens, and it may have
attributes and nested sets of its own. It is not drawn as another circle,
because the lens **is** that set. The two parent circles provide its outline.

A set may take part in at most one overlap per scope; overlapping pairs are
independent, so a third set named by another statement remains separate. An
unknown name, a self-overlap, a repeated pair and an ambiguous name are
reported as errors with the line of the statement.

The pair is drawn at ``r_a + r_b - 0.6 * min(r_a, r_b)`` center distance. The
region set is scaled to at most 85% of the free lens radius, so its label stays
inside the shared area. There is no automatic third intersection; each declared
pair is laid out on its own.

4. Attributes
-------------

Set attributes are the ones that make sense for a translucent circle:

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
     - fill (default: lane-header yellow for outermost sets, a soft palette
       for nested sets)
   * - ``fillopacity``
     - fill opacity from ``0`` to ``1`` (default: ``0.5`` for outermost sets,
       ``0.45`` for nested sets). ``opacity`` is an alias
   * - ``textcolor``
     - text color (default black)
   * - ``bold``
     - draw the label bold (``bold = false`` turns it off, for instance on a
       set whose class sets it)
   * - ``linecolor``
     - outline (default black)
   * - ``style``
     - outline style: ``dashed``, ``dotted``, ``none`` or a dash pattern
   * - ``href``
     - external link (dropped with ``--no-external``)
   * - ``target``
     - where an ``href`` opens, as in HTML: ``_blank``, ``_self``, or a window
       name

The set in an overlap body labels the lens, so its text attributes
(``label``, ``textcolor``, ``bold`` and ``href``) apply. It has no circle of
its own, so ``color``, ``linecolor`` and ``fillopacity`` have nothing to paint.

Unknown attributes are preserved. ``ref``, ``shape`` and ``edgestyle`` are not
part of this diagram type.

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
explicit. A set with children draws its label at the top of the circle; a leaf
draws its label in the middle. An overlap region has ``data-region="true"`` and
no ``<circle>`` of its own: its label marks the lens between its two parents.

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
sets with a real shared region next to a third that stays separate:

.. code-block:: console

   swimflow examples/euler/animal-classes.elr -o animal-classes.svg
   swimflow examples/euler/deployment-targets.elr --bundle targets.html --embed-font
   swimflow examples/euler/pet-owners.elr -o pet-owners.svg
