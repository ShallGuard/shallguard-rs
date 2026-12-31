//! Requirement anchors in comments.

use std::ops::Range;

use tsrs_ast::Kind;
use tsrs_scanner::skip_trivia;

use crate::{Node, Position, Script, Visit, visit_children};

const MARK: &str = "shallguard:";

/// A comment that marks where a script enforces requirements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    /// The first line is 1.
    pub line: usize,
    /// The requirement IDs in the order of the comment.
    pub ids: Vec<String>,
    /// The start of the code that the anchor owns.
    pub start: Position,
    /// The place immediately after that code.
    pub end: Position,
}

/// A comment that starts as an anchor and is not a valid one.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct InvalidAnchor {
    pub line: usize,
    pub message: String,
}

impl Script {
    /// Reads each comment that starts with `shallguard:`, in source order.
    #[shallguard_macros::enforces("REQ-TS-005", "REQ-TS-006")]
    pub fn anchors(&self) -> Vec<Result<Anchor, InvalidAnchor>> {
        let text = self.text();
        if !text.contains(MARK) {
            return Vec::new();
        }
        let mut syntax = Syntax {
            text,
            parents: Vec::new(),
            literals: Vec::new(),
            owners: Vec::new(),
        };
        syntax.visit_node(self.root());
        syntax.literals.sort_by_key(|range| range.start);
        comments(text, &syntax.literals)
            .into_iter()
            .filter_map(|comment| self.anchor(comment, &syntax.owners))
            .collect()
    }

    fn anchor(
        &self,
        comment: Range<usize>,
        owners: &[Owner],
    ) -> Option<Result<Anchor, InvalidAnchor>> {
        let text = self.text();
        let code = &text[comment.clone()];
        let line_comment = code.strip_prefix("//").map(str::trim);
        let marked = match line_comment {
            Some(body) => body.starts_with(MARK),
            None => code[2..].lines().any(|line| {
                let line = line.trim_start_matches(|c: char| c.is_whitespace() || c == '*');
                line.starts_with(MARK)
            }),
        };
        if !marked {
            return None;
        }
        let line = self.position_at(offset(comment.start)).line;
        let invalid = |message: &str| {
            Some(Err(InvalidAnchor {
                line,
                message: message.to_owned(),
            }))
        };
        let Some(body) = line_comment else {
            return invalid("write an anchor as a line comment: // shallguard:enforces REQ-X-001");
        };
        let ids = match ids(&body[MARK.len()..]) {
            Ok(ids) => ids,
            Err(message) => return invalid(&message),
        };
        let line_start = text[..comment.start].rfind('\n').map_or(0, |at| at + 1);
        if !text[line_start..comment.start].trim().is_empty() {
            return invalid("put the anchor alone on the line above the code");
        }
        let next = skip_trivia(text, offset(comment.end)) as usize;
        let Some(owner) = owner(owners, comment.start, next) else {
            return invalid("the anchor has no code: put it above a declaration or in a block");
        };
        Some(Ok(Anchor {
            line,
            ids,
            start: self.position_at(offset(owner.start)),
            end: self.position_at(offset(owner.end)),
        }))
    }
}

fn offset(at: usize) -> u32 {
    u32::try_from(at).expect("BUG: the parser accepted a file above 4 GiB")
}

/// Parses the text after `shallguard:`.
fn ids(text: &str) -> Result<Vec<String>, String> {
    let list = match text.split_once(char::is_whitespace) {
        Some(("enforces", list)) => list,
        Some(("verifies", _)) => {
            return Err("a script cannot verify a requirement: \
                        anchor the Rust test that runs it"
                .to_owned());
        }
        _ => return Err("expected shallguard:enforces and a requirement ID".to_owned()),
    };
    let mut ids = Vec::new();
    for id in list.split(',').map(str::trim) {
        if !is_requirement_id(id) {
            return Err(format!(
                "malformed requirement ID {id:?} (expected REQ-<AREA>-<NNN>)"
            ));
        }
        if ids.iter().any(|known| known == id) {
            return Err(format!("duplicate requirement ID {id:?}"));
        }
        ids.push(id.to_owned());
    }
    Ok(ids)
}

/// Applies the same rule as the Rust anchor macros.
fn is_requirement_id(id: &str) -> bool {
    id.strip_prefix("REQ-")
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(area, number)| {
            area.len() >= 2
                && area.bytes().all(|b| b.is_ascii_uppercase())
                && number.len() == 3
                && number.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Finds every comment. Outside of `literals`, `//` and `/*` always start one.
fn comments(text: &str, literals: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut literals = literals.iter().peekable();
    let mut at = if text.starts_with("#!") {
        text.find('\n').unwrap_or(text.len())
    } else {
        0
    };
    while at < text.len() {
        while literals.next_if(|literal| literal.end <= at).is_some() {}
        if let Some(literal) = literals.peek()
            && literal.contains(&at)
        {
            at = literal.end;
            continue;
        }
        let rest = &text.as_bytes()[at..];
        let length = if rest.starts_with(b"//") {
            text[at..].find(['\n', '\r']).unwrap_or(rest.len())
        } else if rest.starts_with(b"/*") {
            text[at + 2..].find("*/").map_or(rest.len(), |end| end + 4)
        } else {
            at += 1;
            continue;
        };
        found.push(at..at + length);
        at += length;
    }
    found
}

/// Selects the code that a comment owns. `next` is the code after the comment.
fn owner(owners: &[Owner], comment: usize, next: usize) -> Option<&Range<usize>> {
    let declaration = owners
        .iter()
        .filter(|owner| owner.role == Role::Declaration && owner.range.start == next)
        .max_by_key(|owner| owner.range.end);
    let around = owners
        .iter()
        .filter(|owner| owner.role != Role::Statement && owner.range.contains(&comment))
        .min_by_key(|owner| owner.range.len());
    let statement = owners
        .iter()
        .find(|owner| owner.role == Role::Statement && owner.range.start == next);
    match (declaration, around) {
        (Some(declaration), _) => Some(&declaration.range),
        (None, Some(around)) => (around.role == Role::Block).then_some(&around.range),
        (None, None) => statement.map(|statement| &statement.range),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Owns an anchor above it.
    Declaration,
    /// Owns an anchor in it that no declaration owns.
    Block,
    /// Any statement at the top level of the file.
    Statement,
}

struct Owner {
    role: Role,
    range: Range<usize>,
}

struct Syntax {
    text: &'static str,
    parents: Vec<Kind>,
    /// Tokens that can contain `//` or `/*` as text.
    literals: Vec<Range<usize>>,
    owners: Vec<Owner>,
}

impl Visit for Syntax {
    fn visit_node(&mut self, node: Node) {
        if let (Some(full_start), Some(end)) =
            (node.pos().source_offset(), node.end().source_offset())
        {
            self.record(node.kind(), full_start, end as usize);
        }
        self.parents.push(node.kind());
        visit_children(self, node);
        self.parents.pop();
    }
}

impl Syntax {
    fn record(&mut self, kind: Kind, full_start: u32, end: usize) {
        // The start of JSX text is text, even if it looks like a comment.
        if matches!(kind, Kind::JsxText | Kind::JsxTextAllWhiteSpaces) {
            self.literals.push(full_start as usize..end);
            return;
        }
        let range = skip_trivia(self.text, full_start) as usize..end;
        if matches!(
            kind,
            Kind::StringLiteral
                | Kind::NoSubstitutionTemplateLiteral
                | Kind::TemplateHead
                | Kind::TemplateMiddle
                | Kind::TemplateTail
                | Kind::RegularExpressionLiteral
        ) {
            self.literals.push(range);
            return;
        }
        let top_level = matches!(
            self.parents.last(),
            Some(Kind::SourceFile | Kind::ModuleBlock)
        );
        let role = match kind {
            Kind::FunctionDeclaration
            | Kind::ClassDeclaration
            | Kind::InterfaceDeclaration
            | Kind::TypeAliasDeclaration
            | Kind::EnumDeclaration
            | Kind::EnumMember
            | Kind::ModuleDeclaration
            | Kind::MethodDeclaration
            | Kind::MethodSignature
            | Kind::PropertyDeclaration
            | Kind::PropertySignature
            | Kind::PropertyAssignment
            | Kind::Constructor
            | Kind::GetAccessor
            | Kind::SetAccessor
            | Kind::ExportAssignment => Role::Declaration,
            // In a function, an anchor above a variable belongs to the block.
            Kind::VariableStatement if top_level => Role::Declaration,
            Kind::Block | Kind::CaseClause | Kind::DefaultClause => Role::Block,
            // The end of the file is also a node.
            _ if top_level && !range.is_empty() => Role::Statement,
            _ => return,
        };
        self.owners.push(Owner { role, range });
    }
}
