// Benchmark 15: Function generics
import gleam/io
import gleam/int
import gleam/string
import gleam/list

pub fn identity(a: a) -> a {
  a
}

pub fn const_fn(x: a, _: b) -> a {
  x
}

pub fn pair(a: a, b: b) -> #(a, b) {
  #(a, b)
}

pub fn apply_twice(f: fn(a) -> a, x: a) -> a {
  f(f(x))
}

pub fn map(map_fn: fn(a) -> b, list: List(a)) -> List(b) {
  list.map(list, map_fn)
}

pub fn foldl(fold_fn: fn(b, a) -> b, acc: b, list: List(a)) -> b {
  list.fold(list, acc, fn(acc, x) { fold_fn(acc, x) })
}

pub fn compose(f: fn(b) -> c, g: fn(a) -> b) -> fn(a) -> c {
  fn(x) { f(g(x)) }
}

pub fn main() {
  // Identity
  io.println("identity int: " <> int.to_string(identity(42)))
  io.println("identity str: " <> identity("hello"))
  
  // Const
  io.println("const: " <> int.to_string(const_fn(100, "ignored")))
  
  // Pair
  let pair = pair(10, "hello")
  io.println("pair: " <> int.to_string(pair.0) <> ", " <> pair.1)
  
  // Apply twice
  let double = fn(x: Int) { x * 2 }
  io.println("apply_twice: " <> int.to_string(apply_twice(double, 5)))  // 20
  
  // Map
  let numbers = [1, 2, 3, 4, 5]
  let doubled = map(fn(x) { int.to_string(x * 2) }, numbers)
  io.println("doubled: " <> string.join(doubled, ", "))
  
  // Fold left
  let sum = foldl(fn(acc, x) { acc + x }, 0, [1, 2, 3, 4, 5])
  io.println("sum: " <> int.to_string(sum))
  
  // Compose
  let add_one = fn(x: Int) { x + 1 }
  let double = fn(x: Int) { x * 2 }
  let add_one_then_double = compose(double, add_one)
  io.println("compose: " <> int.to_string(add_one_then_double(5)))  // 12
}