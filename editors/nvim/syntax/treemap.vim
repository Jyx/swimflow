" Vim syntax file for the swimflow treemap DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/treemap-dsl.rst: the root
" statement, reusable classes, nodes with the number after a colon, and the
" diagram settings.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. `root`, `class;` and `class: 2;` are also ordinary
" nodes; highlighting the keyword everywhere is the deliberate approximation.
syntax keyword treemapKeyword treemap root class

" Attribute names, for nodes and for the class definitions. `class` is a
" keyword above: it names the statement `class NAME [..];` and the attribute
" `[class = NAME]` alike. Unknown attributes are allowed by the language, so
" the generic `name = value` matcher below catches those as well.
syntax keyword treemapAttribute label color textcolor bold linecolor
syntax keyword treemapAttribute href target showvalue ref
syntax keyword treemapAttribute width height

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the showvalue settings easier to scan.
syntax keyword treemapConstant true false

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match treemapAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The value separator: the number after a colon decides the area.
syntax match treemapOperator ":"

" Numbers: the node values, integers and decimals.
syntax match treemapNumber "\v<\d+"
syntax match treemapNumber "\v<\d+\.\d+"

" Delimiters (the ':' is the operator match above).
syntax match treemapDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region treemapComment start="//" end="$"
syntax region treemapComment start="#" end="$"
syntax region treemapComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match treemapEscape +\\.+ contained
syntax region treemapString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=treemapEscape oneline
syntax region treemapString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=treemapEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link treemapKeyword Keyword
highlight def link treemapAttribute Identifier
highlight def link treemapConstant Constant
highlight def link treemapOperator Operator
highlight def link treemapDelimiter Delimiter
highlight def link treemapNumber Number
highlight def link treemapString String
highlight def link treemapEscape SpecialChar
highlight def link treemapComment Comment

let b:current_syntax = "treemap"