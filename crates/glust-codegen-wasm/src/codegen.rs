//! Main WASM code generation.

use anyhow::{bail, Result};
use std::collections::HashMap;
use std::sync::Arc;

use gleam_core::ast::{
    Assignment, AssignmentKind, BinOp, CallArg, ClauseGuard, Constant, MultiPattern, Pattern,
    Publicity, Statement, TypedExpr, TypedFunction, TypedModule, TypedStatement,
};
use gleam_core::type_::{Type, TypeVar, TypeAliasConstructor};
use wasm_encoder::{
    CodeSection, DataSection, Export, ExportSection, Function, FunctionSection, GlobalSection,
    GlobalType, ImportSection, Instruction, MemorySection, MemoryType, Module as WasmModule,
    Section, TypeSection, ValType,
};

use crate::context::Context;
use crate::emitter::{ModuleEmitter, WasmEmitter, WasmFunctionBuilder};
use crate::types::{gleam_type_to_wasm, WasmValueType};

/// Generate a WebAssembly module from a typed Gleam module.
pub fn generate_wasm_module(module: &TypedModule) -> Result<Vec<u8>> {
    let ctx = Context::from_typed(module);
    let mut wasm = WasmModule::new();

    // Build type section
    let type_section = build_type_section()?;
    wasm.section(&type_section);

    // Import section for WASI
    let import_section = build_import_section()?;
    wasm.section(&import_section);

    // Memory section (1 page = 64KB, 1 page min, no max)
    let mut memory_section = MemorySection::new();
    memory_section.memory(wasm_encoder::MemoryType {
        limits: wasm_encoder::Limits {
            min: 1,
            max: None,
        },
    });
    wasm.section(&memory_section);

    // Global section for string memory
    let global_section = build_global_section()?;
    wasm.section(&global_section);

    // Function section
    let (function_section, func_indices) = build_function_section(&ctx)?;
    wasm.section(&function_section);

    // Export section
    let export_section = build_export_section(&ctx, &func_indices)?;
    wasm.section(&export_section);

    // Code section
    let mut module_emitter = ModuleEmitter::new();
    let code_section = build_code_section(&ctx, &mut module_emitter)?;
    wasm.section(&code_section);

    // Data section for string constants
    let data_section = build_data_section(&ctx)?;
    wasm.section(&data_section);

    Ok(wasm.finish())
}

/// Build the type section with all function types.
fn build_type_section() -> Result<TypeSection> {
    let mut types = wasm_encoder::TypeSection::new();
    
    // Add common function types
    // Unit -> ()
    types.function(vec![], vec![]);
    // i32 -> ()
    types.function(vec![ValType::I32], vec![]);
    // i64 -> ()
    types.function(vec![ValType::I64], vec![]);
    // i32, i32 -> i32 (binary ops)
    types.function(
        vec![ValType::I32, ValType::I32],
        vec![ValType::I32]
    );
    // i64, i64 -> i64
    types.function(
        vec![ValType::I64, ValType::I64],
        vec![ValType::I64]
    );
    // f64, f64 -> f64
    types.function(
        vec![ValType::F64, ValType::F64],
        vec![ValType::F64]
    );
    // ptr, len -> ptr (for string operations)
    types.function(
        vec![ValType::I32, ValType::I32],
        vec![ValType::I32]
    );

    Ok(types)
}

/// Build import section for WASI functions.
fn build_import_section() -> Result<ImportSection> {
    let mut imports = ImportSection::new();

    // fd_write
    imports.import(
        "wasi_snapshot_preview1",
        Some("fd_write"),
        wasm_encoder::EntityType::Function(0),
    );

    // fd_read
    imports.import(
        "wasi_snapshot_preview1",
        Some("fd_read"),
        wasm_encoder::EntityType::Function(0),
    );

    // proc_exit
    imports.import(
        "wasi_snapshot_preview1",
        Some("proc_exit"),
        wasm_encoder::EntityType::Function(0),
    );

    // random_get
    imports.import(
        "wasi_snapshot_preview1",
        Some("random_get"),
        wasm_encoder::EntityType::Function(0),
    );

    // clock_time_get
    imports.import(
        "wasi_snapshot_preview1",
        Some("clock_time_get"),
        wasm_encoder::EntityType::Function(0),
    );

    // fd_seek
    imports.import(
        "wasi_snapshot_preview1",
        Some("fd_seek"),
        wasm_encoder::EntityType::Function(0),
    );

    // fd_close
    imports.import(
        "wasi_snapshot_preview1",
        Some("fd_close"),
        wasm_encoder::EntityType::Function(0),
    );

    Ok(imports)
}

/// Build global section for string memory management.
fn build_global_section() -> Result<GlobalSection> {
    let mut globals = GlobalSection::new();

    // String memory pointer (starts at 0)
    globals.global(
        GlobalType {
            val_type: ValType::I32,
            mutable: true,
        },
        Instruction::I32Const(0),
    );

    // String memory limit (end of linear memory)
    globals.global(
        GlobalType {
            val_type: ValType::I32,
            mutable: false,
        },
        Instruction::I32Const(65536), // 64KB initial
    );

    Ok(globals)
}

/// Build function section.
fn build_function_section(ctx: &Context) -> Result<(FunctionSection, HashMap<String, u32>)> {
    let mut functions = FunctionSection::new();
    let mut func_indices = HashMap::new();

    let mut idx = 0;
    for func in ctx.functions.values() {
        if !func.is_import {
            functions.function(0); // type index 0 for now
            func_indices.insert(func.name.clone(), idx);
            idx += 1;
        }
    }

    Ok((functions, func_indices))
}

/// Build export section.
fn build_export_section(
    ctx: &Context,
    func_indices: &HashMap<String, u32>,
) -> Result<ExportSection> {
    let mut exports = ExportSection::new();

    // Export the main function if it exists
    if let Some(&idx) = func_indices.get("main") {
        exports.export("main", Export::Function(idx));
    }

    // Export all public functions
    for (name, idx) in func_indices {
        exports.export(name, Export::Function(*idx));
    }

    Ok(exports)
}

/// Build code section with function bodies.
fn build_code_section(
    ctx: &Context,
    module_emitter: &mut ModuleEmitter,
) -> Result<CodeSection> {
    for func in ctx.functions.values() {
        if !func.is_import {
            let mut builder = WasmFunctionBuilder::<'_>::new(vec![]);
            generate_function_body(ctx, func, &mut builder)?;
            module_emitter.add_function(builder.finish());
        }
    }
    Ok(module_emitter.finish_code())
}

/// Build data section for string constants.
fn build_data_section(ctx: &Context) -> Result<DataSection> {
    let mut data = DataSection::new();
    
    // Add string constants
    let strings = ctx.string_constants();
    if !strings.is_empty() {
        let mut combined = Vec::new();
        for s in strings {
            combined.extend_from_slice(s.as_bytes());
            combined.push(0); // null terminator
        }
        data.active(
            0, // memory index
            Instruction::I32Const(0),
            combined,
        );
    }

    Ok(data)
}

/// Generate function body for a typed function.
fn generate_function_body(
    ctx: &Context,
    func: &crate::context::FunctionSig,
    builder: &mut WasmFunctionBuilder,
) -> Result<()> {
    let mut emitter = WasmEmitter::new();
    let mut local_ctx = ctx.clone();
    local_ctx.clear_locals();

    // Add parameters as locals
    for param in &func.params {
        local_ctx.add_local(param.clone());
    }

    // Generate dummy return value based on return type
    match &func.return_type {
        WasmValueType::I32 | WasmValueType::I32Bool => {
            emitter.emit(Instruction::I32Const(0));
        }
        WasmValueType::I64 => {
            emitter.emit(Instruction::I64Const(0));
        }
        WasmValueType::F32 => {
            emitter.emit(Instruction::F32Const(0.0));
        }
        WasmValueType::F64 => {
            emitter.emit(Instruction::F64Const(0.0));
        }
        _ => {
            emitter.emit(Instruction::I32Const(0));
        }
    }

    // Copy instructions to builder
    builder.instructions(emitter.finish());
    Ok(())
}