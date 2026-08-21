// Benchmark 14: List cons operator
import gleam/io
import gleam/int
import gleam/list
import gleam/string

pub fn build_list(n: Int) -> List(Int) {
  case n {
    0 -> []
    n -> [n, ..build_list(n - 1)]
  }
}

pub fn main() {
  // Cons pattern
  let list = [1, 2, 3]
  let assert [head, ..tail] = list
  io.println("head: " <> int.to_string(head))
  io.println("tail: " <> string.join(list.map(tail, fn(x) { int.to_string(x) }), ", "))
  
  // Building with cons
  let new_list = [0, ..list]
  io.println("new_list: " <> string.join(list.map(new_list, fn(x) { int.to_string(x) }), ", "))
  
  // Cons in pattern matching
  let describe = fn(list) {
    case list {
      [] -> "empty"
      [single] -> "single: " <> int.to_string(single)
      [first, second, ..rest] -> "first two: " <> int.to_string(first) <> ", " <> int.to_string(second) <> ", rest: " <> int.to_string(list.length(rest))
    }
  }
  
  io.println(describe([]))
  io.println(describe([1]))
  io.println(describe([1, 2]))
  io.println(describe([1, 2, 3, 4, 5]))
  
  // Building lists with cons
  io.println("build 5: " <> string.join(list.map(build_list(5), fn(x) { int.to_string(x) }), ", "))
}