// Benchmark 10: Bit arrays
import gleam/io
import gleam/int
import gleam/bit_array

pub fn main() {
  // Create bit arrays
  let bits1 = <<1, 2, 3>>
  let bits2 = <<4, 5, 6>>
  
  // Concatenation
  let combined = bit_array.concat([bits1, bits2])
  io.println("combined length: " <> int.to_string(bit_array.byte_size(combined)))
  
  // Slice
  case bit_array.slice(combined, 1, 4) {
    Ok(sliced) -> io.println("sliced length: " <> int.to_string(bit_array.byte_size(sliced)))
    Error(_) -> io.println("sliced error")
  }
  
  // Length
  io.println("length bits1: " <> int.to_string(bit_array.byte_size(bits1)))
  
  // To string (if valid UTF-8)
  let utf8_bits = <<"hello">>
  case bit_array.to_string(utf8_bits) {
    Ok(s) -> io.println("utf8 to string: " <> s)
    Error(_) -> io.println("utf8 to string: error")
  }
  
// From string
  let from_str_result = bit_array.from_string("hello")
  let bits = case from_str_result {
    Ok(bits) -> bits
    Error(_) -> panic as "from string error"
  }
  io.println("from string length: " <> int.to_string(bit_array.byte_size(bits)))
  
  // Bit operations
  let slice1_result = bit_array.slice(<<1, 2, 3, 4, 5>>, 0, 3)
  let slice1 = case slice1_result {
    Ok(slice1) -> slice1
    Error(_) -> panic as "slice1 error"
  }
  io.println("slice1 len: " <> int.to_string(bit_array.byte_size(slice1)))
  
  let slice2_result = bit_array.slice(<<1, 2, 3, 4, 5>>, 2, 3)
  let slice2 = case slice2_result {
    Ok(slice2) -> slice2
    Error(_) -> panic as "slice2 error"
  }
  io.println("slice2 len: " <> int.to_string(bit_array.byte_size(slice2)))
  
  // Bit size
  let single_byte = <<255>>
  io.println("bit size: " <> int.to_string(bit_array.bit_size(single_byte)))
  io.println("byte size: " <> int.to_string(bit_array.byte_size(single_byte)))
  
  // Pattern matching on bit arrays
  let pattern_match = fn(bits: BitArray) {
    case bits {
      <<>> -> "empty"
      <<head, rest:bits>> -> "head: " <> int.to_string(head) <> ", rest len: " <> int.to_string(bit_array.byte_size(rest))
      _ -> "other"
    }
  }
  
  io.println(pattern_match(<<>>))
  io.println(pattern_match(<<1, 2, 3>>))
}