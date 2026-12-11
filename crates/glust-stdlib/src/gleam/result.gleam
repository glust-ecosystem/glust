pub fn map(over result: Result(a, e), with fun: fn(a) -> b) -> Result(b, e) {
  todo
}

pub fn map_error(over result: Result(a, e), with fun: fn(e) -> f) -> Result(a, f) {
  todo
}

pub fn try(result: Result(a, e), apply fun: fn(a) -> Result(b, e)) -> Result(b, e) {
  todo
}

pub fn then(result: Result(a, e), fun: fn(a) -> Result(b, e)) -> Result(b, e) {
  todo
}

pub fn unwrap(result: Result(a, e), or default: a) -> a {
  todo
}

pub fn unwrap_or(result: Result(a, e), default: a) -> a {
  todo
}

pub fn or(first: Result(a, e), second: Result(a, e)) -> Result(a, e) {
  todo
}

pub fn and(first: Result(a, e), second: Result(b, e)) -> Result(b, e) {
  todo
}

pub fn is_ok(result: Result(a, e)) -> Bool {
  todo
}

pub fn is_error(result: Result(a, e)) -> Bool {
  todo
}

pub fn replace(result: Result(a, e), value: b) -> Result(b, e) {
  todo
}

pub fn map2(first: Result(a, e), second: Result(b, e), fun: fn(a, b) -> c) -> Result(c, e) {
  todo
}
pub fn all(results: List(Result(a, e))) -> Result(List(a), e) {
  todo
}

pub fn values(results: List(Result(a, e))) -> List(a) {
  todo
}

pub fn unwrap_both(result: Result(a, a)) -> a {
  todo
}

pub fn unwrap_error(result: Result(a, e), or default: e) -> e {
  todo
}

pub fn lazy_unwrap(result: Result(a, e), or default: fn() -> a) -> a {
  todo
}

pub fn lazy_or(first: Result(a, e), second: fn() -> Result(a, e)) -> Result(a, e) {
  todo
}

pub fn flatten(result: Result(Result(a, e), e)) -> Result(a, e) {
  todo
}

pub fn replace_error(result: Result(a, e), error: f) -> Result(a, f) {
  todo
}

pub fn try_recover(
  result: Result(a, e),
  with fun: fn(e) -> Result(a, f),
) -> Result(a, f) {
  todo
}

/// As in Gleam: both lists come out in reverse order.
pub fn partition(results: List(Result(a, e))) -> #(List(a), List(e)) {
  todo
}
