//// Phantom type parameters, used by no field (patch 0083).
pub type Draft

pub type Final

pub type Text(stage) {
  Text(body: String)
}

pub fn draft(body: String) -> Text(Draft) {
  Text(body)
}

pub fn finish(text: Text(Draft)) -> Text(Final) {
  Text(text.body <> ".")
}

pub fn body(text: Text(stage)) -> String {
  text.body
}

pub type Wrap(a) {
  Wrap(text: Text(a), count: Int)
}

pub type Id(kind, extra) {
  Id(value: Int, extra: extra)
}

pub fn wrap(text: Text(a)) -> Wrap(a) {
  Wrap(text, 1)
}

pub fn ids(xs: List(Id(Draft, String))) -> Int {
  case xs {
    [Id(value: v, ..), ..] -> v
    [] -> 0
  }
}

pub fn same(a: Text(Final), b: Text(Final)) -> Bool {
  a == b && body(a) == body(finish(draft("x")))
}

pub fn show(text: Text(Draft), id: Id(Final, Int)) -> #(Text(Draft), Id(Final, Int)) {
  echo #(text, id)
}

/// `a` is used only by the type's own recursive field: still phantom.
pub type Chain(a) {
  Chain(n: Int, next: Result(Chain(a), Nil))
}

/// `c` is used through the recursive field, in `a`'s place.
pub type Swapped(a, c) {
  Swapped(value: a, next: Result(Swapped(c, a), Nil))
}

pub fn chain() -> Chain(String) {
  echo Chain(1, Ok(Chain(2, Error(Nil))))
}

pub fn swapped() -> Swapped(Int, String) {
  Swapped(1, Ok(Swapped("one", Error(Nil))))
}
