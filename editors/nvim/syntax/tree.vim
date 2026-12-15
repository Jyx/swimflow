" Vim syntax file for the swimflow tree DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/tree-dsl.rst: the root statement,
" nested nodes, helper arrows with their attributes, and the diagram
" settings.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. `root` is only the root statement when a name or a
" brace follows it; a plain `root;` is an ordinary node. Highlighting it as a
" keyword everywhere is the deliberate approximation.
syntax keyword treeKeyword tree root

" Attribute names, for nodes and for the helper arrows. Unknown attributes
" are allowed by the language, so the generic `name = value` matcher below
" catches those as well.
syntax keyword treeAttribute label color textcolor bold linecolor shape style
syntax keyword treeAttribute href target edge edgestyle arrow id collapsed ref
syntax keyword treeAttribute from_side to_side bend angled layer
syntax keyword treeAttribute orientation arrows

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the layout and style settings easier to scan.
syntax keyword treeConstant portrait landscape roundedbox
syntax keyword treeConstant dashed dotted
syntax keyword treeConstant yes no true false
syntax keyword treeConstant over under top bottom left right

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match treeAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The link operator; it needs no spaces around it.
syntax match treeOperator "->"

" Numbers: pixel sizes and bend values, which may be negative or fractional.
" The longer forms come last so they win at a shared start position.
syntax match treeNumber "\v<\d+"
syntax match treeNumber "\v<-\d+"
syntax match treeNumber "\v<\.\d+"
syntax match treeNumber "\v<\d+\.\d+"
syntax match treeNumber "\v<-\d+\.\d+"

" Delimiters.
syntax match treeDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region treeComment start="//" end="$"
syntax region treeComment start="#" end="$"
syntax region treeComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match treeEscape +\\.+ contained
syntax region treeString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=treeEscape oneline
syntax region treeString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=treeEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link treeKeyword Keyword
highlight def link treeAttribute Identifier
highlight def link treeConstant Constant
highlight def link treeOperator Operator
highlight def link treeDelimiter Delimiter
highlight def link treeNumber Number
highlight def link treeString String
highlight def link treeEscape SpecialChar
highlight def link treeComment Comment

let b:current_syntax = "tree"