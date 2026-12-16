swimflow
========

Activity, sequence, tree, bst, treemap, venn, euler, sankey, sunburst, pie,
manifest, gantt, timing and state machine diagrams from a small text DSL.

``swimflow`` is a single static binary. It reads a diagram source, lays it out
deterministically and writes standalone files: self-contained SVG by default,
PNG or PDF derived from the same SVG, and an interactive HTML bundle with
drill-down navigation. The live-preview server edits sources in the browser;
a download reproduces exactly what is on screen.

Fourteen diagram types are built in:

* activity/swimlane (``.diag``)
* sequence (``.seq``)
* tree (``.tree``)
* bst (``.bst``)
* treemap (``.tmap``)
* venn (``.venn``)
* euler (``.elr``)
* sankey (``.skey``)
* sunburst (``.sbrst``)
* pie (``.pie``)
* manifest (``.mfst``)
* gantt (``.gantt``)
* timing (``.timing``)
* state machine (``.sm``)

Each type is a plugin that owns its parser and drawing code. Fonts, PNG/PDF
conversion and the HTML bundle are shared. The activity language is a
compatible port of the original Python implementation, with additive features
such as edge labels, rounded edge corners, legends, sequence numbers and
cross-diagram links.

Install
-------

Prebuilt binaries for Linux (x86_64 and aarch64, static musl), macOS (Intel
and Apple silicon) and Windows (x86_64) are on the `releases page
<https://github.com/Jyx/swimflow/releases>`_.

On Linux or macOS, install the latest release into ``$HOME/.local/bin``:

.. code-block:: console

   $ curl -fsSL https://raw.githubusercontent.com/Jyx/swimflow/main/install.sh | sh

The installer checks the download against the release's ``SHA256SUMS`` and
prints a ``PATH`` hint when needed. See ``install.sh --help`` for the version
and directory options. On Windows, download the release zip and put
``swimflow.exe`` on ``PATH``. You can also build from source, below.

Build
-----

.. code-block:: console

   $ make debug             # target/debug/swimflow
   $ make release           # target/release/swimflow
   $ make install           # build release and copy to $HOME/bin/swimflow
   $ make examples          # render the example corpus to SVG

Use ``TYPE=html``, ``TYPE=png`` or ``TYPE=pdf`` with ``make examples`` to
render another format. ``make clean`` removes generated example files.
``make serve`` starts the live-preview server from ``.env``; copy
``.env.example`` to ``.env`` first.

Usage
-----

.. code-block:: console

   swimflow [OPTIONS] [FILE]

``FILE`` defaults to standard input (``-``). Output defaults to the input path
with the format's extension, or to standard output when reading stdin.

.. code-block:: console

   # SVG next to the input file.
   $ swimflow simple.diag

   # PNG, PDF, and self-contained SVG with the font embedded.
   $ swimflow simple.diag -f png --scale 2 -o simple.png
   $ swimflow simple.diag -f pdf -o simple.pdf
   $ swimflow simple.diag --embed-font -o simple.svg

   # An interactive HTML bundle.
   $ swimflow manual.diag --bundle manual.html --embed-font

   # Read from stdin and write SVG to stdout.
   $ echo '{ A -> B; }' | swimflow -o -

   # List the known diagram types, or force one.
   $ swimflow --list-types
   $ swimflow --type sequence file.txt -o -

Run ``swimflow --help`` for every option, or see ``man/swimflow.1``. Options
that have no live-preview equivalent are grouped under ``CLI only`` in the
help; ``--serve`` ignores them and uses its own defaults.

Diagram types
-------------

Activity and swimlane
~~~~~~~~~~~~~~~~~~~~~

An activity diagram is a graph of nodes and edges. A node belongs to the lane
it is declared in, and edges may cross lanes. Links (``ref``) open another
diagram in an HTML bundle, or become anchors in standalone SVG. From
``examples/activity/hello.diag``:

.. include:: examples/activity/hello.diag
   :literal:
   :start-line: 5
   :end-line: 8

Edge operators need surrounding whitespace: write ``A -> B``, not ``A->B``.
The complete grammar is in `docs/dsl.rst <docs/dsl.rst>`_.

Sequence
~~~~~~~~

A sequence diagram shows participants, messages, replies, notes and frames.
From ``examples/sequence/checkout.seq``:

.. include:: examples/sequence/checkout.seq
   :literal:
   :start-line: 5
   :end-line: 25

The complete grammar is in `docs/sequence-dsl.rst <docs/sequence-dsl.rst>`_.

Tree
~~~~

A tree diagram draws a hierarchy as one SVG. Nodes with children can be folded
in an HTML bundle or in the live preview. From ``examples/tree/org-chart.tree``:

.. include:: examples/tree/org-chart.tree
   :literal:
   :start-line: 4
   :end-line: 28

The complete grammar is in `docs/tree-dsl.rst <docs/tree-dsl.rst>`_.

BST
~~~

A binary search tree draws a tree whose nodes are keys: the keys of a node's
left subtree are smaller, those of its right subtree larger, and a source
that is not ordered is an error naming the line. From
``examples/bst/search-tree.bst``:

.. include:: examples/bst/search-tree.bst
   :literal:
   :start-line: 4

The complete grammar is in `docs/bst-dsl.rst <docs/bst-dsl.rst>`_.

Treemap
~~~~~~~

A treemap draws a hierarchy as nested rectangles whose areas follow a number.
From ``examples/treemap/budget.tmap``:

.. include:: examples/treemap/budget.tmap
   :literal:
   :start-line: 0
   :end-line: 20

The complete grammar is in `docs/treemap-dsl.rst <docs/treemap-dsl.rst>`_.

Venn
~~~~

A venn diagram draws overlapping circles around an inner circle. Each outer
circle has an optional size in percent; a small circle only overlaps the inner
one, a large one also reaches its neighbours. From
``examples/venn/skills.venn``:

.. include:: examples/venn/skills.venn
   :literal:
   :start-line: 4
   :end-line: 16

The complete grammar is in `docs/venn-dsl.rst <docs/venn-dsl.rst>`_.

Euler
~~~~~

An euler diagram draws nested sets: a child is inside its parent, siblings are
separate unless a group is declared to overlap, and a shared region is real.
That is the part a venn diagram cannot express. From
``examples/euler/animal-classes.elr``:

.. include:: examples/euler/animal-classes.elr
   :literal:
   :start-line: 4
   :end-line: 22

``examples/euler/pet-owners.elr`` adds a real shared region with
``overlap "Cat owners", "Dog owners" { Both; }``. The body labels the shared
area without adding another set or boundary, so the intersection is not an
empty relation. An euler diagram never draws an intersection the source did
not ask for. The complete grammar is in `docs/euler-dsl.rst
<docs/euler-dsl.rst>`_.

Sankey
~~~~~~

A sankey diagram shows how a quantity splits and merges. Every flow is written
as ``source -> target: value``; the thickness of the link follows the value,
and the height of a node follows the larger of what enters and what leaves it.
From ``examples/sankey/energy-flow.skey``:

.. include:: examples/sankey/energy-flow.skey
   :literal:

The graph must be acyclic; a cycle is reported as an error. The complete
grammar is in `docs/sankey-dsl.rst <docs/sankey-dsl.rst>`_.

Sunburst
~~~~~~~~

A sunburst draws a hierarchy as rings: the root is the center circle and every
deeper level is an annular ring. A node's angular span is its share of its
parent, so the picture follows the same numbers as a treemap but keeps the
depth as radius. In an HTML bundle, clicking a segment makes it the center;
**Reset view** returns to the root. From ``examples/sunburst/budget.sbrst``:

.. include:: examples/sunburst/budget.sbrst
   :literal:

The complete grammar is in `docs/sunburst-dsl.rst <docs/sunburst-dsl.rst>`_.

Pie
~~~

A pie divides a circle into one slice per item: each slice spans its share of
the total, and a legend under the circle lists every slice with its colour,
value and percent. ``donut = true;`` punches a hole with the total in the
middle. From ``examples/pie/budget.pie``:

.. include:: examples/pie/budget.pie
   :literal:

The complete grammar is in `docs/pie-dsl.rst <docs/pie-dsl.rst>`_.

Manifest
~~~~~~~~

A manifest shows which rows belong to which columns, like a spreadsheet with a
mark in every member cell. From ``examples/manifest/editions.mfst``:

.. include:: examples/manifest/editions.mfst
   :literal:
   :start-line: 3
   :end-line: 32

The manifest type is used for the manifests and gits of `Code in Motion (cim)
<https://analogdevicesinc.github.io/cim>`_, a tool for managing code
manifests. Columns can extend other columns; inherited, overridden and
removed rows get different marks. The complete grammar is in
`docs/manifest-dsl.rst <docs/manifest-dsl.rst>`_.

Gantt
~~~~~

A gantt chart puts tasks and milestones on a time axis, in lanes that fold.
The axis is a plain number with a unit (a boot sequence in milliseconds) or a
calendar (a project plan). Items start ``at`` a time or ``after`` other items,
and the critical path can be highlighted. From
``examples/gantt/boot-sequence.gantt``:

.. include:: examples/gantt/boot-sequence.gantt
   :literal:
   :start-line: 5

In an HTML bundle lanes fold, single items hide and the time axis zooms. The
complete grammar is in `docs/gantt-dsl.rst <docs/gantt-dsl.rst>`_.

Timing
~~~~~~

A timing diagram shows the waveforms of digital signals over time, the kind
you see in a microcontroller datasheet for SPI or I2C. A ``clock`` is a
periodic square wave, a ``signal`` is a hand-written waveform of levels
(``0``, ``1``, ``X``, ``Z`` or a bus value), a ``marker`` annotates a
time, and a ``region`` tints a time range over all rows or some of them
(``examples/timing/spi-read-phases.timing`` shows the colour options). From ``examples/timing/i2c-write.timing``:

.. include:: examples/timing/i2c-write.timing
   :literal:
   :start-line: 6

The diagram is static, like the venn and the sankey. The complete grammar is
in `docs/timing-dsl.rst <docs/timing-dsl.rst>`_.

State machine
~~~~~~~~~~~~~

A state machine shows the states of a system and the events that move it from
one state to another, the kind of diagram UML calls a state chart. A
``state`` declaration names a state, ``start`` marks the initial state and
``final`` marks a final state; a transition ``A -> B: "event"`` draws the
arrow. The states are laid out in layers along the transitions and a cycle is
drawn as a return path, so a machine with loops still reads left to right
(``examples/state/serial-link.sm`` shows the retry loop and the reset). From
``examples/state/order-flow.sm``:

.. include:: examples/state/order-flow.sm
   :literal:
   :start-line: 6

The diagram is static, like the venn and the timing. The complete grammar is
in `docs/state-dsl.rst <docs/state-dsl.rst>`_.

Live preview
------------

``swimflow --serve`` (or ``make serve``) serves a directory of diagram files
as an editable browser workspace. It lists the files, shows the selected
source next to its rendered output and re-renders after a short pause. Every
diagram type gets its own tab. Edits stay in browser session buffers; the
server never writes to the source files. Each pane has its own toolbar. The
preview's **Download** button exports the current view; the arrow next to it
picks the format (source, SVG, PNG, PDF or HTML bundle) for the button,
and the browser remembers it. **Expand** (or Escape to restore) lets the rendered
diagram fill the window below the header, hiding the file list and editor.
The editor indents as you type (Enter keeps the indentation and adds a level
after ``{``, ``[`` or a sequence frame; Tab / Shift+Tab indent and outdent the
selected lines). In the editor's toolbar, **Re-indent** tidies the whole source, and **A−** / **A+**
(or Ctrl/Cmd with ``+``, ``-`` and ``0``) change the editor font size.

.. code-block:: console

   $ cp .env.example .env
   $ swimflow --serve

Set ``SWIMFLOW_TOKEN`` on untrusted networks. ``SWIMFLOW_SCALE`` controls the
raster scale of downloaded PNGs (default ``1.0``, the live-preview equivalent
of ``--scale``). Configuration is read from ``.env``; process environment
variables override it.

Shell completion
----------------

The binary answers completion requests itself, so there is no completion file
to install. Add one line to the shell startup file:

.. code-block:: bash

   # bash, ~/.bashrc
   source <(COMPLETE=bash swimflow)

.. code-block:: zsh

   # zsh, ~/.zshrc
   source <(COMPLETE=zsh swimflow)

.. code-block:: fish

   # fish, ~/.config/fish/config.fish
   COMPLETE=fish swimflow | source

.. code-block:: elvish

   # elvish, ~/.config/elvish/rc.elv
   eval (COMPLETE=elvish swimflow | slurp)

.. code-block:: powershell

   # PowerShell, $PROFILE
   COMPLETE=powershell swimflow | Invoke-Expression

Options, diagram types, output formats and file paths are completed. The
emitted snippet calls plain ``swimflow``, so the shell resolves it through
``PATH``: completion keeps working wherever the binary is installed and needs
no regeneration after an upgrade.

Compatibility
-------------

* The parser accepts every file the reference implementation accepts and
  rejects the rest.
* Integer-grid geometry and pixel boxes match the reference exactly.
* New syntax is additive and does not change how existing files parse.
* The docutils/Sphinx options ``:width:``, ``:height:`` and ``:scale:`` are
  not supported; use ``--scale`` for raster scaling (or ``SWIMFLOW_SCALE``
  for downloads from the live preview).
* The committed corpora in ``tests/*_compat.rs`` check this without Python.

Development
-----------

.. code-block:: console

   $ cargo fmt --check
   $ cargo clippy --all-targets -- -D warnings
   $ cargo test

Further documentation
---------------------

* `docs/ <docs/>`_ — language references and architecture
* `examples/README.rst <examples/README.rst>`_ — a runnable tour of every type
* `AGENTS.md <AGENTS.md>`_ — working guide for contributors
* `man/swimflow.1 <man/swimflow.1>`_ — manual page
* `editors/nvim/README.rst <editors/nvim/README.rst>`_ — Neovim support

Acknowledgements
----------------

The activity/swimlane language and its layout model come from `actdiag
<https://github.com/blockdiag/actdiag>`_ (part of the blockdiag family), which
is no longer maintained. swimflow keeps those files working while adding new
diagram types, PNG/PDF output and interactive HTML.

License
-------

Apache-2.0. See `LICENSE <LICENSE>`_.
