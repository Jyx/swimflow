The gantt diagram DSL
=====================

.. note::

   Examples in `../examples/gantt/ <../examples/gantt/>`_.

1. Purpose
----------

A gantt chart puts *items* on a time axis. A **task** is a bar from a start to
an end, a **milestone** is a point, and a **lane** groups the items that
belong together and can be folded.

The axis is generic. It is a plain number with an optional unit, so the same
language draws a boot sequence in milliseconds and a project plan on a
calendar. An item starts ``at`` a time or ``after`` other items, so a
schedule can be written as the dependencies it really has, and the **critical
path** (the chain of dependencies that decides when everything is done) can
be highlighted.

2. Example
----------

.. code-block:: text

    gantt "Cold boot" {
      unit = ms;
      critical = true;

      lane "Boot ROM" {
        task reset "Reset and ROM init" at 0 for 8;
        task load  "Load BL2" after reset for 14;
      }
      lane "Kernel" {
        task init "Early init" after load lag 5 for 20 [color = "#fde0d0"];
        milestone up "System up" after init;
      }
    }

3. Grammar
----------

The tokens (words, strings, comments ``#``, ``//``, ``/* */``) are those of
the treemap; the scanner is shared.

.. code-block:: text

    document  := gantt*
    gantt     := 'gantt' [name] '{' statement* '}'
    statement := 'class' name [attrs] ';'
               | word '=' value ';'                  # diagram attribute
               | member
               | name '->' name [attrs] ';'
    member    := 'lane' name [attrs] '{' member* '}'
               | 'task' name [string] start end [attrs] ';'
               | 'milestone' name [string] start [attrs] ';'
    start     := ( 'at' | 'from' ) time
               | 'after' name ( ',' name )* [ 'lag' time ]
    end       := 'for' time | ( 'to' | 'until' ) time
    attrs     := '[' [ attr ( ',' attr )* ] ']'

A keyword followed by ``;``, ``[`` or ``:`` is a name. The first name of an
item is its **id** (used by ``after`` and ``->``, unique in the file); the
optional string after it is the label that is drawn, which defaults to the id.
Lanes nest. A task needs both a start and an end; a milestone only a start.

4. Time
-------

* A time is a number (``12``, ``.5``, ``-3``). In a diagram with ``start``
  (see below) it is also a date, ``2026-01-05``.
* ``for D`` is a duration, ``to T`` an end time (it must not be before the
  start).
* ``after A, B`` starts the item when the last of A and B has ended.
  ``lag N`` shifts that, and may be negative (an overlap).
* In a calendar, numbers are days after ``start`` and a duration or lag may
  also end in ``d`` (days) or ``w`` (weeks): ``2w``, ``3d``.

Errors, with the line: an unknown item, a duplicate id, a dependency cycle
(the loop is named), a date without ``start``, a unit in a diagram that has no
calendar, a negative duration, an end before the start and an unknown class.

5. Critical path
----------------

Starting at the item that ends last, the chain follows, for every item, the
``after`` dependency that decided its start (its end plus the lag is the
start). Those items and arrows are *critical*. ``->`` arrows and items that
are fixed with ``at`` start a chain but never extend it. With
``critical = true`` the critical path is drawn in red; in a bundle the
**Critical path** button switches it.

6. Attributes
-------------

.. list-table::
   :header-rows: 1

   * - Where
     - Attribute
     - Meaning
   * - diagram
     - ``title``
     - a title above the chart
   * - diagram
     - ``unit``
     - the unit of a numeric axis (``ms``), shown in the corner of the axis
   * - diagram
     - ``start``
     - ``YYYY-MM-DD``: the axis is a calendar and counts days from it
   * - diagram
     - ``width``
     - the width of the chart in pixels (default 1000)
   * - diagram
     - ``critical``
     - ``true`` highlights the critical path
   * - diagram
     - ``arrows``
     - ``false`` leaves out the dependency arrows
   * - task, milestone
     - ``color``
     - the fill; ``class = NAME`` applies a ``class`` definition
   * - task
     - ``progress``
     - 0 to 100: how much of the bar is done (a darker part)
   * - task, milestone
     - ``note``
     - added to the tooltip
   * - lane
     - ``collapsed``
     - the lane starts folded
   * - ``->``
     - ``label``
     - the tooltip of the arrow

Items are colored by their top-level lane unless ``color`` says otherwise.
``class NAME [attrs];`` and ``[class = NAME]`` work as in the other types.

7. Reading the chart
--------------------

One row per item, in source order, under its lane. A lane row shows a thin bar
over the span of everything inside it, also when it is folded. An ``after``
dependency is an arrow from the end of one bar to the start of the next; ``->``
draws an arrow without scheduling anything.

The axis ticks are 1, 2 or 5 times a power of ten (in a calendar also 7, 14
and 28 days) and at least 70 pixels apart.

8. In an HTML bundle
--------------------

* The circle in front of a lane folds and unfolds it; **Collapse all** and
  **Expand all** do it for every lane.
* The cross that appears behind a label when you hover a row hides that item
  (its arrows go with it); **Show all** brings the hidden items back.
* **Time −**, **Time +** and **Time 1×** (and Shift + mouse wheel over the
  chart) zoom the *time axis*: the plot gets wider, up to 32 times, and the
  ticks get finer, while the labels stay where they are. This is separate from
  the page zoom, which scales everything.
* **Critical path** switches the red highlight.

The live preview sends what you did (the folded lanes, the hidden items, the
time zoom, the critical path) with a download, so the exported SVG, PNG or PDF
looks like the screen. The time range and the width of the label column are
those of the whole chart, so hiding an item does not rescale the axis.
