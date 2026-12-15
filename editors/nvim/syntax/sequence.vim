" Vim syntax file for the swimflow sequence DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/sequence-dsl.rst: participants,
" messages with their four operators, notes and frames.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords: the block, the statements and the frame kinds.
syntax keyword sequenceKeyword sequence
syntax keyword sequenceKeyword participant as note over
syntax keyword sequenceKeyword loop opt par alt else and critical break end

" Attribute names. Unknown attributes are allowed by the language, so the
" generic `name = value` matcher below catches those as well.
syntax keyword sequenceAttribute color linecolor textcolor

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the paint settings easier to scan.
" `transparent` is a |:syn| modifier word and cannot be a keyword here, so it
" gets a match instead (a keyword list would eat it and turn the group
" transparent).
syntax keyword sequenceConstant none
syntax match sequenceConstant "\<transparent\>"

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match sequenceAttribute "\<[A-Za-z_][A-Za-z0-9_]*\ze\s*="

" Message operators, longest first: an asynchronous call, a reply, a call and
" a result.
syntax match sequenceOperator "->>\|-->\|->\|--"

" Delimiters, including the ':' that introduces the message text.
syntax match sequenceDelimiter "[{}\[\];,:=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region sequenceComment start="//" end="$"
syntax region sequenceComment start="#" end="$"
syntax region sequenceComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes.
syntax match sequenceEscape +\\.+ contained
syntax region sequenceString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=sequenceEscape oneline
syntax region sequenceString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=sequenceEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link sequenceKeyword Keyword
highlight def link sequenceAttribute Identifier
highlight def link sequenceConstant Constant
highlight def link sequenceOperator Operator
highlight def link sequenceDelimiter Delimiter
highlight def link sequenceString String
highlight def link sequenceEscape SpecialChar
highlight def link sequenceComment Comment

let b:current_syntax = "sequence"