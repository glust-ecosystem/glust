//! Glust WebAssembly Code Generation Backend
//!
//! Emits WebAssembly (WASM) modules from the typed Gleam AST.
//! Targets WASI (WebAssembly System Interface) for standalone execution.

mod codegen;
mod context;
mod emitter;
mod types;

use anyhow::Result;
use gleam_core::ast::TypedModule;

pub use codegen::generate_wasm_module;
