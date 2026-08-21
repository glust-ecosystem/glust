//! WASM type definitions.

use std::fmt;
use std::sync::Arc;

use gleam_core::type_::Type;

/// WASM value types for code generation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WasmValueType {
    /// 32-bit integer (i32)
    I32,
    /// 64-bit integer (i64)
    I64,
    /// 32-bit float (f32)
    F32,
    /// 64-bit float (f64)
    F64,
    /// Boolean (represented as i32)
    I32Bool,
    /// Unit type (no value)
    Unit,
    /// String reference (pointer + length in linear memory)
    StringRef,
    /// List reference (pointer to list structure)
    ListRef,
    /// Result reference (tagged union)
    ResultRef,
    /// Option reference (tagged union)
    OptionRef,
    /// Bytes/bit array reference
    BytesRef,
    /// Opaque reference (for external/custom types)
    OpaqueRef(String),
    /// Custom type reference (local custom type)
    CustomRef(String),
    /// Function type
    Func {
        params: Vec<WasmValueType>,
        return_: Box<WasmValueType>,
    },
    /// Tuple type
    Tuple(Vec<WasmValueType>),
    /// Type variable (for generics)
    TypeVar(u64),
}

impl WasmValueType {
    /// Get the WASM encoder value type for this type.
    pub fn to_valtype(&self) -> wasm_encoder::ValType {
        match self {
            WasmValueType::I32 | WasmValueType::I32Bool => wasm_encoder::ValType::I32,
            WasmValueType::I64 => wasm_encoder::ValType::I64,
            WasmValueType::F32 => wasm_encoder::ValType::F32,
            WasmValueType::F64 => wasm_encoder::ValType::F64,
            WasmValueType::Unit => wasm_encoder::ValType::I32, // Use i32 for unit
            WasmValueType::StringRef => wasm_encoder::ValType::I32, // pointer
            WasmValueType::ListRef => wasm_encoder::ValType::I32, // pointer
            WasmValueType::ResultRef => wasm_encoder::ValType::I32, // tagged union
            WasmValueType::OptionRef => wasm_encoder::ValType::I32,
            WasmValueType::BytesRef => wasm_encoder::ValType::I32, // pointer
            WasmValueType::OpaqueRef(_) => wasm_encoder::ValType::I32,
            WasmValueType::CustomRef(_) => wasm_encoder::ValType::I32,
            WasmValueType::Func { .. } => wasm_encoder::ValType::FuncRef,
            WasmValueType::Tuple(_) => wasm_encoder::ValType::I32, // pointer to struct
            WasmValueType::TypeVar(_) => wasm_encoder::ValType::I32,
        }
    }

    /// Check if this type is a reference type (pointer).
    pub fn is_ref(&self) -> bool {
        matches!(
            self,
            WasmValueType::StringRef
                | WasmValueType::ListRef
                | WasmValueType::ResultRef
                | WasmValueType::OptionRef
                | WasmValueType::BytesRef
                | WasmValueType::OpaqueRef(_)
                | WasmValueType::CustomRef(_)
                | WasmValueType::Func { .. }
        )
    }

    /// Get the size in bytes for stack allocation.
    pub fn stack_size(&self) -> u32 {
        match self {
            WasmValueType::I32
            | WasmValueType::I32Bool
            | WasmValueType::Unit
            | WasmValueType::StringRef
            | WasmValueType::ListRef
            | WasmValueType::ResultRef
            | WasmValueType::OptionRef
            | WasmValueType::BytesRef
            | WasmValueType::OpaqueRef(_)
            | WasmValueType::CustomRef(_)
            | WasmValueType::Func { .. } => 4,
            WasmValueType::I64 | WasmValueType::F64 => 8,
            WasmValueType::F32 => 4,
            WasmValueType::Tuple(types) => types.iter().map(|t| t.stack_size()).sum(),
            WasmValueType::TypeVar(_) => 4,
        }
    }
}

/// Convert a Gleam type to a WASM value type.
pub fn gleam_type_to_wasm(ty: &gleam_core::type_::Type) -> WasmValueType {
    use gleam_core::type_::Type::*;
    match ty {
        Named {
            name,
            module,
            arguments,
            ..
        } => match (name.as_str(), module.as_str()) {
            ("Int", "gleam") => WasmValueType::I64,
            ("Float", "gleam") => WasmValueType::F64,
            ("String", "gleam") => WasmValueType::StringRef,
            ("Bool", "gleam") => WasmValueType::I32Bool,
            ("Nil", "gleam") => WasmValueType::Unit,
            ("List", "gleam") => WasmValueType::ListRef,
            ("Result", "gleam") => WasmValueType::ResultRef,
            ("Option", "gleam") | ("Option", "gleam/option") => WasmValueType::OptionRef,
            ("BitArray", "gleam") => WasmValueType::BytesRef,
            (name, module) if module == "gleam" => WasmValueType::OpaqueRef(name.to_string()),
            (name, _) => WasmValueType::CustomRef(name.to_string()),
        },
        Fn {
            arguments, return_, ..
        } => {
            let params = arguments.iter().map(|a| gleam_type_to_wasm(a)).collect();
            let ret = Box::new(gleam_type_to_wasm(return_));
            WasmValueType::Func {
                params,
                return_: ret,
            }
        }
        Var { type_ } => match &*type_.borrow() {
            gleam_core::type_::TypeVar::Link { type_ } => gleam_type_to_wasm(type_),
            gleam_core::type_::TypeVar::Generic { id } => WasmValueType::TypeVar(*id),
            gleam_core::type_::TypeVar::Unbound { .. } => WasmValueType::I32,
        },
        Tuple { elements } => WasmValueType::Tuple(
            elements
                .iter()
                .map(|e| gleam_type_to_wasm(e.as_ref()))
                .collect(),
        ),
    }
}

/// WASM type for function signatures and type sections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasmType {
    I32,
    I64,
    F32,
    F64,
    FuncRef,
    Struct(Vec<WasmType>),
    Array(Box<WasmType>),
    // Custom types would be defined separately
}

impl WasmType {
    pub fn to_valtype(&self) -> wasm_encoder::ValType {
        match self {
            WasmType::I32 => wasm_encoder::ValType::I32,
            WasmType::I64 => wasm_encoder::ValType::I64,
            WasmType::F32 => wasm_encoder::ValType::F32,
            WasmType::F64 => wasm_encoder::ValType::F64,
            WasmType::FuncRef => wasm_encoder::ValType::FuncRef,
            WasmType::Struct(_) => wasm_encoder::ValType::I32, // pointer
            WasmType::Array(_) => wasm_encoder::ValType::I32,  // pointer
        }
    }
}
