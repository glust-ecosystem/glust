import gleam/io
import gleam/list
import gleam/string.{inspect}

pub type Pair(a, b) {
  Pair(left: a, right: b)
}

pub fn texts(xs: List(Pair(Int, String))) -> List(String) {
  list.map(xs, string.inspect)
}

pub fn one(p: Pair(Int, String)) -> String {
  inspect(p) <> string.inspect([p])
}

pub fn logged(xs: List(Int)) -> List(Int) {
  io.debug(xs) |> list.map(io.debug)
}
