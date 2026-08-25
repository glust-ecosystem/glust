pub type Dict(key, value)

pub fn new() -> Dict(key, value) {
  todo
}

pub fn insert(dict: Dict(key, value), key: key, value: value) -> Dict(key, value) {
  todo
}

pub fn get(dict: Dict(key, value), key: key) -> Result(value, Nil) {
  todo
}

pub fn keys(dict: Dict(key, value)) -> List(key) {
  todo
}

pub fn values(dict: Dict(key, value)) -> List(value) {
  todo
}

pub fn size(dict: Dict(key, value)) -> Int {
  todo
}

pub fn to_list(dict: Dict(key, value)) -> List(#(key, value)) {
  todo
}

pub fn from_list(list: List(#(key, value))) -> Dict(key, value) {
  todo
}

pub fn has_key(dict: Dict(key, value), key: key) -> Bool {
  todo
}

pub fn delete(dict: Dict(key, value), key: key) -> Dict(key, value) {
  todo
}

pub fn update(
  dict: Dict(key, value),
  key: key,
  with: fn(Result(value, Nil)) -> value,
) -> Dict(key, value) {
  todo
}

pub fn merge(base: Dict(key, value), over: Dict(key, value)) -> Dict(key, value) {
  todo
}

pub fn fold(
  dict: Dict(key, value),
  initial: state,
  fun: fn(state, key, value) -> state,
) -> state {
  todo
}

pub fn map(dict: Dict(key, value), fun: fn(key, value) -> b) -> Dict(key, b) {
  todo
}

pub fn filter(dict: Dict(key, value), fun: fn(key, value) -> Bool) -> Dict(key, value) {
  todo
}

pub fn take(dict: Dict(key, value), keys: List(key)) -> Dict(key, value) {
  todo
}

pub fn drop(dict: Dict(key, value), keys: List(key)) -> Dict(key, value) {
  todo
}

pub fn flip(dict: Dict(key, value)) -> Dict(value, key) {
  todo
}

pub fn any(dict: Dict(key, value), predicate: fn(key, value) -> Bool) -> Bool {
  todo
}

pub fn all(dict: Dict(key, value), predicate: fn(key, value) -> Bool) -> Bool {
  todo
}

pub fn combine(a: Dict(key, value), b: Dict(key, value)) -> Dict(key, value) {
  todo
}

pub fn singleton(key: key, value: value) -> Dict(key, value) {
  todo
}

pub fn push() -> Dict(key, value) {
  todo
}

pub fn fetch(from: Dict(key, value), get: fn(key) -> result) -> Dict(key, result) {
  todo
}
