//// The gleam/bool functions added in patch 0078.
import gleam/bool

pub fn logic(a: Bool, b: Bool) -> List(Bool) {
  [
    bool.and(a, b),
    bool.or(a, b),
    bool.nor(a, b),
    bool.nand(a, b),
    bool.exclusive_or(a, b),
    bool.exclusive_nor(a, b),
  ]
}
