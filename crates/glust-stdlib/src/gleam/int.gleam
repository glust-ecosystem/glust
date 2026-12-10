import gleam/order.{type Order}

pub fn add(a: Int, b: Int) -> Int {
  a + b
}

pub fn subtract(a: Int, b: Int) -> Int {
  a - b
}

pub fn multiply(a: Int, b: Int) -> Int {
  a * b
}

pub fn divide(a: Int, b: Int) -> Result(Int, Nil) {
  case b {
    0 -> Error(Nil)
    _ -> Ok(a / b)
  }
}

pub fn remainder(a: Int, b: Int) -> Result(Int, Nil) {
  case b {
    0 -> Error(Nil)
    _ -> Ok(a % b)
  }
}

pub fn to_string(x: Int) -> String {
  todo
}

pub fn min(a: Int, b: Int) -> Int {
  case a < b {
    True -> a
    False -> b
  }
}

pub fn max(a: Int, b: Int) -> Int {
  case a > b {
    True -> a
    False -> b
  }
}

pub fn parse(string: String) -> Result(Int, Nil) {
  todo
}

pub fn compare(a: Int, with b: Int) -> Order {
  todo
}

pub fn absolute_value(x: Int) -> Int {
  todo
}

pub fn clamp(x: Int, min min_bound: Int, max max_bound: Int) -> Int {
  todo
}

pub fn to_float(x: Int) -> Float {
  todo
}
