//// `bool.guard` and `bool.lazy_guard` with Gleam's labels, as `use`
//// lines read them (patch 0059).
import gleam/bool

pub fn describe(age: Int) -> String {
  use <- bool.guard(when: age < 0, return: "invalid")
  use <- bool.lazy_guard(age < 18, fn() { "young" })
  "adult"
}

pub fn plain(flag: Bool) -> Int {
  bool.guard(flag, 1, fn() { 2 })
}
