// delete-a-node.bst -- two search trees and a drill-down between them.
//
//   swimflow examples/bst/delete-a-node.bst -o delete-a-node.html
//
// The first block is the tree with the key 70 in it, the second one the
// tree after 70 is gone: the node with two children is replaced by the
// smallest key of its right subtree. `ref` on 70 opens the second block
// when the bundle shows the tree, so one diagram can hold the whole story.

bst "Delete 70" {
  root 50;

  30 {
    20;
    40;
  }
  70 [ref = "After", label = "70?"] {
    60;
    80;
  }
}

bst "After" {
  root 50;

  30 {
    20;
    40;
  }
  80 [label = "80 (was 70)"] {
    60;
  }
}
