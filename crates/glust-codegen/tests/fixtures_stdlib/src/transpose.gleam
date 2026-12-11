import gleam/list

pub fn columns() -> List(List(Int)) {
  list.transpose([[1, 2, 3], [101, 102]])
}
