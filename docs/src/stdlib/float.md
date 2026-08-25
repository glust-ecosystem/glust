# gleam/float

Floating-point arithmetic. Maps `Float` to Rust's `f64`.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `add` | `(Float, Float) -> Float` | Addition |
| `subtract` | `(Float, Float) -> Float` | Subtraction |
| `multiply` | `(Float, Float) -> Float` | Multiplication |
| `divide` | `(Float, Float) -> Float` | Division |
| `to_string` | `(Float) -> String` | Convert to string |
| `floor` | `(Float) -> Int` | Round down |
| `ceiling` | `(Float) -> Int` | Round up |
| `round` | `(Float) -> Int` | Round to nearest |
| `truncate` | `(Float) -> Int` | Truncate toward zero |
| `absolute_value` | `(Float) -> Float` | Absolute value |

## Example

```gleam
import gleam/float

pub fn main() -> Nil {
  let pi = 3.14
  let doubled = float.multiply(pi, 2.0)
  io.println(float.to_string(doubled)) // "6.28"
}
```
