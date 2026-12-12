import gleam/option.{type Option}

pub type Dict(key, value)

pub fn new() -> Dict(key, value) {
  todo
}

pub fn insert(
  into dict: Dict(key, value),
  for key: key,
  insert value: value,
) -> Dict(key, value) {
  todo
}

pub fn get(from dict: Dict(key, value), get key: key) -> Result(value, Nil) {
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

pub fn delete(from dict: Dict(key, value), delete key: key) -> Dict(key, value) {
  todo
}

pub fn update(
  dict: Dict(key, value),
  key: key,
  with: fn(Result(value, Nil)) -> value,
) -> Dict(key, value) {
  todo
}

pub fn merge(into base: Dict(key, value), from over: Dict(key, value)) -> Dict(key, value) {
  todo
}

pub fn fold(
  over dict: Dict(key, value),
  from initial: state,
  with fun: fn(state, key, value) -> state,
) -> state {
  todo
}

pub fn map_values(in dict: Dict(key, value), with fun: fn(key, value) -> b) -> Dict(key, b) {
  todo
}

pub fn filter(in dict: Dict(key, value), keeping fun: fn(key, value) -> Bool) -> Dict(key, value) {
  todo
}

pub fn take(from dict: Dict(key, value), keeping keys: List(key)) -> Dict(key, value) {
  todo
}

pub fn drop(from dict: Dict(key, value), drop keys: List(key)) -> Dict(key, value) {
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

pub fn combine(
  dict: Dict(key, value),
  other: Dict(key, value),
  with fun: fn(value, value) -> value,
) -> Dict(key, value) {
  todo
}

pub fn singleton(key: key, value: value) -> Dict(key, value) {
  todo
}

pub fn upsert(
  in dict: Dict(key, value),
  update key: key,
  with fun: fn(Option(value)) -> value,
) -> Dict(key, value) {
  todo
}

pub fn is_empty(dict: Dict(key, value)) -> Bool {
  todo
}

pub fn each(dict: Dict(key, value), fun: fn(key, value) -> a) -> Nil {
  todo
}
