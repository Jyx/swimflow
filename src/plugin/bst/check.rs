//! The BST rules: a node is a key, and the tree is ordered by those keys.
//!
//! A binary search tree keeps its nodes in order: every key in a node's left
//! subtree is smaller than the node's key, and every key in its right subtree
//! larger. The grammar of a `bst` block is the tree grammar, so any source
//! the parser accepts may still be an invalid search tree; this module turns
//! those cases into errors that name the offending line.

use crate::plugin::tree::ast::{Node, Tree};

/// The first and last key a node may hold (`None` means no limit there).
type Bounds = (Option<i64>, Option<i64>);

/// The key of a node: its name, read as a whole number.
fn key_of(name: &str, line: usize, what: &str) -> Result<i64, String> {
    match name.trim().parse::<i64>().ok() {
        Some(key) => Ok(key),
        None => Err(format!(
            "line {line}: the {what} key {name:?} is not a whole number"
        )),
    }
}

/// The root's key: from the `root` statement, or from a numeric block name.
fn root_key(tree: &Tree) -> Result<i64, String> {
    let needed = "a bst diagram needs a root key: write `root 50;` or name the block with a number";
    if let Some(name) = tree.root.name.clone() {
        return key_of(name.as_str(), 1, "root");
    }
    // A block named with a number says the root key; any other name is only
    // a name, so such a block still needs its own `root` statement.
    if let Some(id) = tree.id.clone() {
        return match key_of(id.as_str(), 1, "block name") {
            Ok(key) => Ok(key),
            Err(_) => Err(format!("{needed} (the block name {id:?} is not a key)")),
        };
    }
    Err(needed.to_string())
}

/// Whether `key` is inside `bounds`; the message names the limit it breaks.
fn in_bounds(key: i64, bounds: Bounds, line: usize) -> Result<(), String> {
    if let Some(lo) = bounds.0
        && key <= lo
    {
        return Err(format!(
            "line {line}: the key {key} is not greater than {lo}"
        ));
    }
    if let Some(hi) = bounds.1
        && key >= hi
    {
        return Err(format!(
            "line {line}: the key {key} is not smaller than {hi}"
        ));
    }
    Ok(())
}

/// The range the left (or right) child of a node holding `key` may use.
fn side_bounds(bounds: Bounds, key: i64, left: bool) -> Bounds {
    let (lo, hi) = bounds;
    if left {
        (lo, Some(if let Some(hi) = hi { hi.min(key) } else { key }))
    } else {
        (Some(if let Some(lo) = lo { lo.max(key) } else { key }), hi)
    }
}

/// Check the children of a node holding `key` inside `bounds`. The line
/// reported is the line of that node, the one a complaint about its children
/// belongs to.
///
/// A node with two children puts the smaller key first (the left child) and
/// the larger second (the right child); a single child may be either side, and
/// its key decides which, so it only has to differ from the node.
fn check_children(key: i64, bounds: Bounds, children: &[Node], line: usize) -> Result<(), String> {
    match children.len() {
        0 => Ok(()),
        1 => {
            let child = &children[0];
            let child_key = key_of(&child.name, child.line, "node")?;
            if child_key == key {
                return Err(format!(
                    "line {line}: the key {key} is used twice (a node holds its parent's key)",
                    line = child.line
                ));
            }
            // A single child is a left or a right child by its key, and the
            // node's own bound joins the range accordingly.
            walk(child, side_bounds(bounds, key, child_key < key))
        }
        2 => {
            let (left, right) = (&children[0], &children[1]);
            let left_key = key_of(&left.name, left.line, "node")?;
            let right_key = key_of(&right.name, right.line, "node")?;
            if left_key > key && right_key < key {
                return Err(format!(
                    "line {line}: the children of {key} are written the wrong way round (the left child must be smaller, the right larger)"
                ));
            }
            walk(left, side_bounds(bounds, key, true))?;
            walk(right, side_bounds(bounds, key, false))?;
            Ok(())
        }
        _ => Err(format!(
            "line {line}: a BST node has at most two children (left and right)"
        )),
    }
}

/// The line to report for the root: it has no line of its own, so the first
/// of its children stands for it, and line 1 when it has none.
fn root_line(children: &[Node]) -> usize {
    children.first().map(|child| child.line).unwrap_or(1)
}

/// Walk the tree, checking every node against the range its position allows.
fn walk(node: &Node, bounds: Bounds) -> Result<(), String> {
    let key = key_of(&node.name, node.line, "node")?;
    in_bounds(key, bounds, node.line)?;
    check_children(key, bounds, &node.children, node.line)
}

/// Check that a parsed `bst` block is a search tree.
pub fn check(tree: &Tree) -> Result<(), String> {
    let key = root_key(tree)?;
    check_children(key, (None, None), &tree.children, root_line(&tree.children))
}

#[cfg(test)]
mod tests {
    use crate::plugin::bst::check::check;
    use crate::plugin::tree::parser::parse_with;

    fn checked(source: &str) -> Result<(), String> {
        let document = parse_with("bst", source).expect("parse");
        check(&document.trees[0])
    }

    #[test]
    fn a_well_ordered_tree_passes() {
        assert!(checked("bst { root 50; 30; 70; }").is_ok());
        assert!(checked("bst { root 50; 30 { 20; 40; } 70 { 60; 80; } }").is_ok());
        assert!(checked("bst 50 { 30; 70; }").is_ok());
        assert!(checked("bst { root 50; 30 { 20 { 10; } } 70; }").is_ok());
    }

    #[test]
    fn keys_must_be_numbers() {
        let err = checked("bst { root 50; top; }").unwrap_err();
        assert!(err.contains("not a whole number"), "{err}");
    }

    #[test]
    fn a_node_has_at_most_two_children() {
        let err = checked("bst { root 50; 30 { 10; 20; 40; } }").unwrap_err();
        assert!(err.contains("at most two children"), "{err}");
    }

    #[test]
    fn the_order_holds_for_the_whole_subtree() {
        let err = checked("bst { root 50; 30 { 20; 55; } }").unwrap_err();
        assert!(err.contains("not smaller than 50"), "{err}");
        let err = checked("bst { root 50; 70 { 45; 80; } }").unwrap_err();
        assert!(err.contains("not greater than 50"), "{err}");
    }

    #[test]
    fn two_children_are_written_left_first() {
        let err = checked("bst { root 50; 70 { 60; 90; } 30; }").unwrap_err();
        assert!(err.contains("wrong way round"), "{err}");
    }

    #[test]
    fn a_duplicate_key_is_reported() {
        let err = checked("bst { root 50; 50; }").unwrap_err();
        assert!(err.contains("used twice"), "{err}");
    }

    #[test]
    fn a_root_key_is_required() {
        let err = checked("bst { A; }").unwrap_err();
        assert!(err.contains("root key"), "{err}");
    }

    #[test]
    fn a_named_block_still_needs_a_root_key() {
        // A name is not a key, so the block has to say its root itself.
        let err = checked("bst \"Search tree\" { 30; }").unwrap_err();
        assert!(err.contains("needs a root key"), "{err}");
        assert!(err.contains("\"Search tree\""), "{err}");
    }
}
