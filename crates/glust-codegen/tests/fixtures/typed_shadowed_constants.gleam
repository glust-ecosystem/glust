// Gleam lets a local variable take a module constant's name. A Rust `const`
// would turn that local into a pattern that compares against the constant.
const text = "module text"

const limit = 3

const both = limit

pub const names = ["a", "b"]

pub fn shadow(text: String, limit: Int) -> #(String, Int) {
  #(text, limit)
}

pub fn later() -> #(String, Int, Int, List(String)) {
  let pair = shadow(text, limit)
  let text = "local"
  let limit = case pair {
    #(_, limit) -> limit + both
  }
  let names = [text, ..names]
  #(text, limit, both, names)
}

pub fn closure() -> fn(Int) -> Int {
  fn(limit) { limit + 1 }
}

pub fn guard(n: Int) -> Bool {
  case n {
    limit if limit > both -> True
    _ -> False
  }
}
