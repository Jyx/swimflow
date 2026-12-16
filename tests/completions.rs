//! Dynamic shell completion tests.
//!
//! The binary answers completion requests itself: `COMPLETE=bash swimflow`
//! prints the registration script to source, and the protocol variables that
//! script sets make it print candidates. There is no generated file to keep in
//! sync with the CLI, so these tests run the real binary.
//!
//! ```console
//! $ echo 'source <(COMPLETE=bash swimflow)' >> ~/.bashrc
//! ```

use std::path::Path;
use std::process::Command;

mod common;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_swimflow")
}

/// Ask the binary to complete `words`, where `index` is the shell word being
/// completed (`0` is the program itself).
fn complete(dir: &Path, words: &[&str], index: usize) -> Vec<String> {
    let output = Command::new(bin())
        .current_dir(dir)
        .env("COMPLETE", "bash")
        .env("_CLAP_COMPLETE_INDEX", index.to_string())
        .arg("--")
        .arg("swimflow")
        .args(words)
        .output()
        .expect("run swimflow");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("completion output is UTF-8")
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

fn scratch(name: &str) -> common::TempDir {
    common::TempDir::new(&format!("swimflow-complete-{name}-"))
}

/// Ask the binary for the registration snippet of `shell`.
fn registration(shell: &str) -> String {
    let output = Command::new(bin())
        .env("COMPLETE", shell)
        .output()
        .expect("run swimflow");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("registration script is UTF-8")
}

#[test]
fn the_binary_prints_the_bash_registration_script() {
    let script = registration("bash");
    assert!(script.contains("_clap_complete_swimflow"), "{script}");
    assert!(script.contains("complete -o nospace"), "{script}");
    assert!(script.contains("COMPLETE=\"bash\""), "{script}");
}

/// The snippet must call `swimflow` by name, so the shell finds it through
/// `PATH` wherever it is installed. This test runs the binary by its build
/// path, which is exactly the case that would otherwise bake the path in.
#[test]
fn the_registration_calls_swimflow_through_path() {
    for shell in ["bash", "zsh", "fish", "elvish", "powershell"] {
        let script = registration(shell);
        assert!(
            !script.contains(bin()),
            "{shell} registration bakes in the build path: {script}"
        );
        assert!(script.contains("swimflow"), "{shell}: {script}");
    }
}

#[test]
fn options_and_their_values_are_completed() {
    let dir = scratch("values");
    assert!(
        complete(&dir, &["--ty"], 1)
            .iter()
            .any(|word| word == "--type"),
        "a partial long option completes"
    );
    let mut types = complete(&dir, &["--type", ""], 2);
    types.sort();
    assert_eq!(
        types,
        vec![
            "activity", "bst", "euler", "gantt", "manifest", "pie", "sankey", "sequence", "state",
            "sunburst", "timing", "tree", "treemap", "venn",
        ]
    );
    let mut formats = complete(&dir, &["--format", ""], 2);
    formats.sort();
    assert_eq!(formats, vec!["html", "pdf", "png", "svg"]);
}

#[test]
fn input_and_output_paths_are_completed() {
    let dir = scratch("paths");
    std::fs::write(dir.join("simple.diag"), "{}\n").unwrap();
    std::fs::create_dir(dir.join("nested")).unwrap();
    let names = complete(&dir, &[""], 1);
    assert!(names.iter().any(|name| name == "simple.diag"), "{names:?}");
    assert!(names.iter().any(|name| name == "nested/"), "{names:?}");
    assert!(
        complete(&dir, &["-o", ""], 2)
            .iter()
            .any(|name| name == "simple.diag"),
        "the output path completes files"
    );
}
