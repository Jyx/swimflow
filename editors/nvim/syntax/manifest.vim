" Vim syntax file for the swimflow manifest DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/manifest-dsl.rst: columns and
" their entries with remove/override, rows and row groups, column groups,
" inheritance with extends, reusable classes, and the diagram settings.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. A keyword followed by ';', '[' or ':' is a name
" (`remove;` is a row called "remove"); highlighting the keyword everywhere
" is the deliberate approximation.
syntax keyword manifestKeyword manifest group column row rowgroup
syntax keyword manifestKeyword remove override class

" Attribute names, for the diagram, the columns, the rows, the groups and the
" class definitions. `class` is a keyword above: it names the statement
" `class NAME [..];` and the attribute `[class = NAME]` alike. Unknown
" attributes are allowed by the language, so the generic `name = value`
" matcher below catches those as well.
syntax keyword manifestAttribute title sort showcount countlabel legend
syntax keyword manifestAttribute hidemarks extends label color textcolor
syntax keyword manifestAttribute bold shape href markcolor note

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the sort, shape and hidemarks settings easier to scan.
syntax keyword manifestConstant count name source
syntax keyword manifestConstant roundedbox box
syntax keyword manifestConstant direct inherited removed
syntax keyword manifestConstant none
syntax keyword manifestConstant true false

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match manifestAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The separator between a row and the columns it belongs to.
syntax match manifestOperator ":"

" Delimiters.
syntax match manifestDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region manifestComment start="//" end="$"
syntax region manifestComment start="#" end="$"
syntax region manifestComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match manifestEscape +\\.+ contained
syntax region manifestString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=manifestEscape oneline
syntax region manifestString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=manifestEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link manifestKeyword Keyword
highlight def link manifestAttribute Identifier
highlight def link manifestConstant Constant
highlight def link manifestOperator Operator
highlight def link manifestDelimiter Delimiter
highlight def link manifestString String
highlight def link manifestEscape SpecialChar
highlight def link manifestComment Comment

let b:current_syntax = "manifest"