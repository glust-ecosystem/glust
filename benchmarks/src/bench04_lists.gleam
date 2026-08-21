// Benchmark 04: Lists and list operations
import gleam/io
import gleam/int
import gleam/list
import gleam/bool
import gleam/string

pub fn main() {
  let numbers = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
  
  // Map
  let doubled = list.map(numbers, fn(x) { x * 2 })
  io.println("doubled: " <> string.join(doubled, ", "))
  
  // Filter
  let evens = list.filter(numbers, fn(x) { x % 2 == 0 })
  io.println("evens: " <> string.join(evens, ", "))
  
  // Fold
  let sum = list.fold(numbers, 0, fn(acc, x) { acc + x })
  io.println("sum: " <> int.to_string(sum))
  
  // Length
  io.println("length: " <> int.to_string(list.length(numbers)))
  
  // Reverse
  let reversed = list.reverse(numbers)
  io.println("reversed: " <> string.join(reversed, ", "))
  
  // Take/Drop
  let first_three = list.take(numbers, 3)
  let rest = list.drop(numbers, 3)
  io.println("first_three: " <> string.join(first_three, ", "))
  io.println("rest: " <> string.join(rest, ", "))
  
  // Append
  let more = [11, 12, 13]
  let combined = list.append(numbers, more)
  io.println("combined: " <> string.join(list.map(combined, fn(x) { int.to_string(x) }), ", "))
  
  // Contains
  io.println("contains 5: " <> bool.to_string(list.contains(numbers, 5)))
  io.println("contains 20: " <> bool.to_string(list.contains(numbers, 20)))
  
  // Find
  let found = list.find(numbers, fn(x) { x > 5 })
  case found {
    Ok(val) -> io.println("first > 5: " <> int.to_string(val))
    Error(_) -> io.println("not found")
  }
}