import gleam/dict.{type Dict}
import gleam/set.{type Set}

pub fn trim(d: Dict(String, Int)) -> Dict(String, Int) {
  dict.delete(from: d, delete: "x")
  |> dict.drop(drop: ["y"])
  |> dict.take(keeping: ["a", "b"])
  |> dict.filter(keeping: fn(_k, v) { v > 0 })
  |> dict.merge(from: dict.from_list([#("c", 1)]))
}

pub fn shapes(a: Set(Int), b: Set(Int)) -> Set(Int) {
  set.insert(into: a, this: 1)
  |> set.delete(this: 2)
  |> set.union(and: b)
  |> set.intersection(and: b)
  |> set.difference(minus: set.from_list([3]))
  |> set.symmetric_difference(and: a)
  |> set.filter(keeping: fn(x) { x > 0 })
  |> set.take(keeping: [1, 2])
  |> set.drop(drop: [9])
  |> set.map(with: fn(x) { x + 1 })
}

pub fn facts(a: Set(Int)) -> Bool {
  set.contains(in: a, this: 1)
  && set.is_subset(a, of: a)
  && set.is_disjoint(a, from: set.new())
  && set.fold(over: a, from: 0, with: fn(acc, x) { acc + x }) > 0
  && !set.is_empty(a)
}

pub fn visit(a: Set(Int)) -> Nil {
  set.each(a, fn(x) { x })
}

// Nothing fixes the key, value or member types here (patch 0074).
pub fn nothing_yet() -> Bool {
  dict.is_empty(dict.new()) && set.is_empty(set.new()) && dict.size(dict.from_list([])) == 0
}
