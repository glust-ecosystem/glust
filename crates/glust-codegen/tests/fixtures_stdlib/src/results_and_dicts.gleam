//// `gleam/result` and `gleam/dict` with Gleam's labels, and the functions
//// added in patch 0060.
import gleam/dict
import gleam/option.{None, Some}
import gleam/result

pub fn counts(words: List(String)) -> dict.Dict(String, Int) {
  let d = dict.new() |> dict.insert(for: "seed", insert: 0, into: _)
  let d = dict.fold(over: d, from: d, with: fn(acc, k, v) { dict.insert(acc, k, v) })
  case dict.is_empty(d) {
    True -> d
    False ->
      do_counts(words, d)
  }
}

fn do_counts(words: List(String), d: dict.Dict(String, Int)) -> dict.Dict(String, Int) {
  case words {
    [] -> d
    [w, ..rest] ->
      do_counts(
        rest,
        dict.upsert(in: d, update: w, with: fn(c) {
          case c {
            Some(n) -> n + 1
            None -> 1
          }
        }),
      )
  }
}

pub fn results(r: Result(Int, String)) -> Int {
  let a = result.map(over: r, with: fn(x) { x + 1 })
  let b = result.map_error(over: a, with: fn(_) { 0 })
  let c = result.try(Ok(1), apply: fn(x) { Ok(x) })
  let _ = result.flatten(Ok(c))
  let _ = result.replace_error(r, Nil)
  let _ = result.try_recover(r, with: fn(_) { Ok(0) })
  let _ = result.lazy_or(r, fn() { Ok(1) })
  let _ = result.unwrap_error(r, "none")
  result.unwrap_both(b) + result.lazy_unwrap(c, or: fn() { 0 })
}

pub fn walk(d: dict.Dict(String, Int)) -> Nil {
  dict.each(d, fn(_, _) { Nil })
  let _ = dict.get(from: d, get: "a")
  Nil
}
