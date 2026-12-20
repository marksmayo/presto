//! Which element sits inside which, on a tree that carries only each element's parent.

use presto::screen::{Element, ScreenTree};

fn el(parent: Option<usize>) -> Element {
    Element { parent, ..Default::default() }
}

#[test]
#[allow(clippy::field_reassign_with_default)] // `ends` is private: the tree has to start from the default
fn an_ancestor_is_found_by_walking_up_the_parents() {
    // 0 is the root; 1 and 3 are its children; 2 sits inside 1.
    let mut tree = ScreenTree::default();
    tree.elements = vec![el(None), el(Some(0)), el(Some(1)), el(Some(0))].into();
    assert!(tree.is_ancestor(1, 2));
    assert!(tree.is_ancestor(0, 2), "a grandparent counts");
    assert!(!tree.is_ancestor(2, 1), "a child is not its parent's ancestor");
    assert!(!tree.is_ancestor(3, 2), "a sibling's branch is another branch");
    assert!(!tree.is_ancestor(0, 0));
}
