//! Runs the real binary and checks what it prints, and where.

use std::fs;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oxide"))
        .args(args)
        .output()
        .unwrap()
}

/// Whether `line` is `YYYY-MM-DDTHH:MM:SS.ffffffZ <level> …`, with the
/// level right-aligned to 5 characters.
fn is_log_line(line: &str, level: &str) -> bool {
    let bytes = line.as_bytes();
    if bytes.len() < 27 {
        return false;
    }

    let timestamp_ok = bytes[..27].iter().enumerate().all(|(i, &b)| match i {
        4 | 7 => b == b'-',
        10 => b == b'T',
        13 | 16 => b == b':',
        19 => b == b'.',
        26 => b == b'Z',
        _ => b.is_ascii_digit(),
    });

    timestamp_ok && line[27..].starts_with(&format!(" {level:>5} "))
}

fn is_any_log_line(line: &str) -> bool {
    ["ERROR", "WARN", "INFO", "DEBUG", "TRACE"]
        .iter()
        .any(|level| is_log_line(line, level))
}

fn stdout_lines(output: &Output) -> Vec<String> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn fatal_error_is_one_error_line_on_stdout() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("f");
    fs::write(&file, "").unwrap();

    let output = run(&[file.to_str().unwrap()]);
    let lines = stdout_lines(&output);

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty(), "stderr: {:?}", output.stderr);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(is_log_line(&lines[0], "ERROR"), "{lines:?}");
    assert!(lines[0].contains("server folder"), "{lines:?}");
}

#[test]
fn config_error_is_logged_on_stdout() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("config.toml"), "[network]\nport = 0").unwrap();

    let output = run(&[dir.path().to_str().unwrap()]);
    let lines = stdout_lines(&output);

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty(), "stderr: {:?}", output.stderr);
    assert!(is_log_line(&lines[0], "ERROR"), "{lines:?}");
    assert!(lines[0].contains("config.toml"), "{lines:?}");
    assert!(!lines[1..].iter().any(|l| is_any_log_line(l)), "{lines:?}");
}

#[test]
fn invalid_level_is_logged_on_stdout() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("config.toml"),
        "[logging]\nlevel = \"loud\"",
    )
    .unwrap();

    let output = run(&[dir.path().to_str().unwrap()]);
    let lines = stdout_lines(&output);

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty(), "stderr: {:?}", output.stderr);
    assert!(is_log_line(&lines[0], "ERROR"), "{lines:?}");
    assert!(lines.join("\n").contains("info"), "{lines:?}");
}

#[test]
fn log_level_flag_hides_info() {
    let dir = tempfile::tempdir().unwrap();

    // 203.0.113.1 (TEST-NET-3) is never local, so binding fails at once.
    let output = run(&[
        dir.path().to_str().unwrap(),
        "--log-level",
        "warn",
        "--address",
        "203.0.113.1",
    ]);
    let lines = stdout_lines(&output);
    let errors: Vec<_> = lines.iter().filter(|l| is_log_line(l, "ERROR")).collect();
    let config = fs::read_to_string(dir.path().join("config.toml")).unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(!lines.iter().any(|l| l.contains("created")), "{lines:?}");
    assert_eq!(errors.len(), 1, "{lines:?}");
    assert!(errors[0].contains("failed to bind"), "{lines:?}");
    assert!(config.contains("level = \"info\""), "{config}");
}
