" Detect swimflow sequence diagram files.
"
" `setfiletype` only changes the filetype when it is still empty, so another
" plugin or a modeline keeps precedence.

autocmd BufNewFile,BufRead *.seq,*.seqdiag,*.sdiag setfiletype sequence