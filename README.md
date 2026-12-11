# Glust

**Glust is a blast! Compile your Gleam code into native binaries and kick some ass!**

> **Glust** — a Rust-native transpiler that compiles pure Gleam to idiomatic
> Rust, reusing the upstream Gleam compiler (`gleam-core`) for parsing and type
> analysis.

Gleam source in, real Cargo packages out: fully typed, memory-safe Rust that
integrates with crates.io, rust-analyzer, and everything else in the Rust
ecosystem.

| Property | Description |
|---|---|
| **Source** | Pure Gleam |
| **Target** | Rust (2021 edition), via generated Cargo packages |
| **Type safety** | Full — reuses `gleam-core`'s type checker |
| **Stdlib** | Hand-written Rust implementations of `gleam/*` |
| **FFI** | `@external(erlang, MODULE, FN)` bindings become calls into Rust "port" modules |

Full documentation lives in the mdbook under [`docs/`](docs/src/README.md).

## Quick start

```sh
cargo build --release          # build the glust CLI
glust build --path apps/totp   # transpile + cargo-check a Gleam project
make -C apps                   # build every example app (binaries land in apps/<name>/)
make -C apps run APP=totp ARGS="list"
```

---

# Case study: `apps/totp` — pure Gleam riding on Rust ports

`apps/totp` is a complete command-line TOTP manager (add / list / generate
codes for `otpauth://` accounts, encrypted-at-rest storage). It is written in
pure Gleam and shows Glust's FFI story end-to-end: all application logic lives
in type-checked Gleam, while the unavoidable "edges of the world" — time,
files, crypto, JSON — are thin hand-written Rust *ports*.

## Layered architecture

```
┌─────────────────────────────────────────────────────────────┐
│                        main.gleam                           │
│             CLI dispatch: add / list / code / …             │
├───────────────────────┬─────────────────────────────────────┤
│     otpauth.gleam     │            storage.gleam            │
│   otpauth:// parsing  │   Account records, load/save/find   │
│      (pure logic)     │   over ~/.glust-totp/accounts.json  │
├───────────────────────┴─────────────────────────────────────┤
│                         ffi.gleam                           │
│    declarations only — no bodies, e.g.                      │
│    @external(erlang, "ports_crypto", "totp")                │
├─────────────────────────────────────────────────────────────┤
│   ports_os        ports_crypto      ports_fs    ports_json  │
│   time, argv,     TOTP, base32,     read/write   serde_json │
│   env, stdin,     SHA-256,          files       tuples ⇄    │
│   percent-decode  ChaCha20-Poly1305             JSON        │
└─────────────────────────────────────────────────────────────┘
        Gleam — typed, total, testable      Rust — the edges
```

Everything above the bottom layer is Gleam. Everything below it is ordinary
Rust that you wrote once and never have to think about again from the Gleam
side.

## Source layout

```
apps/totp/
├── gleam.toml            package metadata (name = "totp")
├── glust.toml            FFI configuration: crates.io dependencies
├── src/
│   ├── main.gleam        CLI entrypoint + command flows
│   ├── otpauth.gleam     otpauth:// URI parser (pure string processing)
│   ├── storage.gleam     Account type + persistence operations
│   └── ffi.gleam         external function declarations (no bodies)
└── ports/
    ├── ports_os.rs       time, argv, environment, stdin
    ├── ports_crypto.rs   RFC 6238 TOTP, base32, SHA-256, AEAD encrypt/decrypt
    ├── ports_fs.rs       file read/write/exists
    └── ports_json.rs     account list ⇄ JSON file
```

## The FFI seam: `@external` becomes a Rust call

Each function in `ffi.gleam` declares *what* it needs without saying *how*:

```gleam
// src/ffi.gleam
@external(erlang, "ports_crypto", "totp")
pub fn totp(secret: BitArray, counter: Int, digits: Int) -> String
```

Glust's typed codegen turns that declaration into a wrapper whose body is a
direct call into the port module named by the attribute:

```
        Gleam source (ffi.gleam)              Generated Rust (ffi.rs)
┌───────────────────────────────────┐   ┌─────────────────────────────────┐
│ @external(erlang,                 │   │ pub fn totp(secret: Vec<u8>,    │
│   "ports_crypto", "totp")         │ ─►│   counter: i64, digits: i64)    │
│ pub fn totp(secret: BitArray,     │   │   -> String {                   │
│   counter: Int, digits: Int)      │   │   crate::ports_crypto::totp(    │
│                                   │   │     secret, counter, digits)    │
│                                   │   │ }                               │
└───────────────────────────────────┘   └───────────────┬─────────────────┘
                                                       │
                                                       ▼
                                       ┌─────────────────────────────────┐
                                       │ ports/ports_crypto.rs           │
                                       │ HMAC-SHA1 + dynamic truncation, │
                                       │ zero-padded decimal code        │
                                       └─────────────────────────────────┘
```

Types map across the seam automatically: `BitArray` → `Vec<u8>`, `Int` →
`i64`, `String` → `String`, `Result(a, b)` → `Result<a, b>`, `List(a)` →
`Vec<a>`, tuples → Rust tuples.

## What `glust build` produces

`glust build --path apps/totp` transpiles the Gleam modules through the full
typed pipeline (parse → gleam-core inference → Rust codegen) and assembles a
plain Cargo package:

(Set `GLUST_BUILD_DIR` to put that package somewhere else, for example when
the source tree is on a slow or network file system. It works like
`CARGO_TARGET_DIR`.)

```
apps/totp/.glust/                    a normal Cargo package
├── Cargo.toml                       [dependencies] written from glust.toml
│                                    (serde, chacha20poly1305, sha1/sha2, …)
└── src/
    ├── lib.rs                       pub mod declarations
    ├── main.rs                      fn main() { totp::crate_main::main() }
    ├── crate_main.rs  ┐
    ├── otpauth.rs     │  transpiled Gleam
    ├── storage.rs     │  (typed pipeline)
    ├── ffi.rs         ┘  @external wrappers → crate::ports_*
    ├── gleam_list.rs …  stdlib bridge, copied in
    └── ports_{os,crypto,fs,json}.rs   your ports/, copied verbatim
```

Two things happen at the boundary automatically:

1. **Ports are linked in.** Every `ports_*.rs` file in the project's `ports/`
   directory is copied into the generated crate as a sibling module, so
   `crate::ports_crypto::…` just works.
2. **Dependencies are declared.** The `[ffi.mappings]` table in `glust.toml`
   names the crates.io crates the ports use; `glust build` writes them into
   the generated `Cargo.toml`.

```toml
# apps/totp/glust.toml
[ffi.mappings]
serde_json        = { crate_name = "serde_json",        version = "1" }
chacha20poly1305  = { crate_name = "chacha20poly1305",  version = "0.10" }
sha1              = { crate_name = "sha1",              version = "0.10" }
# …
```

## End-to-end flow: `totp code alice@example.com`

```
 main.gleam            storage.gleam         ffi.gleam            ports (Rust)
     │                     │                    │                     │
     │ find("alice@…")     │                    │                     │
     ├────────────────────►│ read_accounts      │                     │
     │                     ├───────────────────►│ serde_json parse    │
     │                     │                    ├────────────────────►│
     │                     │  List(Account)     │  Vec<(…6-tuple…)>   │
     │                     │◄───────────────────┤◄────────────────────┤
     │ base32_decode(secret_enc)                │                     │
     ├─────────────────────────────────────────►│ BASE32_NOPAD decode │
     │                                          ├────────────────────►│
     │ decrypt(key(), ciphertext)               │ ChaCha20-Poly1305   │
     ├─────────────────────────────────────────►├────────────────────►│
     │ counter = unix_time_seconds() / period   │                     │
     │ totp(secret_bytes, counter, digits)      │ HMAC-SHA1 → code    │
     ├─────────────────────────────────────────►├────────────────────►│
     │                                          │                     │
     │◄───────────────── "Example: alice@example.com code: 952015" ────┤
```

Note the tuple in the middle: Gleam records cannot cross into Rust, so
`storage.gleam` converts `Account ⇄ #(name, issuer, secret_enc, digits,
period, algorithm)` and the port serializes plain tuples with serde.

## Try it

```sh
make -C apps totp                                   # build → apps/totp/totp
apps/totp/totp add "otpauth://totp/Example:alice@example.com?secret=JBSWY3DPEHPK3PXP&issuer=Example"
apps/totp/totp list
apps/totp/totp code alice@example.com
GLUST_TOTP_PASSPHRASE=hunter2 apps/totp/totp code alice@example.com
```

## Why this shape

- **Logic stays in Gleam**: URI parsing, storage rules, and command flows are
  pure, statically typed, and compile-gated against `cargo check`.
- **Effects stay in Rust**: each port is a handful of small functions wrapping
  battle-tested crates (`serde_json`, `chacha20poly1305`, `sha2`, …).
- **The seam is declarative**: `@external(erlang, "ports_x", "f")` is the
  entire contract — no glue code to maintain, no IDL, no code generation step
  beyond the transpile you were doing anyway.

## License

Glust is dual-licensed under either the [Apache License, Version 2.0](LICENSE-APACHE)
or the [MIT license](LICENSE-MIT), at your option — the same convention used by
the Rust toolchain and most of its ecosystem.

Two consequences worth making explicit:

- **Upstream**: Glust reuses [`gleam-core`](https://github.com/gleam-lang/gleam)
  (Apache-2.0) for parsing and type analysis; that dependency keeps its own
  license and remains untouched.
- **Downstream**: the standard-library bridge files that get copied into your
  generated crates are permissively licensed, so the Rust code Glust generates
  from *your* Gleam source is yours alone — license it however you like.

MIT OR Apache-2.0 - Copyright (c) 2026 Antonio Ognio

Made with ❤️ from 🇵🇪. El Perú es clave 🔑.
