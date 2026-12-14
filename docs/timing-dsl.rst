The timing diagram DSL
======================

.. note::

   Examples in `../examples/timing/ <../examples/timing/>`_.

1. Purpose
----------

A timing diagram shows the waveforms of digital signals over time: the kind
you see in a microcontroller datasheet for SPI, I2C or any other bus. Each
signal is a row with its name on the left; its waveform runs to the right
through high and low levels.

The language is small. A **clock** is a periodic square wave, a **signal** is
a hand-written waveform of levels, and a **marker** annotates a time with a
dashed line. The diagram is as long as its longest waveform.

2. Example
----------

.. code-block:: text

    timing "SPI write" {
      unit = ns;

      clock SCLK [period = 2];

      signal CS "Chip select" {
        1 for 2;
        0 for 18;
        1 for 2;
      }

      signal MOSI "Data out" {
        X for 2;
        1 for 2;
        0 for 2;
        1 for 2;
        X for 16;
      }
    }

3. Grammar
----------

The tokens (words, strings, comments ``#``, ``//``, ``/* */``) are those of
the treemap; the scanner is shared.

.. code-block:: text

    document  := timing*
    timing    := 'timing' [name] '{' statement* '}'
    statement := 'class' name [attrs] ';'
               | word '=' value ';'                  # diagram attribute
               | 'clock' name [string] [ 'for' time ] [attrs] ';'
               | 'signal' name [string] [attrs] '{' segment* '}'
               | 'marker' name 'at' time [attrs] ';'
               | 'region' name 'from' time 'to' time [attrs] ';'
    segment   := level [ 'for' time ] [attrs] ';'
    level     := '0' | '1' | 'X' | 'Z' | string
    attrs     := '[' [ attr ( ',' attr )* ] ']'

A keyword followed by ``;``, ``[`` or ``{`` is a name, so a signal may be
called ``signal``. The first name of a signal is its id; the optional string
after it is the label that is drawn, which defaults to the id. A level is
``0``, ``1``, ``X`` or ``Z`` (the letters are case-insensitive) or a quoted
string, which is a bus value.

4. Time
-------

Time is counted in ticks. A segment lasts ``for N`` ticks, or one tick when
the duration is left out; a signal starts at tick 0 and its span is the sum
of its segments. The diagram is as long as its longest waveform, so signals
of different lengths end where they end.

* ``clock NAME [period = N]`` is a square wave that starts low and toggles
  every ``period / 2`` ticks (the default period is 2). Without ``for`` it
  spans the whole diagram; ``for N`` stops it early.
* ``marker NAME at T`` draws a dashed line at time ``T`` with its label on
  top. A marker past the last waveform widens the canvas.
* ``region NAME from T1 to T2`` tints the time range from ``T1`` to ``T2``
  with a translucent band and puts its label on top, in the region colour.
  It covers every row, or only the rows named in ``signals = "A, B"``
  (signal ids, in any order); rows next to each other share one band. A
  region past the last waveform widens the canvas.

The marker and region labels share a band on top. A label is centred on its
line or its region and kept on the canvas; one that would run into another
moves down a line.

Errors, with the line: an unknown class, a duplicate class, a segment
duration or a clock period that is not greater than 0, a signal without a
segment, a marker at a negative time, a region that does not run forward
from a time of 0 or more, a region naming an unknown signal, a clock that would toggle more
than 10000 times (a tiny period over a long span), and a diagram with nothing to draw (a
clock alone needs ``for``).

5. Levels
---------

.. list-table::
   :header-rows: 1

   * - Level
     - Drawing
   * - ``0``
     - the line at the low rail
   * - ``1``
     - the line at the high rail
   * - ``X``
     - a grey hexagon between the rails (unknown)
   * - ``Z``
     - the line at the middle rail (high impedance, not driven)
   * - ``"0xA5"``
     - a yellow hexagon between the rails with the value in it (a bus)

The waveform is a polyline through the rails. The ends of an ``X`` or bus
hexagon slant to the middle rail, so two values next to each other cross
there, as in a datasheet, and a line coming from a rail meets the hexagon at
its tip. A value that does not fit its hexagon is shortened with ``...``.

6. Attributes
-------------

.. list-table::
   :header-rows: 1

   * - Where
     - Attribute
     - Meaning
   * - diagram
     - ``unit``
     - the unit of the times (``ns``), noted in the document description
   * - diagram
     - ``tick``
     - the pixels of one tick (1 to 400); by default 40, shrunk so a long
       diagram stays about 1600 pixels wide (down to 4)
   * - diagram
     - ``grid``
     - ``none`` drops the faded grid lines and the time axis
   * - clock
     - ``period``
     - the full period of the square wave in ticks (default 2)
   * - clock, signal, marker
     - ``color``
     - the line colour; ``class = NAME`` applies a ``class`` definition
   * - clock, signal
     - ``textcolor``
     - the colour of the label and of the bus values
   * - signal, segment
     - ``buscolor``
     - the fill of the ``X`` and bus hexagons; a segment's own ``buscolor``
       (``"0x48" for 4 [buscolor = "#d9ead3"];``) wins over the signal's
   * - region
     - ``color``
     - the colour of the band and of its label (default a light blue)
   * - region
     - ``opacity``
     - how strong the band is, from 0 to 1 (default 0.18)
   * - region
     - ``signals``
     - the comma-separated ids of the rows it covers (default all)
   * - region
     - ``textcolor``
     - the colour of its label, when it should differ from ``color``

``class NAME [attrs];`` and ``[class = NAME]`` work as in the other types;
the explicit attributes win. A class may carry both ``color`` and ``buscolor``,
so one class can colour a region and the bus values of the same phase:

.. code-block:: text

    class address [color = "#e69138", buscolor = "#fce5cd"];
    region "Address" from 6 to 12 [class = address, signals = "SCLK, MOSI"];
    signal MOSI { X for 6; "REG 0x0A" for 6 [class = address]; }

Regions are drawn under the waveforms, in source order, so a later region
tints over an earlier one. Hovering a region shows its name and its times.

7. Reading the diagram
----------------------

One row per signal, in source order, with the label right-aligned in the
gutter on the left. Every other row has a light band across the label and
the waveform, so the eye can follow a label to its row. Faded vertical grid
lines run under the waveforms and a time axis under the last row; they step
by 1, 2, 5, 10, ... ticks so they stay apart at any scale, and the last axis
label carries the ``unit``. Markers are drawn over the waveforms.

Hovering a segment shows a tooltip with the signal, its level and the times
it starts, ends and lasts (``MOSI: 1, 2 ns to 4 ns (2 ns)``); hovering a
clock shows its period. The tooltips are SVG ``<title>`` elements, so they
work in a plain SVG file as well as in an HTML bundle. The whole diagram
is one SVG; apart from the tooltips it is static, like the venn and the sankey: there is no runtime
and no toolbar.