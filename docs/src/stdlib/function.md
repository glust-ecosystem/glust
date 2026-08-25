# gleam/function

Function utilities and combinators.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `identity` | `(a) -> a` | Return input unchanged |
| `compose` | `(fn(a) -> b, fn(b) -> c) -> fn(a) -> c` | Compose two functions |
| `constant` | `(a) -> fn(b) -> a` | Always return the same value |
| `flip` | `(fn(a, b) -> c) -> fn(b, a) -> c` | Swap argument order |
| `negate` | `(fn(a) -> Bool) -> fn(a) -> Bool` | Negate predicate |
| `tap` | `(a, fn(a) -> b) -> a` | Side effect, return original |
| `apply` | `(a, fn(a) -> b) -> b` | Apply function to value |
| `once` | `(fn(a) -> b) -> fn(a) -> b` | Mark as called once |

## Example

```gleam
import gleam/function

pub fn main() -> Nil {
  let ident = function.identity(42)
  io.println(int.to_string(ident)) // 42

  let add_one = fn(x) { x + 1 }
  let double = fn(x) { x * 2 }
  let add_one_then_double = function.compose(add_one, double)
  io.println(int.to_string(add_one_then_double(3))) // 8
}
```
