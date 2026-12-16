" Vim syntax file for the swimflow bst (binary search tree) DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/bst-dsl.rst, which is the tree
" grammar read under the `bst` block keyword: the bst statement with its
" name, the root key, nested nodes named by their integer key, the helper
" arrows with their attributes, and the diagram settings.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. `root` is only the root statement when a key or a
" brace follows it; a plain `root;` is an ordinary node. Highlighting it as a
" keyword everywhere is the deliberate approximation.
syntax keyword bstKeyword bst root

" Attribute names, for nodes and for the helper arrows. Unknown attributes
" are allowed by the language, so the generic `name = value` matcher below
" catches those as well.
syntax keyword bstAttribute label color textcolor bold linecolor shape style
syntax keyword bstAttribute href target edgelabel edgestyle arrow id collapsed ref
syntax keyword bstAttribute from to bend angled layer
syntax keyword bstAttribute orientation arrows

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the layout and style settings easier to scan.
syntax keyword bstConstant portrait landscape roundedbox
syntax keyword bstConstant dashed dotted
syntax keyword bstConstant yes no true false
syntax keyword bstConstant over under top bottom left right

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match bstAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The link operator; it needs no spaces around it.
syntax match bstOperator "->"

" Numbers: the node keys and the attribute values such as pixel sizes and
" bend values, which may be negative or fractional. The longer forms come
" last so they win at a shared start position.
syntax match bstNumber "\v<\d+"
syntax match bstNumber "\v<-\d+"
syntax match bstNumber "\v<\.\d+"
syntax match bstNumber "\v<\d+\.\d+"
syntax match bstNumber "\v<-\d+\.\d+"

" Delimiters.
syntax match bstDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region bstComment start="//" end="$"
syntax region bstComment start="#" end="$"
syntax region bstComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match bstEscape +\\.+ contained
syntax region bstString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=bstEscape oneline
syntax region bstString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=bstEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link bstKeyword Keyword
highlight def link bstAttribute Identifier
highlight def link bstConstant Constant
highlight def link bstOperator Operator
highlight def link bstDelimiter Delimiter
highlight def link bstNumber Number
highlight def link bstString String
highlight def link bstEscape SpecialChar
highlight def link bstComment Comment

let b:current_syntax = "bst"