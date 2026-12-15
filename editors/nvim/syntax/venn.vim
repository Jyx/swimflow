" Vim syntax file for the swimflow venn DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/venn-dsl.rst: the center
" statement, reusable classes, circles with the size after a colon, and the
" diagram settings.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. `center`, `class;` and `class: 2%;` are also ordinary
" circles; highlighting the keyword everywhere is the deliberate
" approximation.
syntax keyword vennKeyword venn center class

" Attribute names, for the circles and for the class definitions. `class` is
" a keyword above: it names the statement `class NAME [..];` and the
" attribute `[class = NAME]` alike. Unknown attributes are allowed by the
" language, so the generic `name = value` matcher below catches those as well.
syntax keyword vennAttribute label size color fillopacity opacity textcolor
syntax keyword vennAttribute bold linecolor style href target
syntax keyword vennAttribute width height

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the style settings easier to scan.
syntax keyword vennConstant dashed dotted none
syntax keyword vennConstant true false

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match vennAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The size separator and its optional percent sign.
syntax match vennOperator "[:%]"

" Numbers: the circle sizes, integers and decimals.
syntax match vennNumber "\v<\d+"
syntax match vennNumber "\v<\d+\.\d+"

" Delimiters.
syntax match vennDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region vennComment start="//" end="$"
syntax region vennComment start="#" end="$"
syntax region vennComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match vennEscape +\\.+ contained
syntax region vennString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=vennEscape oneline
syntax region vennString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=vennEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link vennKeyword Keyword
highlight def link vennAttribute Identifier
highlight def link vennConstant Constant
highlight def link vennOperator Operator
highlight def link vennDelimiter Delimiter
highlight def link vennNumber Number
highlight def link vennString String
highlight def link vennEscape SpecialChar
highlight def link vennComment Comment

let b:current_syntax = "venn"