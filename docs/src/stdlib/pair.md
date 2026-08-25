# gleam/pair

Two-element tuple utility type.

## Type

```gleam
pub type Pair(a, b) {
  Pair(first: a, second: b)
}
```

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `new` | `(a, b) -> Pair(a, b)` | Create a pair |
| `first` | `(Pair(a, b)) -> a` | Get first element |
| `second` | `(Pair(a, b)) -> b` | Get second element |
| `swap` | `(Pair(a, b)) -> Pair(b, a)` | Swap elements |
| `map_first` | `(Pair(a, b), fn(a) -> c) -> Pair(c, b)` | Transform first |
| `map_second` | `(Pair(a, b), fn(b) -> c) -> Pair(a, c)` | Transform second |
| `map_both` | `(Pair(a, b), fn(a) -> c, fn(b) -> d) -> Pair(c, d)` | Transform both |
| `fold` | `(Pair(a, b), fn(a, b) -> c) -> c` | Reduce to single value |
| `from` | `(a, b) -> Pair(a, b)` | Create (alias for new) |
| `inspect` | `(Pair(a, b), String) -> Pair(a, b)` | Debug print |

## Example

```gleam
import gleam/pair

pub fn main() -> Nil {
  let p = pair.new(1, "hello")
  io.println(int.to_string(pair.first(p)))  // 1
  io.println(pair.second(p))                 // hello
}
```
