pub fn guard(
  when requirement: Bool,
  return consequence: a,
  otherwise alternative: fn() -> a,
) -> a {
  case requirement {
    True -> consequence
    False -> alternative()
  }
}

pub fn lazy_guard(
  when requirement: Bool,
  return consequence: fn() -> a,
  otherwise alternative: fn() -> a,
) -> a {
  case requirement {
    True -> consequence()
    False -> alternative()
  }
}

pub fn to_string(x: Bool) -> String {
  case x {
    True -> "True"
    False -> "False"
  }
}

pub fn negate(x: Bool) -> Bool {
  case x {
    True -> False
    False -> True
  }
}