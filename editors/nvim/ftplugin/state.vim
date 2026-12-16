" Filetype settings for swimflow state machine diagrams.

if exists("b:did_ftplugin")
  finish
endif
let b:did_ftplugin = 1

setlocal commentstring=//%s
setlocal comments=://
setlocal suffixesadd=.sm,.state

" Names may contain '-' and '.', so let word motions stay inside them.
setlocal iskeyword+=.,-

let b:undo_ftplugin = "setlocal commentstring< comments< suffixesadd< iskeyword<"