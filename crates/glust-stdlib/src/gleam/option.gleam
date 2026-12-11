pub type Option(a) {
  Some(a)
  None
}

pub fn map(over option: Option(a), with fun: fn(a) -> b) -> Option(b) {
  todo
}

pub fn from_result(result: Result(a, e)) -> Option(a) {
  todo
}

pub fn then(option: Option(a), apply fun: fn(a) -> Option(b)) -> Option(b) {
  todo
}

pub fn unwrap(option: Option(a), or default: a) -> a {
  todo
}

pub fn unwrap_or(option: Option(a), default: a) -> a {
  todo
}

pub fn is_some(option: Option(a)) -> Bool {
  todo
}

pub fn is_none(option: Option(a)) -> Bool {
  todo
}

pub fn or(first: Option(a), second: Option(a)) -> Option(a) {
  todo
}

pub fn and(first: Option(a), second: Option(b)) -> Option(b) {
  todo
}

pub fn flatten(option: Option(Option(a))) -> Option(a) {
  todo
}

pub fn value(option: Option(a), default: a) -> a {
  todo
}

// Added in patch 0033: the rest of Gleam's `gleam/option`.

pub fn all(list: List(Option(a))) -> Option(List(a)) {
  todo
}

pub fn values(options: List(Option(a))) -> List(a) {
  todo
}

pub fn to_result(option: Option(a), e: e) -> Result(a, e) {
  todo
}

pub fn lazy_unwrap(option: Option(a), or default: fn() -> a) -> a {
  todo
}

pub fn lazy_or(first: Option(a), second: fn() -> Option(a)) -> Option(a) {
  todo
}
