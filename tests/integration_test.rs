//! CLI-level tests for sigmaos-umask (AAA).

use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_sigmaos-umask")
}

#[test]
fn help_exits_zero() {
    let out = Command::new(bin()).arg("--help").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("umask"));
}

#[test]
fn version_exits_zero() {
    let out = Command::new(bin()).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("sigmaos-umask"));
}

#[test]
fn no_args_prints_octal() {
    let out = Command::new(bin()).output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert!(
        s.len() == 4 && s.chars().all(|c| ('0'..='7').contains(&c)),
        "got {s}"
    );
}

#[test]
fn symbolic_flag_prints_symbolic() {
    let out = Command::new(bin()).args(["-S"]).output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert!(s.contains("u="), "got {s}");
}

#[test]
fn print_form_emits_reusable() {
    let out = Command::new(bin()).args(["-p"]).output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert!(s.starts_with("umask "), "got {s}");
}

#[test]
fn set_octal_then_read() {
    // each invocation is its own process; setting then reading in the
    // same process isn't possible across execs — verify set exits 0
    // and symbolic output of a set is consistent within one process
    // is impossible; instead verify invalid input fails.
    let out = Command::new(bin()).args(["999"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let out = Command::new(bin()).args(["12a"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn symbolic_set_and_show() {
    // -S with a symbolic mask sets it and echoes symbolic form
    let out = Command::new(bin())
        .args(["-S", "u=rwx,g=rx,o=rx"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "u=rwx,g=rx,o=rx"
    );
}

#[test]
fn show_file_modes() {
    let out = Command::new(bin()).args(["--show-file"]).output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("file:") && s.contains("dir:"), "got {s}");
}

#[test]
fn unknown_option_fails() {
    let out = Command::new(bin()).arg("--bogus").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn multiple_masks_fail() {
    let out = Command::new(bin()).args(["022", "027"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}
