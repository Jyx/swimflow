" Vim syntax file for the swimflow timing DSL.
"
" No tree-sitter or external dependency: this is plain Vimscript regex syntax.
" It covers the grammar documented in docs/timing-dsl.rst: clocks, signals
" with their waveform segments, markers, regions, reusable classes, and the
" diagram settings. A segment level is 0, 1, X or Z (case-insensitive) or a
" quoted bus value.
"
" Install by adding editors/nvim to 'runtimepath' (see editors/nvim/README.rst).

if exists("b:current_syntax")
  finish
endif

" Structural keywords. A keyword followed by ';', '[' or '{' is a name, so a
" signal may be called `signal`; highlighting the keyword everywhere is the
" deliberate approximation.
syntax keyword timingKeyword timing clock signal marker region class
syntax keyword timingKeyword for at from to

" Attribute names, for the signals, the segments and the class definitions.
" `class` is a keyword above: it names the statement `class NAME [..];` and
" the attribute `[class = NAME]` alike. Unknown attributes are allowed by the
" language, so the generic `name = value` matcher below catches those as well.
syntax keyword timingAttribute unit tick grid period color textcolor fill
syntax keyword timingAttribute opacity signals

" Attribute values. These are ordinary names syntactically, but colouring
" them makes the grid setting easier to scan.
syntax keyword timingConstant none

" The waveform levels X and Z (0 and 1 are numbers). The letters are
" case-insensitive; a signal that happens to be called x is coloured too,
" which is the deliberate approximation.
syntax match timingLevel "\<[XxZz]\>"

" Attribute statements of the form `key = value`, including user attributes.
" `\ze` stops before the whitespace and `=`.
syntax match timingAttribute "\<[A-Za-z_][A-Za-z0-9_.-]*\ze\s*="

" Numbers: the ticks, integers and decimals (opacity = .1).
syntax match timingNumber "\<\d\+"
syntax match timingNumber "\<\.\d\+"
syntax match timingNumber "\<\d\+\.\d\+"

" Delimiters.
syntax match timingDelimiter "[{}\[\];,=]"

" Comments: // and # to end of line, plus /* ... */ across lines.
syntax region timingComment start="//" end="$"
syntax region timingComment start="#" end="$"
syntax region timingComment start="/\*" end="\*/"

" Strings. Single- and double-quoted strings are line-local; the scanner
" accepts \n, \t and \<char> escapes. Bus values are strings.
syntax match timingEscape +\\.+ contained
syntax region timingString start=+"+ skip=+\\\\\|\\"+ end=+"+ contains=timingEscape oneline
syntax region timingString start=+'+ skip=+\\\\\|\\'+ end=+'+ contains=timingEscape oneline

" Small files: parse from the beginning so multiline comments and strings stay
" correct when scrolling.
syntax sync fromstart

highlight def link timingKeyword Keyword
highlight def link timingAttribute Identifier
highlight def link timingConstant Constant
highlight def link timingLevel Constant
highlight def link timingNumber Number
highlight def link timingDelimiter Delimiter
highlight def link timingString String
highlight def link timingEscape SpecialChar
highlight def link timingComment Comment

let b:current_syntax = "timing"