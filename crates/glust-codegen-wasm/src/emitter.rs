//! WASM instruction emitter.

use anyhow::Result;
use wasm_encoder::{CodeSection, Function as WasmFunction, Instruction};

/// Emitter for WASM instructions within a function.
pub struct WasmEmitter<'a> {
    instructions: Vec<wasm_encoder::Instruction<'a>>,
    /// Stack depth tracking for validation.
    stack_depth: i32,
    /// Maximum stack depth reached.
    max_stack_depth: i32,
}

impl<'a> WasmEmitter<'a> {
    /// Create a new emitter.
    pub fn new() -> Self {
        Self {
            instructions: Vec::new(),
            stack_depth: 0,
            max_stack_depth: 0,
        }
    }

    /// Emit a raw instruction.
    pub fn emit(&mut self, instr: wasm_encoder::Instruction<'a>) {
        self.update_stack_depth(&instr);
        self.instructions.push(instr);
    }

    /// Emit multiple instructions.
    pub fn emit_all(&mut self, instrs: Vec<wasm_encoder::Instruction<'a>>) {
        for instr in instrs {
            self.emit(instr);
        }
    }

    /// Get the emitted instructions.
    pub fn finish(self) -> Vec<wasm_encoder::Instruction<'a>> {
        self.instructions
    }

    /// Get the current stack depth.
    pub fn stack_depth(&self) -> i32 {
        self.stack_depth
    }

    /// Get the maximum stack depth reached.
    pub fn max_stack_depth(&self) -> i32 {
        self.max_stack_depth
    }

    /// Update stack depth based on instruction.
    fn update_stack_depth(&mut self, instr: &wasm_encoder::Instruction<'a>) {
        // This is a simplified stack depth tracking
        // In practice, we'd need a more complete implementation
        use wasm_encoder::Instruction::*;
        match instr {
            I32Const(_) | I64Const(_) | F32Const(_) | F64Const(_) |
            GlobalGet(_) | LocalGet(_) | RefNull(_) | RefFunc(_) => {
                self.stack_depth += 1;
            }
            Drop => {
                self.stack_depth = self.stack_depth.saturating_sub(1);
            }
            Select => {
                self.stack_depth -= 2; // cond, t, f -> result
            }
            // Binary ops consume 2, produce 1
            I32Add | I32Sub | I32Mul | I32DivS | I32DivU | I32RemS | I32RemU |
            I32And | I32Or | I32Xor | I32Shl | I32ShrS | I32ShrU | I32Rotl | I32Rotr |
            I64Add | I64Sub | I64Mul | I64DivS | I64DivU | I64RemS | I64RemU |
            I64And | I64Or | I64Xor | I64Shl | I64ShrS | I64ShrU | I64Rotl | I64Rotr |
            F32Add | F32Sub | F32Mul | F32Div | F32Min | F32Max | F32Copysign |
            F64Add | F64Sub | F64Mul | F64Div | F64Min | F64Max | F64Copysign => {
                self.stack_depth -= 1; // 2 in, 1 out
            }
            // Unary ops: 1 in, 1 out (no change)
            I32Eqz | I32Clz | I32Ctz | I32Popcnt |
            I64Eqz | I64Clz | I64Ctz | I64Popcnt |
            F32Abs | F32Neg | F32Ceil | F32Floor | F32Trunc | F32Nearest | F32Sqrt |
            F64Abs | F64Neg | F64Ceil | F64Floor | F64Trunc | F64Nearest | F64Sqrt |
            I32Extend8S | I32Extend16S | I64Extend8S | I64Extend16S | I64Extend32S |
            I32WrapI64 | I64ExtendI32S | I64ExtendI32U |
            F32ConvertI32S | F32ConvertI32U | F32ConvertI64S | F32ConvertI64U |
            F64ConvertI32S | F64ConvertI32U | F64ConvertI64S | F64ConvertI64U |
            F32DemoteF64 | F64PromoteF32 |
            I32ReinterpretF32 | I64ReinterpretF64 |
            F32ReinterpretI32 | F64ReinterpretI64 => {
                // 1 in, 1 out - no change
            }
            // Comparison ops: 2 in, 1 out (i32)
            I32Eq | I32Neq | I32LtS | I32LtU | I32GtS | I32GtU | I32LeS | I32LeU |
            I64Eq | I64Neq | I64LtS | I64LtU | I64GtS | I64GtU | I64LeS | I64LeU |
            F32Eq | F32Neq | F32Lt | F32Gt | F32Le | F32Ge |
            F64Eq | F64Neq | F64Lt | F64Gt | F64Le | F64Ge => {
                self.stack_depth -= 1; // 2 in, 1 out
            }
            // Conversion ops
            I32TruncF32S | I32TruncF32U | I32TruncF64S | I32TruncF64U |
            I64TruncF32S | I64TruncF32U | I64TruncF64S | I64TruncF64U => {
                self.stack_depth -= 0; // 1 in (float), 1 out (int)
            }
            F32ConvertI32S | F32ConvertI32U | F32ConvertI64S | F32ConvertI64U |
            F64ConvertI32S | F64ConvertI32U | F64ConvertI64S | F64ConvertI64U |
            F32DemoteF64 | F64PromoteF32 |
            I32ReinterpretF32 | I64ReinterpretF64 |
            F32ReinterpretI32 | F64ReinterpretI64 => {
                // 1 in, 1 out
            }
            // Memory ops
            I32Load(_) | I64Load(_) | F32Load(_) | F64Load(_) |
            I32Load8_S(_) | I32Load8_U(_) | I32Load16_S(_) | I32Load16_U(_) |
            I64Load8_S(_) | I64Load8_U(_) | I64Load16_S(_) | I64Load16_U(_) |
            I64Load32_S(_) | I64Load32_U(_) => {
                self.stack_depth -= 0; // addr in, value out
            }
            I32Store(_) | I64Store(_) | F32Store(_) | F64Store(_) |
            I32Store8(_) | I32Store16(_) | I64Store8(_) | I64Store16(_) |
            I64Store32(_) => {
                self.stack_depth -= 2; // addr + value in, nothing out
            }
            MemorySize(_) | MemoryGrow(_) => {
                self.stack_depth += 1;
            }
            // Control flow
            Block(_) | Loop(_) | If(_) => {
                // Block/Loop/If don't change stack directly
            }
            Else => {
                // Else doesn't change stack depth directly
            }
            End => {
                // End doesn't change stack depth directly
            }
            Br(_) | BrIf(_) | BrTable(_, _) => {
                // Branch doesn't change stack depth in a simple way
            }
            Return => {
                // Return doesn't change stack depth
            }
            Call(_) | CallIndirect { .. } => {
                // Calls consume params, push results
                // We'd need function type info for precise tracking
            }
            LocalGet(_) | GlobalGet(_) => {
                self.stack_depth += 1;
            }
            LocalSet(_) | GlobalSet(_) => {
                self.stack_depth = self.stack_depth.saturating_sub(1);
            }
            LocalTee(_) => {
                // 1 in, 1 out
            }
            _ => {
                // Unknown instruction - conservative estimate
            }
        }
        self.max_stack_depth = self.max_stack_depth.max(self.stack_depth);
    }

    /// Create a new function builder.
    pub fn function(&self, locals: Vec<wasm_encoder::ValType>) -> WasmFunctionBuilder<'a> {
        WasmFunctionBuilder::new(locals)
    }
}

/// Builder for a WASM function.
pub struct WasmFunctionBuilder<'a> {
    func: wasm_encoder::Function,
    emitter: WasmEmitter<'a>,
    locals_count: u32,
}

impl<'a> WasmFunctionBuilder<'a> {
    pub fn new(locals: Vec<wasm_encoder::ValType>) -> Self {
        // Convert ValType to (u32, ValType) for wasm_encoder
        let locals_with_count: Vec<(u32, wasm_encoder::ValType)> = locals
            .into_iter()
            .enumerate()
            .map(|(i, vt)| (i as u32, vt))
            .collect();
        let mut func = wasm_encoder::Function::new(locals_with_count);
        Self {
            func,
            emitter: WasmEmitter::new(),
            locals_count: 0,
        }
    }

    pub fn instruction(&mut self, instr: wasm_encoder::Instruction<'a>) -> &mut Self {
        self.emitter.emit(instr);
        self
    }

    pub fn instructions(&mut self, instrs: Vec<wasm_encoder::Instruction<'a>>) -> &mut Self {
        self.emitter.emit_all(instrs);
        self
    }

    pub fn finish(mut self) -> wasm_encoder::Function {
        // Write the instructions to the function
        for instr in self.emitter.finish() {
            self.func.instruction(instr);
        }
        self.func.instruction(wasm_encoder::Instruction::End);
        self.func
    }
}

/// Module-level code section emitter.
pub struct ModuleEmitter {
    code_section: CodeSection,
    string_data: Vec<u8>,
    string_offsets: Vec<u32>,
}

impl ModuleEmitter {
    pub fn new() -> Self {
        Self {
            code_section: CodeSection::new(),
            string_data: Vec::new(),
            string_offsets: Vec::new(),
        }
    }

    /// Add a function to the code section.
    pub fn add_function(&mut self, func: wasm_encoder::Function) {
        self.code_section.function(&func);
    }

    /// Add string data and return the offset.
    pub fn add_string(&mut self, s: &str) -> u32 {
        let offset = self.string_data.len() as u32;
        self.string_data.extend_from_slice(s.as_bytes());
        self.string_data.push(0); // null terminator
        offset
    }

    /// Finish and get the code section.
    pub fn finish_code(&mut self) -> CodeSection {
        let mut new_section = CodeSection::new();
        std::mem::swap(&mut self.code_section, &mut new_section);
        new_section
    }

    /// Get string data for data section.
    pub fn string_data(&self) -> &[u8] {
        &self.string_data
    }
}