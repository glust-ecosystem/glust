// Benchmark 02: Let bindings and variable shadowing
import gleam/io
import gleam/int

pub fn main() {
  let x = 10
  let y = 20
  let z = x + y
  
  // Shadowing
  let x = 100
  let y = x + 50
  
  io.println(int.to_string(z))   // 30
  io.println(int.to_string(x))   // 100
  io.println(int.to_string(y))   // 150
  
  // Nested let
  let result = {
    let a = 5
    let b = 10
    a * b + a
  }
  
  io.println(int.to_string(result))  // 55
}