//! Runs the real binary. Expected counts were worked out by hand from
//! `fixtures/sample.log`, by line number:
//!
//! - blank (3): 3, 9, 17
//! - invalid (6): 6 no timestamp, 8 month 13, 12 no level, 14 no message,
//!   15 space instead of `T`, 21 offset with 60 minutes
//! - FATAL (2): 11, 20
//! - ERROR (2): 5, 16
//! - WARN (2): 4, 10
//! - INFO (3): 1, 7, 18
//! - DEBUG (1): 2
//! - TRACE (1): 13
//! - UNKNOWN (1): 19
//!
//! That is 3 + 6 + 12 = 21 lines. Valid lines with "timeout" in the message, in
//! any case: 5 ERROR, 10 WARN, 11 FATAL, 18 INFO, 19 UNKNOWN. With "disk":
//! 11 FATAL, 16 ERROR, 20 FATAL.

use std::io::Write;
use std::process::{Command, Output, Stdio};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/sample.log");

const UNFILTERED: &str = "\
Total lines:   21
Blank lines:   3
Invalid lines: 6
Matched:       12
  FATAL    2
  ERROR    2
  WARN     2
  INFO     3
  DEBUG    1
  TRACE    1
  UNKNOWN  1
";

fn run(args: &[&str], stdin: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rust-log-analyzer"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Ignore the result: the program may exit without reading stdin.
    let _ = child.stdin.take().unwrap().write_all(stdin);
    child.wait_with_output().unwrap()
}

#[track_caller]
fn assert_success(output: &Output, expected_stdout: &str) {
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected_stdout);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
}

#[track_caller]
fn assert_failure(output: &Output, code: i32, expected_in_stderr: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(expected_in_stderr), "stderr: {stderr}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(code));
}

#[test]
fn file_input() {
    assert_success(&run(&[FIXTURE], b""), UNFILTERED);
}

#[test]
fn stdin_input() {
    let log = std::fs::read(FIXTURE).unwrap();
    assert_success(&run(&[], &log), UNFILTERED);
    assert_success(&run(&["-"], &log), UNFILTERED);
}

#[test]
fn empty_input() {
    assert_success(
        &run(&[], b""),
        "\
Total lines:   0
Blank lines:   0
Invalid lines: 0
Matched:       0
  FATAL    0
  ERROR    0
  WARN     0
  INFO     0
  DEBUG    0
  TRACE    0
",
    );
}

#[test]
fn min_level_filter() {
    assert_success(
        &run(&["--min-level", "info", FIXTURE], b""),
        "\
Total lines:   21
Blank lines:   3
Invalid lines: 6
Matched:       9
  FATAL    2
  ERROR    2
  WARN     2
  INFO     3
  DEBUG    0
  TRACE    0
Excluded:      1 (unknown level, below the minimum)
",
    );
}

#[test]
fn min_level_error_includes_fatal() {
    assert_success(
        &run(&["-l", "error", FIXTURE], b""),
        "\
Total lines:   21
Blank lines:   3
Invalid lines: 6
Matched:       4
  FATAL    2
  ERROR    2
  WARN     0
  INFO     0
  DEBUG    0
  TRACE    0
Excluded:      1 (unknown level, below the minimum)
",
    );
}

#[test]
fn min_level_fatal() {
    assert_success(
        &run(&["-l", "fatal", FIXTURE], b""),
        "\
Total lines:   21
Blank lines:   3
Invalid lines: 6
Matched:       2
  FATAL    2
  ERROR    0
  WARN     0
  INFO     0
  DEBUG    0
  TRACE    0
Excluded:      1 (unknown level, below the minimum)
",
    );
}

/// Line 19 lacks "disk", so it is not the minimum level that leaves it out.
#[test]
fn excluded_counts_only_entries_with_the_substring() {
    assert_success(
        &run(&["-l", "error", "-c", "disk", FIXTURE], b""),
        "\
Total lines:   21
Blank lines:   3
Invalid lines: 6
Matched:       3
  FATAL    2
  ERROR    1
  WARN     0
  INFO     0
  DEBUG    0
  TRACE    0
",
    );
}

#[test]
fn substring_filter_keeps_unknown_levels() {
    assert_success(
        &run(&["--contains", "timeout", FIXTURE], b""),
        "\
Total lines:   21
Blank lines:   3
Invalid lines: 6
Matched:       5
  FATAL    1
  ERROR    1
  WARN     1
  INFO     1
  DEBUG    0
  TRACE    0
  UNKNOWN  1
",
    );
}

#[test]
fn combined_filters() {
    let expected = "\
Total lines:   21
Blank lines:   3
Invalid lines: 6
Matched:       3
  FATAL    1
  ERROR    1
  WARN     1
  INFO     0
  DEBUG    0
  TRACE    0
Excluded:      1 (unknown level, below the minimum)
";
    assert_success(
        &run(&["-l", "warn", "-c", "TimeOut", FIXTURE], b""),
        expected,
    );
    assert_success(
        &run(&[FIXTURE, "--contains=TimeOut", "--min-level=warn"], b""),
        expected,
    );
}

#[test]
fn missing_file() {
    assert_failure(&run(&["does-not-exist.log"], b""), 1, "does-not-exist.log");
}

#[test]
fn invalid_flags() {
    for (args, expected) in [
        (&["--nope"][..], "unknown option '--nope'"),
        (&["--min-level", "loud"], "invalid level 'loud'"),
        (&["--min-level"], "--min-level needs a value"),
        (&["--contains"], "--contains needs a value"),
        (&["a.log", "b.log"], "only one FILE"),
    ] {
        assert_failure(&run(args, b""), 2, expected);
    }
}

#[test]
fn help() {
    let output = run(&["--help"], b"");
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("Usage:"));
}
