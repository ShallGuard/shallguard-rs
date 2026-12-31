//! Scanning of TypeScript and JavaScript sources for requirement anchors.
//!
//! These languages have no attributes, so an anchor is a line comment. No
//! compiler checks it. The check therefore treats an invalid one as an error.

use std::path::Path;

use shallguard_ts::Script;

use super::{Anchors, EnforcementAnchor, EnforcementScopeKind, InvalidAnchor, SourceRange};

/// Adds the anchors of one script to `anchors`.
#[shallguard::enforces("REQ-TS-006", "REQ-TS-007")]
pub(super) fn scan_script(file: &Path, text: &str, anchors: &mut Anchors) {
    // Bundled libraries can be large. Do not parse a file without anchors.
    if !text.contains("shallguard:") {
        return;
    }
    let mut invalid = |line, message| {
        anchors.invalid.push(InvalidAnchor {
            file: file.to_path_buf(),
            line,
            message,
        });
    };
    let script = match Script::parse(&file.to_string_lossy(), text) {
        Ok(script) => script,
        Err(error) => return invalid(error.position.line, error.message),
    };
    for anchor in script.anchors() {
        match anchor {
            Ok(anchor) => anchors.enforcement.push(EnforcementAnchor {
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
            Err(error) => invalid(error.line, error.message),
        }
    }
}
