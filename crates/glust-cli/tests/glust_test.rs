//! `glust test`: runs every public, zero-argument `*_test` function under
//! `test/`, reports each one, and exits non-zero when any fails.

use std::process::Command;

#[test]
fn runs_tests_reports_failures_and_exit_code() {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/testing");
    let work = tempfile::TempDir::new().expect("temp dir");
    let project = work.path().join("testing");
    copy_dir(std::path::Path::new(fixture), &project);

    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["test", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run glust test");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(1), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("ok   calc_test.add_test"), "{stdout}");
    assert!(stdout.contains("ok   calc_test.add_zero_test"), "{stdout}");
    assert!(stdout.contains("FAIL calc_test.wrong_sum_test"), "{stdout}");
    assert!(stdout.contains("FAIL calc_test.panics_with_message_test: boom"), "{stdout}");
    assert!(!stdout.contains("helper_test"), "{stdout}");
    assert!(!stdout.contains("private_test"), "{stdout}");
    assert!(stdout.contains("2 passed, 2 failed"), "{stdout}");
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}
