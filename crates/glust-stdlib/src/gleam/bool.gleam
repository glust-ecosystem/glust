pub fn guard(requirement: Bool, consequence: fn() -> a, alternative: fn() -> a) -> a {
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