// Benchmark 03: Functions and recursion
import gleam/io
import gleam/int

pub fn factorial(n: Int) -> Int {
  case n {
    0 -> 1
    _ -> n * factorial(n - 1)
  }
}

pub fn fibonacci(n: Int) -> Int {
  case n {
    0 -> 0
    1 -> 1
    _ -> fibonacci(n - 1) + fibonacci(n - 2)
  }
}

pub fn sum_range(start: Int, end: Int) -> Int {
  case start > end {
    True -> 0
    False -> start + sum_range(start + 1, end)
  }
}

pub fn main() {
  io.println(int.to_string(factorial(5)))     // 120
  io.println(int.to_string(fibonacci(10)))    // 55
  io.println(int.to_string(sum_range(1, 10))) // 55
}