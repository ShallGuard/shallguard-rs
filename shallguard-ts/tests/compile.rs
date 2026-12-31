#![cfg(feature = "compile")]

use std::fs;
use std::path::Path;

use shallguard_ts::compile::{check, emit};

const CONFIG: &str = r#"{
  "compilerOptions": { "target": "ES2023", "strict": true, "types": [] },
  "include": ["web/**/*.ts"]
}"#;

fn project(code: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("BUG: no temporary directory");
    fs::create_dir(dir.path().join("web")).expect("BUG: cannot create the fixture");
    fs::write(dir.path().join("tsconfig.json"), CONFIG).expect("BUG: cannot write the fixture");
    fs::write(dir.path().join("web/a.ts"), code).expect("BUG: cannot write the fixture");
    dir
}

fn run(dir: &Path) -> (bool, bool) {
    let config = dir.join("tsconfig.json");
    let checked = check(&config).is_ok();
    assert!(!dir.join("web/a.js").exists(), "the check wrote a file");
    (checked, emit(&config, dir, &dir.join("out")).is_ok())
}

#[shallguard_macros::verifies("REQ-TS-004")]
#[test]
fn writes_javascript_for_correct_types() {
    let dir = project("const a: number = 1;");
    assert_eq!(run(dir.path()), (true, true));
    let script = fs::read_to_string(dir.path().join("out/web/a.js")).expect("BUG: no output");
    assert!(script.contains("const a = 1;"), "{script}");
}

#[shallguard_macros::verifies("REQ-TS-004")]
#[test]
fn rejects_incorrect_types_and_writes_nothing() {
    let dir = project("const a: number = 'text';");
    assert_eq!(run(dir.path()), (false, false));
    assert!(!dir.path().join("out").exists());
}
