//! Recognition of tests that a runner or a Rust test starts.

use tsrs_ast::Kind;

use crate::Node;

/// The test that a verification anchor marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Test {
    /// A call such as `test("name", () => {})`. A JavaScript test runner
    /// starts it.
    Named(String),
    /// A function at the top level of the file. Only its caller starts it.
    Function(String),
}

impl Test {
    /// The title of the call or the name of the function.
    pub fn name(&self) -> &str {
        match self {
            Self::Named(name) | Self::Function(name) => name,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallKind {
    Test,
    /// A group of tests, for example `describe`.
    Suite,
}

pub(crate) struct RunnerCall {
    pub kind: CallKind,
    /// The runner does not start it, for example `test.skip`.
    pub disabled: bool,
}

/// Recognizes the calls of the common test runners.
pub(crate) fn runner_call(call: Node) -> Option<RunnerCall> {
    if call.kind() != Kind::CallExpression {
        return None;
    }
    let names = callee(call.expression()?)?;
    let names = match names.as_slice() {
        ["Deno", rest @ ..] => rest,
        names => names,
    };
    let (root, modifiers) = names.split_first()?;
    let (mut kind, mut disabled) = match *root {
        "test" | "it" | "specify" => (CallKind::Test, false),
        "xtest" | "xit" | "xspecify" => (CallKind::Test, true),
        "describe" | "suite" | "context" => (CallKind::Suite, false),
        "xdescribe" | "xcontext" => (CallKind::Suite, true),
        _ => return None,
    };
    for modifier in modifiers {
        match *modifier {
            "describe" => kind = CallKind::Suite,
            "skip" | "todo" | "fixme" => disabled = true,
            "each" | "for" | "only" | "concurrent" | "sequential" | "serial" | "parallel"
            | "fails" | "failing" | "skipIf" | "runIf" => {}
            _ => return None,
        }
    }
    let options = call
        .arguments()
        .iter()
        .filter(|argument| argument.kind() == Kind::ObjectLiteralExpression);
    disabled |= options
        .flat_map(|options| options.properties())
        .any(|&option| skips(option));
    Some(RunnerCall { kind, disabled })
}

/// Reads the test in a statement such as `test("name", () => {});`.
pub(crate) fn test_call(statement: Node) -> Option<Result<Test, &'static str>> {
    if statement.kind() != Kind::ExpressionStatement {
        return None;
    }
    let mut call = statement.expression()?;
    while matches!(call.kind(), Kind::AwaitExpression | Kind::VoidExpression) {
        call = call.expression()?;
    }
    let found = runner_call(call)?;
    if found.kind == CallKind::Suite {
        return Some(Err("anchor each test, not a group of tests"));
    }
    if found.disabled {
        return Some(Err("a skipped test is not evidence"));
    }
    let Some((title, rest)) = call.arguments().split_first() else {
        return Some(Err(NO_TITLE));
    };
    if !matches!(
        title.kind(),
        Kind::StringLiteral | Kind::NoSubstitutionTemplateLiteral
    ) {
        return Some(Err(NO_TITLE));
    }
    let title = title
        .text()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if title.is_empty() || title.contains('`') {
        return Some(Err(NO_TITLE));
    }
    let has_body = rest.iter().any(|argument| {
        !matches!(
            argument.kind(),
            Kind::ObjectLiteralExpression | Kind::NumericLiteral
        )
    });
    if !has_body {
        return Some(Err("a test without a function is not evidence"));
    }
    Some(Ok(Test::Named(title)))
}

const NO_TITLE: &str = "the title of the test must be a plain string without backticks";

/// Whether an option such as `skip: true` disables the test.
fn skips(option: Node) -> bool {
    let named = option.name().is_some_and(|name| {
        matches!(name.kind(), Kind::Identifier | Kind::StringLiteral)
            && matches!(name.text(), "skip" | "todo" | "ignore")
    });
    let off = option.kind() == Kind::PropertyAssignment
        && option
            .initializer()
            .is_some_and(|value| value.kind() == Kind::FalseKeyword);
    named && !off
}

/// Gives the names of a callee: `test.skip.each([1])` gives `test`, `skip`,
/// and `each`.
fn callee(mut node: Node) -> Option<Vec<&'static str>> {
    let mut names = Vec::new();
    loop {
        match node.kind() {
            Kind::Identifier => {
                names.push(node.text());
                names.reverse();
                return Some(names);
            }
            Kind::PropertyAccessExpression => {
                let name = node.name()?;
                if name.kind() != Kind::Identifier {
                    return None;
                }
                names.push(name.text());
                node = node.expression()?;
            }
            Kind::CallExpression => node = node.expression()?,
            Kind::TaggedTemplateExpression => node = node.as_tagged_template_expression().tag,
            _ => return None,
        }
    }
}
