# shallguard-ts

This library reads TypeScript and JavaScript source code for
[ShallGuard](https://github.com/shallguard/shallguard-rs). It needs no
Node.js and no installed compiler. The parser and the type checker are the
Rust crates of [tsrs](https://github.com/oxc-project/tsrs).

The library has three parts:

- **Syntax walk.** `Script::parse` reads one file. The trait `Visit` goes
  through the syntax tree, in the same way as `syn::visit::Visit` does for
  Rust.
- **Anchors.** `Script::anchors` finds each comment
  `// shallguard:enforces REQ-X-001` and the code that it owns. It also finds
  each comment `// shallguard:verifies REQ-X-001` and its test. It also reports
  each invalid anchor.
- **Compiler.** With the feature `compile`, `compile::check` checks the types
  of a project, and `compile::emit` also writes the JavaScript files.

This example collects the names of all functions:

```rust
use shallguard_ts::{Kind, Node, Script, Visit, visit_children};

struct Functions(Vec<String>);

impl Visit for Functions {
    fn visit_node(&mut self, node: Node) {
        if node.kind() == Kind::FunctionDeclaration
            && let Some(name) = node.name()
        {
            self.0.push(name.text().to_owned());
        }
        visit_children(self, node);
    }
}

let script = Script::parse("web/app.ts", "function start(): void {}")?;
let mut functions = Functions(Vec::new());
functions.visit_node(script.root());
assert_eq!(functions.0, ["start"]);
# Ok::<(), shallguard_ts::SyntaxError>(())
```

## Limits

- The library finds a test from its syntax. It does not start the test.
- The library keeps each syntax tree in memory until the program ends. The same
  path and text use one tree, so a program can read unchanged files again. Each
  changed text adds a tree.
- The package needs Rust 1.100.
