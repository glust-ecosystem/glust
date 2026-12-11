// A function whose return is itself a function that returns a function
// (G0.53). The innermost closures capture, so they are not `fn` pointers.

pub fn make_counter() -> fn(Int) -> fn() -> Int {
  fn(start) { fn() { start + 1 } }
}

pub fn add3() -> fn(Int) -> fn(Int) -> fn(Int) -> Int {
  fn(a) { fn(b) { fn(c) { a + b + c } } }
}

pub fn apply_curried(f: fn(Int) -> fn(Int) -> Int) -> Int {
  f(10)(3)
}

fn curried_sub(a: Int) -> fn(Int) -> Int {
  fn(b) { a - b }
}

fn run(f: fn() -> Int) -> Int {
  f()
}

// A recursive generic function passes its function parameter on as it is
// (wrapping it would instantiate without end).
pub fn each_ok(items: List(a), check: fn(a) -> Result(Nil, String)) -> Result(Nil, String) {
  case items {
    [] -> Ok(Nil)
    [x, ..rest] ->
      case check(x) {
        Ok(Nil) -> each_ok(rest, check)
        Error(e) -> Error(e)
      }
  }
}

pub fn use_them() -> Int {
  let next = make_counter()(41)
  let sum = add3()(1)(2)(3)
  let times = fn(x) { fn(y) { x * y } }
  let minus = apply_curried(fn(a) { fn(b) { a - b } })
  // A named function that returns a function, passed as a value; and a
  // boxed function passed to a function parameter.
  let named = apply_curried(curried_sub)
  let ran = run(next)
  named + ran + next() + sum + make_counter()(0)() + times(6)(7) + minus
}
