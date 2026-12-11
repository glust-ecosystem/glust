pub type Order {
  Lt
  Eq
  Gt
}

pub fn compare(a: a, b: a) -> Order {
  todo
}

pub fn negate(order: Order) -> Order {
  todo
}

pub fn to_int(order: Order) -> Int {
  todo
}

pub fn from_int(int: Int) -> Order {
  todo
}

pub fn inverse(order: Order) -> Order {
  todo
}

pub fn max(a: Order, b: Order) -> Order {
  todo
}

pub fn min(a: Order, b: Order) -> Order {
  todo
}

pub fn break_tie(in order: Order, with other: Order) -> Order {
  todo
}

pub fn lazy_break_tie(in order: Order, with comparison: fn() -> Order) -> Order {
  todo
}

pub fn reverse(orderer: fn(a, a) -> Order) -> fn(a, a) -> Order {
  todo
}
