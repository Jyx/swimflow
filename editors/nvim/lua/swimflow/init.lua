-- Minimal Neovim plugin wrapper for the swimflow diagram filetypes.
--
-- lazy.nvim and packer can use editors/nvim as the plugin directory directly;
-- the ftplugin/syntax/ftdetect files then work without calling setup().
-- This module is for users who prefer an explicit Lua call or want to register
-- the filetypes with Neovim's newer vim.filetype API.

local M = {}

--- Extension -> filetype for every diagram type swimflow reads.
M.filetypes = {
  diag = "actdiag",
  actdiag = "actdiag",
  seq = "sequence",
  seqdiag = "sequence",
  sdiag = "sequence",
  tree = "tree",
  treediag = "tree",
  bst = "bst",
  bstdiag = "bst",
  tmap = "treemap",
  treemap = "treemap",
  venn = "venn",
  elr = "euler",
  skey = "sankey",
  sankey = "sankey",
  sbrst = "sunburst",
  sunburst = "sunburst",
  mfst = "manifest",
  gantt = "gantt",
  timing = "timing",
  sm = "state",
  state = "state",
}

function M.setup()
  vim.filetype.add({
    extension = M.filetypes,
  })
end

return M
