//! Context for WASM code generation.

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::Arc;

use gleam_core::ast::{Definition, TypedCustomType, TypedFunction, TypedImport, TypedModule};
use gleam_core::type_::{ModuleInterface, Type};

use crate::types::{WasmType, WasmValueType};

/// Context for WASM code generation.
/// Tracks type information, imports, and other state needed for codegen.
pub struct Context {
    /// The name of the current module being compiled.
    current_module: String,
    /// Imported modules and their aliases.
    imports: HashMap<String, String>,
    /// Custom types defined in this module.
    custom_types: HashMap<String, CustomTypeInfo>,
    /// Module interfaces for cross-module type resolution.
    interfaces: HashMap<String, ModuleInterface>,
    /// Function signatures for resolving calls.
    pub functions: HashMap<String, FunctionSig>,
    /// Local variable types in the current function.
    locals: Vec<WasmValueType>,
    /// Label stack for control flow (blocks, loops, ifs).
    label_stack: Vec<LabelInfo>,
    /// Memory offset for string constants.
    string_memory_offset: u32,
    /// String constants data section.
    string_constants: Vec<String>,
}

impl Clone for Context {
    fn clone(&self) -> Self {
        Self {
            current_module: self.current_module.clone(),
            imports: self.imports.clone(),
            custom_types: self.custom_types.clone(),
            // ModuleInterface doesn't implement Clone, so we create a new empty map
            interfaces: HashMap::new(),
            functions: self.functions.clone(),
            locals: self.locals.clone(),
            label_stack: self.label_stack.clone(),
            string_memory_offset: self.string_memory_offset,
            string_constants: self.string_constants.clone(),
        }
    }
}

/// Information about a custom type.
#[derive(Debug, Clone)]
pub struct CustomTypeInfo {
    pub name: String,
    pub params: Vec<String>,
    pub constructors: Vec<ConstructorInfo>,
    pub is_opaque: bool,
}

/// Information about a constructor.
#[derive(Debug, Clone)]
pub struct ConstructorInfo {
    pub name: String,
    pub fields: Vec<Option<String>>,
    pub tag: u32,
}

/// Function signature for call resolution.
#[derive(Debug, Clone)]
pub struct FunctionSig {
    pub name: String,
    pub params: Vec<WasmValueType>,
    pub return_type: WasmValueType,
    pub is_import: bool,
    pub import_module: Option<String>,
    pub import_name: Option<String>,
}

/// Label information for control flow.
#[derive(Debug, Clone)]
pub struct LabelInfo {
    pub label_type: LabelType,
    pub result_type: Option<WasmValueType>,
    pub stack_height: usize,
}

/// Type of label for control flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelType {
    Block,
    Loop,
    If,
    Else,
}

impl Context {
    /// Create a new context for a typed module.
    pub fn from_typed(module: &TypedModule) -> Self {
        let mut ctx = Self {
            current_module: module.name.to_string(),
            imports: HashMap::new(),
            custom_types: HashMap::new(),
            interfaces: HashMap::new(),
            functions: HashMap::new(),
            locals: Vec::new(),
            label_stack: Vec::new(),
            string_memory_offset: 0,
            string_constants: Vec::new(),
        };

        // Register imports
        for import in &module.definitions.imports {
            if let Some(alias) = import.used_name() {
                ctx.imports
                    .insert(import.module.to_string(), alias.to_string());
            }
        }

        // Register custom types
        for ty in &module.definitions.custom_types {
            ctx.register_type(ty);
        }

        // Register functions
        for func in &module.definitions.functions {
            ctx.register_function(func);
        }

        ctx
    }

    /// Create a context with additional interfaces (for cross-module compilation).
    pub fn with_interfaces(
        module: &TypedModule,
        interfaces: HashMap<String, ModuleInterface>,
    ) -> Self {
        let mut ctx = Self::from_typed(module);
        ctx.interfaces = interfaces;
        ctx
    }

    /// Register a custom type.
    fn register_type(&mut self, ty: &TypedCustomType) {
        let name = ty.name.to_string();
        let params = ty
            .typed_parameters
            .iter()
            .filter_map(|p| match p.as_ref() {
                gleam_core::type_::Type::Var { type_: tv } => {
                    if let gleam_core::type_::TypeVar::Generic { id } = tv.borrow().deref() {
                        Some(format!("T{}", id))
                    } else {
                        None
                    }
                }
                _ => None,
            })
            .collect();

        let mut constructors = Vec::new();
        for (tag, constructor) in ty.constructors.iter().enumerate() {
            let fields = constructor
                .arguments
                .iter()
                .map(|arg| arg.label.as_ref().map(|(_, n)| n.to_string()))
                .collect();
            constructors.push(ConstructorInfo {
                name: constructor.name.to_string(),
                fields,
                tag: tag as u32,
            });
        }

        self.custom_types.insert(
            name.clone(),
            CustomTypeInfo {
                name,
                params,
                constructors,
                is_opaque: ty.opaque,
            },
        );
    }

    /// Register a function signature.
    fn register_function(&mut self, func: &TypedFunction) {
        if let Some((_, name)) = &func.name {
            let params = func
                .arguments
                .iter()
                .map(|arg| self.type_to_wasm_value(&arg.type_))
                .collect();
            let return_type = self.type_to_wasm_value(&func.return_type);

            // Check if this is an external function
            let (is_import, import_module, import_name) = if let Some(ext) = &func.external_erlang {
                (true, Some(ext.0.to_string()), Some(ext.1.to_string()))
            } else if let Some(ext) = &func.external_javascript {
                (true, Some(ext.0.to_string()), Some(ext.1.to_string()))
            } else {
                (false, None, None)
            };

            self.functions.insert(
                name.to_string(),
                FunctionSig {
                    name: name.to_string(),
                    params,
                    return_type,
                    is_import,
                    import_module,
                    import_name,
                },
            );
        }
    }

    /// Convert a Gleam type to a WASM value type.
    fn type_to_wasm_value(&self, ty: &Type) -> WasmValueType {
        use gleam_core::type_::Type::*;
        match ty {
            Named {
                name,
                module,
                arguments,
                ..
            } => {
                // Resolve type aliases
                if let Some(alias) = self.resolve_type_alias(name, module) {
                    return self.type_to_wasm_value(&alias.type_);
                }

                match (name.as_str(), module.as_str()) {
                    ("Int", "gleam") => WasmValueType::I64,
                    ("Float", "gleam") => WasmValueType::F64,
                    ("String", "gleam") => WasmValueType::StringRef,
                    ("Bool", "gleam") => WasmValueType::I32,
                    ("Nil", "gleam") => WasmValueType::Unit,
                    ("List", "gleam") => WasmValueType::ListRef,
                    ("Result", "gleam") => WasmValueType::ResultRef,
                    ("Option", "gleam") | ("Option", "gleam/option") => WasmValueType::OptionRef,
                    ("BitArray", "gleam") => WasmValueType::BytesRef,
                    (name, module) if module == "gleam" => {
                        // Other gleam types - treat as opaque refs
                        WasmValueType::OpaqueRef(name.to_string())
                    }
                    (name, _) => {
                        // Check if it's a local custom type
                        if self.custom_types.contains_key(name) {
                            WasmValueType::CustomRef(name.to_string())
                        } else {
                            // Imported type - treat as opaque ref
                            WasmValueType::OpaqueRef(name.to_string())
                        }
                    }
                }
            }
            Fn {
                arguments, return_, ..
            } => {
                let params: Vec<_> = arguments
                    .iter()
                    .map(|a| self.type_to_wasm_value(a))
                    .collect();
                let ret = Box::new(self.type_to_wasm_value(return_));
                WasmValueType::Func {
                    params,
                    return_: ret,
                }
            }
            Var { type_ } => match &*type_.borrow() {
                gleam_core::type_::TypeVar::Link { type_ } => self.type_to_wasm_value(type_),
                gleam_core::type_::TypeVar::Generic { id } => WasmValueType::TypeVar(*id),
                gleam_core::type_::TypeVar::Unbound { .. } => WasmValueType::I32,
            },
            Tuple { elements } => {
                let types: Vec<_> = elements
                    .iter()
                    .map(|e| self.type_to_wasm_value(e))
                    .collect();
                WasmValueType::Tuple(types)
            }
        }
    }

    /// Resolve a type alias.
    fn resolve_type_alias(
        &self,
        name: &str,
        module: &str,
    ) -> Option<&gleam_core::type_::TypeAliasConstructor> {
        if module == "gleam" {
            return None;
        }
        self.interfaces
            .get(module)
            .and_then(|iface| iface.type_aliases.get(name))
    }

    /// Push a new label onto the stack.
    pub fn push_label(&mut self, label_type: LabelType, result_type: Option<WasmValueType>) {
        self.label_stack.push(LabelInfo {
            label_type,
            result_type,
            stack_height: self.locals.len(),
        });
    }

    /// Pop a label from the stack.
    pub fn pop_label(&mut self) -> Option<LabelInfo> {
        self.label_stack.pop()
    }

    /// Get the current label.
    pub fn current_label(&self) -> Option<&LabelInfo> {
        self.label_stack.last()
    }

    /// Add a local variable.
    pub fn add_local(&mut self, ty: WasmValueType) -> u32 {
        let idx = self.locals.len() as u32;
        self.locals.push(ty);
        idx
    }

    /// Get a local's type.
    pub fn get_local_type(&self, idx: u32) -> Option<WasmValueType> {
        self.locals.get(idx as usize).cloned()
    }

    /// Clear locals for a new function.
    pub fn clear_locals(&mut self) {
        self.locals.clear();
    }

    /// Add a string constant and return its memory offset.
    pub fn add_string_constant(&mut self, s: &str) -> u32 {
        let offset = self.string_memory_offset;
        self.string_memory_offset += s.len() as u32 + 1; // +1 for null terminator
        self.string_constants.push(s.to_string());
        offset
    }

    /// Get all string constants.
    pub fn string_constants(&self) -> &[String] {
        &self.string_constants
    }

    /// Look up a function signature.
    pub fn get_function(&self, name: &str) -> Option<&FunctionSig> {
        self.functions.get(name)
    }

    /// Look up a custom type.
    pub fn get_custom_type(&self, name: &str) -> Option<&CustomTypeInfo> {
        self.custom_types.get(name)
    }

    /// Look up an import alias.
    pub fn get_import(&self, module: &str) -> Option<&String> {
        self.imports.get(module)
    }

    /// Get the current module name.
    pub fn current_module(&self) -> &str {
        &self.current_module
    }
}
