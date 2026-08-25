# gleam/string_tree

Efficient string concatenation using a tree-of-parts approach. Wraps `bytes_tree` internally.

## Type

Maps to a `Vec<String>` internally.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `new` | `() -> StringTree` | Empty tree |
| `from_string` | `(String) -> StringTree` | Wrap existing string |
| `append` | `(StringTree, StringTree) -> StringTree` | Concatenate trees |
| `prepend` | `(StringTree, StringTree) -> StringTree` | Prepend tree |
| `to_string` | `(StringTree) -> String` | Convert to string |
| `byte_size` | `(StringTree) -> Int` | Total byte count |
| `inspect` | `(StringTree) -> StringTree` | Debug print |
| `concat` | `(List(StringTree)) -> StringTree` | Concatenate list |
| `join` | `(List(StringTree), String) -> StringTree` | Join with separator |

## Example

```gleam
import gleam/string_tree

pub fn main() -> Nil {
  let tree = string_tree.from_string("Hello")
  let tree = string_tree.append(tree, string_tree.from_string(", World!"))
  io.println(string_tree.to_string(tree)) // "Hello, World!"
}
```
