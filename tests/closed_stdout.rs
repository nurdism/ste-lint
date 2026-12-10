//! A reader that closes the output early, such as `| head`, must not make the
//! checker panic. A panic gives exit code 101, and when stderr goes to the same
//! closed pipe, the panic message is lost too.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// A new folder with one Markdown file that holds `text`.
fn document(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ste-lint-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create the folder");
    let file = dir.join("doc.md");
    std::fs::write(&file, text).expect("write the document");
    file
}

/// The dictionary file of the tests, as in `src/dict.rs`.
fn dictionary() -> PathBuf {
    std::env::var_os("STE_LINT_DICTIONARY")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".local/dictionary.tsv"))
}

/// One test at a time makes its pipe and runs its checker. On macOS a new pipe
/// gets its close-on-exec flag after it is made, so a checker that the other
/// test starts in that gap keeps the reader open. Then the write succeeds, and
/// stderr is empty (about 1 run in 500 under load).
static ONE_PIPE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Runs the checker on `file` with a stdout pipe that has no reader, and gives
/// the exit code and the stderr text.
fn run_with_closed_stdout(file: &PathBuf) -> (Option<i32>, String) {
    let _turn = ONE_PIPE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (reader, writer) = std::io::pipe().expect("make a pipe");
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_ste-lint"))
        .arg("--dictionary")
        .arg(dictionary())
        .arg("--strict")
        .arg(file)
        .stdout(writer)
        .stderr(Stdio::piped())
        .output()
        .expect("run ste-lint");
    if let Some(dir) = file.parent() {
        let _ = std::fs::remove_dir_all(dir);
    }
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn a_closed_stdout_keeps_the_pass_of_a_correct_document() {
    let file = document("pass", "The tool shows the data.\n");
    let (code, stderr) = run_with_closed_stdout(&file);
    assert_eq!(code, Some(0), "stderr: {stderr}");
    assert!(stderr.contains("cannot write"), "stderr gives the reason: {stderr}");
}

#[test]
fn a_closed_stdout_keeps_the_failure_of_a_document_with_an_error() {
    let file = document("fail", "Utilize the tool.\n");
    let (code, stderr) = run_with_closed_stdout(&file);
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert!(stderr.contains("cannot write"), "stderr gives the reason: {stderr}");
}
