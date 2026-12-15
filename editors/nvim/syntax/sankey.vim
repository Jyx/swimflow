" Vim syntax file for the swimflow sankey DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/sankey-dsl.rst: nodes, the flows
" between them with their value after a colon, reusable classes, and the
" diagram settings.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. `class;` is also an ordinary node; highlighting the
" keyword everywhere is the deliberate approximation.
syntax keyword sankeyKeyword sankey class

" Attribute names, for the nodes, the flows and the class definitions.
" `class` is a keyword above: it names the statement `class NAME [..];` and
" the attribute `[class = NAME]` alike. Unknown attributes are allowed by the
" language, so the generic `name = value` matcher below catches those as well.
syntax keyword sankeyAttribute label color textcolor bold linecolor style
syntax keyword sankeyAttribute fillopacity opacity href target
syntax keyword sankeyAttribute align width height

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the align and style settings easier to scan.
syntax keyword sankeyConstant left justify
syntax keyword sankeyConstant dashed dotted none
syntax keyword sankeyConstant true false

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match sankeyAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The flow operator and the value separator.
syntax match sankeyOperator "->\|:"

" Numbers: the flow values, decimals and an exponent (1e3).
syntax match sankeyNumber "\<\d\+\%(\.\d\+\)\?\%([eE][-+]\?\d\+\)\?"

" Delimiters.
syntax match sankeyDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region sankeyComment start="//" end="$"
syntax region sankeyComment start="#" end="$"
syntax region sankeyComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match sankeyEscape +\\.+ contained
syntax region sankeyString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=sankeyEscape oneline
syntax region sankeyString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=sankeyEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link sankeyKeyword Keyword
highlight def link sankeyAttribute Identifier
highlight def link sankeyConstant Constant
highlight def link sankeyOperator Operator
highlight def link sankeyDelimiter Delimiter
highlight def link sankeyNumber Number
highlight def link sankeyString String
highlight def link sankeyEscape SpecialChar
highlight def link sankeyComment Comment

let b:current_syntax = "sankey"