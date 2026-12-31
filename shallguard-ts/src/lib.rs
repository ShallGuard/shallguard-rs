#![doc = include_str!("../README.md")]

mod anchor;
#[cfg(feature = "compile")]
pub mod compile;
mod script;
mod test_site;
mod visit;

pub use anchor::{Anchor, Claim, InvalidAnchor};
pub use script::{Position, Script, SyntaxError};
pub use test_site::Test;
pub use tsrs_ast::{Kind, is_assignment_operator, is_expression_node};
pub use visit::{Visit, visit_children};

/// One node of a syntax tree. A copy refers to the same node.
pub type Node = tsrs_core::P<tsrs_ast::Node>;
