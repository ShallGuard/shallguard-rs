use shallguard_ts::{Claim, Script, Test};

/// Gives the IDs and the first and last line that each valid anchor owns.
fn anchors(path: &str, code: &str) -> Vec<(String, usize, usize)> {
    let script = Script::parse(path, code).unwrap_or_else(|error| panic!("BUG: {error}"));
    script
        .anchors()
        .into_iter()
        .map(|anchor| anchor.unwrap_or_else(|error| panic!("line {}: {error}", error.line)))
        .map(|anchor| (anchor.ids.join(" "), anchor.start.line, anchor.end.line))
        .collect()
}

fn rejects(code: &str, line: usize, reason: &str) {
    let script = Script::parse("a.ts", code).unwrap_or_else(|error| panic!("BUG: {error}"));
    let found = script.anchors();
    let [Err(error)] = found.as_slice() else {
        panic!("{code} gave {found:?}");
    };
    assert_eq!(error.line, line, "{code}");
    assert!(error.message.contains(reason), "{code} gave {error}");
}

fn owns(ids: &str, start: usize, end: usize) -> (String, usize, usize) {
    (ids.to_owned(), start, end)
}

#[shallguard_macros::verifies("REQ-TS-005")]
#[test]
fn an_anchor_owns_the_declaration_below_it() {
    let code = "\
// shallguard:enforces REQ-UI-001, REQ-UI-002
// The reason for the anchor.
export function show(): void {
}
/** Text for the reader. */
// shallguard:enforces REQ-UI-003
const pick = (): number => {
  return 1;
};
class Panel {
  // shallguard:enforces REQ-UI-004
  render(): void {
  }
}
// shallguard:enforces REQ-UI-005
start();
";
    assert_eq!(
        anchors("a.ts", code),
        [
            owns("REQ-UI-001 REQ-UI-002", 3, 4),
            owns("REQ-UI-003", 7, 9),
            owns("REQ-UI-004", 12, 13),
            owns("REQ-UI-005", 16, 16),
        ]
    );
}

#[shallguard_macros::verifies("REQ-TS-005")]
#[test]
fn an_anchor_in_a_block_owns_the_smallest_block() {
    let code = "\
function show(kind: number): string {
  if (kind > 1) {
    // shallguard:enforces REQ-UI-001
    const text = 'č';
    return text;
  }
  if (kind > 0) {
    // shallguard:enforces REQ-UI-002
  }
  switch (kind) {
    case 0:
      // shallguard:enforces REQ-UI-003
      return '';
  }
  return `${(() => {
    // shallguard:enforces REQ-UI-004
    return 1;
  })()}`;
  // shallguard:enforces REQ-UI-005
}
";
    assert_eq!(
        anchors("a.ts", code),
        [
            owns("REQ-UI-001", 2, 6),
            owns("REQ-UI-002", 7, 9),
            owns("REQ-UI-003", 11, 13),
            owns("REQ-UI-004", 15, 18),
            owns("REQ-UI-005", 1, 20),
        ]
    );
}

#[shallguard_macros::verifies("REQ-TS-005")]
#[test]
fn text_that_looks_like_an_anchor_is_not_one() {
    let code = "\
const a = '// shallguard:enforces REQ-NO-001';
const b = `
// shallguard:enforces REQ-NO-002
${a}
// shallguard:enforces REQ-NO-003
`;
const c = /[/]/ + '/*';
const d = /\\/\\/ shallguard:enforces REQ-NO-004/;
// The mark shallguard:enforces REQ-NO-005 is part of a sentence.
const e = 4 / 2; /* text */
// shallguard:enforces REQ-UI-001
const f = 1;
";
    assert_eq!(anchors("a.ts", code), [owns("REQ-UI-001", 12, 12)]);
    let code = "\
const page = <p>
// shallguard:enforces REQ-NO-001
<a href=\"//x\">text</a></p>;
// shallguard:enforces REQ-UI-001
const f = 1;
";
    assert_eq!(anchors("a.tsx", code), [owns("REQ-UI-001", 5, 5)]);
}

#[shallguard_macros::verifies("REQ-TS-006")]
#[test]
fn invalid_anchors_give_the_line_and_the_reason() {
    let at = "\nfunction show(): void {}";
    for (mark, reason) in [
        (
            "// shallguard:enforce REQ-UI-001",
            "expected shallguard:enforces",
        ),
        ("// shallguard:enforces", "expected shallguard:enforces"),
        (
            "// shallguard:enforces REQ-UI-1",
            "malformed requirement ID",
        ),
        (
            "// shallguard:enforces REQ-UI-001 text",
            "malformed requirement ID",
        ),
        (
            "// shallguard:enforces REQ-UI-001,",
            "malformed requirement ID",
        ),
        (
            "// shallguard:enforces REQ-UI-001, REQ-UI-001",
            "duplicate requirement ID",
        ),
        ("/* shallguard:enforces REQ-UI-001 */", "line comment"),
        (
            "/**\n * shallguard:enforces REQ-UI-001\n */",
            "line comment",
        ),
    ] {
        rejects(&format!("{mark}{at}"), 1, reason);
    }
    rejects(
        "const a = 1; // shallguard:enforces REQ-UI-001\nstart();",
        1,
        "line above",
    );
    rejects(
        "f(1, // shallguard:enforces REQ-UI-001\n  2);",
        1,
        "line above",
    );
    rejects(
        "start();\n// shallguard:enforces REQ-UI-001\n",
        2,
        "no code",
    );
    rejects(
        "class A {\n  a = 1;\n  // shallguard:enforces REQ-UI-001\n}",
        3,
        "no code",
    );
}

/// Gives the test that the only anchor in `code` marks.
fn verified(code: &str) -> Test {
    let script = Script::parse("a.ts", code).unwrap_or_else(|error| panic!("BUG: {error}"));
    match script.anchors().pop() {
        Some(Ok(anchor)) => match anchor.claim {
            Claim::Verifies(test) => test,
            Claim::Enforces => panic!("{code} is not a test"),
        },
        other => panic!("{code} gave {other:?}"),
    }
}

const VERIFIES: &str = "// shallguard:verifies REQ-UI-001\n";

#[shallguard_macros::verifies("REQ-TS-009")]
#[test]
fn a_test_call_verifies_requirements() {
    for call in [
        "test('keeps the filter', () => {});",
        "it(\"keeps the filter\", async () => {});",
        "test(`keeps  the filter`, { skip: false }, run);",
        "await test('keeps the filter', () => {});",
        "test.only('keeps the filter', () => {});",
        "test.each([1, 2])('keeps the filter', (n) => {});",
        "test.each`a\n${1}`('keeps the filter', () => {});",
        "test.skipIf(windows)('keeps the filter', () => {});",
        "Deno.test('keeps the filter', () => {});",
    ] {
        let named = Test::Named("keeps the filter".to_owned());
        assert_eq!(verified(&format!("{VERIFIES}{call}")), named, "{call}");
        let group = format!("describe('view', () => {{\n{VERIFIES}{call}\n}});");
        if !call.starts_with("await") {
            assert_eq!(verified(&group), named, "{group}");
        }
    }
    assert_eq!(
        verified(&format!("{VERIFIES}function testView(): void {{}}")),
        Test::Function("testView".to_owned())
    );
}

#[shallguard_macros::verifies("REQ-TS-009")]
#[test]
fn a_test_that_does_not_run_is_not_evidence() {
    for (code, reason) in [
        ("test.skip('a', () => {});", "skipped test"),
        ("it.todo('a');", "skipped test"),
        ("xit('a', () => {});", "skipped test"),
        ("test.skip.each([1])('a', () => {});", "skipped test"),
        ("test('a', { skip: true }, () => {});", "skipped test"),
        ("test('a', { skip: 'later' }, () => {});", "skipped test"),
        ("test('a');", "without a function"),
        ("test('a', { timeout: 5 });", "without a function"),
        ("test(`a ${b}`, () => {});", "plain string"),
        ("test(name, () => {});", "plain string"),
        ("test('', () => {});", "plain string"),
        ("describe('a', () => {});", "not a group"),
        ("start('a', () => {});", "above a test call"),
        ("const a = () => {};", "above a test call"),
    ] {
        rejects(&format!("{VERIFIES}{code}"), 1, reason);
    }
    let test = format!("{VERIFIES}test('a', () => {{}});");
    for group in [
        "describe.skip('b', () => {",
        "xdescribe('b', () => {",
        "test.describe.fixme('b', () => {",
        "describe('b', { skip: true }, () => {",
        "describe.skip('b', () => { describe('c', () => {",
    ] {
        let close = "});".repeat(group.matches('{').count() - group.matches('}').count());
        rejects(&format!("{group}\n{test}\n{close}"), 2, "skipped group");
    }
    // The end of a skipped group ends its effect.
    let after = format!("describe.skip('b', () => {{}});\n{test}");
    assert_eq!(verified(&after), Test::Named("a".to_owned()));
}
