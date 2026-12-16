The binary search tree (BST) diagram DSL
=========================================

.. note::

   The grammar, the attributes and the layout are those of the tree diagram:
   see `tree-dsl.rst <tree-dsl.rst>`_ for everything that is not about the
   keys. Other languages: `dsl.rst <dsl.rst>`_ (activity),
   `sequence-dsl.rst <sequence-dsl.rst>`_ (sequence),
   `treemap-dsl.rst <treemap-dsl.rst>`_ (treemap),
   `venn-dsl.rst <venn-dsl.rst>`_ (venn),
   `euler-dsl.rst <euler-dsl.rst>`_ (euler),
   `sankey-dsl.rst <sankey-dsl.rst>`_ (sankey),
   `sunburst-dsl.rst <sunburst-dsl.rst>`_ (sunburst) and
   `manifest-dsl.rst <manifest-dsl.rst>`_ (manifest).

A BST diagram draws a *binary search tree*: every node holds a key, a whole
number, and the keys of a node's left subtree are smaller than it while the
keys of its right subtree are larger. It is a diagram type of its own (see
`plugin-architecture.rst <plugin-architecture.rst>`_) that lives in ``.bst``
files (``.bstdiag`` works too), reuses the tree grammar, the tree layout and
the tree folding, and adds one thing: the check that what was written really
is a search tree. The whole diagram is drawn as **one SVG**.

.. code-block:: text

    bst "Search tree" {
      root 50;

      30 {
        20 { 10; }
        40;
      }
      70 {
        60 { 55; }
        80 { 75; 90; }
      }
    }

1. Grammar
----------

.. code-block:: text

    document  := block*
    block     := 'bst' [name] '{' statement* '}'
    statement := 'root' key [attrs] ( ';' | '{' node* '}' )
               | word '=' value ';'              # a diagram attribute
               | name '->' name ('->' name)* [attrs] ';'   # a link
               | node
    node      := key [attrs] ( ';' | '{' node* '}' )
    key       := [ '-' ] digits
    attrs     := '[' [ attr ( ',' attr )* ] ']'
    attr      := word [ '=' value ]

* A node is written as its key: an integer, optionally negative. Node names
  that are not integers, such as ``top``, are an error.
* The root key comes from ``root 50;``, or from a block named with a number
  (``bst 50 { … }``). Without either, the block is rejected.
* A block may be named (``bst "Search tree" { … }``) and a file may hold
  several blocks; each is rendered as its own diagram.
* Comments, quoting and nesting follow the tree language exactly.

2. The BST rules
----------------

A search tree is defined by its order, so a ``bst`` block is checked after
parsing. Every rule that fails is reported with the line it happened on:

.. list-table::
   :header-rows: 1

   * - Written
     - Reported
   * - ``bst { root 50; top; }``
     - a key that is not a whole number
   * - ``bst { 30; }`` (no root key)
     - a block without a root key
   * - ``bst { root 50; 30 { 10; 20; 40; } }``
     - a third child: a node has a left and a right one, at most
   * - ``bst { root 50; 30 { 20; 55; } }``
     - a key outside the range its position allows (55 is under 30, so
       it must stay below 50)
   * - ``bst { root 50; 70 { 60; 90; } 30; }``
     - children written the wrong way round: with two children, the first
       must be smaller than the node, the second larger
   * - ``bst { root 50; 50; }``
     - a key used twice

A node with one child does not say which side it is on; the key decides, so
the single child only has to differ from the node.

3. Attributes, folding and layout
---------------------------------

Everything the tree diagram offers works the same way here: the node
attributes (``label``, ``color``, ``textcolor``, ``bold``, ``linecolor``,
``shape``, ``style``, ``href``, ``target``, ``edgelabel``, ``edgestyle``,
``arrow``, ``id``, ``collapsed``, ``ref``), the diagram attributes
(``orientation = portrait;`` / ``landscape;``, ``arrows = yes;``), the
helper arrows ``a -> b``, and the fold circles with the **Collapse all**,
**Expand all** and **Hide folding** buttons of an HTML bundle. Keys are
numbers, so they are the natural labels; ``label = "50 (n)"`` replaces the
text that is drawn. ``ref = "other"`` opens another ``bst`` block of the
same file.

A helper arrow names its ends by the ``id`` attribute, never by a key, just
as in a tree, since only an ``id`` says *which* node is meant:

.. code-block:: text

    bst "Search tree" {
      root 50;

      30 [id = lo] { 20; 40; }
      70 [id = hi] { 60; 80; }

      // the range that is missing between the two subtrees
      lo -> hi [label = "41..49"];
    }

The layout is the tree layout: a node with two children draws the smaller
key on the left and the larger on the right, which is exactly how a search
tree is drawn. A node with one child hangs straight under its parent, as in
any other tree; its key still says which side it belongs to, but only the
check reads that, the drawing does not lean one way or the other. The
bundle runs the same ``src/plugin/tree/runtime.js`` that a tree diagram
does, so folding a branch re-lays out the tree.
