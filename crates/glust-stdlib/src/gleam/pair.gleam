pub type Pair(a, b) {
  Pair(first: a, second: b)
}

pub fn new(first: a, second: b) -> Pair(a, b) {
  todo
}

pub fn first(pair: Pair(a, b)) -> a {
  todo
}

pub fn second(pair: Pair(a, b)) -> b {
  todo
}

pub fn swap(pair: Pair(a, b)) -> Pair(b, a) {
  todo
}

pub fn map_first(pair: Pair(a, b), fun: fn(a) -> c) -> Pair(c, b) {
  todo
}

pub fn map_second(pair: Pair(a, b), fun: fn(b) -> c) -> Pair(a, c) {
  todo
}

pub fn map_both(pair: Pair(a, b), fun: fn(a) -> c, other: fn(b) -> d) -> Pair(c, d) {
  todo
}

pub fn fold(pair: Pair(a, b), with: fn(a, b) -> c) -> c {
  todo
}

pub fn from(a: a, b: b) -> Pair(a, b) {
  todo
}

pub fn inspect(pair: Pair(a, b), label: String) -> Pair(a, b) {
  todo
}
