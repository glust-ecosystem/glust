// Benchmark 08: Pipe operator and function composition
import gleam/io
import gleam/int
import gleam/string
import gleam/list

pub fn double(x: Int) -> Int {
  x * 2
}

pub fn add_five(x: Int) -> Int {
  x + 5
}

pub fn to_string_int(x: Int) -> String {
  int.to_string(x)
}

pub fn main() {
  // Basic pipe
  let result = 10 |> double |> add_five
  io.println(int.to_string(result))  // 25
  
  // Pipe with string conversion
  let result2 = 21 |> double |> add_five |> to_string_int
  io.println(result2)  // "47"
  
  // Pipe with list operations
  let numbers = [1, 2, 3, 4, 5]
  let sum = numbers
    |> list.map(fn(x) { x * 2 })
    |> list.filter(fn(x) { x > 5 })
    |> list.fold(0, fn(acc, x) { acc + x })
  
  io.println(int.to_string(sum))  // 24 (6+8+10)
  
  // Nested pipes
  let result2 = 5
    |> double
    |> add_five
    |> double
  
  io.println(int.to_string(result2))  // 30
}