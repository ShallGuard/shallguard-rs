//! A walk through a syntax tree, in the style of `syn::visit`.

use crate::Node;

/// Visits the nodes of a syntax tree from the root to the leaves.
///
/// Look at [`crate::Kind`] to find the nodes of interest. Call
/// [`visit_children`] to continue below a node. A visitor that does not call
/// it skips that part of the tree.
pub trait Visit {
    /// Handles one node.
    fn visit_node(&mut self, node: Node) {
        visit_children(self, node);
    }
}

/// Visits each direct child of `node` in source order.
#[shallguard_macros::enforces("REQ-TS-002")]
pub fn visit_children<V: Visit + ?Sized>(visitor: &mut V, node: Node) {
    node.for_each_child(&mut |child| {
        visitor.visit_node(child);
        false
    });
}
