// Benchmark 09: Generics
import gleam/io
import gleam/int
import gleam/string

pub type Box(a) {
  Box(content: a)
}

pub type Pair(a, b) {
  Pair(first: a, second: b)
}

pub type Result(a, e) {
  Ok(a)
  Error(e)
}

pub fn map_box(box: Box(a), f: fn(a) -> b) -> Box(b) {
  Box(box.content |> f)
}

pub fn pair_map_first(pair: Pair(a, b), f: fn(a) -> c) -> Pair(c, b) {
  Pair(f(pair.first), pair.second)
}

pub fn result_map(result: Result(a, e), f: fn(a) -> b) -> Result(b, e) {
  case result {
    Ok(val) -> Ok(f(val))
    Error(err) -> Error(err)
  }
}

pub fn identity(x: a) -> a {
  x
}

pub fn const_fn(x: a, _: b) -> a {
  x
}

pub fn main() {
  // Generic Box
  let int_box = Box(42)
  let str_box = map_box(int_box, fn(x) { int.to_string(x) })
  io.println("boxed string: " <> str_box.content)
  
  // Generic Pair
  let pair = Pair(42, "hello")
  let mapped = pair_map_first(pair, fn(x) { x * 2 })
  io.println("pair: " <> int.to_string(mapped.first) <> ", " <> mapped.second)
  
  // Generic Result
  let result: Result(Int, String) = Ok(42)
  let mapped_result = result_map(result, fn(x) { x * 2 })
  case mapped_result {
    Ok(val) -> io.println("result: " <> int.to_string(val))
    Error(e) -> io.println("error: " <> e)
  }
  
  // Identity
  io.println("identity int: " <> int.to_string(identity(42)))
  io.println("identity str: " <> identity("hello"))
  
  // Const function
  io.println("const: " <> int.to_string(const_fn(100, "ignored")))
}