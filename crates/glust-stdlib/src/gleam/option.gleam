pub type Option(a) {
  Some(a)
  None
}

pub fn map(option: Option(a), fun: fn(a) -> b) -> Option(b) {
  todo
}

pub fn from_result(result: Result(a, e)) -> Option(a) {
  todo
}

pub fn then(option: Option(a), fun: fn(a) -> Option(b)) -> Option(b) {
  todo
}

pub fn unwrap(option: Option(a), default: a) -> a {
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
