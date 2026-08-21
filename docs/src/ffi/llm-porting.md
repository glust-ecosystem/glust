# LLM Port Generation

Hand-writing port modules is honest work, but most `@external(erlang, ...)`
bindings follow the same recipe: find a well-maintained crates.io crate, map
the types, return `Err(String)` on failure. That recipe is exactly what a
coding LLM is good at — so Glust can do it for you.

`glust ffi resolve` finds every unresolved external binding in your package,
asks your LLM of choice to write the port module, **verifies it with a real
`cargo check` harness**, and repairs it from compiler errors until it
compiles. You bring the API key; Glust brings the type system.

## Configuration

Add an `[ffi.llm]` section to `glust.toml`:

```toml
[ffi.llm]
provider = "minimax"        # any genai adapter: openai, anthropic, gemini, deepseek, ...
model = "MiniMax-M3"
# base_url = "https://api.minimaxi.com/anthropic/v1/"   # optional endpoint override
# api_key_env = "MINIMAX_API_KEY"                       # default: provider's convention
# max_retries = 2           # cargo-check-driven repair rounds (default 2)
# timeout_seconds = 300     # per-request timeout
```

Keys are read from the environment at invocation time (**BYOK**): MiniMax uses
`MINIMAX_API_KEY`, OpenAI `OPENAI_API_KEY`, Anthropic `ANTHROPIC_API_KEY`, and
so on. Nothing is sent anywhere until you run `glust ffi resolve`; `glust
build` never needs a key.

## Usage

```console
$ export MINIMAX_API_KEY="..."
$ glust ffi resolve            # generate ports/ports_<module>.rs + update glust.toml
$ glust ffi resolve --dry-run  # print the generated module, write nothing
```

Given this Gleam source:

```gleam
@external(erlang, "crypto", "sha256")
pub fn sha256(data: BitArray) -> BitArray
```

Glust collects the binding's exact Rust signature (`fn sha256(data: Vec<u8>)
-> Vec<u8>`), prompts the model with the port-module contract, and writes
`ports/ports_crypto.rs`. It then records the routing in `glust.toml`:

```toml
[ffi.mappings.crypto]
crate_name = "sha2"
version = "0.10"
features = []
module = "ports_crypto"
```

Re-running `glust ffi resolve` skips anything already covered by
`[ffi.mappings]`, so the command is idempotent and never overwrites your
hand-written ports.

## The verification loop

Generated code is not trusted until it compiles against the real signatures:

```text
 ┌──────────────┐   signatures    ┌───────────────┐    prompt     ┌─────────┐
 │ typed Gleam  │────────────────▶│ prompt builder│──────────────▶│   LLM   │
 │  @external   │                 │ (+ skills)    │               └────┬────┘
 └──────────────┘                 └───────────────┘                    │ JSON
                                                                      ▼
 ┌──────────────┐  cargo check   ┌───────────────┐    parse      ┌──────────┐
 │ ports/*.rs   │◀───────────────│ scratch crate │◀──────────────│ response │
 │ + glust.toml │      pass      │    harness    │◀─── (repair) ─┤  parser  │
 └──────────────┘                └───────────────┘   compiler    └──────────┘
                                                      errors
```

1. **Signatures** are extracted from the typed AST using the same Rust type
   mapping codegen uses, so wrappers line up by construction.
2. The model must answer with a JSON object: `{module_doc, crates,
   functions}`. Markdown fences and `<think>` blocks are stripped before
   parsing; a missing function is rejected.
3. The module is compiled in a scratch crate whose `lib.rs` calls every
   requested function with its exact signature. Compiler failures are fed
   back for repair (up to `max_retries` rounds).
4. Only a compiling module is written to `ports/` and routed via
   `glust.toml`. Your `.gleam` sources are never modified.

## Project skills

Prompts can carry project-specific guidance — house rules, preferred crates,
security policies. Inline fragments or files, both appended to the system
prompt:

```toml
[ffi.llm]
provider = "minimax"
model = "MiniMax-M3"
skill_files = ["docs/porting-rules.md"]

[ffi.llm.skills]
crypto-policy = "Only use RustCrypto crates. Never implement primitives by hand."
```

Inline fragments and files compose; both are appended to the system prompt.

The skill format intentionally mirrors [agent skills](https://agentskills.io):
a named markdown fragment. A future `glust-llm` release can load packaged
skills from installed agent skills directly.

## Provider notes

| Provider  | Adapter      | Key env             | Notes                                   |
|-----------|--------------|---------------------|-----------------------------------------|
| MiniMax   | `minimax`    | `MINIMAX_API_KEY`   | Anthropic-compatible endpoint; M-series reasoning blocks are stripped automatically |
| OpenAI    | `openai`     | `OPENAI_API_KEY`    |                                         |
| Anthropic | `anthropic`  | `ANTHROPIC_API_KEY` |                                         |
| DeepSeek  | `deepseek`   | `DEEPSEEK_API_KEY`  |                                         |
| Ollama    | `ollama`     | none                | Local models; no key needed             |

MiniMax China endpoints differ from the global ones; set `base_url` to
`https://api.minimaxi.com/anthropic/v1/` if your key is from the China
platform.

## Security notes

- Generated modules are ordinary Rust: review them like a dependency before
  committing. The harness proves they compile, not that they are correct.
- Only add `[ffi.llm]` to projects whose sources you trust; the prompt
  includes your Gleam signatures (not bodies) plus any skills you configure.
- API keys live in your shell environment, never in `glust.toml`.
