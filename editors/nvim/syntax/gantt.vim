" Vim syntax file for the swimflow gantt DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/gantt-dsl.rst: lanes, tasks and
" milestones with their at/after/for/to starts and ends, the lag, the
" dependency arrows, reusable classes, and the diagram settings. Times are
" numbers, calendar dates and durations with a d or w suffix.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. A keyword followed by ';', '[' or ':' is a name;
" highlighting the keyword everywhere is the deliberate approximation.
syntax keyword ganttKeyword gantt lane task milestone class
syntax keyword ganttKeyword at from after lag for to until

" Attribute names, for the items, the lanes and the class definitions.
" `class` is a keyword above: it names the statement `class NAME [..];` and
" the attribute `[class = NAME]` alike. Unknown attributes are allowed by the
" language, so the generic `name = value` matcher below catches those as well.
syntax keyword ganttAttribute title unit start width critical arrows
syntax keyword ganttAttribute color progress note collapsed label

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the critical and arrows settings easier to scan.
syntax keyword ganttConstant true false

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match ganttAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The dependency arrow.
syntax match ganttOperator "->"

" Times: plain numbers, decimals and the negative form (-3). Durations carry
" a day or week suffix (2w, 3d) and calendar dates are YYYY-MM-DD. The
" longer forms come last so they win at a shared start position; the word
" boundaries keep digits inside item ids (load_bl2) uncoloured.
syntax match ganttNumber "\<\d\+"
syntax match ganttNumber "\<\.\d\+"
syntax match ganttNumber "\<-\?\d\+"
syntax match ganttNumber "\<\d\+\.\d\+"
syntax match ganttNumber "\<-\?\d\+\.\d\+"
syntax match ganttNumber "\<\d\+[dw]\>"
syntax match ganttDate "\<\d\{4\}-\d\{2\}-\d\{2\}\>"

" Delimiters.
syntax match ganttDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region ganttComment start="//" end="$"
syntax region ganttComment start="#" end="$"
syntax region ganttComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match ganttEscape +\\.+ contained
syntax region ganttString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=ganttEscape oneline
syntax region ganttString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=ganttEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link ganttKeyword Keyword
highlight def link ganttAttribute Identifier
highlight def link ganttConstant Constant
highlight def link ganttOperator Operator
highlight def link ganttDate Number
highlight def link ganttNumber Number
highlight def link ganttDelimiter Delimiter
highlight def link ganttString String
highlight def link ganttEscape SpecialChar
highlight def link ganttComment Comment

let b:current_syntax = "gantt"