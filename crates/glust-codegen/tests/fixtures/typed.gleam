pub type User {
  User(name: String, age: Int)
}

pub fn greet(name) {
  "Hello, " <> name
}

pub fn birthday(user: User) -> User {
  User(..user, age: user.age + 1)
}

pub fn apply_twice(x: Int, f: fn(Int) -> Int) -> Int {
  f(f(x))
}

pub fn quad(x: Int) -> Int {
  apply_twice(x, fn(n) { n * 2 })
}

pub fn with_default(x, default: fn(Int) -> Int) -> Int {
  default(x)
}

pub fn double_it(x: Int) -> Int {
  use y <- with_default(x)
  y * 2
}

pub fn double(x: Int) -> Int {
  x * 2
}

pub fn quadruple(x: Int) -> Int {
  x |> double |> double
}

pub type Boxed(a) {
  Boxed(value: a)
}

pub fn unbox(b: Boxed(Int)) -> Int {
  b.value
}

pub fn flip(b) {
  case b {
    True -> False
    False -> True
  }
}

pub fn classify(n) {
  case n {
    x if x < 0 -> "negative"
    x if x == 0 -> "zero"
    _ -> "positive"
  }
}

pub fn get_second(pair) -> Int {
  let assert #(first, second) = pair
  second
}

pub fn assert_positive(n: Int) -> Int {
  assert n > 0
  n * 2
}

pub fn cons(x: Int, xs: List(Int)) -> List(Int) {
  [x, ..xs]
}

pub fn prepend_one(x: Int, ys: List(Int)) -> List(Int) {
  [1, x, ..ys]
}
