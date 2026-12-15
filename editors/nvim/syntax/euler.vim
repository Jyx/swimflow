" Vim syntax file for the swimflow euler DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/euler-dsl.rst: nested sets, the
" overlap and disjoint statements, reusable classes, sizes after a colon, and
" the diagram settings.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. `class;` and `class: 2%;` are also ordinary sets;
" highlighting the keyword everywhere is the deliberate approximation.
syntax keyword eulerKeyword euler class overlap overlaps disjoint

" Attribute names, for the sets and for the class definitions. `class` is a
" keyword above: it names the statement `class NAME [..];` and the attribute
" `[class = NAME]` alike. Unknown attributes are allowed by the language, so
" the generic `name = value` matcher below catches those as well.
syntax keyword eulerAttribute label size shape arrange color fillopacity
syntax keyword eulerAttribute opacity textcolor bold linecolor style
syntax keyword eulerAttribute href target
syntax keyword eulerAttribute width height

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the shape and style settings easier to scan.
syntax keyword eulerConstant rect ellipse
syntax keyword eulerConstant row column
syntax keyword eulerConstant dashed dotted none
syntax keyword eulerConstant true false

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match eulerAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The size separator and its optional percent sign.
syntax match eulerOperator "[:%]"

" Numbers: the set sizes, integers and decimals.
syntax match eulerNumber "\v<\d+"
syntax match eulerNumber "\v<\d+\.\d+"

" Delimiters.
syntax match eulerDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region eulerComment start="//" end="$"
syntax region eulerComment start="#" end="$"
syntax region eulerComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match eulerEscape +\\.+ contained
syntax region eulerString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=eulerEscape oneline
syntax region eulerString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=eulerEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link eulerKeyword Keyword
highlight def link eulerAttribute Identifier
highlight def link eulerConstant Constant
highlight def link eulerOperator Operator
highlight def link eulerDelimiter Delimiter
highlight def link eulerNumber Number
highlight def link eulerString String
highlight def link eulerEscape SpecialChar
highlight def link eulerComment Comment

let b:current_syntax = "euler"