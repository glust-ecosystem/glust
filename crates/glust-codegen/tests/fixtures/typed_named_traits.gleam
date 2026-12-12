// Gleam types may take the names of the Rust traits Glust writes in
// bounds (`T: Clone + PartialEq`, `impl Clone + Fn`, `Rc<dyn Fn>`).
pub type Clone {
  Clone(of: String)
}

pub type PartialEq {
  Same
  Different
}

pub type Fn {
  Fn(arity: Int)
}

pub type Box(a) {
  Box(value: a)
}

pub fn first(xs: List(a), default: a) -> a {
  case xs {
    [x, ..] -> x
    [] -> default
  }
}

pub fn apply(f: fn(Int) -> Int, x: Int) -> Int {
  f(x)
}

pub fn adder(n: Int) -> fn(Int) -> Int {
  fn(x) { x + n }
}

pub fn compare(a: x, b: x) -> PartialEq {
  case a == b {
    True -> Same
    False -> Different
  }
}

pub fn copies(c: Clone, f: Fn) -> #(Clone, Fn, Box(Clone)) {
  #(Clone(c.of <> "'"), Fn(f.arity + 1), Box(c))
}

pub fn maker() -> fn(Int) -> fn(Int) -> Int {
  adder
}
