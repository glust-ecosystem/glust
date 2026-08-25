# gleam/bytes_tree

Efficient binary data construction using a tree-of-buffers approach.

## Type

Maps to a `Vec<u8>` internally.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `new` | `() -> BytesTree` | Empty tree |
| `from_bit_array` | `(BitArray) -> BytesTree` | Wrap existing bytes |
| `append` | `(BytesTree, BytesTree) -> BytesTree` | Concatenate trees |
| `prepend` | `(BytesTree, BytesTree) -> BytesTree` | Prepend tree |
| `to_bit_array` | `(BytesTree) -> BitArray` | Convert to bytes |
| `byte_size` | `(BytesTree) -> Int` | Total byte count |
| `inspect` | `(BytesTree) -> BytesTree` | Debug print |

## Example

```gleam
import gleam/bit_array
import gleam/bytes_tree

pub fn main() -> Nil {
  let tree = bytes_tree.from_string("hello")
  let tree = bytes_tree.append(tree, bytes_tree.from_string(" world"))
  let bits = bytes_tree.to_bit_array(tree)
  io.println(bit_array.to_string(bits)) // "hello world"
}
```
