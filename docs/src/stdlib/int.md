# gleam/int

Integer arithmetic and conversions. Maps `Int` to Rust's `i64`.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `add` | `(Int, Int) -> Int` | Addition |
| `subtract` | `(Int, Int) -> Int` | Subtraction |
| `multiply` | `(Int, Int) -> Int` | Multiplication |
| `divide` | `(Int, Int) -> Result(Int, Nil)` | Division (errors on zero) |
| `remainder` | `(Int, Int) -> Result(Int, Nil)` | Modulo (errors on zero) |
| `to_string` | `(Int) -> String` | Convert to decimal string |
| `to_float` | `(Int) -> Float` | Convert to floating-point |
| `absolute_value` | `(Int) -> Int` | Absolute value |
| `min` | `(Int, Int) -> Int` | Minimum of two values |
| `max` | `(Int, Int) -> Int` | Maximum of two values |
| `clamp` | `(Int, Int, Int) -> Int` | Clamp to range |
| `parse` | `(String) -> Result(Int, Nil)` | Parse from string |
| `power` | `(Int, Int) -> Result(Float, Nil)` | Exponentiation |
| `random` | `() -> Int` | Random integer |
| `digits` | `(Int) -> List(Int)` | Extract decimal digits |
| `undigits` | `(List(Int)) -> Result(Int, Nil)` | Digits to integer |
| `to_base` | `(Int, Int) -> String` | Convert to arbitrary base |
| `byte_size` | `(Int) -> Int` | Size in bytes |
| `bit_size` | `(Int) -> Int` | Size in bits |

## Example

```gleam
import gleam/int

pub fn main() -> Nil {
  let sum = int.add(10, 20)
  let rem = int.remainder(10, 3)
  case rem {
    Ok(r) -> io.println(int.to_string(r))
    Error(_) -> io.println("division by zero")
  }
}
```
