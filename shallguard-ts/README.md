# shallguard-ts

This library reads TypeScript and JavaScript source code for
[ShallGuard](https://github.com/shallguard/shallguard-rs). It needs no
Node.js and no installed compiler. The parser and the type checker are the
Rust crates of [tsrs](https://github.com/oxc-project/tsrs).

The library has two parts:

- **Syntax walk.** `Script::parse` reads one file. The trait `Visit` goes
  through the syntax tree, in the same way as `syn::visit::Visit` does for
  Rust.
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

- The library does not find requirement anchors yet. The anchor syntax for
  these languages is an [open decision](https://github.com/shallguard/spec/discussions/2)
  of the specification.
- The compiler keeps each syntax tree in memory until the program ends. Use
  the library in a program that runs once, or parse each file only once.
- The package needs Rust 1.100. The other ShallGuard packages need Rust 1.89.
