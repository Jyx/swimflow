" Vim syntax file for the swimflow sunburst DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/sunburst-dsl.rst: the root
" statement, reusable classes, nodes with the weight after a colon, and the
" diagram settings.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. `root`, `class;` and `class: 42;` are also ordinary
" nodes; highlighting the keyword everywhere is the deliberate approximation.
syntax keyword sunburstKeyword sunburst root class

" Attribute names, for the nodes and for the class definitions. `class` is a
" keyword above: it names the statement `class NAME [..];` and the attribute
" `[class = NAME]` alike. Unknown attributes are allowed by the language, so
" the generic `name = value` matcher below catches those as well.
syntax keyword sunburstAttribute label color textcolor bold linecolor style
syntax keyword sunburstAttribute fillopacity opacity href target
syntax keyword sunburstAttribute width height

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the style settings easier to scan.
syntax keyword sunburstConstant dashed dotted none
syntax keyword sunburstConstant true false

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match sunburstAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The weight separator.
syntax match sunburstOperator ":"

" Numbers: the node weights, integers and decimals.
syntax match sunburstNumber "\v<\d+"
syntax match sunburstNumber "\v<\d+\.\d+"

" Delimiters.
syntax match sunburstDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region sunburstComment start="//" end="$"
syntax region sunburstComment start="#" end="$"
syntax region sunburstComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match sunburstEscape +\\.+ contained
syntax region sunburstString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=sunburstEscape oneline
syntax region sunburstString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=sunburstEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link sunburstKeyword Keyword
highlight def link sunburstAttribute Identifier
highlight def link sunburstConstant Constant
highlight def link sunburstOperator Operator
highlight def link sunburstDelimiter Delimiter
highlight def link sunburstNumber Number
highlight def link sunburstString String
highlight def link sunburstEscape SpecialChar
highlight def link sunburstComment Comment

let b:current_syntax = "sunburst"