# gleam/option

Optional value handling. The `Option` type is in the Gleam prelude.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `map` | `(Option(a), fn(a) -> b) -> Option(b)` | Transform if present |
| `from_result` | `(Result(a, e)) -> Option(a)` | Convert result to option |
| `then` | `(Option(a), fn(a) -> Option(b)) -> Option(b)` | Chain operations |
| `unwrap` | `(Option(a), a) -> a` | Get value or default |
| `unwrap_or` | `(Option(a), a) -> a` | Get value or default |
| `is_some` | `(Option(a)) -> Bool` | Check if present |
| `is_none` | `(Option(a)) -> Bool` | Check if absent |
| `or` | `(Option(a), Option(a)) -> Option(a)` | First present wins |
| `and` | `(Option(a), Option(b)) -> Option(b)` | Both must be present |
| `flatten` | `(Option(Option(a))) -> Option(a)` | Remove one nesting |
| `value` | `(Option(a), a) -> a` | Get value or default |

## Example

```gleam
import gleam/option.{Some, None}

pub fn main() -> Nil {
  let val = option.unwrap(Some(10), 0)
  io.println(int.to_string(val)) // 10
}
```

**Note**: Use destructured imports (`import gleam/option.{Some, None}`) rather than qualified constructors (`option.Some(10)`) due to a type inference limitation.
