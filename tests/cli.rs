use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const LOG: &str = "\
2026-01-01T00:00:00Z INFO started
2026-01-01T00:00:01Z WARN Timeout on db
not a log line
2026-01-01T00:00:02Z ERROR timeout on cache
2026-01-01T00:00:03Z ERROR disk full

2026-01-01T00:00:04Z FATAL timeout on boot
";

fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rust-log-analyzer"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Ignore the result: the program may exit without reading stdin.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn stdout(output: &Output) -> &str {
    std::str::from_utf8(&output.stdout).unwrap()
}

#[test]
fn summarizes_stdin() {
    let output = run(&[], LOG);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        "\
Total lines:   7
Blank lines:   1
Invalid lines: 1
Matched:       5
  ERROR    2
  WARN     1
  INFO     1
  DEBUG    0
  TRACE    0
  UNKNOWN  1
"
    );
}

#[test]
fn filters_a_file() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("filters_a_file.log");
    std::fs::write(&path, LOG).unwrap();
    let output = run(&["-l", "warn", "-c", "TIMEOUT", path.to_str().unwrap()], "");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        "\
Total lines:   7
Blank lines:   1
Invalid lines: 1
Matched:       2
  ERROR    1
  WARN     1
  INFO     0
  DEBUG    0
  TRACE    0
"
    );
}

#[test]
fn missing_file_exits_1() {
    let output = run(&["does-not-exist.log"], "");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("does-not-exist.log"));
}

#[test]
fn bad_arguments_exit_2() {
    let output = run(&["--min-level", "loud"], "");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("loud"));
}

#[test]
fn help_exits_0() {
    let output = run(&["--help"], "");
    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).contains("Usage:"));
}
