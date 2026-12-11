import gleam/order.{type Order}

pub fn map(list: List(a), fun: fn(a) -> b) -> List(b) {
  todo
}

pub fn filter(list: List(a), fun: fn(a) -> Bool) -> List(a) {
  todo
}

pub fn append(xs: List(a), ys: List(a)) -> List(a) {
  todo
}

pub fn length(list: List(a)) -> Int {
  todo
}

pub fn reverse(list: List(a)) -> List(a) {
  todo
}

pub fn contains(list: List(a), value: a) -> Bool {
  todo
}

pub fn first(list: List(a)) -> Result(a, Nil) {
  todo
}

pub fn fold(list: List(a), initial: b, fun: fn(b, a) -> b) -> b {
  todo
}

pub fn each(list: List(a), fun: fn(a) -> b) -> Nil {
  todo
}

pub fn find(list: List(a), fun: fn(a) -> Bool) -> Result(a, Nil) {
  todo
}

pub fn drop(list: List(a), n: Int) -> List(a) {
  todo
}

pub fn take(list: List(a), n: Int) -> List(a) {
  todo
}

pub fn index(list: List(a), i: Int) -> Result(a, Nil) {
  todo
}

pub fn sort(list: List(a), by compare: fn(a, a) -> Order) -> List(a) {
  todo
}

pub fn any(in list: List(a), satisfying predicate: fn(a) -> Bool) -> Bool {
  todo
}

pub fn all(in list: List(a), satisfying predicate: fn(a) -> Bool) -> Bool {
  todo
}

pub fn flat_map(over list: List(a), with fun: fn(a) -> List(b)) -> List(b) {
  todo
}

pub fn flatten(lists: List(List(a))) -> List(a) {
  todo
}

pub fn filter_map(list: List(a), with fun: fn(a) -> Result(b, e)) -> List(b) {
  todo
}
