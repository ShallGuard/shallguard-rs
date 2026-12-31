use shallguard_ts::{Kind, Node, Position, Script, Visit, visit_children};

/// Collects the calls together with the function that contains them.
struct Calls {
    script: Script,
    owners: Vec<String>,
    found: Vec<(String, String, Position)>,
}

impl Visit for Calls {
    fn visit_node(&mut self, node: Node) {
        let owner = matches!(
            node.kind(),
            Kind::ClassDeclaration | Kind::MethodDeclaration | Kind::FunctionDeclaration
        );
        if owner && let Some(name) = node.name() {
            self.owners.push(name.text().to_owned());
        }
        if node.kind() == Kind::CallExpression
            && let Some(callee) = node.expression()
        {
            self.found.push((
                self.owners.join("."),
                callee.text().to_owned(),
                self.script.position(node),
            ));
        }
        visit_children(self, node);
        if owner {
            self.owners.pop();
        }
    }
}

fn calls(path: &str, code: &str) -> Vec<(String, String, Position)> {
    let script = Script::parse(path, code).expect("BUG: invalid fixture");
    let mut calls = Calls {
        script,
        owners: Vec::new(),
        found: Vec::new(),
    };
    calls.visit_node(script.root());
    calls.found
}

#[shallguard_macros::verifies("REQ-TS-001")]
#[test]
fn parses_typescript_and_javascript() {
    for (path, code) in [
        ("a.ts", "const a: number = 1;"),
        ("a.tsx", "const a: Node = <p>text</p>;"),
        ("a.js", "const a = 1;"),
        ("a.mjs", "export const a = 1;"),
        ("a.jsx", "const a = <p>text</p>;"),
    ] {
        assert!(Script::parse(path, code).is_ok(), "{path}");
    }
}

#[shallguard_macros::verifies("REQ-TS-001")]
#[test]
fn reports_the_place_of_a_syntax_error() {
    let error = Script::parse("web/a.ts", "let a = 1;\nlet = = 2;")
        .err()
        .expect("BUG: the code is valid");
    assert_eq!(error.path, "web/a.ts");
    assert_eq!(error.position.line, 2);
    assert!(error.to_string().starts_with("web/a.ts:2:"), "{error}");
}

#[shallguard_macros::verifies("REQ-TS-002")]
#[test]
fn walks_nested_items_with_positions_after_comments() {
    let code = "class Store {\n  save(): void {\n    // hash() in a comment\n    hash(\"write()\");\n  }\n}\nstart();";
    let at = |line, column| Position { line, column };
    let expected = [
        ("Store.save".to_owned(), "hash".to_owned(), at(4, 5)),
        (String::new(), "start".to_owned(), at(7, 1)),
    ];
    assert_eq!(calls("a.ts", code), expected);
    assert_eq!(calls("a.js", &code.replace(": void", "")), expected);
}

#[shallguard_macros::verifies("REQ-TS-003")]
#[test]
fn finds_comments_that_switch_off_type_errors() {
    let code = "// @ts-nocheck\nconst text = '// @ts-ignore';\n// @ts-ignore\nconst a = 1;\n// @ts-expect-error\nconst b = 1;";
    let script = Script::parse("a.ts", code).expect("BUG: invalid fixture");
    let lines: Vec<_> = script.suppressions().iter().map(|at| at.line).collect();
    assert_eq!(lines, [1, 3, 5]);
    let clean = Script::parse("a.ts", "// @ts-check\nconst a = 1;").expect("BUG: invalid fixture");
    assert!(clean.suppressions().is_empty());
}

#[shallguard_macros::verifies("REQ-TS-011")]
#[test]
fn gives_the_end_of_a_node() {
    let code = "function save(): void {\n  hash(\"é😀\");\n}  // after\nstart()";
    let script = Script::parse("a.ts", code).expect("BUG: invalid fixture");
    let mut ends = Vec::new();
    script.root().for_each_child(&mut |node| {
        ends.push(script.end_position(node));
        false
    });
    let at = |line, column| Position { line, column };
    assert_eq!(ends[..2], [at(3, 2), at(4, 8)]);
}

#[shallguard_macros::verifies("REQ-TS-012")]
#[test]
fn an_unchanged_file_keeps_one_tree() {
    let tree = |path, code| {
        let script = Script::parse(path, code).expect("BUG: invalid fixture");
        std::ptr::from_ref(script.root().get())
    };
    let first = tree("same.ts", "const a = 1;");
    assert_eq!(tree("same.ts", "const a = 1;"), first);
    let other_thread = std::thread::spawn(move || {
        let script = Script::parse("same.ts", "const a = 1;").expect("BUG: invalid fixture");
        std::ptr::from_ref(script.root().get()).addr()
    });
    assert_eq!(other_thread.join().expect("BUG: panic"), first.addr());
    assert_ne!(tree("same.ts", "const a = 2;"), first);
    assert_ne!(tree("other.ts", "const a = 1;"), first);
    for _ in 0..2 {
        assert!(Script::parse("same.ts", "const = 1;").is_err());
    }
}
