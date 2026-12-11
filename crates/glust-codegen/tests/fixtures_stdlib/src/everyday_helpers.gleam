import gleam/int
import gleam/list
import gleam/order
import gleam/result

pub fn by_size_then_name(a: #(Int, String), b: #(Int, String)) -> order.Order {
  int.compare(a.0, b.0)
  |> order.break_tie(order.lazy_break_tie(order.Eq, fn() { order.Eq }))
}

pub fn largest_first(items: List(Int)) -> List(Int) {
  list.sort(items, by: order.reverse(int.compare))
}

pub fn defaults() -> Int {
  result.unwrap(int.parse("x"), or: 0) + result.unwrap_error(Ok(1), or: 2)
}

pub fn split(results: List(Result(Int, String))) -> #(List(Int), List(String)) {
  result.partition(results)
}

pub fn running(items: List(Int)) -> #(Int, List(Int)) {
  list.map_fold(over: items, from: 0, with: fn(acc, x) { #(acc + x, acc) })
}

pub fn shapes(items: List(Int)) -> Int {
  let windows = list.window(items, by: 2)
  let pairs = list.combination_pairs(items)
  let mixed = list.interleave([items, items])
  list.length(windows) + list.length(pairs) + list.length(mixed)
}

pub fn keyed() -> Result(Int, Nil) {
  use #(value, _rest) <- result.try(list.key_pop([#("a", 1)], "a"))
  use zipped <- result.try(list.strict_zip([value], ["x"]))
  Ok(list.length(zipped))
}

pub fn checked(items: List(Int)) -> Result(Nil, Int) {
  list.try_each(over: items, with: fn(x) {
    case x < 10 {
      True -> Ok(Nil)
      False -> Error(x)
    }
  })
}
