//! Scanning of TypeScript and JavaScript sources for requirement anchors.
//!
//! These languages have no attributes, so an anchor is a line comment. No
//! compiler checks it. The check therefore treats an invalid one as an error.

use std::collections::BTreeSet;
use std::path::Path;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens as _;
use shallguard_ts::{Anchor, Claim, Script, Test};
use syn::visit::Visit;

use super::{
    Anchors, EnforcementAnchor, EnforcementScopeKind, InvalidAnchor, SourceRange,
    VerificationAnchor, is_test_attribute,
};

/// The parts of a scan that need all files.
#[derive(Default)]
pub(super) struct ScriptTests {
    /// Each string in an enabled Rust test. A Rust test that starts a script
    /// function names it in a string.
    named_in_rust: BTreeSet<String>,
    functions: Vec<VerificationAnchor>,
}

impl ScriptTests {
    pub(super) fn add_rust(&mut self, file: &syn::File) {
        self.visit_file(file);
    }

    fn add_strings(&mut self, tokens: TokenStream) {
        for token in tokens {
            match token {
                TokenTree::Group(group) => self.add_strings(group.stream()),
                TokenTree::Literal(literal) => {
                    if let Ok(text) = syn::parse_str::<syn::LitStr>(&literal.to_string()) {
                        self.named_in_rust.insert(text.value());
                    }
                }
                _ => {}
            }
        }
    }

    /// Adds the anchors on functions that a Rust test starts.
    #[shallguard::enforces("REQ-TS-010")]
    pub(super) fn finish(self, anchors: &mut Anchors) {
        for anchor in self.functions {
            if self.named_in_rust.contains(&anchor.test_fn) {
                anchors.verification.push(anchor);
            } else {
                anchors.invalid.push(InvalidAnchor {
                    message: format!(
                        "no enabled Rust test names the function in a string: {:?}",
                        anchor.test_fn
                    ),
                    file: anchor.file,
                    line: anchor.line,
                });
            }
        }
    }
}

impl<'ast> Visit<'ast> for ScriptTests {
    fn visit_item_fn(&mut self, function: &'ast syn::ItemFn) {
        let has = |matches: &dyn Fn(&syn::Path) -> bool| {
            function.attrs.iter().any(|attr| matches(attr.path()))
        };
        if has(&is_test_attribute) && !has(&|path| path.is_ident("ignore")) {
            self.add_strings(function.block.to_token_stream());
        }
    }
}

/// Adds the anchors of one script to `anchors` or `tests`.
#[shallguard::enforces("REQ-TS-006", "REQ-TS-007", "REQ-TS-009")]
pub(super) fn scan_script(file: &Path, text: &str, anchors: &mut Anchors, tests: &mut ScriptTests) {
    // Bundled libraries can be large. Do not parse a file without anchors.
    if !text.contains("shallguard:") {
        return;
    }
    let invalid = |line, message| InvalidAnchor {
        file: file.to_path_buf(),
        line,
        message,
    };
    let script = match Script::parse(&file.to_string_lossy(), text) {
        Ok(script) => script,
        Err(error) => {
            anchors
                .invalid
                .push(invalid(error.position.line, error.message));
            return;
        }
    };
    for anchor in script.anchors() {
        match anchor {
            Ok(anchor) => add(file, anchor, anchors, tests),
            Err(error) => anchors.invalid.push(invalid(error.line, error.message)),
        }
    }
}

fn add(file: &Path, anchor: Anchor, anchors: &mut Anchors, tests: &mut ScriptTests) {
    let verification = |test: &Test, ids| VerificationAnchor {
        file: file.to_path_buf(),
        line: anchor.line,
        test_fn: test.name().to_owned(),
        inline_modules: Vec::new(),
        ids,
    };
    match &anchor.claim {
        Claim::Enforces => anchors.enforcement.push(EnforcementAnchor {
            file: file.to_path_buf(),
            line: anchor.line,
            ids: anchor.ids,
            scope_kind: EnforcementScopeKind::Unmapped,
            scope: Some(SourceRange {
                start_line: anchor.start.line,
                start_column: anchor.start.column,
                end_line: anchor.end.line,
                end_column: anchor.end.column,
            }),
        }),
        Claim::Verifies(test @ Test::Named(_)) => {
            anchors.verification.push(verification(test, anchor.ids));
        }
        Claim::Verifies(test @ Test::Function(_)) => {
            tests.functions.push(verification(test, anchor.ids));
        }
    }
}
