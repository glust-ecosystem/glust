# Quick Start

## Prerequisites

- Rust 1.75+ (stable)
- Cargo
- Git

## Installation

```bash
git clone https://github.com/glust-ecosystem/glust
cd glust
cargo install --path crates/glust-cli
```

## Your First Transpilation

Create a Gleam file:

```bash
mkdir -p my_project/src
cat > my_project/src/main.gleam << 'EOF'
pub fn main() {
  io.println("Hello from Glust!")
}
EOF
```

Transpile and run:

```bash
cd my_project
glust build
# or for release:
glust build --release
```

The generated Rust code lives in `.glust/`:

```bash
cd .glust
cargo run
# Output: Hello from Glust!
```

---

## Project Structure

```
my_project/
├── gleam.toml          # Gleam package config (optional)
├── src/
│   └── main.gleam
└── .glust/             # Generated Cargo package (created by glust build)
    ├── Cargo.toml
    ├── Cargo.lock
    ├── src/
    │   ├── lib.rs
    │   ├── main.rs
    │   └── gleam_list.rs   # Stdlib bridge
    └── ...
```

---

## CLI Commands

| Command | Description |
|---|---|
| `glust parse <file.gleam>` | Parse and emit untyped Rust to stdout |
| `glust build [--path PATH] [--release]` | Transpile entire package to `.glust/` and run `cargo check`/`build` |
| `glust parse --help` | Show parse options |
| `glust build --help` | Show build options |

---

## Using the Stdlib

Import Gleam stdlib modules normally — they're mapped to the Rust bridge:

```gleam
import gleam/list
import gleam/option.{type Option, Some, None}
import gleam/result
import gleam/int
import gleam/string

pub fn process(items: List(Int)) -> Option(Int) {
  list.fold(items, 0, fn(acc, x) { acc + x })
  |> result.from_ok
  |> option.from_result
}
```

Available modules:
- `gleam/list` — list operations
- `gleam/result` — `Result` type and helpers
- `gleam/option` — `Option` type and helpers
- `gleam/int` — integer operations
- `gleam/float` — floating-point operations
- `gleam/string` — string operations
- `gleam/io` — I/O (println, print, debug)
- `gleam/bool` — boolean operations
- `gleam/bit_array` — binary data

---

## Next Steps

- [Architecture](architecture.md) — Understand the transpilation pipeline
- [CLI Reference](cli/parse.md) — Full CLI documentation
- [Stdlib Bridge](stdlib/overview.md) — Available modules and functions