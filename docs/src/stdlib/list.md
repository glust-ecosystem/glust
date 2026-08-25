# gleam/list

List operations. Maps `List(a)` to `Vec<T>` in Rust.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `map` | `(List(a), fn(a) -> b) -> List(b)` | Transform each element |
| `filter` | `(List(a), fn(a) -> Bool) -> List(a)` | Keep matching elements |
| `append` | `(List(a), List(a)) -> List(a)` | Concatenate lists |
| `length` | `(List(a)) -> Int` | Number of elements |
| `reverse` | `(List(a)) -> List(a)` | Reverse order |
| `contains` | `(List(a), a) -> Bool` | Check membership |
| `first` | `(List(a)) -> Result(a, Nil)` | First element |
| `fold` | `(List(a), b, fn(b, a) -> b) -> b` | Reduce to single value |
| `each` | `(List(a), fn(a) -> b) -> Nil` | Side effects only |
| `find` | `(List(a), fn(a) -> Bool) -> Result(a, Nil)` | Find first match |
| `drop` | `(List(a), Int) -> List(a)` | Skip first N |
| `take` | `(List(a), Int) -> List(a)` | First N elements |
| `index` | `(List(a), Int) -> Result(a, Nil)` | Element at position |

## Example

```gleam
import gleam/list

pub fn main() -> Nil {
  let nums = [1, 2, 3, 4, 5]
  let doubled = list.map(nums, fn(x) { x * 2 })
  let total = list.fold(nums, 0, fn(acc, x) { acc + x })
}
```
