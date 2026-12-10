import gleam/bytes_tree
import gleam/dict
import gleam/int
import gleam/io
import gleam/list
import gleam/order
import gleam/string
import gleam/string_tree

fn order_name(o: order.Order) -> String {
  case o {
    order.Lt -> "lt"
    order.Eq -> "eq"
    order.Gt -> "gt"
  }
}

fn show(xs: List(Int)) -> String {
  string.join(list.map(xs, int.to_string), ",")
}

pub fn run() {
  // strings
  io.println(string.join(["a", "b", "c"], with: ", "))
  io.println(order_name(string.compare("apple", "banana")))
  // lists
  io.println(show(list.sort([3, 1, 2, 1], by: int.compare)))
  let words = list.sort(["pear", "fig", "apple"], string.compare)
  io.println(string.join(words, " "))
  io.println(case list.any([1, 2, 3], fn(x) { x > 2 }) {
    True -> "any yes"
    False -> "any no"
  })
  io.println(case list.all([1, 2, 3], fn(x) { x > 2 }) {
    True -> "all yes"
    False -> "all no"
  })
  io.println(show(list.flat_map([1, 2], fn(x) { [x, x * 10] })))
  io.println(show(list.filter_map(["1", "x", "3"], int.parse)))
  // ints
  io.println(order_name(int.compare(2, 2)))
  io.println(int.to_string(int.absolute_value(-7)))
  io.println(int.to_string(int.clamp(15, min: 0, max: 10)))
  // io.debug returns its argument
  io.println(int.to_string(io.debug(42)))
  // dict
  let d = dict.from_list([#("a", 1), #("b", 2)])
  let d = dict.update(d, "a", fn(r) {
    case r {
      Ok(v) -> v + 10
      Error(_) -> 0
    }
  })
  let d = dict.map_values(d, fn(_k, v) { v * 2 })
  let d = dict.combine(d, dict.from_list([#("b", 1), #("c", 5)]), fn(a, b) { a + b })
  io.println(show(list.map(list.sort(dict.keys(d), string.compare), fn(k) {
    case dict.get(d, k) {
      Ok(v) -> v
      Error(_) -> -1
    }
  })))
  // string_tree
  let t =
    string_tree.from_string("b")
    |> string_tree.append("c")
    |> string_tree.prepend("a")
  io.println(string_tree.to_string(t))
}

pub fn trees() -> BitArray {
  let t = string_tree.from_strings(["x", "y"]) |> string_tree.append_tree(string_tree.new())
  let _ = string_tree.is_empty(t)
  let _ = string_tree.byte_size(string_tree.join([t, t], with: "-"))
  bytes_tree.new()
  |> bytes_tree.append(<<1, 2>>)
  |> bytes_tree.prepend(<<0>>)
  |> bytes_tree.to_bit_array
}

pub fn bits(name: String, tail: BitArray) -> BitArray {
  <<1, 255, name:utf8, tail:bits>>
}
