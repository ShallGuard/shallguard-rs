//! Type checks and JavaScript output for a project with a `tsconfig.json`.
//!
//! The compiler prints its diagnostics to the standard output, in the format
//! of `tsc`.

use std::path::Path;

use tsrs_core::context::Context;
use tsrs_execute::{execute, sys, tsc};

/// The type checker is recursive. The compiler uses the same stack size.
const STACK_BYTES: usize = 512 << 20;

/// The compiler reported errors on the standard output.
#[derive(Debug, thiserror::Error)]
#[error("{project} has TypeScript errors")]
pub struct CompileError {
    pub project: String,
}

/// Checks the types and writes no files.
#[shallguard_macros::enforces("REQ-TS-004")]
pub fn check(project: &Path) -> Result<(), CompileError> {
    run(project, &["--noEmit", "true"])
}

/// Checks the types and writes the JavaScript files to `out_dir`.
///
/// The directories below `out_dir` are the same as below `source_dir`.
#[shallguard_macros::enforces("REQ-TS-004")]
pub fn emit(project: &Path, source_dir: &Path, out_dir: &Path) -> Result<(), CompileError> {
    let source_dir = source_dir.to_string_lossy();
    let out_dir = out_dir.to_string_lossy();
    run(
        project,
        &[
            "--noEmit",
            "false",
            "--noEmitOnError",
            "true",
            "--rootDir",
            &source_dir,
            "--outDir",
            &out_dir,
        ],
    )
}

fn run(project: &Path, options: &[&str]) -> Result<(), CompileError> {
    let project = project.to_string_lossy().into_owned();
    let args = ["--project", &project]
        .iter()
        .chain(options)
        .map(|arg| (*arg).to_owned())
        .collect();
    let status = std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(move || {
            let system: &'static sys::OsSys = Box::leak(Box::new(sys::new_system()));
            let result = execute::command_line(&Context::background(), system, args);
            tsc::System::flush(system);
            result.status as i32
        })
        .expect("BUG: cannot start the compiler thread")
        .join();
    match status {
        Ok(0) => Ok(()),
        _ => Err(CompileError { project }),
    }
}
