pub fn compare_both(a: Int, b: Int) -> String {
  case a, b {
    1, 2 -> "one two"
    1, _ -> "one other"
    _, 2 -> "other two"
    _, _ -> "other"
  }
}

pub fn triple_case(x: Int, y: Int, z: Int) -> Int {
  case x, y, z {
    1, 2, 3 -> 6
    a, b, c -> a + b + c
  }
}
