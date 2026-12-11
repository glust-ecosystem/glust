import gleam/bit_array
import gleam/list
import gleam/option
import gleam/order
import gleam/string
import gleam/string_tree

pub fn labelled(line: String) -> List(String) {
  let cleaned = string.replace(in: line, each: "-", with: " ")
  case string.contains(does: cleaned, contain: " ") {
    True -> string.split(cleaned, on: " ")
    False -> [cleaned]
  }
}

pub fn codepoints(text: String) -> Int {
  let points = string.to_utf_codepoints(text)
  let total = list.fold(points, 0, fn(acc, cp) { acc + string.utf_codepoint_to_int(cp) })
  case string.utf_codepoint(total) {
    Ok(cp) -> string.utf_codepoint_to_int(cp) + string.length(string.from_utf_codepoints(points))
    Error(Nil) -> 0
  }
}

pub fn optional(text: String) -> Bool {
  case string.to_option(text) {
    option.Some(_) -> True
    option.None -> False
  }
}

pub fn shout(tree: string_tree.StringTree) -> List(string_tree.StringTree) {
  string_tree.uppercase(tree)
  |> string_tree.replace(each: "A", with: "4")
  |> string_tree.reverse
  |> string_tree.lowercase
  |> string_tree.split(on: ",")
}

pub fn same(a: string_tree.StringTree, b: string_tree.StringTree) -> Bool {
  string_tree.is_equal(a, b)
}

pub fn decoded(bits: BitArray) -> Result(String, Nil) {
  case bit_array.slice(from: bits, at: 0, take: 2) {
    Ok(head) -> bit_array.to_string(head)
    Error(Nil) -> bit_array.base64_decode("aGk") |> result_to_text
  }
}

fn result_to_text(bits: Result(BitArray, Nil)) -> Result(String, Nil) {
  case bits {
    Ok(b) -> bit_array.to_string(b)
    Error(Nil) -> bit_array.base16_decode("41") |> result_to_text
  }
}

pub fn ordered(a: BitArray, b: BitArray) -> Bool {
  bit_array.compare(a, with: b) == order.Lt
}
