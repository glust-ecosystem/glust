# gleam/bool

Boolean logic operations.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `guard` | `(Bool, fn() -> a, fn() -> a) -> a` | Conditional execution |
| `to_string` | `(Bool) -> String` | Convert to "True"/"False" |
| `negate` | `(Bool) -> Bool` | Logical NOT |

## Example

```gleam
import gleam/bool

pub fn main() -> Nil {
  let is_true = bool.negate(False)
  io.println(bool.to_string(is_true)) // "True"
}
```
