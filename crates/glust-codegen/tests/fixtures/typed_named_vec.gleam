//// A user type named `Vec` used in lists, results and bit
//// arrays in the same module (patch 0079).
pub type Vec {
  Vec(x: Float, y: Float)
}

pub fn first_x(ps: List(Vec)) -> Float {
  case ps {
    [Vec(x, _), ..] -> x
    [] -> 0.0
  }
}

pub fn maybe(ps: List(Vec)) -> Result(Vec, Nil) {
  case ps {
    [p, ..] -> Ok(p)
    [] -> Error(Nil)
  }
}

pub fn checked(p: Vec) -> Result(Vec, String) {
  case p.x >=. 0.0 {
    True -> Ok(p)
    False -> Error("negative")
  }
}

pub fn bytes(n: Int) -> BitArray {
  <<n, 2, 3>>
}
