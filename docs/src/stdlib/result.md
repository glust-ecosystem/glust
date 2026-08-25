# gleam/result

Success/error value handling.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `map` | `(Result(a, e), fn(a) -> b) -> Result(b, e)` | Transform success value |
| `map_error` | `(Result(a, e), fn(e) -> f) -> Result(a, f)` | Transform error value |
| `then` | `(Result(a, e), fn(a) -> Result(b, e)) -> Result(b, e)` | Chain operations |
| `unwrap` | `(Result(a, e), a) -> a` | Get value or default |
| `unwrap_or` | `(Result(a, e), a) -> a` | Get value or default |
| `or` | `(Result(a, e), Result(a, e)) -> Result(a, e)` | First success wins |
| `and` | `(Result(a, e), Result(b, e)) -> Result(b, e)` | Both must succeed |
| `is_ok` | `(Result(a, e)) -> Bool` | Check if success |
| `is_error` | `(Result(a, e)) -> Bool` | Check if error |
| `replace` | `(Result(a, e), b) -> Result(b, e)` | Replace success value |
| `map2` | `(Result(a, e), Result(b, e), fn(a, b) -> c) -> Result(c, e)` | Combine two results |

## Example

```gleam
import gleam/result

pub fn main() -> Nil {
  let ok_val = result.unwrap(Ok(42), 0)
  io.println(int.to_string(ok_val)) // 42
}
```
