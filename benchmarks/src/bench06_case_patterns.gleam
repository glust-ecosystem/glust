// Benchmark 06: Case expressions and pattern matching
import gleam/io
import gleam/int
import gleam/string
import gleam/result
import gleam/option

pub type Result(a, e) {
  Ok(a)
  Error(e)
}

pub type Option(a) {
  Some(a)
  None
}

pub fn divide(a: Int, b: Int) -> Result(Int, String) {
  case b == 0 {
    True -> Error("division by zero")
    False -> Ok(a / b)
  }
}

pub fn parse_int(s: String) -> Result(Int, String) {
  // Simplified - in real code would use int.parse
  case s == "42" {
    True -> Ok(42)
    False -> Error("not a number")
  }
}

pub fn main() {
  // Basic case
  let x = 42
  let result = case x {
    0 -> "zero"
    1 -> "one"
    42 -> "the answer"
    _ -> "other: " <> int.to_string(x)
  }
  io.println(result)
  
  // Case on Result
  let div_result = divide(10, 2)
  let div_msg = case div_result {
    Ok(val) -> "result: " <> int.to_string(val)
    Error(msg) -> "error: " <> msg
  }
  io.println(div_msg)
  
  let div_error = divide(10, 0)
  let err_msg = case div_error {
    Ok(val) -> "result: " <> int.to_string(val)
    Error(msg) -> "error: " <> msg
  }
  io.println(err_msg)
  
  // Nested case
  let parse_result = parse_int("42")
  let final_result = case parse_result {
    Ok(num) -> case num > 0 {
      True -> "positive: " <> int.to_string(num)
      False -> "non-positive: " <> int.to_string(num)
    }
    Error(msg) -> "parse error: " <> msg
  }
  io.println(final_result)
  
  // Case with guards
  let classify = fn(n: Int) {
    case n {
      n if n < 0 -> "negative"
      0 -> "zero"
      n if n < 10 -> "small positive"
      n if n < 100 -> "medium positive"
      _ -> "large positive"
    }
  }
  
  io.println(classify(-5))
  io.println(classify(0))
  io.println(classify(5))
  io.println(classify(50))
  io.println(classify(200))
}