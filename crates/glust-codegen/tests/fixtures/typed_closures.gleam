// Closures that capture variables, including closures that return closures.
// Regression fixture for "closure may outlive the current function" (E0373).

pub fn curried_sum() -> Int {
  let add = fn(x) { fn(y) { x + y } }
  add(2)(3)
}

pub fn captured_string_still_usable() -> String {
  let greeting = "hello"
  let greet = fn(name) { greeting <> ", " <> name }
  greet("ana") <> " / " <> greeting
}

pub fn adder(x: Int) -> fn(Int) -> Int {
  fn(y) { x + y }
}

pub fn use_adder() -> Int {
  let add_ten = adder(10)
  add_ten(5)
}

pub fn prefixer(prefix: String) -> fn(String) -> String {
  fn(s) { prefix <> s }
}

pub fn apply_twice(f: fn(Int) -> Int, x: Int) -> Int {
  f(f(x))
}

pub fn pass_captured() -> Int {
  let n = 4
  apply_twice(fn(x) { x * n }, 2)
}
