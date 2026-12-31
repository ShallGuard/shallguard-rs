//! One parsed TypeScript or JavaScript file.

use tsrs_ast::{SourceFile, SourceFileParseOptions};
use tsrs_core::{P, ScriptKind};
use tsrs_scanner::{get_ecma_line_and_utf16_character_of_position, skip_trivia};

use crate::Node;

/// A place in a source file. The first line and the first column are 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: usize,
    /// Counted in UTF-16 units, as TypeScript editors do.
    pub column: usize,
}

/// The first syntax error of a file.
#[derive(Debug, thiserror::Error)]
#[error("{path}:{}:{}: {message}", position.line, position.column)]
pub struct SyntaxError {
    pub path: String,
    pub position: Position,
    pub message: String,
}

/// A file without syntax errors.
#[derive(Clone, Copy)]
pub struct Script(P<SourceFile>);

impl Script {
    /// Parses `code`. The extension of `path` selects the language.
    #[shallguard_macros::enforces("REQ-TS-001")]
    pub fn parse(path: &str, code: &str) -> Result<Self, SyntaxError> {
        let kind = match path.rsplit_once('.').map(|(_, extension)| extension) {
            Some("js" | "mjs" | "cjs") => ScriptKind::JS,
            Some("jsx") => ScriptKind::JSX,
            Some("tsx") => ScriptKind::TSX,
            _ => ScriptKind::TS,
        };
        // The parser needs an absolute name. It does not read the file.
        let name = format!("/{path}");
        let options = SourceFileParseOptions {
            path: name.as_str().into(),
            file_name: name,
            external_module_indicator_options: Default::default(),
        };
        let script = Self(tsrs_parser::parse_source_file(options, code, kind));
        match script.0.diagnostics().first() {
            Some(error) => Err(SyntaxError {
                path: path.to_owned(),
                position: script.position_at(error.pos().unwrap_or(0)),
                message: error.localize(),
            }),
            None => Ok(script),
        }
    }

    /// The node that contains all statements.
    pub fn root(&self) -> Node {
        self.0.as_node()
    }

    /// The start of the code of `node`, after its comments.
    #[shallguard_macros::enforces("REQ-TS-002")]
    pub fn position(&self, node: Node) -> Position {
        let start = node.pos().source_offset().unwrap_or(0);
        self.position_at(skip_trivia(self.0.text(), start))
    }

    /// The comments that switch off type errors: `@ts-ignore`,
    /// `@ts-expect-error` and `@ts-nocheck`.
    #[shallguard_macros::enforces("REQ-TS-003")]
    pub fn suppressions(&self) -> Vec<Position> {
        let lines = self.0.comment_directives.get().iter();
        let lines = lines.map(|directive| directive.loc.pos().source_offset().unwrap_or(0));
        let file = self.0.check_js_directive();
        let file = file.filter(|directive| !directive.enabled);
        let file = file.map(|directive| directive.range.pos());
        let mut positions: Vec<_> = lines.chain(file).map(|at| self.position_at(at)).collect();
        positions.sort();
        positions
    }

    pub(crate) fn text(&self) -> &'static str {
        self.0.get().text()
    }

    pub(crate) fn position_at(&self, offset: u32) -> Position {
        let (line, column) = get_ecma_line_and_utf16_character_of_position(&*self.0, offset);
        let column = usize::try_from(i64::from(column)).expect("BUG: negative column");
        Position {
            line: line + 1,
            column: column + 1,
        }
    }
}
