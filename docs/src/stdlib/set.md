# gleam/set

Unique element set. Maps to `Vec<K>` in Rust (insertion-ordered).

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `new` | `() -> Set(a)` | Empty set |
| `insert` | `(Set(a), a) -> Set(a)` | Add element |
| `contains` | `(Set(a), a) -> Bool` | Check membership |
| `delete` | `(Set(a), a) -> Set(a)` | Remove element |
| `to_list` | `(Set(a)) -> List(a)` | Convert to list |
| `from_list` | `(List(a)) -> Set(a)` | Build from list |
| `size` | `(Set(a)) -> Int` | Number of elements |
| `fold` | `(Set(a), s, fn(s, a) -> s) -> s` | Fold over elements |
| `any` | `(Set(a), fn(a) -> Bool) -> Bool` | Check if any element matches |
| `all` | `(Set(a), fn(a) -> Bool) -> Bool` | Check if all elements match |
| `map` | `(Set(a), fn(a) -> b) -> Set(b)` | Transform elements |
| `filter` | `(Set(a), fn(a) -> Bool) -> Set(a)` | Keep matching elements |
| `take` | `(Set(a), List(a)) -> Set(a)` | Keep only given elements |
| `drop` | `(Set(a), List(a)) -> Set(a)` | Remove given elements |
| `union` | `(Set(a), Set(a)) -> Set(a)` | Set union |
| `intersection` | `(Set(a), Set(a)) -> Set(a)` | Set intersection |
| `difference` | `(Set(a), Set(a)) -> Set(a)` | Elements in A but not B |
| `is_subset` | `(Set(a), Set(a)) -> Bool` | Check subset relation |
| `is_disjoint` | `(Set(a), Set(a)) -> Bool` | Check no common elements |
| `symmetric_difference` | `(Set(a), Set(a)) -> Set(a)` | Elements in exactly one set |

## Example

```gleam
import gleam/set

pub fn main() -> Nil {
  let s = set.new()
  let s = set.insert(s, 1)
  let s = set.insert(s, 2)
  let s = set.insert(s, 3)
  io.println(int.to_string(set.size(s))) // 3
}
```
