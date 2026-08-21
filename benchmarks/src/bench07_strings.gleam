// Benchmark 07: String operations
import gleam/io
import gleam/string
import gleam/int
import gleam/bool
import gleam/list

pub fn main() {
  let s1 = "hello"
  let s2 = "world"
  
  // Concatenation
  let combined = s1 <> " " <> s2
  io.println("combined: " <> combined)
  
  // Length
  io.println("length: " <> int.to_string(string.length(combined)))
  
  // Case
  io.println("upper: " <> string.uppercase(combined))
  io.println("lower: " <> string.lowercase(combined))
  
  // Substring/trim
  let padded = "  hello world  "
  io.println("trimmed: '" <> string.trim(combined) <> "'")
  io.println("trim_left: '" <> string.trim_start(padded) <> "'")
  io.println("trim_right: '" <> string.trim_end(padded) <> "'")
  
  // Replace
  let replaced = string.replace(combined, "world", "Gleam")
  io.println("replaced: " <> replaced)
  
  // Split
  let parts = string.split(combined, " ")
  io.println("parts: " <> string.join(parts, ", "))
  
  // Contains/starts_with/ends_with
  io.println("contains 'world': " <> bool.to_string(string.contains(combined, "world")))
  io.println("starts with 'hello': " <> bool.to_string(string.starts_with(combined, "hello")))
  io.println("ends with 'world': " <> bool.to_string(string.ends_with(combined, "world")))
  
  // Int to string / string to int
  let num_str = int.to_string(42)
  io.println("int to string: " <> num_str)
  
  // String repeat
  let repeated = string.repeat("ab", 3)
  io.println("repeated: " <> repeated)
  
  // Reverse
  io.println("reversed: " <> string.reverse("hello"))
}