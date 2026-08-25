# Adding Stdlib Modules

Guide for adding new Gleam standard library modules to Glust.

## Architecture

Each stdlib module has two files:

### 1. Gleam Declaration (`src/gleam/<name>.gleam`)

Contains type signatures only (bodies are `todo`). Used by the upstream Gleam compiler to build `ModuleInterface` records for type checking.

```gleam
// crates/glust-stdlib/src/gleam/example.gleam
pub fn my_function(arg: Type) -> ReturnType {
  todo
}
```

**Rules:**
- Bodies must be `todo` (they're never executed)
- Use Gleam's type syntax, not Rust's
- Generic types use lowercase letters: `fn(a) -> b`
- Prelude types (`Option`, `Result`, `List`, etc.) are available without import
- **Avoid reserved keywords** as parameter names (e.g., `override`, `type`, `fn`, `let`, `case`, `if`, `else`, `use`, `import`, `pub`, `as`, `assert`, `panic`, `todo`, `echo`, `external`, `target`, `gleam`, `nil`, `true`, `false`)

### 2. Rust Implementation (`src/gleam_<name>.rs`)

Hand-written Rust that provides the actual runtime behavior. Copied verbatim into generated crates.

```rust
// crates/glust-stdlib/src/gleam_example.rs
pub fn my_function(arg: RustType) -> RustReturnType {
    // implementation
}
```

**Rules:**
- Functions must be **free functions** (not methods on a struct)
- Use `impl Fn(...)` for higher-order parameters
- Types map as: `Int`→`i64`, `Float`→`f64`, `String`→`String`, `Bool`→`bool`, `Nil`→`()`, `List(a)`→`Vec<T>`, `Result(a, e)`→`Result<T, E>`, `Option(a)`→`Option<T>`, `BitArray`→`Vec<u8>`
- Generic functions should use bounded type parameters where needed

### 3. Register in `lib.rs`

Add the module declaration to `crates/glust-stdlib/src/lib.rs`:

```rust
pub mod gleam_example;
```

## Type Mapping Reference

| Gleam | Rust | Notes |
|-------|------|-------|
| `Int` | `i64` | 64-bit signed |
| `Float` | `f64` | 64-bit float |
| `String` | `String` | UTF-8 owned |
| `Bool` | `bool` | |
| `Nil` | `()` | Unit type |
| `List(a)` | `Vec<T>` | |
| `Result(a, e)` | `Result<T, E>` | |
| `Option(a)` | `Option<T>` | |
| `BitArray` | `Vec<u8>` | |
| `Dict(k, v)` | `Vec<(K, V)>` | Insertion-ordered |
| `Set(a)` | `Vec<K>` | Insertion-ordered |
| `fn(a) -> b` | `impl Fn(A) -> B` | For function parameters |
| `#(a, b)` | `(A, B)` | Tuples |

## Testing

After adding a module:

1. `cargo build -p glust-stdlib` — Verify Rust compiles
2. `cargo test -p glust-parser -- infers_stdlib` — Verify Gleam declarations parse
3. `cargo test -p glust-codegen` — Verify codegen still works
4. Create a test fixture in `crates/glust-codegen/tests/fixtures_stdlib/` that imports and uses the new module
5. `cargo test -p glust-codegen` — Verify fixture compiles

## Common Pitfalls

1. **Reserved keywords**: Don't use `override`, `type`, `fn`, `let`, `case`, etc. as parameter names in Gleam declarations
2. **Abstract types**: Gleam `pub type Dict(key, value)` without constructors creates an abstract type. The Rust side should use type aliases (`pub type Dict<K, V> = Vec<(K, V)>`) and free functions
3. **Generic inference**: If a function has generic type parameters that Rust can't infer (like `Result<T, E>` where `E` is unconstrained), the codegen may need type annotations
4. **Qualified constructors**: `option.Some(10)` doesn't work through the type inference pipeline. Users must use destructured imports: `import gleam/option.{Some}`
