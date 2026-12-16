// line comment
# hash comment
/* block
   comment */
bst "Demo" {
  orientation = landscape;
  arrows = yes;
  root 50 [color = "#cfe8ff", shape = roundedbox];
  30 [id = lo] {
    20 [bold, textcolor = "#111827"];
    40 [collapsed];
  }
  70 [id = hi, ref = "After"] {
    60;
    90 [label = "80 (was 70)"];
  }
  lo -> hi [edgestyle = dashed, from = bottom, to = top];
  lo -> hi [bend = -30.5, angled, layer = under, label = "gap"];
  leaf [style = dotted];
}