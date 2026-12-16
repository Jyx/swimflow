The state machine DSL
=====================

.. note::

   Examples in `../examples/state/ <../examples/state/>`_.

1. Purpose
----------

A state machine diagram shows the states of a system and the events that
move it from one state to another: the kind of diagram UML calls a state
chart. Each state is a rounded box with its label; a transition is an arrow
between two states, optionally named with the event that fires it. The
initial state is marked with a dot in front of it, a final state with a
bullseye.

The language is small. A **state** declaration names a state, **start** marks
the initial state, **final** marks a final state, and a transition
``A -> B: "event"`` draws the arrow. States that only appear in a transition
are created by it, with their id as the label.

2. Example
----------

.. code-block:: text

    state "Order handling" {
      class done [color = "#d9ead3", linecolor = "#6aa84f"];

      state idle "Awaiting payment";
      state paid "Payment received";
      state shipped "Shipped";
      state done "Completed" [class = done, final];

      start idle;

      idle -> paid: "pay";
      paid -> shipped: "ship";
      paid -> idle: "payment failed";
      shipped -> done: "deliver";
    }

3. Grammar
----------

The tokens (words, strings, comments ``#``, ``//``, ``/* */``) are those of
the treemap; the scanner is shared.

.. code-block:: text

    document  := state*
    state     := 'state' [name] '{' statement* '}'
    statement := 'class' name [attrs] ';'
               | word '=' value ';'                  # diagram attribute
               | 'state' name [string] [attrs] ';'   # state declaration
               | 'start' name ';'                    # initial state
               | name '->' name [ ':' string ] [attrs] ';'
    attrs     := '[' [ attr ( ',' attr )* ] ']'

A keyword followed by ``;``, ``[`` or ``{`` is a name, so a state may be
called ``state`` or ``start``. The first name of a declaration is its id;
the optional string after it is the label that is drawn, which defaults to
the id. A transition names its states by id; the optional quoted string
after the colon is the event label.

4. States and transitions
-------------------------

A state is declared with ``state NAME ["label"] [attrs];``. It may also
appear for the first time in a ``start`` or in a transition, and is then
created by it with its id as the label; a later declaration updates the
label and adds its attributes. ``start NAME;`` marks a state as initial (a
machine may have more than one), and the ``final`` attribute marks a final
state, drawn as a bullseye with its label beside it.

The states are laid out in layers along the transitions: the initial state
sits in the first column (or row), and every state sits one layer past the
states it can be reached from. A transition back to a state of an earlier
layer — a cycle — is drawn as a return path that dips below the machine (or
right of it), so a machine with loops still reads left to right. Parallel
transitions of one pair fan out along the side they leave from, a transition
between two states of one layer bulges around them, and a transition to its
own state loops around it. ``direction = vertical`` turns the layers into
rows, top to bottom.

Errors, with the line: an unknown class, a duplicate class, an unknown
``direction`` value, and a machine with no states.

5. Attributes
-------------

.. list-table::
   :header-rows: 1

   * - Where
     - Attribute
     - Meaning
   * - diagram
     - ``direction``
     - ``horizontal`` (the default) lays the layers out left to right,
       ``vertical`` turns them into rows, top to bottom
   * - state
     - ``color``
     - the fill of the box (or of the bullseye); ``class = NAME`` applies a
       ``class`` definition
   * - state
     - ``linecolor``
     - the outline
   * - state
     - ``textcolor``
     - the colour of the label
   * - state
     - ``opacity``
     - how strong the fill is, from 0 to 1
   * - state
     - ``bold``
     - the label in bold
   * - state
     - ``style``
     - the dash pattern of the outline (``dashed``, ``dotted``, ``none`` or
       a comma-separated pattern)
   * - state
     - ``final``
     - marks a final state (the bullseye); bare, or ``= true`` / ``= false``
   * - transition
     - ``color``
     - the line, the arrow head and the label; ``linecolor`` and
       ``textcolor`` win over it
   * - transition
     - ``style``
     - the dash pattern of the line

``class NAME [attrs];`` and ``[class = NAME]`` work as in the other types;
the explicit attributes win.

6. Reading the diagram
----------------------

One column (or row) per layer, the states of a layer stacked and centred.
The initial state has a solid dot in front of it with an arrow to the state;
a final state is a ring with a filled dot in it. A transition leaves the
source on the side that faces the next layer and enters the target on the
side that faces it back, with a filled arrow head at the target; its event
label sits on the middle of the curve, on a white halo so it stays readable
over the lines behind it.

Hovering a state shows its label (and whether it is initial or final);
hovering a transition shows its two states and its event
(``idle -> paid: pay``). The tooltips are SVG ``<title>`` elements, so they
work in a plain SVG file as well as in an HTML bundle. The whole diagram is
one SVG; apart from the tooltips it is static, like the venn and the timing:
there is no runtime and no toolbar.