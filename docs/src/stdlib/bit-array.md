# gleam/bit_array

Binary data operations. Maps `BitArray` to `Vec<u8>` in Rust.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `from_string` | `(String) -> BitArray` | Convert string to bytes |
| `bit_size` | `(BitArray) -> Int` | Size in bits |
| `byte_size` | `(BitArray) -> Int` | Size in bytes |
| `pad_to_bytes` | `(BitArray, Int) -> BitArray` | Pad to byte boundary |
| `append` | `(BitArray, BitArray) -> BitArray` | Concatenate |
| `slice` | `(BitArray, Int, Int) -> BitArray` | Extract sub-range |
| `is_utf8` | `(BitArray) -> Bool` | Check if valid UTF-8 |
| `to_string` | `(BitArray) -> Result(String, Nil)` | Convert to string |
| `concat` | `(List(BitArray)) -> BitArray` | Join list of bit arrays |
| `base64_encode` | `(BitArray, Bool) -> String` | Base64 encode |
| `base64_decode` | `(String) -> Result(BitArray, Nil)` | Base64 decode |
| `base64_url_encode` | `(BitArray, Bool) -> String` | URL-safe base64 encode |
| `base64_url_decode` | `(String) -> Result(BitArray, Nil)` | URL-safe base64 decode |
| `base16_encode` | `(BitArray) -> String` | Hex encode |
| `base16_decode` | `(String) -> Result(BitArray, Nil)` | Hex decode |
| `inspect` | `(BitArray) -> BitArray` | Debug print |
| `compare` | `(BitArray, BitArray) -> gleam/order.Order` | Compare bytes |
| `starts_with` | `(BitArray, BitArray) -> Bool` | Prefix check |

## Example

```gleam
import gleam/bit_array

pub fn main() -> Nil {
  let bits = bit_array.from_string("hello")
  io.println(int.to_string(bit_array.byte_size(bits))) // 5
}
```
