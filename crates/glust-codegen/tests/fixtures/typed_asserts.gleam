// `let assert` as the last statement evaluates to the asserted value, and
// `panic as` takes any String expression.

pub fn last_assert(n: Int) -> Int {
  let assert 5 = n
}

pub fn last_assert_list(xs: List(Int)) -> List(Int) {
  let assert [_, ..] = xs
}

pub fn last_let(n: Int) -> Int {
  let m = n + 1
}

pub fn fail(reason: String) -> Int {
  panic as reason
}

pub fn fail_literal() -> Int {
  panic as "stop"
}
