pub fn greet(name: String) -> String {
  let greeting = "Hello, " <> name
  greeting <> "!"
}

pub fn is_positive(n: Int) -> Bool {
  n > 0
}

pub fn sign(n: Int) -> String {
  case n > 0 {
    True -> "positive"
    False -> "non-positive"
  }
}

pub fn add(a: Int, b: Int) -> Int {
  a + b
}

pub fn classify(n: Int) -> String {
  let doubled = n * 2
  case doubled % 2 {
    0 -> "even"
    _ -> "odd"
  }
}

pub fn sum_to(n: Int) -> Int {
  let a = 1
  let b = a + n
  let c = b * 2
  c
}
