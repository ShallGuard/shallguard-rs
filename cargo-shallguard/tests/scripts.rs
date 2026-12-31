//! The check of requirements that TypeScript code enforces.

use std::fs;
use std::path::Path;
use std::process::Command;

const SCRIPT: &str = "// shallguard:enforces REQ-UI-001\nfunction show(): void {}\n";

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().expect("BUG: no parent")).expect("create fixture directory");
    fs::write(path, text).expect("write fixture");
}

fn fixture(enforced: &str, scan_roots: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("create fixture");
    let root = dir.path();
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    write(root, "src/lib.rs", "");
    write(
        root,
        "tests/ui.rs",
        "#[shallguard::verifies(\"REQ-UI-001\")]\n#[test]\nfn shows() { assert!(true); }\n",
    );
    write(root, "web/app.ts", SCRIPT);
    write(root, ".shallguard/baseline.toml", "schema = 1\ngap = []\n");
    write(
        root,
        "docs/requirements.md",
        &format!(
            "- **REQ-UI-001** — The page SHALL show the map. *Enforced:* {enforced} ·\n  \
             *Verified:* [test] `tests/ui.rs` (`shows`)\n"
        ),
    );
    write(
        root,
        "shallguard.toml",
        &format!(
            "schema = 1\nminimum_requirements = 1\nbaseline = \".shallguard/baseline.toml\"\n\
             verify_outlier_threshold = 6\n[[documents]]\npath = \"docs/requirements.md\"\n\
             source_root = \".\"\n{scan_roots}\n[areas.UI]\nlabel = \"Interface\"\n\
             hard_enforcement = true\nhard_verification = true\n\
             [artifacts]\nroot = \"target/shallguard\"\n"
        ),
    );
    dir
}

fn check(root: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_cargo-shallguard"))
        .args(["shallguard", "check"])
        .current_dir(root)
        .output()
        .expect("run the check");
    let text = [output.stdout, output.stderr].concat();
    (
        output.status.success(),
        String::from_utf8_lossy(&text).into_owned(),
    )
}

fn fails(root: &Path, reason: &str) {
    let (passed, output) = check(root);
    assert!(!passed, "the check passed without {reason:?}: {output}");
    assert!(output.contains(reason), "{output}");
}

const WEB: &str = "scan_roots = [\"web\"]";

#[shallguard::verifies("REQ-TS-007")]
#[test]
fn a_script_enforces_a_requirement() {
    let dir = fixture("`web/app.ts` (`show`)", WEB);
    let root = dir.path();
    let (passed, output) = check(root);
    assert!(passed, "{output}");
    assert!(output.contains("1/1"), "{output}");

    write(root, "web/app.ts", "function show(): void {}\n");
    fails(root, "no enforcement anchor");
    write(root, "web/app.ts", &SCRIPT.replace("001", "002"));
    fails(root, "unknown requirement ID REQ-UI-002");
    fs::remove_file(root.join("web/app.ts")).expect("remove the script");
    fails(root, "cited path does not exist: web/app.ts");
}

#[shallguard::verifies("REQ-TS-006")]
#[test]
fn an_invalid_script_anchor_fails_the_check() {
    let dir = fixture("`web/app.ts` (`show`)", WEB);
    let root = dir.path();
    write(
        root,
        "web/other.ts",
        "// shallguard:enforce REQ-UI-001\nstart();\n",
    );
    fails(
        root,
        "web/other.ts:\n        1  expected shallguard:enforces",
    );
    write(
        root,
        "web/other.ts",
        "// shallguard:enforces REQ-UI-001\nlet = = 1;\n",
    );
    fails(root, "web/other.ts:\n        2  ");
    // A file without anchors does not stop the check.
    write(root, "web/other.ts", "let = = 1;\n");
    let (passed, output) = check(root);
    assert!(passed, "{output}");
}

#[shallguard::verifies("REQ-TS-008")]
#[test]
fn additional_scan_roots_are_explicit_and_checked() {
    let without = fixture("`web/app.ts` (`show`)", "");
    fails(without.path(), "no enforcement anchor");
    let missing = fixture("`web/app.ts` (`show`)", "scan_roots = [\"missing\"]");
    fails(missing.path(), "scan root does not exist: missing");
    let outside = fixture("`web/app.ts` (`show`)", "scan_roots = [\"../web\"]");
    fails(outside.path(), "documents.scan_roots");
}

#[shallguard::verifies("REQ-TRACE-020")]
#[test]
fn an_enforcement_segment_without_a_code_path_gives_a_warning() {
    let warning = "names no path that the check can verify";
    for (enforced, warns) in [
        ("the page", true),
        ("`web/missing.py`", true),
        ("`build.rs`", true),
        ("`ci/checks.yml`", false),
        ("`web/app.ts` (`show`)", false),
    ] {
        let dir = fixture(enforced, WEB);
        write(dir.path(), "build.rs", "fn main() {}\n");
        write(dir.path(), "ci/checks.yml", "name: Checks\n");
        let (passed, output) = check(dir.path());
        assert!(passed, "{enforced}: {output}");
        assert_eq!(output.contains(warning), warns, "{enforced}: {output}");
    }
}

/// Changes the evidence of the fixture from the Rust test to `evidence`.
fn cite(root: &Path, evidence: &str) {
    let path = root.join("docs/requirements.md");
    let text = fs::read_to_string(&path).expect("read the document");
    let (start, _) = text.split_once("[test]").expect("BUG: no evidence");
    fs::write(path, format!("{start}[test] {evidence}\n")).expect("write the document");
}

#[shallguard::verifies("REQ-TS-009")]
#[test]
fn a_script_test_verifies_a_requirement() {
    let dir = fixture("`web/app.ts` (`show`)", WEB);
    let root = dir.path();
    fs::remove_file(root.join("tests/ui.rs")).expect("remove the Rust test");
    let test = "// shallguard:verifies REQ-UI-001\ntest('shows the map', () => {});\n";
    write(root, "web/app.test.js", test);
    // The formatter can put a line break in the title.
    cite(root, "`web/app.test.js` (`shows the\n  map`)");
    let (passed, output) = check(root);
    assert!(passed, "{output}");
    assert!(!output.contains("warnings"), "{output}");

    cite(root, "`web/app.test.js` (`shows another map`)");
    fails(root, "does not resolve to a verification anchor");
    cite(root, "`web/app.test.js` (`shows the map`)");
    write(
        root,
        "web/app.test.js",
        &test.replace("test(", "test.skip("),
    );
    fails(root, "a skipped test is not evidence");
    write(
        root,
        "web/app.test.js",
        "test('shows the map', () => {});\n",
    );
    fails(root, "no test anchor verifies it");
}

#[shallguard::verifies("REQ-TS-010")]
#[test]
fn a_script_function_needs_a_rust_test_that_names_it() {
    let dir = fixture("`web/app.ts` (`show`)", WEB);
    let root = dir.path();
    write(
        root,
        "tests/ui.ts",
        "// shallguard:verifies REQ-UI-001\nfunction testMap(): void {}\n",
    );
    cite(root, "`tests/ui.ts` (`testMap`)");
    for (rust, runs) in [
        ("#[test]\nfn shows() { run(\"testMap\"); }", true),
        (
            "#[test]\nfn shows() { assert!(run(\"testMap\").is_ok()); }",
            true,
        ),
        (
            "mod nested { #[tokio::test] async fn shows() { run(\"testMap\"); } }",
            true,
        ),
        ("#[test]\nfn shows() { run(\"testOther\"); }", false),
        ("#[test]\nfn shows() { /* run(\"testMap\") */ }", false),
        (
            "#[test]\n#[ignore]\nfn shows() { run(\"testMap\"); }",
            false,
        ),
        ("fn shows() { run(\"testMap\"); }", false),
    ] {
        write(root, "tests/ui.rs", rust);
        if runs {
            let (passed, output) = check(root);
            assert!(passed, "{rust}: {output}");
        } else {
            fails(root, "no enabled Rust test names the function");
        }
    }
}
