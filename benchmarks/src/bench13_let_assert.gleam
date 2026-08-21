// Benchmark 13: Let assert
import gleam/io
import gleam/int
import gleam/result

pub fn get_first(list: List(a)) -> a {
  case list {
    [] -> panic as "empty list"
    [first, .._] -> first
  }
}

pub fn safe_head(list: List(a)) -> Result(a, String) {
  case list {
    [] -> Error("empty list")
    [first, .._] -> Ok(first)
  }
}

pub fn main() {
  let numbers = [1, 2, 3]
  
  // Let assert with pattern that matches
  let assert [first, .._] = numbers
  io.println("first: " <> int.to_string(first))
  
  // Let assert with tuple
  let assert #(x, y) = #(10, 20)
  io.println("tuple: " <> int.to_string(x) <> ", " <> int.to_string(y))
  
  // Let assert with record
  let assert Point(x, y) = Point(10, 20)
  io.println("point: " <> int.to_string(x) <> ", " <> int.to_string(y))
  
  // Let assert that fails (would panic)
  // let assert [] = numbers  // This would panic
  
  // Boolean assert
  let x = 10
  let assert x = 5 + 5
  io.println("assertion passed: x = 5 + 5")
  
  // Safe head using Result
  case safe_head([1, 2, 3]) {
    Ok(val) -> io.println("safe head: " <> int.to_string(val))
    Error(e) -> io.println("error: " <> e)
  }
  
  case safe_head([]) {
    Ok(val) -> io.println("safe head: " <> int.to_string(val))
    Error(e) -> io.println("expected error: " <> e)
  }
}

// Need Point type for the test
pub type Point {
  Point(x: Int, y: Int)
}