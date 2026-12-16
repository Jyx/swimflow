swimflow support for Neovim
===========================

Vimscript syntax, filetype detection and filetype settings for the swimflow
diagram languages. No tree-sitter grammar or external dependency is required.

Every diagram type is its own filetype, named after the type swimflow renders
(it is the word `--type` takes on the command line). The activity filetype is
named ``actdiag`` for compatibility with existing editor setups; it covers the
swimflow extensions as well.

Diagram types
-------------

.. list-table::
   :header-rows: 1

   * - Type
     - Filetypes (extensions)
     - Syntax file
   * - Activity / swimlane
     - ``actdiag`` (``.diag``, ``.actdiag``)
     - ``syntax/actdiag.vim``
   * - Sequence
     - ``sequence`` (``.seq``, ``.seqdiag``, ``.sdiag``)
     - ``syntax/sequence.vim``
   * - Tree
     - ``tree`` (``.tree``, ``.treediag``)
     - ``syntax/tree.vim``
   * - BST
     - ``bst`` (``.bst``, ``.bstdiag``)
     - ``syntax/bst.vim``
   * - Treemap
     - ``treemap`` (``.tmap``, ``.treemap``)
     - ``syntax/treemap.vim``
   * - Venn
     - ``venn`` (``.venn``)
     - ``syntax/venn.vim``
   * - Euler
     - ``euler`` (``.elr``)
     - ``syntax/euler.vim``
   * - Sankey
     - ``sankey`` (``.skey``, ``.sankey``)
     - ``syntax/sankey.vim``
   * - Sunburst
     - ``sunburst`` (``.sbrst``, ``.sunburst``)
     - ``syntax/sunburst.vim``
   * - Manifest
     - ``manifest`` (``.mfst``)
     - ``syntax/manifest.vim``
   * - Gantt
     - ``gantt`` (``.gantt``)
     - ``syntax/gantt.vim``
   * - Timing
     - ``timing`` (``.timing``)
     - ``syntax/timing.vim``
   * - State machine
     - ``state`` (``.sm``, ``.state``)
     - ``syntax/state.vim``

What is included
----------------

Every filetype ships the same three files:

.. list-table::
   :header-rows: 1

   * - Path
     - Purpose
   * - ``ftdetect/<filetype>.vim``
     - maps the extensions to the filetype
   * - ``syntax/<filetype>.vim``
     - keywords, attributes, constants, comments, strings, numbers, operators
   * - ``ftplugin/<filetype>.vim``
     - ``commentstring=//%s``, comments, suffixes and ``iskeyword``

Plus:

.. list-table::
   :header-rows: 1

   * - Path
     - Purpose
   * - ``lua/swimflow/init.lua``
     - optional ``require("swimflow").setup()`` filetype registration

Installation
------------

Manual / package directory
~~~~~~~~~~~~~~~~~~~~~~~~~~

Put this directory on Neovim's ``runtimepath``. Using a package is the
simplest option:

.. code-block:: console

   mkdir -p ~/.local/share/nvim/site/pack/swimflow/start
   ln -s /path/to/swimflow/editors/nvim \
     ~/.local/share/nvim/site/pack/swimflow/start/swimflow.nvim

Or append it from your ``init.lua`` before filetype detection runs:

.. code-block:: lua

   vim.opt.runtimepath:append("/path/to/swimflow/editors/nvim")

.. note::

   Both of these assume a plain Neovim. Under lazy.nvim -- NvChad and
   similar distros -- ``lazy.setup()`` replaces the runtimepath
   (``performance.rtp.reset``) and narrows the packpath
   (``performance.reset_packpath``), both on by default, so a package
   directory or an ``init.lua`` runtimepath append is silently dropped.
   Use the lazy.nvim spec below instead.

Then open an example:

.. code-block:: console

   nvim examples/activity/zoom-demo.diag
   :set ft?            " actdiag
   :set commentstring? " //%s

lazy.nvim / NvChad
~~~~~~~~~~~~~~~~~~

Add this to ``lua/plugins/init.lua`` (NvChad) or any lazy.nvim plugin spec.
Keep it non-lazy so ``ftdetect`` and the filetype registration are available
before the first diagram file is opened. lazy adds the plugin directory to
the runtimepath *after* its reset, which is why this survives where the two
approaches above do not:

.. code-block:: lua

   {
     dir = "/path/to/swimflow/editors/nvim",
     name = "swimflow.nvim",
     lazy = false,
     config = function()
       require("swimflow").setup()
     end,
   }

If you would rather not register it as a plugin, lazy's
``performance.rtp.paths`` in the lazy config is applied after the reset as
well:

.. code-block:: lua

   performance = {
     rtp = {
       paths = { "/path/to/swimflow/editors/nvim" },
     },
   }

packer.nvim
~~~~~~~~~~~

.. code-block:: lua

   use({
     "/path/to/swimflow/editors/nvim",
     as = "swimflow.nvim",
     config = function()
       require("swimflow").setup()
     end,
   })

Highlight groups
----------------

Every syntax file links its groups to standard Vim groups, prefixed with the
filetype, so it follows your colorscheme by default. For example, the sequence
syntax file defines ``sequenceKeyword``, ``sequenceAttribute``,
``sequenceConstant``, ``sequenceOperator``, ``sequenceDelimiter``,
``sequenceString``, ``sequenceEscape`` and ``sequenceComment``; the activity
syntax file uses the same names with the ``actdiag`` prefix (plus
``actdiagTripleString`` and ``actdiagNumber``).

.. list-table::
   :header-rows: 1

   * - Group (suffix)
     - Standard link
   * - ``Keyword``
     - ``Keyword``
   * - ``Attribute``
     - ``Identifier``
   * - ``Constant``
     - ``Constant``
   * - ``Operator``
     - ``Operator``
   * - ``Delimiter``
     - ``Delimiter``
   * - ``Number``
     - ``Number``
   * - ``String``, ``TripleString``
     - ``String``
   * - ``Escape``
     - ``SpecialChar``
   * - ``Comment``
     - ``Comment``

Override any of them in your config, for example:

.. code-block:: lua

   vim.api.nvim_set_hl(0, "sequenceKeyword", { fg = "#c678dd", bold = true })

Verification
------------

The editor files are checked by ``tests/editor.rs``:

.. code-block:: console

   cargo test --test editor

When ``nvim`` is installed, the test opens every file in ``examples/``
headlessly, checks the filetype and commentstring of every diagram type, and
verifies representative syntax groups in the per-type fixtures
``tests/fixtures/syntax_highlight.<ext>``. Without ``nvim`` it still checks
that the editor files are present and wired up.

Manual review checklist
-----------------------

This is a useful smoke test whenever a syntax file changes. Open the review
files in a real Neovim session (with the ``editors/nvim`` files on your
``runtimepath``, or the plugin installed) and check the colours:

.. code-block:: console

   $ nvim examples/activity/hello.diag examples/sequence/checkout.seq

To exercise the local ``editors/nvim`` files without any user config, start
Neovim with ``--clean`` after adding the directory to ``runtimepath`` (see the
installation notes above).

* ``examples/activity/hello.diag`` — keywords, comments, one edge.
* ``examples/activity/deployment.diag`` — classes, legend, edge labels, numbers.
* ``examples/activity/zoom-demo.diag`` — multiple diagrams and ``ref`` values.
* ``examples/activity/unicode.diag`` — unicode ids and a multiline triple-quoted
  string.
* ``examples/activity/cross-file/overview.diag`` — cross-file ``ref``.
* ``examples/sequence/checkout.seq`` — participants, messages, notes, frames.
* ``examples/sequence/colors.seq`` — message attributes and colours.
* ``examples/tree/file-system.tree`` — nested nodes, ``shape`` and ``style``.
* ``examples/tree/helper-arrows.tree`` — links with ``bend``, ``angled`` and
  sides.
* ``examples/bst/search-tree.bst`` — a search tree drawn ordered.
* ``examples/bst/delete-a-node.bst`` — two blocks and a ``ref`` between
  them.
* ``examples/treemap/budget.tmap`` — classes, values and nested containers.
* ``examples/venn/skills.venn`` — the center, classes and sized circles.
* ``examples/euler/animal-classes.elr`` — nested sets with classes.
* ``examples/euler/pet-owners.elr`` — a real shared region via ``overlap``.
* ``examples/sankey/energy-flow.skey`` — flows with values and classes.
* ``examples/sankey/website-funnel.skey`` — ``align = justify`` and a
  labelled loss flow.
* ``examples/sunburst/budget.sbrst`` — weights, classes and nested nodes.
* ``examples/manifest/editions.mfst`` — groups, ``extends``, ``remove`` and
  ``override``.
* ``examples/gantt/boot-sequence.gantt`` — lanes, tasks, milestones and the
  ``after``/``lag`` dependencies.
* ``examples/gantt/project-plan.gantt`` — a calendar with dates and ``2w``
  durations.
* ``examples/timing/spi-write.timing`` — clocks, signals and bus values.
* ``examples/timing/spi-read-phases.timing`` — regions, markers and fills.

Useful commands:

.. code-block:: vim

   :set ft?
   :set commentstring?
   :echo synIDattr(synID(line('.'), col('.'), 1), 'name')
   :hi sequenceKeyword