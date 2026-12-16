" Vim syntax file for the swimflow state machine DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/state-dsl.rst: state declarations,
" the initial-state marker, the transitions with their event labels, reusable
" classes, and the diagram settings.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. A keyword followed by ';', '[' or '{' is a name, so a
" state may be called `state` or `start`; highlighting the keyword everywhere
" is the deliberate approximation.
syntax keyword stateKeyword state start class

" Attribute names, for the states, the transitions and the class definitions.
" `class` is a keyword above: it names the statement `class NAME [..];` and
" the attribute `[class = NAME]` alike. The `final` flag marks a final state.
" Unknown attributes are allowed by the language, so the generic `name = value`
" matcher below catches those as well.
syntax keyword stateAttribute direction color linecolor textcolor opacity
syntax keyword stateAttribute bold style final

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match stateAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" The transition arrow.
syntax match stateOperator "->"

" Numbers: labels and ids may carry them; they are coloured like the numbers
" of the other types.
syntax match stateNumber "\<\d\+"
syntax match stateNumber "\<\.\d\+"
syntax match stateNumber "\<\d\+\.\d\+"

" Delimiters. The colon of the transition label is one of them.
syntax match stateDelimiter "[{}\[\];,=:]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region stateComment start="//" end="$"
syntax region stateComment start="#" end="$"
syntax region stateComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes. Event labels are strings.
syntax match stateEscape +\\.+ contained
syntax region stateString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=stateEscape oneline
syntax region stateString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=stateEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link stateKeyword Keyword
highlight def link stateAttribute Identifier
highlight def link stateOperator Operator
highlight def link stateNumber Number
highlight def link stateDelimiter Delimiter
highlight def link stateString String
highlight def link stateEscape SpecialChar
highlight def link stateComment Comment

let b:current_syntax = "state"