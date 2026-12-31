# ShallGuard in TypeScript and JavaScript

This file completes `SKILL.md` for TypeScript and JavaScript code. Read
`SKILL.md` first. This file gives the command, the anchor syntax, and the
rules that exist only in these languages.

The command is part of the Rust implementation. A repository needs a Cargo
package to use it, for example a Rust application with a web interface. If
you also change Rust code, read `rust.md`.

## The command

The command is `cargo shallguard <command>`. Where `SKILL.md` writes
`shallguard check`, run `cargo shallguard check`. You need version 0.2.0 or
later. An earlier version does not read these files, and it does not report
that. ShallGuard needs no Node.js and no npm package.

ShallGuard reads the files with the extensions `ts`, `tsx`, `mts`, `cts`,
`js`, `jsx`, `mjs`, and `cjs`. It scans `src/` and `tests/` below every
source root and every prefix. Name each other directory in the field
`scan_roots` of the document. The path is relative to the repository root:

```toml
[[documents]]
path = "docs/USER_STORIES_AND_REQUIREMENTS.md"
source_root = "."
scan_roots = ["web"]
```

ShallGuard does not enter the directories `target` and `node_modules`.

## Anchor syntax

An anchor is a line comment that is alone on its line. Separate several IDs
with a comma. The comment has no other text.

**Enforcement anchor.** Put it above a declaration, or inside the block that
makes the requirement true:

```typescript
// shallguard:enforces REQ-UI-004
function changeView(view: MapView): void {
  if (view === "flows") {
    // shallguard:enforces REQ-MAP-019, REQ-MAP-020
    restoreFilter();
  }
}
```

**Verification anchor on a test of a test runner.** Put it above the call:

```typescript
// shallguard:verifies REQ-UI-004
test("restores the filter", () => {
  // assertions
});
```

**Verification anchor on a script function.** Use this form only when a Rust
test starts the function. An enabled Rust test must contain the name of the
function in a string, for example `run("testHistory")`:

```typescript
// shallguard:verifies REQ-UI-004
function testHistory(): void {
  // assertions
}
```

Only these forms are anchors. ShallGuard does not read the same text in a
string, a template, a regular expression, or JSX text. A comment that starts
with `shallguard:` and is not a valid anchor is an error.

## Citations

Cite the file and the name of the declaration in the `*Enforced:*` line. Cite
the file and the title of the test, or the name of the function, in the
`*Verified:*` line:

```markdown
*Enforced:* `web/navigation.ts` (`changeView`) ·
*Verified:* [test] `web/navigation.test.ts` (`restores the filter`)
```

If you change the title of an anchored test, change the citation in the same
change.

## Rules that exist only in these languages

- ShallGuard knows the calls `test`, `it`, `specify`, and `Deno.test`. Anchor
  each test, not a group such as `describe`.
- The title of the test must be a plain string without backticks.
- A skipped test, a test in a skipped group, and a test without a function
  cannot carry an anchor. The check fails.
- **ShallGuard does not start the test runner.** Confirm that the CI of the
  repository starts it before you claim `[test]`. If no job starts the test,
  the honest class is `[pending]`.
- ShallGuard cannot find a test that skips itself in its body. Do not anchor
  such a test.
- No compiler validates the anchor ID. The command `cargo shallguard check`
  is the only check that finds a typo.
- The commands `impact`, `coverage`, and `test-index` do not analyze these
  languages. When you move a verification anchor from a Rust test to a
  script, `coverage` no longer runs that test for the requirement.

## Comments next to anchors

Put the explanation above the anchor. The lines between the anchor and the
code can also hold a comment, but the anchor is easier to find directly above
the code:

```typescript
// Requirements:
// A change of the view keeps the filter of each view.
// shallguard:enforces REQ-UI-004
function changeView(view: MapView): void {
```
