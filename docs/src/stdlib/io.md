# gleam/io

I/O operations. Maps to `eprintln!` / `print!` in Rust.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `println` | `(String) -> Nil` | Print line to stderr |
| `print` | `(String) -> Nil` | Print to stderr (no newline) |
| `debug` | `(a) -> a` | Print debug representation |

## Example

```gleam
import gleam/io

pub fn main() -> Nil {
  io.println("Hello!")
  let x = io.debug(42)
}
```
