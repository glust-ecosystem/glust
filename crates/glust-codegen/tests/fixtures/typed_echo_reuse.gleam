//// A variable or field printed by `echo` and used again (patch 0082).
pub type Machine {
  Machine(seen: List(String), count: Int)
}

pub fn twice(names: List(String)) -> List(String) {
  echo names
  ["first", ..names]
}

pub fn fields(m: Machine) -> Machine {
  echo m.seen
  Machine(..m, count: m.count + 1)
}

pub fn pairs(pair: #(List(Int), Int)) -> #(List(Int), Int) {
  let #(xs, n) = pair
  echo xs
  #(xs, n)
}
