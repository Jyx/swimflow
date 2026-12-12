// unbalanced.bst -- inserting sorted keys gives a tree that is one long
// chain: what a search tree degenerates into without rebalancing.
//
//   swimflow examples/bst/unbalanced.bst -o unbalanced.svg

bst "Sorted inserts" {
  orientation = landscape;
  root 10;

  20 {
    30 {
      40 {
        50 [collapsed] {
          60;
        }
      }
    }
  }
}
