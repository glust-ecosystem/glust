// Gleam's `gleam/pair` works on 2-tuples, `#(a, b)`. `map_both`, `fold`,
// `from` and `inspect` are Glust-only names kept from an earlier version.

pub fn new(first: a, second: b) -> #(a, b) {
  todo
}

pub fn first(pair: #(a, b)) -> a {
  todo
}

pub fn second(pair: #(a, b)) -> b {
  todo
}

pub fn swap(pair: #(a, b)) -> #(b, a) {
  todo
}

pub fn map_first(of pair: #(a, b), with fun: fn(a) -> c) -> #(c, b) {
  todo
}

pub fn map_second(of pair: #(a, b), with fun: fn(b) -> c) -> #(a, c) {
  todo
}

pub fn map_both(pair: #(a, b), fun: fn(a) -> c, other: fn(b) -> d) -> #(c, d) {
  todo
}

pub fn fold(pair: #(a, b), with: fn(a, b) -> c) -> c {
  todo
}

pub fn from(a: a, b: b) -> #(a, b) {
  todo
}

pub fn inspect(pair: #(a, b), label: String) -> #(a, b) {
  todo
}
