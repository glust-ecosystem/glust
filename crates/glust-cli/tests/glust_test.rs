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

    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(stdout.contains("ok   calc_test.add_test"), "{stdout}");
    assert!(stdout.contains("ok   calc_test.add_zero_test"), "{stdout}");
    // A failure names the Gleam file and line, and for `let assert` the
    // value that did not match, as `gleam test` does.
    assert!(
        stdout.contains(
            "FAIL calc_test.wrong_sum_test: Pattern match failed, no pattern matched the value.\n  \
             at test/calc_test.gleam:12\n  unmatched value: 5\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout.contains("FAIL calc_test.panics_with_message_test: boom\n  at test/calc_test.gleam:16\n"),
        "{stdout}"
    );
    assert!(!stdout.contains("helper_test"), "{stdout}");
    assert!(!stdout.contains("private_test"), "{stdout}");
    assert!(stdout.contains("2 passed, 2 failed"), "{stdout}");
}

/// Path dependencies from `[dependencies]` in gleam.toml: a dependency's
/// own dependency, a Rust port shipped by a dependency, and no dependency
/// tests in the run.
#[test]
fn path_dependencies_are_compiled_with_the_package() {
    let work = copy_fixture("pathdeps");
    let output = glust(
        &["test", "--path"],
        &work.path().join("pathdeps/app"),
        &work,
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(stdout.contains("ok   app_test.title_test"), "{stdout}");
    assert!(
        stdout.contains("ok   app_test.transitive_dependency_test"),
        "{stdout}"
    );
    assert!(!stdout.contains("never_runs_test"), "{stdout}");
    assert!(stdout.contains("2 passed, 0 failed"), "{stdout}");
}

/// `[dev-dependencies]` with a `path` in the root package are compiled with
/// it, so its tests can import them, as in Gleam. A dependency's own
/// dev-dependencies are not (this one points nowhere and is not read).
#[test]
fn dev_dependencies_of_the_root_package_are_compiled() {
    let work = copy_fixture("pathdeps");
    let root = work.path().join("pathdeps");
    let check = root.join("glue/glust_check");
    std::fs::create_dir_all(check.join("src")).unwrap();
    std::fs::write(
        check.join("gleam.toml"),
        "name = \"glust_check\"\nversion = \"0.1.0\"\n\n[dev-dependencies]\nmissing = { path = \"../does_not_exist\" }\n",
    )
    .unwrap();
    std::fs::write(
        check.join("src/glust_check.gleam"),
        "pub fn twice(x: Int) -> Int {\n  x * 2\n}\n",
    )
    .unwrap();
    let app = root.join("app");
    let manifest = std::fs::read_to_string(app.join("gleam.toml")).unwrap();
    std::fs::write(
        app.join("gleam.toml"),
        format!("{manifest}\n[dev-dependencies]\nglust_check = {{ path = \"../glue/glust_check\" }}\n"),
    )
    .unwrap();
    std::fs::write(
        app.join("test/check_test.gleam"),
        "import glust_check\n\npub fn twice_test() {\n  let assert 6 = glust_check.twice(3)\n}\n",
    )
    .unwrap();
    let output = glust(&["test", "--path"], &app, &work);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(stdout.contains("ok   check_test.twice_test"), "{stdout}");
    assert!(stdout.contains("3 passed, 0 failed"), "{stdout}");
}

#[test]
fn path_dependency_errors_name_the_problem() {
    // A module name defined twice.
    let work = copy_fixture("pathdeps");
    let app = work.path().join("pathdeps/app");
    std::fs::create_dir_all(app.join("src/glust_text")).unwrap();
    std::fs::write(app.join("src/glust_text/words.gleam"), "pub fn x() { 1 }\n").unwrap();
    let output = glust(&["build", "--path"], &app, &work);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        stderr.contains("two files define the module `glust_text/words`"),
        "{stderr}"
    );

    // A path that does not exist.
    let work = copy_fixture("pathdeps");
    let app = work.path().join("pathdeps/app");
    std::fs::remove_dir_all(work.path().join("pathdeps/glue/glust_text")).unwrap();
    let output = glust(&["build", "--path"], &app, &work);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        stderr.contains("dependency `glust_text` points to"),
        "{stderr}"
    );
}

fn copy_fixture(name: &str) -> tempfile::TempDir {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let work = tempfile::TempDir::new().expect("temp dir");
    copy_dir(&fixture, &work.path().join(name));
    work
}

fn glust(
    args: &[&str],
    project: &std::path::Path,
    work: &tempfile::TempDir,
) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(args)
        .arg(project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run glust")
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

/// Gleam's Int has no upper limit; Glust's is 64 bits. Past the limit a
/// release build used to wrap around silently (`max + 1` printed a large
/// negative number) while a debug build stopped. Both must stop: a wrong
/// number is worse than a crash.
#[test]
fn an_int_overflow_stops_a_release_build_too() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/testing.gleam"),
        "import gleam/int\nimport gleam/io\n\npub fn main() {\n  let assert Ok(max) = int.parse(\"9223372036854775807\")\n  io.println(int.to_string(max + 1))\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--release", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let run = Command::new(work.path().join("target/release/testing"))
        .output()
        .expect("run the program");
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!stdout.contains("-9223372036854775808"), "wrapped: {stdout}");
    assert!(!run.status.success(), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stderr.contains("overflow"), "{stderr}");
}

/// Rust gives tuples `Debug` and `PartialEq` only up to 12 fields. A
/// 13-tuple used to pass Glust and fail in rustc with E0369 and Rust's
/// types; Glust must refuse it in Gleam's terms. A 12-tuple still works.
#[test]
fn a_tuple_over_twelve_elements_is_refused_with_a_message() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    let source = |n: usize| {
        let types = vec!["Int"; n].join(", ");
        let values = (1..=n).map(|i| i.to_string()).collect::<Vec<_>>().join(", ");
        format!(
            "import gleam/io\n\nfn make() -> #({types}) {{\n  #({values})\n}}\n\n\
             pub fn main() {{\n  case make() == make() {{\n    True -> io.println(\"same\")\n    \
             False -> io.println(\"different\")\n  }}\n}}\n"
        )
    };
    let build = || {
        Command::new(env!("CARGO_BIN_EXE_glust"))
            .args(["build", "--path"])
            .arg(&project)
            .env("CARGO_TARGET_DIR", work.path().join("target"))
            .env("GLUST_BUILD_DIR", work.path().join("build"))
            .output()
            .expect("run glust")
    };
    std::fs::write(project.join("src/testing.gleam"), source(13)).unwrap();
    let output = build();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("tuples of more than 12 elements are not supported yet (this one has 13)"), "{stderr}");
    assert!(!stderr.contains("E0369"), "{stderr}");
    std::fs::write(project.join("src/testing.gleam"), source(12)).unwrap();
    let output = build();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
}

/// Gleam on Erlang has no infinite Float: `1.0e308 *. 10.0` raises
/// `badarith`. Rust gives `inf`, and the program used to print "inf" and
/// carry on. It must stop instead, with the report `gleam run` prints for
/// an Erlang error (G0.100), not a Rust panic.
#[test]
fn a_float_overflow_stops_the_program() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/testing.gleam"),
        "import gleam/float\nimport gleam/io\n\npub fn main() {\n  let assert Ok(huge) = float.parse(\"1.0e308\")\n  io.println(float.to_string(huge *. 10.0))\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    // A debug `glust build` only checks; build the binary as the compat
    // suite does.
    let cargo = Command::new("cargo")
        .args(["build", "-q"])
        .current_dir(work.path().join("build"))
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run cargo");
    assert!(cargo.status.success(), "{}", String::from_utf8_lossy(&cargo.stderr));
    let run = Command::new(work.path().join("target/debug/testing"))
        .output()
        .expect("run the program");
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!stdout.contains("inf"), "printed: {stdout}");
    assert_eq!(run.status.code(), Some(1), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stderr.contains("Erlang error"), "{stderr}");
    assert!(stderr.contains("erlang:error(Badarith)"), "{stderr}");
    assert!(stderr.contains("erlang.*"), "{stderr}");
    assert!(stderr.contains("testing.main"), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
}

/// Gleam ignores what `main` returns. A `main` that returns a `Result`
/// gave rustc's "unused `Result`" warning in the generated `main.rs`,
/// where Gleam is silent.
#[test]
fn a_main_that_returns_a_result_builds_without_warnings() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/testing.gleam"),
        "import gleam/io\n\npub fn main() -> Result(Int, Nil) {\n  io.println(\"hi\")\n  Ok(1)\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(!stderr.contains("warning: unused"), "{stderr}");
}

/// `utf8_codepoint` and `bytes-size(n)` segments in bit array patterns,
/// as a parser that reads text byte by byte writes them. They used to stop
/// the build with "not supported yet". Invalid UTF-8 (a lone lead byte, a
/// surrogate) must not match, as on Erlang.
#[test]
fn utf8_codepoint_patterns_read_characters() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/testing.gleam"),
        "import gleam/int\nimport gleam/io\nimport gleam/string\n\nfn codes(b: BitArray) -> List(String) {\n  case b {\n    <<c:utf8_codepoint, rest:bytes>> -> [int.to_string(string.utf_codepoint_to_int(c)), ..codes(rest)]\n    <<>> -> []\n    _ -> [\"bad\"]\n  }\n}\n\nfn tag(b: BitArray) -> String {\n  case b {\n    <<t:bytes-size(2), 0, _:bytes>> -> string.inspect(t)\n    _ -> \"none\"\n  }\n}\n\npub fn main() {\n  io.println(string.join(codes(<<\"a\u{e9}\u{20ac}\u{1f600}\":utf8>>), \",\"))\n  io.println(string.join(codes(<<97, 0xC3>>), \",\"))\n  io.println(string.join(codes(<<0xED, 0xA0, 0x80>>), \",\"))\n  io.println(tag(<<\"ok\":utf8, 0, 9>>))\n  io.println(tag(<<\"ok\":utf8, 1>>))\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let cargo = Command::new("cargo")
        .args(["build", "-q"])
        .current_dir(work.path().join("build"))
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run cargo");
    assert!(cargo.status.success(), "{}", String::from_utf8_lossy(&cargo.stderr));
    let run = Command::new(work.path().join("target/debug/testing"))
        .output()
        .expect("run the program");
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(stdout, "97,233,8364,128512\n97,bad\nbad\n\"ok\"\nnone\n");
}

/// `utf16` and `utf32` segments write a string in that encoding (big-endian
/// unless `little`), and a string literal with one of them matches those
/// bytes in a pattern.
#[test]
fn utf16_and_utf32_segments_encode_strings() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/testing.gleam"),
        "import gleam/io\nimport gleam/string\n\npub fn main() {\n  let word = \"a\\u{1F642}\"\n  io.println(string.inspect(<<word:utf16>>))\n  io.println(string.inspect(<<word:utf32-little>>))\n  case <<word:utf16-little>> {\n    <<\"a\":utf16-little, _:bytes>> -> io.println(\"starts with a\")\n    _ -> io.println(\"no\")\n  }\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let cargo = Command::new("cargo")
        .args(["build", "-q"])
        .current_dir(work.path().join("build"))
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run cargo");
    assert!(cargo.status.success(), "{}", String::from_utf8_lossy(&cargo.stderr));
    let run = Command::new(work.path().join("target/debug/testing"))
        .output()
        .expect("run the program");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "<<0, 97, 216, 61, 222, 66>>\n<<97, 0, 0, 0, 66, 246, 1, 0>>\nstarts with a\n"
    );
}

/// `float` segments, 64 and 32 bits, big and little, are written and read as
/// on Erlang; bytes holding an infinity or NaN do not match a float.
#[test]
fn float_segments_round_trip() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/testing.gleam"),
        "import gleam/io\nimport gleam/string\n\nfn read(b: BitArray) -> String {\n  case b {\n    <<x:float>> -> string.inspect(x)\n    <<x:float-little-size(32)>> -> string.inspect(x)\n    _ -> \"no\"\n  }\n}\n\npub fn main() {\n  io.println(string.inspect(<<21.5:float>>))\n  io.println(read(<<21.5:float>>))\n  io.println(read(<<0.75:float-little-size(32)>>))\n  io.println(read(<<0x7F, 0xF0, 0, 0, 0, 0, 0, 0>>))\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let cargo = Command::new("cargo")
        .args(["build", "-q"])
        .current_dir(work.path().join("build"))
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run cargo");
    assert!(cargo.status.success(), "{}", String::from_utf8_lossy(&cargo.stderr));
    let run = Command::new(work.path().join("target/debug/testing"))
        .output()
        .expect("run the program");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "<<64, 53, 128, 0, 0, 0, 0, 0>>\n21.5\n0.75\nno\n"
    );
}

/// A `bytes-size(n)` segment whose size is read earlier in the same pattern
/// (a length-prefixed string) matches; too few bytes do not match. Glust
/// used to refuse any size that was not a constant.
#[test]
fn length_prefixed_bytes_patterns_read_strings() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/testing.gleam"),
        "import gleam/bit_array\nimport gleam/io\nimport gleam/string\n\nfn read(b: BitArray) -> List(String) {\n  case b {\n    <<len, text:bytes-size(len), rest:bytes>> ->\n      case bit_array.to_string(text) {\n        Ok(s) -> [s, ..read(rest)]\n        Error(_) -> [\"?\"]\n      }\n    <<>> -> []\n    _ -> [\"short\"]\n  }\n}\n\npub fn main() {\n  io.println(string.join(read(<<4, \"dawn\":utf8, 0, 6, \"harbor\":utf8>>), \",\"))\n  io.println(string.join(read(<<1, \"a\":utf8, 3, \"bc\":utf8>>), \",\"))\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let cargo = Command::new("cargo")
        .args(["build", "-q"])
        .current_dir(work.path().join("build"))
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run cargo");
    assert!(cargo.status.success(), "{}", String::from_utf8_lossy(&cargo.stderr));
    let run = Command::new(work.path().join("target/debug/testing"))
        .output()
        .expect("run the program");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "dawn,,harbor\na,short\n");
}

/// A failed `let assert` is reported as `gleam run` reports it (the
/// Gleam compiler's `gleam@@main.erl`): Gleam's message, the unmatched
/// value, and the Gleam file, function and line, with exit status 1. It
/// used to be a Rust panic naming the generated `.rs` file, with status 101.
#[test]
fn a_failed_let_assert_is_reported_as_gleam_does() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/testing.gleam"),
        "import gleam/int\nimport gleam/io\n\nfn parse(text: String) -> Int {\n  let assert Ok(n) = int.parse(text)\n  n\n}\n\npub fn main() {\n  io.println(int.to_string(parse(\"12\")))\n  io.println(int.to_string(parse(\"twelve\")))\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let cargo = Command::new("cargo")
        .args(["build", "-q"])
        .current_dir(work.path().join("build"))
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run cargo");
    assert!(cargo.status.success(), "{}", String::from_utf8_lossy(&cargo.stderr));
    let run = Command::new(work.path().join("target/debug/testing"))
        .output()
        .expect("run the program");
    assert_eq!(String::from_utf8_lossy(&run.stdout), "12\n");
    assert_eq!(
        String::from_utf8_lossy(&run.stderr),
        "\u{1b}[31;1mruntime error\u{1b}[39m: let assert\u{1b}[0m\n\n\
         Pattern match failed, no pattern matched the value.\n\n\
         unmatched value:\n  Error(Nil)\n\n\
         stacktrace:\n  testing.parse\u{1b}[90m src/testing.gleam:5\u{1b}[0m\n\n"
    );
    assert_eq!(run.status.code(), Some(1));
}

/// A program Gleam rejects must not build. The untyped fallback used to
/// take over after a type error, built this program (it ignores labels)
/// and left Gleam's error in a log line.
#[test]
fn a_type_error_stops_the_build() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/broken.gleam"),
        "fn half(of n: Int) -> Int {\n  n / 2\n}\n\npub fn main() -> Int {\n  half(off: 10)\n}\n",
    )
    .unwrap();
    let output = glust(&["build", "--path"], &project, &work);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("Unknown label"), "{stderr}");
    assert!(!stderr.contains("untyped"), "{stderr}");
    assert!(!stderr.contains("build succeeded"), "{stderr}");
}

/// When the untyped fallback is asked for and fails as well, the type
/// error is the headline. The fallback's complaint (here, a constant
/// without an annotation) is unrelated and used to come first.
#[test]
fn a_type_error_is_shown_before_the_fallback_error() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/broken.gleam"),
        "const names = [\"a\"]\n\nfn twice() { 1 }\n\nfn twice() { 2 }\n\npub fn main() { twice() }\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_UNTYPED_FALLBACK", "1")
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    let headline = stderr
        .lines()
        .find(|line| line.starts_with("Error:"))
        .unwrap_or_default();
    assert!(headline.contains("type analysis failed"), "{stderr}");
    assert!(!headline.contains("annotation"), "{stderr}");
    let duplicate = stderr.find("Duplicate definition").expect(&stderr);
    let fallback = stderr.find("untyped fallback").expect(&stderr);
    assert!(duplicate < fallback, "{stderr}");
}

/// Gleam warns about an unused variable; rustc must not warn about it a
/// second time, pointing into a generated `.rs` file the user never wrote.
#[test]
fn an_unused_variable_is_warned_about_once() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/spare.gleam"),
        "pub fn main() -> Int {\n  let unused = 1\n  2\n}\n",
    )
    .unwrap();
    let output = glust(&["build", "--path"], &project, &work);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(stderr.contains("Unused variable"), "{stderr}");
    assert!(!stderr.contains("unused variable: `unused`"), "{stderr}");
}

/// A syntax error is the same for type analysis and the untyped fallback,
/// so it is shown once, with its place in the file, and never with a Rust
/// backtrace: it is the user's mistake, not a crash in Glust.
#[test]
fn a_syntax_error_is_shown_once_without_a_backtrace() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/broken.gleam"),
        "fn big(n: Int) -> Bool { n > 3 }\n\npub fn main() {\n  case 5 {\n    n if big(n) -> 1\n    _ -> 0\n  }\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("RUST_BACKTRACE", "1")
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("broken.gleam:5:10"), "{stderr}");
    assert!(stderr.contains("Functions cannot be called in clause guards"), "{stderr}");
    assert_eq!(stderr.matches("Unsupported expression").count(), 1, "{stderr}");
    assert!(!stderr.contains("Stack backtrace"), "{stderr}");
    assert!(!stderr.contains("untyped fallback"), "{stderr}");
}

#[test]
fn a_code_generation_refusal_names_the_file_and_line() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/sized.gleam"),
        "pub fn one() -> Int {\n  1\n}\n\npub fn wide(n: Int) -> BitArray {\n  let m = n + 1\n  [m]\n  |> fn(_) { <<m:size(12)>> }\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        // The place is the expression Glust refused (line 8, column 14),
        // not only the definition it is in.
        stderr.contains("sized.gleam:8:14: in function `wide` of module `sized`: bit array segments"),
        "{stderr}"
    );
}

#[test]
fn a_refused_pattern_names_its_own_line_and_column() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    std::fs::write(
        project.join("src/sized.gleam"),
        "pub fn first(b: BitArray) -> Int {\n  case b {\n    <<>> -> 0\n    <<n:size(12), _:bits>> -> n\n    _ -> 1\n  }\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .output()
        .expect("run glust");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("sized.gleam:4:5: in function `first` of module `sized`: bit array segments"),
        "{stderr}"
    );
}

/// Like `gleam`, a package with a `src/` directory compiles `src/`, `test/`
/// and `dev/` only. A nested example project under `examples/` that depends
/// on a package this one does not have used to be compiled too, and failed
/// with "cannot resolve imports".
#[test]
fn only_src_test_and_dev_belong_to_a_package() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    let example = project.join("examples/demo/src");
    std::fs::create_dir_all(&example).unwrap();
    std::fs::write(
        example.join("demo.gleam"),
        "import not_a_dependency/thing\n\npub fn main() { thing.run() }\n",
    )
    .unwrap();
    std::fs::write(project.join("test/calc_test.gleam"), "import calc\n\npub fn add_test() {\n  let assert 3 = calc.add(1, 2)\n}\n").unwrap();
    let output = glust(&["test", "--path"], &project, &work);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(stdout.contains("1 passed, 0 failed"), "{stdout}");
}

/// `glust build` without `--release` only type-checks the generated Rust
/// (`cargo check`) and makes no binary. It used to log "running `cargo
/// debug`" and "build succeeded (debug)", which read as if a debug binary
/// had been built, so an old binary was run by mistake.
#[test]
fn a_debug_build_says_it_only_checks() {
    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("CARGO_TARGET_DIR", work.path().join("target"))
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    // The log goes to standard output.
    let log = String::from_utf8_lossy(&output.stdout).to_string() + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{log}");
    assert!(log.contains("running `cargo check`"), "{log}");
    assert!(log.contains("no binary was built"), "{log}");
    assert!(!log.contains("cargo debug"), "{log}");
}

/// `glust --version` says which Glust this is, and every generated crate
/// carries the same text as `crate::GLUST_VERSION`, so a program can report
/// the Glust that built it (Nabokov's `version` command does).
#[test]
fn the_version_is_printed_and_written_into_the_generated_crate() {
    let output = Command::new(env!("CARGO_BIN_EXE_glust")).arg("--version").output().expect("run glust");
    let printed = String::from_utf8_lossy(&output.stdout).trim().to_string();
    assert!(output.status.success(), "{printed}");
    let version = printed.strip_prefix("glust ").expect("starts with glust");
    assert!(version.starts_with(env!("CARGO_PKG_VERSION")), "{version}");

    let work = copy_fixture("testing");
    let project = work.path().join("testing");
    let output = Command::new(env!("CARGO_BIN_EXE_glust"))
        .args(["build", "--path"])
        .arg(&project)
        .env("GLUST_BUILD_DIR", work.path().join("build"))
        .output()
        .expect("run glust");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let lib = std::fs::read_to_string(work.path().join("build/src/lib.rs")).unwrap();
    assert!(lib.contains(&format!("pub const GLUST_VERSION: &str = {version:?};")), "{lib}");
}
