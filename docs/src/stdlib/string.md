# gleam/string

String manipulation operations.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `concat` | `(List(String)) -> String` | Join strings |
| `length` | `(String) -> Int` | Character count |
| `byte_size` | `(String) -> Int` | Byte count |
| `is_empty` | `(String) -> Bool` | Check if empty |
| `starts_with` | `(String, String) -> Bool` | Prefix check |
| `ends_with` | `(String, String) -> Bool` | Suffix check |
| `contains` | `(String, String) -> Bool` | Substring check |
| `trim` | `(String) -> String` | Remove surrounding whitespace |
| `trim_start` | `(String) -> String` | Remove leading whitespace |
| `trim_end` | `(String) -> String` | Remove trailing whitespace |
| `replace` | `(String, String, String) -> String` | Replace all occurrences |
| `split` | `(String, String) -> List(String)` | Split by delimiter |
| `uppercase` | `(String) -> String` | Convert to uppercase |
| `lowercase` | `(String) -> String` | Convert to lowercase |
| `reverse` | `(String) -> String` | Reverse characters |
| `at` | `(String, Int) -> String` | Character at index |
| `substring` | `(String, Int, Int) -> String` | Extract substring |

## Example

```gleam
import gleam/string

pub fn main() -> Nil {
  let greeting = string.concat(["Hello, ", "World!"])
  io.println(greeting)
}
```
