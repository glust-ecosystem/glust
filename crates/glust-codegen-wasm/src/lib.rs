//! Glust WebAssembly Code Generation Backend
//!
//! Emits WebAssembly (WASM) modules from the typed Gleam AST.
//! Targets WASI (WebAssembly System Interface) for standalone execution.

use anyhow::Result;
use gleam_core::ast::TypedModule;
use wasm_encoder::{
    Export, ExportSection, Function, FunctionSection, Instruction, Module as WasmModule,
    TypeSection, ValType,
};

/// Generate a minimal WebAssembly module that returns 42.
/// This is a placeholder implementation for the WASM backend.
pub fn generate_wasm_module(_module: &TypedModule) -> Result<Vec<u8>> {
    let mut wasm = WasmModule::new();

    // Type section: one function type (no params, returns i32)
    let mut types = TypeSection::new();
    types.function(vec![], vec![ValType::I32]);
    wasm.section(&types);

    // Function section
    let mut functions = FunctionSection::new();
    functions.function(0);
    wasm.section(&functions);

    // Export section
    let mut exports = ExportSection::new();
    exports.export("run", Export::Function(0));
    wasm.section(&exports);

    // Code section
    let _code_section = wasm_encoder::CodeSection::new();
    let mut func = Function::new(vec![]);
    func.instruction(Instruction::I32Const(42));
    func.instruction(Instruction::End);
    let mut codes = wasm_encoder::CodeSection::new();
    codes.function(&func);
    wasm.section(&codes);

    Ok(wasm.finish())
}
