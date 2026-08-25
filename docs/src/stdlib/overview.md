# Stdlib Bridge

Glust provides hand-written Rust implementations of Gleam's standard library modules. Each module has two layers:

1. **Gleam declarations** (`crates/glust-stdlib/src/gleam/<name>.gleam`) — type signatures only (bodies are `todo`), used to build `ModuleInterface` records for the type checker.
2. **Rust implementations** (`crates/glust-stdlib/src/gleam_<name>.rs`) — copied into the generated crate as `mod gleam_<name>;`.

## Type Mapping

| Gleam Type | Rust Type |
|------------|-----------|
| `Int` | `i64` |
| `Float` | `f64` |
| `String` | `String` |
| `Bool` | `bool` |
| `Nil` | `()` |
| `List(a)` | `Vec<T>` |
| `Result(a, e)` | `Result<T, E>` |
| `Option(a)` | `Option<T>` |
| `BitArray` | `Vec<u8>` |
| `Dict(k, v)` | `Vec<(K, V)>` |
| `Set(a)` | `Vec<K>` |
| Higher-order params | `impl Fn(...)` |

## Available Modules

### Core Types

| Module | Description | Functions |
|--------|-------------|-----------|
| [`gleam/int`](int.md) | Integer arithmetic and conversions | add, subtract, multiply, divide, remainder, to_string, to_float, min, max, clamp, absolute_value, parse, power, digits, undigits, to_base, byte_size, bit_size |
| [`gleam/float`](float.md) | Floating-point arithmetic | add, subtract, multiply, divide, to_string, floor, ceiling, round, truncate, absolute_value |
| [`gleam/string`](string.md) | String operations | concat, length, byte_size, is_empty, starts_with, ends_with, contains, trim, trim_start, trim_end, replace, split, uppercase, lowercase, reverse, at, substring |
| [`gleam/bool`](bool.md) | Boolean logic | guard, to_string, negate |
| [`gleam/bit_array`](bit-array.md) | Binary data | from_string, bit_size, byte_size, pad_to_bytes, append, slice, is_utf8, to_string, concat, base64_encode, base64_decode, base64_url_encode, base64_url_decode, base16_encode, base16_decode, inspect, compare, starts_with |
| [`gleam/io`](io.md) | I/O operations | println, print, debug |

### Collections

| Module | Description | Functions |
|--------|-------------|-----------|
| [`gleam/list`](list.md) | List operations | map, filter, append, length, reverse, contains, first, fold, each, find, drop, take, index |
| [`gleam/dict`](dict.md) | Key-value dictionary | new, insert, get, keys, values, size, to_list, from_list, has_key, delete, merge, fold, map_values, filter, take, drop, flip, any, all, singleton |
| [`gleam/set`](set.md) | Unique element set | new, insert, contains, delete, to_list, from_list, size, fold, any, all, map, filter, take, drop, union, intersection, difference, is_subset, is_disjoint, symmetric_difference |

### Data Structures

| Module | Description | Functions |
|--------|-------------|-----------|
| [`gleam/option`](option.md) | Optional values | map, from_result, then, unwrap, unwrap_or, is_some, is_none, or, and, flatten, value |
| [`gleam/result`](result.md) | Success/error values | map, map_error, then, unwrap, unwrap_or, or, and, is_ok, is_error, replace, map2 |
| [`gleam/order`](order.md) | Comparison ordering | compare, negate, to_int, from_int, inverse, max, min |
| [`gleam/pair`](pair.md) | Two-element tuple | new, first, second, swap, map_first, map_second, map_both, fold, from, inspect |
| [`gleam/function`](function.md) | Function utilities | identity, compose, constant, flip, negate, tap, apply, once |
| [`gleam/bytes_tree`](bytes-tree.md) | Efficient binary construction | new, from_bit_array, append, prepend, to_bit_array, byte_size, inspect |
| [`gleam/string_tree`](string-tree.md) | Efficient string concatenation | new, from_string, append, prepend, to_string, byte_size, inspect, concat, join |

## How It Works

1. `infer_stdlib()` reads all `.gleam` files from `crates/glust-stdlib/src/gleam/`, parses and type-checks them via the upstream Gleam compiler.
2. `infer_stdlib_interfaces()` extracts `ModuleInterface` records from the typed modules.
3. User code is type-checked against these interfaces (`infer_package_with()`).
4. During codegen, stdlib imports (`gleam/list`) become `use crate::gleam_list as list;`.
5. `glust build` copies the hand-written `.rs` files into the generated crate.

## Limitations

- **Qualified constructors**: `option.Some(10)` doesn't work through the type inference pipeline. Use destructured imports: `import gleam/option.{Some}`.
- **No `gleam/dynamic`**: Runtime type representation is not bridged (tightly coupled to Erlang/JS runtime).
- **No `gleam/uri`**: URI parsing not yet implemented.
- **No `gleam/http`, `gleam/json`**: These are separate packages, not part of the stdlib.
