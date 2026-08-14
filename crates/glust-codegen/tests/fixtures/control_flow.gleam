pub fn double(x: Int) -> Int {
  x * 2
}

pub fn add(a: Int, b: Int) -> Int {
  a + b
}

pub fn chain(x: Int) -> Int {
  x |> double |> add(10)
}

pub fn classify(n: Int) -> String {
  case n {
    x if x > 0 -> "positive"
    x if x < 0 -> "negative"
    _ -> "zero"
  }
}

pub fn rank(score: Int) -> String {
  case score {
    s if s >= 90 -> "A"
    s if s >= 80 -> "B"
    s if s >= 70 -> "C"
    _ -> "D"
  }
}

pub fn not_implemented() -> Int {
  todo
}

pub fn crash() -> Int {
  panic as "boom"
}

pub fn negate(b: Bool) -> Bool {
  !b
}

pub fn describe(n: Int) -> String {
  case n {
    x if x == 0 -> "zero"
    x if x == 1 -> "one"
    _ -> "many"
  }
}