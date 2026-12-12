// Self tail calls become loops (G0.11): through `case` arms, blocks, a
// `let assert`, list patterns that borrow the list, a shadowed argument, a
// discarded argument and a function argument.

pub fn count(n: Int, acc: Int) -> Int {
  case n {
    0 -> acc
    _ -> count(n - 1, acc + 1)
  }
}

pub fn sum_list(xs: List(Int), acc: Int) -> Int {
  case xs {
    [] -> acc
    [x, ..rest] -> sum_list(rest, acc + x)
  }
}

pub fn build(n: Int, acc: List(Int)) -> List(Int) {
  case n {
    0 -> acc
    _ -> {
      let n = n - 1
      build(n, [n + 1, ..acc])
    }
  }
}

pub fn last(xs: List(a), _unused: Int) -> Result(a, Nil) {
  case xs {
    [] -> Error(Nil)
    [x] -> Ok(x)
    [_, ..rest] -> last(rest, 0)
  }
}

pub fn find_first(xs: List(a), keep: fn(a) -> Bool) -> Result(a, Nil) {
  case xs {
    [] -> Error(Nil)
    [x, ..rest] ->
      case keep(x) {
        True -> Ok(x)
        False -> find_first(rest, keep)
      }
  }
}

pub fn halve(n: Int, steps: Int) -> Int {
  let assert True = n >= 0
  case n <= 1 {
    True -> steps
    False -> halve(n / 2, steps + 1)
  }
}

pub fn piped_count(n: Int, acc: Int) -> Int {
  case n {
    0 -> acc
    _ -> acc + 1 |> piped_count(n - 1, _)
  }
}

pub fn piped_first(acc: Int, n: Int) -> Int {
  case n {
    0 -> acc
    _ -> acc + n |> piped_first(n - 1)
  }
}

pub fn piped_steps(items: List(Int), acc: List(Int)) -> List(Int) {
  case items {
    [] -> acc
    [x, ..rest] -> x * 2 |> fn(y) { [y, ..acc] } |> piped_steps(rest, _)
  }
}
