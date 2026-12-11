//! Glust's hand-written Rust implementation of the Gleam standard library.
//!
//! Each `gleam/<name>` module has:
//! - a Gleam declaration (`src/gleam/<name>.gleam`) whose annotated signatures
//!   are type-checked to build the module's `ModuleInterface`, and
//! - a hand-written Rust implementation (`src/gleam_<name>.rs`) that is copied
//!   into the generated crate as `mod gleam_<name>;`.
//!
//! The Rust types mirror the Glust type mapping: `Int`→`i64`, `Float`→`f64`,
//! `String`→`String`, `Bool`→`bool`, `Nil`→`()`, `List(a)`→`Vec<T>`,
//! `Result(a, e)`→`Result<T, E>`, `Option(a)`→`Option<T>`. Higher-order
//! parameters are `impl Fn(...)`. Predicates take elements by value and the
//! implementation clones where it must keep the element (every generated type
//! derives `Clone`).
//!
//! The modules are declared here so the implementations are compiled and
//! linted as part of the workspace; the generated package copies the same
//! `.rs` files verbatim.

#![allow(clippy::result_unit_err)]

pub mod gleam_bit_array;
pub mod gleam_bool;
pub mod gleam_bytes_tree;
pub mod gleam_dict;
pub mod gleam_float;
pub mod gleam_function;
pub mod gleam_inspect;
pub mod gleam_int;
pub mod gleam_io;
pub mod gleam_list;
pub mod gleam_option;
pub mod gleam_order;
pub mod gleam_pair;
pub mod gleam_result;
pub mod gleam_set;
pub mod gleam_string;
pub mod gleam_string_tree;
