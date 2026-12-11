import gleam/list
import gleam/option.{type Option, Some, None}
import gleam/string
import gleam/int
import gleam/order.{type Order}

/// BitArrays are a sequence of binary data of any length.
/// The `BitArray` type itself lives in the prelude, as in the standard library.

/// Converts a UTF-8 `String` type into a `BitArray`.
pub fn from_string(x: String) -> BitArray {
  todo
}

/// Returns an integer which is the number of bits in the bit array.
pub fn bit_size(x: BitArray) -> Int {
  todo
}

/// Returns an integer which is the number of bytes in the bit array.
pub fn byte_size(x: BitArray) -> Int {
  todo
}

/// Pads a bit array with zeros so that it is a whole number of bytes.
pub fn pad_to_bytes(x: BitArray) -> BitArray {
  todo
}

/// Creates a new bit array by joining two bit arrays.
pub fn append(to first: BitArray, suffix second: BitArray) -> BitArray {
  concat([first, second])
}

/// Extracts a sub-section of a bit array.
pub fn slice(
  from string: BitArray,
  at position: Int,
  take length: Int,
) -> Result(BitArray, Nil) {
  todo
}

/// Tests to see whether a bit array is valid UTF-8.
pub fn is_utf8(bits: BitArray) -> Bool {
  todo
}

/// Converts a bit array to a string.
/// Returns an error if the bit array is invalid UTF-8 data.
pub fn to_string(bits: BitArray) -> Result(String, Nil) {
  todo
}

/// Creates a new bit array by joining multiple binaries.
pub fn concat(bit_arrays: List(BitArray)) -> BitArray {
  todo
}

/// Encodes a BitArray into a base 64 encoded string.
pub fn base64_encode(input: BitArray, padding: Bool) -> String {
  todo
}

/// Decodes a base 64 encoded string into a `BitArray`.
pub fn base64_decode(encoded: String) -> Result(BitArray, Nil) {
  todo
}

/// Encodes a `BitArray` into a base 64 encoded string with URL and filename safe alphabet.
pub fn base64_url_encode(input: BitArray, padding: Bool) -> String {
  todo
}

/// Decodes a base 64 encoded string with URL and filename safe alphabet into a `BitArray`.
pub fn base64_url_decode(encoded: String) -> Result(BitArray, Nil) {
  todo
}

/// Encodes a `BitArray` into a base 16 encoded string.
pub fn base16_encode(input: BitArray) -> String {
  todo
}

/// Decodes a base 16 encoded string into a `BitArray`.
pub fn base16_decode(input: String) -> Result(BitArray, Nil) {
  todo
}

/// Converts a bit array to a string containing the decimal value of each byte.
pub fn inspect(input: BitArray) -> String {
  todo
}

/// Compare two bit arrays as sequences of bytes.
pub fn compare(a: BitArray, with b: BitArray) -> Order {
  todo
}

/// Checks whether the first `BitArray` starts with the second one.
pub fn starts_with(bits: BitArray, prefix: BitArray) -> Bool {
  todo
}