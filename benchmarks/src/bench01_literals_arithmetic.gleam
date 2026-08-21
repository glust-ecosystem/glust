// Benchmark 01: Basic literals and arithmetic
import gleam/io
import gleam/int
import gleam/float
import gleam/bool

pub fn main() {
  let int_val = 42
  let float_val = 3.14
  let bool_val = True
  let string_val = "hello"
  
  io.println(int.to_string(int_val))
  io.println(float.to_string(float_val))
  io.println(bool.to_string(bool_val))
  io.println(string_val)
  
  // Arithmetic
  let sum = 10 + 5
  let diff = 10 - 5
  let prod = 10 * 5
  let quot = 10 / 5
  let rem = 10 % 3
  
  io.println(int.to_string(sum))
  io.println(int.to_string(diff))
  io.println(int.to_string(prod))
  io.println(int.to_string(quot))
  io.println(int.to_string(rem))
  
  // Float arithmetic
  let fsum = 10.5 +. 5.5
  io.println(float.to_string(fsum))
}