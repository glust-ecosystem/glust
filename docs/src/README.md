# Glust Documentation

> **Glust** — A Rust-native transpiler that compiles pure Gleam to idiomatic Rust, reusing the upstream Gleam compiler (`gleam-core`) for parsing and type analysis.

---

## What is Glust?

Glust transpiles Gleam source code to idiomatic Rust by reusing the upstream Gleam compiler (`gleam-core`) for parsing and type analysis. The generated Rust code is fully typed, memory-safe, and integrates with the Rust ecosystem (Cargo, crates.io, rust-analyzer).

### Key Properties

| Property | Description |
|---|---|
| **Target** | Rust (2021 edition) |
| **Source** | Pure Gleam (no Erlang/JS externals) |
| **Type Safety** | Full — reuses gleam-core type checker |
| **Build System** | Cargo (generates `.glust/` Cargo package) |
| **Stdlib** | Hand-written Rust implementations of `gleam/*` |
| **Testing** | Compile-gate: every fixture must pass `cargo check` |

---

## Quick Example

**Gleam** (`src/main.gleam`):
```gleam
pub fn main() {
  let numbers = [1, 2, 3, 4, 5]
  let doubled = list.map(numbers, fn(x) { x * 2 })
  io.println(int.to_string(list.fold(doubled, 0, fn(acc, x) { acc + x })))
}
```

**Generated Rust** (simplified):
```rust
pub fn main() -> () {
    let numbers = vec![1i64, 2, 3, 4, 5];
    let doubled = list::map(numbers.clone(), |x: i64| x * 2);
    io::println(int::to_string(list::fold(
        doubled.clone(),
        0i64,
        |acc: i64, x: i64| acc + x
    )))
}
```

---

## Milestones

| Milestone | Status | Description |
|---|---|---|
| **M1** | ✅ Complete | Untyped AST → Rust (literals, functions, types, pipes, case, constants) |
| **M2** | ✅ Complete | Typed pipeline (inference, unannotated fns, generics, cross-module, opaque types, bit arrays) |
| **M3** | 🟡 In Progress | FFI system (`@external`, `@glust.port`, glust.toml, glust-ports registry) |
| **M4** | ✅ Complete | WASM backend (`wasm_encoder`, WASI stdlib bridge via `glust-wasi`) |

---

## Quick Links

- [Quick Start](quick-start.md) — Install and run your first transpilation
- [Architecture](architecture.md) — High-level design and data flow
- [CLI Reference](cli/parse.md) — `glust parse` and `glust build`
- [Stdlib Bridge](stdlib/overview.md) — Available `gleam/*` modules
- [WASM Backend](wasm/overview.md) — WebAssembly compilation

---

## License

MIT License - Copyright (c) 2026 Antonio Ognio

Made with ❤️ from 🇵🇪. El Perú es clave 🔑.