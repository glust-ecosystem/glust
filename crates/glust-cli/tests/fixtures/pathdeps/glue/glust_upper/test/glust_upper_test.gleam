// Tests of a dependency are not compiled into the app.
pub fn never_runs_test() {
  panic as "dependency tests must not run"
}
