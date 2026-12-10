pub fn map(result: Result(a, e), fun: fn(a) -> b) -> Result(b, e) {
  todo
}

pub fn map_error(result: Result(a, e), fun: fn(e) -> f) -> Result(a, f) {
  todo
}

pub fn try(result: Result(a, e), fun: fn(a) -> Result(b, e)) -> Result(b, e) {
  todo
}

pub fn then(result: Result(a, e), fun: fn(a) -> Result(b, e)) -> Result(b, e) {
  todo
}

pub fn unwrap(result: Result(a, e), default: a) -> a {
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
