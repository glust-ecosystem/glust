# gleam/dict

Key-value dictionary. Maps to `Vec<(K, V)>` in Rust (insertion-ordered).

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `new` | `() -> Dict(k, v)` | Empty dictionary |
| `insert` | `(Dict(k, v), k, v) -> Dict(k, v)` | Add or update entry |
| `get` | `(Dict(k, v), k) -> Result(v, Nil)` | Look up value |
| `keys` | `(Dict(k, v)) -> List(k)` | All keys |
| `values` | `(Dict(k, v)) -> List(v)` | All values |
| `size` | `(Dict(k, v)) -> Int` | Number of entries |
| `to_list` | `(Dict(k, v)) -> List(#(k, v))` | Convert to list of pairs |
| `from_list` | `(List(#(k, v))) -> Dict(k, v)` | Build from list |
| `has_key` | `(Dict(k, v), k) -> Bool` | Check if key exists |
| `delete` | `(Dict(k, v), k) -> Dict(k, v)` | Remove entry |
| `merge` | `(Dict(k, v), Dict(k, v)) -> Dict(k, v)` | Merge two dicts |
| `fold` | `(Dict(k, v), s, fn(s, k, v) -> s) -> s` | Fold over entries |
| `map_values` | `(Dict(k, v), fn(k, v) -> b) -> Dict(k, b)` | Transform values |
| `filter` | `(Dict(k, v), fn(k, v) -> Bool) -> Dict(k, v)` | Keep matching entries |
| `take` | `(Dict(k, v), List(k)) -> Dict(k, v)` | Keep only given keys |
| `drop` | `(Dict(k, v), List(k)) -> Dict(k, v)` | Remove given keys |
| `flip` | `(Dict(k, v)) -> Dict(v, k)` | Swap keys and values |
| `any` | `(Dict(k, v), fn(k, v) -> Bool) -> Bool` | Check if any entry matches |
| `all` | `(Dict(k, v), fn(k, v) -> Bool) -> Bool` | Check if all entries match |
| `singleton` | `(k, v) -> Dict(k, v)` | Single-entry dict |

## Example

```gleam
import gleam/dict

pub fn main() -> Nil {
  let d = dict.new()
  let d = dict.insert(d, "one", 1)
  let d = dict.insert(d, "two", 2)
  io.println(int.to_string(dict.size(d))) // 2
}
```
