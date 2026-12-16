" Detect swimflow bst (binary search tree) diagram files.
"
" `setfiletype` only changes the filetype when it is still empty, so another
" plugin or a modeline keeps precedence.

autocmd BufNewFile,BufRead *.bst,*.bstdiag setfiletype bst