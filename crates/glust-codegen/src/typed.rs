//! Milestone 2: type-driven code generation from the typed AST.
//!
//! Walks `TypedModule` (produced by gleam-core's `infer_module`) and emits
//! idiomatic Rust. Unlike the Milestone 1 untyped backend this has exact
//! types on every node, so unannotated functions work and `String` coercion
//! never needs a heuristic hint. `use` also arrives here pre-desugared into a
//! `Call` whose final argument is an `Fn` closure.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{bail, Context as _, Result};
use gleam_core::ast::{
    Assignment, AssignmentKind, BinOp, CallArg, ClauseGuard, Constant, MultiPattern, Pattern,
    Statement, TypedExpr, TypedFunction, TypedModule, TypedStatement,
};
use gleam_core::type_::{Type, TypeVar};

use crate::{binop_code, binop_code_with, escape_string, rust_visibility, var_to_rust, ConstructorRef, Context, Emitter};

/// Generate Rust source for a fully typed Gleam module.
///
/// Standalone entry point used by tests and single-module builds; the
/// `interfaces` map holds only the module itself (its own types decide which
/// fields are boxed), so cross-module record resolution is unavailable.
pub fn generate_typed_module(module: &TypedModule) -> Result<String> {
    let own = HashMap::from([(module.name.to_string(), module.type_info.clone())]);
    generate_typed_module_inner(module, &own, &HashMap::new())
}

/// Generate Rust for every module of a package, resolving imported types and
/// record fields against the package's module interfaces.
///
/// Returns `(rust module name, source)` pairs.
pub fn generate_typed_package(modules: &[(String, TypedModule)]) -> Result<Vec<(String, String)>> {
    generate_typed_package_with(modules, &HashMap::new())
}

/// Like [`generate_typed_package`], but also resolving imported types and
/// record fields against pre-built interfaces such as the stdlib.
pub fn generate_typed_package_with(
    modules: &[(String, TypedModule)],
    extra: &HashMap<String, gleam_core::type_::ModuleInterface>,
) -> Result<Vec<(String, String)>> {
    generate_typed_package_with_routing(modules, extra, &HashMap::new())
}

/// Like [`generate_typed_package_with`], but also routing `@external`
/// bindings through port modules: an entry `"crypto" -> "ports_crypto"`
/// makes the wrapper for `@external(erlang, "crypto", f)` call
/// `crate::ports_crypto::f` instead of `crypto::f`.
pub fn generate_typed_package_with_routing(
    modules: &[(String, TypedModule)],
    extra: &HashMap<String, gleam_core::type_::ModuleInterface>,
    external_routing: &HashMap<String, String>,
) -> Result<Vec<(String, String)>> {
    let mut interfaces = HashMap::new();
    for (name, module) in modules {
        interfaces.insert(name.clone(), module.type_info.clone());
    }
    interfaces.extend(
        extra
            .iter()
            .map(|(name, interface)| (name.clone(), interface.clone())),
    );

    modules
        .iter()
        .map(|(name, module)| {
            let rust = generate_typed_module_inner(module, &interfaces, external_routing)?;
            Ok((rust_module_name(name), rust))
        })
        .collect()
}

/// The Rust module name for a Gleam module path.
///
/// `my/mod` becomes `my_mod`; a module named `lib` is renamed because `lib.rs`
/// is the crate root in the generated project, and a module named `main` is
/// renamed because `src/main.rs` is the binary crate root.
pub fn rust_module_name(module: &str) -> String {
    match module {
        "lib" => "crate_lib".to_string(),
        "main" => "crate_main".to_string(),
        // `src/box.gleam` cannot become `mod box;`: `box` is a Rust keyword.
        // A nested module (`shapes/box`) is already `shapes_box`.
        _ if crate::rust_ident(module) != module => format!("crate_{module}"),
        _ => module.replace("/", "_"),
    }
}

/// Transpile a single Gleam module to Rust against the package's interfaces.
fn generate_typed_module_inner(
    module: &TypedModule,
    interfaces: &HashMap<String, gleam_core::type_::ModuleInterface>,
    external_routing: &HashMap<String, String>,
) -> Result<String> {
    let mut ctx = Context::from_typed(
        module.name.as_str(),
        &module.definitions.imports,
        &module.definitions.custom_types,
        interfaces,
    );
    ctx.external_routing = external_routing.clone();
    ctx.echo_file = echo_file(module);
    ctx.line_starts = module.type_info.line_numbers.line_starts.clone();

    let mut out = Emitter::new();

    // Imported modules are emitted as sibling `mod` items in `main.rs`, so a
    // Gleam `import my/mod as m` becomes `use crate::my_mod as m;`. Stdlib
    // modules (`gleam/list`) become `use crate::gleam_list as list;`.
    for import in &module.definitions.imports {
        let module = import.module.as_str();
        if module == "gleam" {
            continue;
        }
        let rust_name = rust_module_name(module);
        // A Gleam import used only for types or fully qualified paths renders
        // as an unused Rust `use`; Gleam itself reports truly unused imports.
        match import.used_name() {
            Some(alias) if alias.as_str() != rust_name => {
                out.push_line("#[allow(unused_imports)]");
                // `import shapes/box` names the module `box`, a Rust keyword.
                let alias = crate::rust_ident(&alias);
                out.push_line(format!("use crate::{rust_name} as {alias};"));
            }
            Some(_) => {
                out.push_line("#[allow(unused_imports)]");
                out.push_line(format!("use crate::{rust_name};"));
            }
            None => {}
        }
    }
    if !module.definitions.imports.is_empty() {
        out.newline();
    }

    // An error names the definition it came from and where that starts, so
    // the CLI can point at the Gleam source line (see `SourceItem`).
    let at = |kind: &'static str, name: &str, location: src_span::SrcSpan| SourceItem {
        module: module.name.to_string(),
        kind,
        name: name.to_string(),
        offset: location.start,
    };

    for ty in &module.definitions.custom_types {
        generate_custom_type(&mut out, ty, &ctx.current_module, &ctx)
            .context(at("type", &ty.name, ty.location))?;
        out.newline();
        generate_inspect_function(&mut out, ty, &ctx).context(at("type", &ty.name, ty.location))?;
        out.newline();
    }

    for constant in &module.definitions.constants {
        generate_constant(&mut out, constant, &ctx)
            .context(at("constant", &constant.name, constant.location))?;
        out.newline();
    }

    for function in &module.definitions.functions {
        let name = function.name.as_ref().map_or("", |(_, name)| name.as_str());
        *ctx.current_function.borrow_mut() = name.to_string();
        generate_function(&mut out, function, &ctx)
            .context(at("function", name, function.location))?;
        out.newline();
    }

    // Patterns look inside a boxed field through a borrow (see
    // `PatternRender::render_boxed`); `&Box<T>` and `&&Box<T>` both coerce
    // to the argument.
    if ctx.uses_unbox.get() {
        out.push_line("#[allow(dead_code)]");
        out.push_line("fn __unbox<T>(boxed: &std::boxed::Box<T>) -> &T {");
        out.push_line_indented("boxed".to_string());
        out.push_line("}");
    }

    // A `utf8_codepoint` segment in a bit array pattern reads one UTF-8
    // character off the front of a byte slice; invalid UTF-8 does not match,
    // as on Erlang.
    // A `bytes-size(n)` segment with a size known only at run time splits
    // the rest of the bytes; too few bytes, or a negative size, do not
    // match, as on Erlang.
    if ctx.uses_bytes_split.get() {
        out.push_line("#[allow(dead_code)]");
        out.push_line("fn __bytes_split(bytes: &[u8], n: i64) -> Option<(&[u8], &[u8])> {");
        out.push_line_indented("let n = usize::try_from(n).ok()?;".to_string());
        out.push_line_indented("(n <= bytes.len()).then(|| bytes.split_at(n))".to_string());
        out.push_line("}");
    }

    if ctx.uses_utf8_split.get() {
        out.push_line("#[allow(dead_code)]");
        out.push_line("fn __utf8_split(bytes: &[u8]) -> Option<(u32, &[u8])> {");
        out.push_line_indented("let len = match *bytes.first()? { 0x00..=0x7f => 1, 0xc2..=0xdf => 2, 0xe0..=0xef => 3, 0xf0..=0xf4 => 4, _ => return None };".to_string());
        out.push_line_indented("let c = std::str::from_utf8(bytes.get(..len)?).ok()?.chars().next()?;".to_string());
        out.push_line_indented("Some((c as u32, &bytes[len..]))".to_string());
        out.push_line("}");
    }

    if ctx.uses_float_split.get() {
        // A float segment matches only bytes that hold a finite float, as
        // on Erlang: NaN and the infinities do not match.
        out.push_line("#[allow(dead_code)]");
        out.push_line("fn __float_split(bytes: &[u8], size: usize, little: bool) -> Option<(f64, &[u8])> {");
        out.push_line_indented("let (head, rest) = bytes.split_at_checked(size)?;".to_string());
        out.push_line_indented("let mut head = head.to_vec();".to_string());
        out.push_line_indented("if little { head.reverse(); }".to_string());
        out.push_line_indented("let value = match size { 2 => crate::gleam_inspect::f16_value(u16::from_be_bytes(head.try_into().ok()?)), 4 => f32::from_be_bytes(head.try_into().ok()?) as f64, _ => f64::from_be_bytes(head.try_into().ok()?) };".to_string());
        out.push_line_indented("value.is_finite().then_some((value, rest))".to_string());
        out.push_line("}");
    }

    if ctx.uses_utf_wide_split.get() {
        // A `utf16_codepoint` or `utf32_codepoint` segment reads one code
        // point off the front, as on Erlang: UTF-16 takes a surrogate pair
        // as one code point, and a lone surrogate, a value past U+10FFFF or
        // too few bytes do not match.
        out.push_line("#[allow(dead_code)]");
        out.push_line("fn __utf_wide_split(bytes: &[u8], wide: bool, little: bool) -> Option<(u32, &[u8])> {");
        out.push_line_indented("let unit = |at: usize, size: usize| -> Option<u32> { let mut part = bytes.get(at..at + size)?.to_vec(); if little { part.reverse(); } Some(part.iter().fold(0u32, |n, b| (n << 8) | u32::from(*b))) };".to_string());
        out.push_line_indented("let (c, len) = if wide { (unit(0, 4)?, 4) } else { match unit(0, 2)? { high @ 0xd800..=0xdbff => match unit(2, 2)? { low @ 0xdc00..=0xdfff => (0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00), 4), _ => return None }, c => (c, 2) } };".to_string());
        out.push_line_indented("char::from_u32(c).map(|_| (c, &bytes[len..]))".to_string());
        out.push_line("}");
    }

    Ok(out.finish())
}

/// The Gleam definition a code generation error came from: attached to the
/// error as context, so a caller with the source text can turn `offset` (a
/// byte offset into the module's source) into a line and column.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceItem {
    /// The Gleam module name, such as `shapes/box`.
    pub module: String,
    /// `type`, `constant` or `function`.
    pub kind: &'static str,
    /// The definition's name.
    pub name: String,
    /// Byte offset of the definition's start in the module's source.
    pub offset: u32,
}

impl std::fmt::Display for SourceItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "in {} `{}` of module `{}`", self.kind, self.name, self.module)
    }
}

/// Where in the module's source the expression that failed starts: attached
/// to an error as context, inside `SourceItem`. It shows as nothing in the
/// message itself; a caller with the source text turns `offset` into a line
/// and column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceSpan {
    /// Byte offset of the expression's start in the module's source.
    pub offset: u32,
}

impl std::fmt::Display for SourceSpan {
    fn fmt(&self, _f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Ok(())
    }
}

fn generate_custom_type(
    out: &mut Emitter,
    ty: &gleam_core::ast::TypedCustomType,
    current_module: &str,
    ctx: &Context,
) -> Result<()> {
    let publicity = rust_visibility(ty.publicity);

    // For opaque types, the type is public but constructors are not exported.
    // In Rust, we model this by making the type public but keeping fields/variants private.
    let is_opaque = ty.opaque;
    let field_publicity = if is_opaque { "" } else { publicity };

    // Gleam values are freely copyable, so generated types derive `Clone` (and
    // `Debug`, for `io.debug`'s `T: Debug` generic). Gleam's `==` is
    // structural on every value, so they derive `PartialEq` too.
    out.push_line("#[derive(Clone, Debug, PartialEq)]");
    // A field that holds a function is a Rust fn pointer, and the derived
    // `PartialEq` compares it. Gleam's `==` compares such a record without a
    // word, so rustc's lint about comparing fn pointers is silenced here.
    let has_fn_field = ty
        .constructors
        .iter()
        .flat_map(|constructor| &constructor.arguments)
        .any(|arg| is_fn_type(&arg.type_));
    if has_fn_field {
        out.push_line("#[allow(unpredictable_function_pointer_comparisons)]");
    }

    // Phantom parameters are dropped (see `phantom_parameters`).
    let kept = kept_arguments(current_module, &ty.name, &ty.typed_parameters, ctx)
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    let params = typed_params(&kept);
    // A field that leads back to this type is a `Box` (see
    // `constructor_boxing`).
    let boxed = |constructor: &gleam_core::ast::RecordConstructor<Arc<Type>>, index: usize, rust: String| {
        let boxing = constructor_boxing(current_module, &ty.name, &constructor.name, ctx);
        if boxing.get(index).copied().unwrap_or(false) {
            format!("std::boxed::Box<{rust}>")
        } else {
            rust
        }
    };
    // In the order of the type's parameters: uses such as `Three<i64, String,
    // bool>` give the arguments in that order (a `HashMap` has none).
    let generic = if params.is_empty() {
        String::new()
    } else {
        format!("<{}>", ordered_params(&kept, &params).join(", "))
    };

    // `type User { User(id: Int, name: String) }` → a Rust struct.
    if let [constructor] = ty.constructors.as_slice() {
        // `type Pair { Pair(Int, String) }` (no labels) → a tuple struct.
        if !constructor.arguments.is_empty()
            && constructor.arguments.iter().all(|arg| arg.label.is_none())
        {
            let fields = constructor
                .arguments
                .iter()
                .enumerate()
                .map(|(i, arg)| {
                    rust_type_params(&arg.type_, &params, current_module, ctx)
                        .map(|ty| format!("{field_publicity}{}", boxed(constructor, i, ty)))
                })
                .collect::<Result<Vec<_>>>()?;
            out.push_line(format!(
                "{publicity}struct {}{generic}({});",
                ty.name,
                fields.join(", ")
            ));
            return Ok(());
        }
        if !constructor.arguments.is_empty() {
            out.push_line(format!("{publicity}struct {}{generic} {{", ty.name));
            {
                let _indent = out.indent();
                for (i, arg) in constructor.arguments.iter().enumerate() {
                    let (label, ty) = labelled_arg_type(arg, &params, current_module, ctx)?;
                    out.push_line(format!("{field_publicity}{label}: {},", boxed(constructor, i, ty)));
                }
            }
            out.push_line("}");
            return Ok(());
        }
    }

    // `type Color { Red, Green }` → a unit-style enum.
    if ty.constructors.iter().all(|c| c.arguments.is_empty()) {
        out.push_line(format!("{publicity}enum {}{generic} {{", ty.name));
        {
            let _indent = out.indent();
            for constructor in &ty.constructors {
                out.push_line(format!("{},", constructor.name));
            }
        }
        out.push_line("}");
        return Ok(());
    }

    // Otherwise a general enum; every variant may carry positional fields.
    out.push_line(format!("{publicity}enum {}{generic} {{", ty.name));
    {
        let _indent = out.indent();
        for constructor in &ty.constructors {
            if constructor.arguments.is_empty() {
                out.push_line(format!("{},", constructor.name));
                continue;
            }
            // Fully labelled variants become struct variants, so labelled
            // construction and patterns (`Note(weight: w)`) map one to one.
            if constructor.arguments.iter().all(|arg| arg.label.is_some()) {
                let fields = constructor
                    .arguments
                    .iter()
                    .enumerate()
                    .map(|(i, arg)| {
                        let (label, ty) = labelled_arg_type(arg, &params, current_module, ctx)?;
                        Ok(format!("{label}: {}", boxed(constructor, i, ty)))
                    })
                    .collect::<Result<Vec<_>>>()?;
                out.push_line(format!("{} {{ {} }},", constructor.name, fields.join(", ")));
                continue;
            }
            let fields = constructor
                .arguments
                .iter()
                .enumerate()
                .map(|(i, arg)| {
                    rust_type_params(&arg.type_, &params, current_module, ctx)
                        .map(|ty| boxed(constructor, i, ty))
                })
                .collect::<Result<Vec<_>>>()?;
            out.push_line(format!("{}({}),", constructor.name, fields.join(", ")));
        }
    }
    out.push_line("}");
    Ok(())
}

fn generate_constant(
    out: &mut Emitter,
    constant: &gleam_core::ast::TypedModuleConstant,
    ctx: &Context,
) -> Result<()> {
    let publicity = rust_visibility(constant.publicity);

    // Gleam constants are lower case by the language's own rules. The typer
    // copies a constant's value into each guard that uses it, so a private
    // constant may have no Rust use left; Gleam already warns about truly
    // unused ones.
    out.push_line("#[allow(dead_code)]");
    match constant_form(&constant.value) {
        // Gleam strings are immutable and `const` cannot own a `String` in
        // Rust, so a String constant becomes a `&'static str`.
        ConstantForm::Str => {
            let code = constant_to_rust(&constant.value, ctx)?;
            out.push_line(format!(
                "{publicity}const {}: &'static str = {code};",
                constant_ident(&constant.name, &constant.value)
            ));
        }
        // Rust needs a `const`'s type written out: `pub const limit: i64 = 200i64;`.
        ConstantForm::Plain => {
            let code = constant_to_rust(&constant.value, ctx)?;
            let ty = rust_type(
                &constant.type_,
                &mut HashMap::new(),
                false,
                &ctx.current_module,
                ctx,
            )?;
            out.push_line(format!(
                "{publicity}const {}: {ty} = {code};",
                constant_ident(&constant.name, &constant.value)
            ));
        }
        // A Rust `const` cannot own heap values (`String`, `Vec`), so a
        // constant that holds them is a function that builds the value:
        // `pub fn home() -> Point { Point { x: 1i64, label: "home".to_string() } }`.
        ConstantForm::Function => {
            let code = owned_constant_to_rust(&constant.value, ctx)?;
            let ty = rust_type(
                &constant.type_,
                &mut HashMap::new(),
                false,
                &ctx.current_module,
                ctx,
            )?;
            out.push_line(format!("{publicity}fn {}() -> {ty} {{", constant.name));
            {
                let _indent = out.indent();
                out.push_line(code);
            }
            out.push_line("}");
        }
    }
    Ok(())
}

/// How a module constant is rendered in Rust, and so how a use of it reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ConstantForm {
    /// `const limit: i64 = 200i64;`, used as `limit`.
    Plain,
    /// `const name: &'static str = "...";`, used as `name.to_string()`.
    Str,
    /// `fn home() -> Point { ... }`, used as `home()`.
    Function,
}

/// The form of a constant, decided from its value alone, so that its
/// definition and every use, in this module or another, agree.
fn constant_form(literal: &Constant<Arc<Type>>) -> ConstantForm {
    if matches!(literal, Constant::String { .. }) {
        return ConstantForm::Str;
    }
    // An operator may call `format!` or other constants' functions, which a
    // Rust `const` cannot.
    if matches!(literal, Constant::BinaryOperator { .. }) {
        return ConstantForm::Function;
    }
    let type_ = literal.type_();
    if type_is_copy(&type_) || is_fn_type(&type_) {
        ConstantForm::Plain
    } else {
        ConstantForm::Function
    }
}

/// Whether a type is a function type, following type variable links.
fn is_fn_type(ty: &Type) -> bool {
    match ty {
        Type::Fn { .. } => true,
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => is_fn_type(type_),
            _ => false,
        },
        _ => false,
    }
}

/// A use of a constant whose Rust name is `path`, as an owned Gleam value.
/// The Rust name of a module constant. A Rust `const` takes part in
/// patterns, so a local variable of the same name, which Gleam allows,
/// would compare against the constant instead of binding a new name
/// (`fn words(text: String)` beside `const text`). `CONST_TEXT` can be
/// neither a Gleam variable (lower case) nor a Gleam type or constructor
/// (no `_`). A constant that is a function (`fn home()`) keeps its name:
/// a local variable may shadow a function.
fn constant_ident(name: &str, literal: &Constant<Arc<Type>>) -> String {
    match constant_form(literal) {
        ConstantForm::Function => crate::rust_ident(name),
        ConstantForm::Str | ConstantForm::Plain => format!("CONST_{}", name.to_uppercase()),
    }
}

fn constant_use(path: String, literal: &Constant<Arc<Type>>) -> String {
    match constant_form(literal) {
        ConstantForm::Plain => path,
        ConstantForm::Str => format!("{path}.to_string()"),
        ConstantForm::Function => format!("{path}()"),
    }
}

fn generate_function(out: &mut Emitter, function: &TypedFunction, ctx: &Context) -> Result<()> {
    let publicity = rust_visibility(function.publicity);
    let name = function
        .name
        .as_ref()
        .map(|(_, n)| crate::rust_ident(n))
        .unwrap_or_default();

    // Generic type variables are renamed `T`, `U`, ... in order of first
    // appearance in the signature, and every function that mentions them must
    // declare them: `pub fn identity<T>(x: T) -> T`.
    let signature_ids = collect_signature_ids(function, ctx);
    let mut generics = HashMap::new();
    let generic_names = signature_ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            generic_letter(i, &mut generics, *id);
            generics[id].clone()
        })
        .collect::<Vec<_>>();
    // Gleam allows `==` on every type, so a type parameter must be
    // comparable too. Records and custom types already derive PartialEq, so
    // this costs callers nothing. With `with_static`, the parameters are also
    // `'static`, which every Gleam value is (values are owned, never borrowed
    // references), so that costs callers nothing either.
    let declare = |with_static: bool| {
        if generic_names.is_empty() {
            String::new()
        } else {
            let lifetime = if with_static { " + 'static" } else { "" };
            format!(
                "<{}>",
                generic_names
                    .iter()
                    .map(|g| {
                        format!(
                            "{g}: {} + std::fmt::Debug + {}{lifetime}",
                            std_trait("Clone", &ctx.current_module, ctx),
                            std_trait("PartialEq", &ctx.current_module, ctx)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    };
    let generic_decl = declare(false);

    let args = function
        .arguments
        .iter()
        .map(|arg| {
            let name = arg
                .get_variable_name()
                .map(|n| crate::rust_ident(n))
                .unwrap_or_else(|| "_".to_string());
            let ty = rust_type(&arg.type_, &mut generics, true, &ctx.current_module, ctx)?;
            Ok((name, ty))
        })
        .collect::<Result<Vec<_>>>()?;

    // A returned function type is `impl Fn` too, so a function can return a
    // closure that captures its arguments (`fn adder(x) { fn(y) { x + y } }`).
    let return_ty = rust_type(
        &function.return_type,
        &mut generics,
        true,
        &ctx.current_module,
        ctx,
    )?;

    // FFI: an `@external(erlang, MODULE, FUNCTION)` function has no Gleam body;
    // its `MODULE`/`FUNCTION` name the Rust path to call
    // (`ports_crypto::hmac_sha1`, `serde_json::to_string`, `std::time::...`).
    if let Some((module, external_function, _)) = &function.external_erlang {
        let module = module.to_string();
        let external_function = external_function.to_string();
        out.push_line(format!(
            "{publicity}fn {name}{generic_decl}({}) -> {return_ty} {{",
            args.iter()
                .map(|(n, t)| format!("{n}: {t}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        {
            let _indent = out.indent();
            let arg_names = args
                .iter()
                .map(|(n, _)| n.clone())
                .collect::<Vec<_>>()
                .join(", ");
            // `[ffi.mappings]` entries with a `module` (port) target route the
            // binding through a crate-local port module, called by its GLEAM
            // name — a port module implements the Gleam API (that is the
            // contract the LLM generator prompts for and the compile gate
            // verifies). Otherwise the module string is the Rust path itself
            // (`std::*`, `ports_*`, or a crate) called by the external FN name.
            let target = if let Some(port) = ctx.external_routing.get(&module) {
                format!("crate::{port}::{name}")
            } else if module == "std" || module.starts_with("std::") {
                format!("{module}::{external_function}")
            } else if module.starts_with("ports_") {
                format!("crate::{module}::{external_function}")
            } else {
                format!("{module}::{external_function}")
            };
            out.push_line(format!("{target}({arg_names})"));
        }
        out.push_line("}");
        return Ok(());
    }

    // The body comes first: it decides whether the parameters must be
    // `'static` (a `case` of function type, see `fn_case`).
    let outer_dyn_fn = ctx.uses_dyn_fn.replace(false);
    let outer_discards = ctx.discards_result.replace(false);
    let params = function
        .arguments
        .iter()
        .filter_map(|arg| arg.get_variable_name().map(|n| n.to_string()))
        .collect();
    let outer_params = ctx.function_params.replace(params);
    let mut tail_calls = HashSet::new();
    if let Some((_, gleam_name)) = &function.name {
        collect_tail_calls(
            &function.body,
            gleam_name,
            &ctx.current_module,
            function.arguments.len(),
            &mut tail_calls,
        );
    }
    let loops = !tail_calls.is_empty();
    let outer_tail_calls = ctx.tail_calls.replace(tail_calls);
    let mut body = Emitter::new();
    ctx.block_start.set(None);
    let emitted = emit_statements(&mut body, &function.body, &mut generics, ctx);
    ctx.tail_calls.replace(outer_tail_calls);
    let with_static = ctx.uses_dyn_fn.replace(outer_dyn_fn);
    let discards_result = ctx.discards_result.replace(outer_discards);
    ctx.function_params.replace(outer_params);
    let generic_decl = declare(with_static);
    emitted?;
    // A function that calls itself in tail position runs as a loop: its
    // arguments are kept in one tuple, unpacked at the top of each round,
    // and a tail call refills the tuple and continues (see `tail_jump`).
    let args = if loops {
        args.into_iter()
            .enumerate()
            .map(|(i, (n, t))| if n == "_" { (format!("__d{i}"), t) } else { (n, t) })
            .collect::<Vec<_>>()
    } else {
        args
    };
    if loops {
        out.push_line("#[allow(unused_mut, unused_variables)]");
    }
    if discards_result {
        // Gleam has already warned about the unused `Result`.
        out.push_line("#[allow(unused_must_use)]");
    }
    out.push_line(format!(
        "{publicity}fn {name}{generic_decl}({}) -> {return_ty} {{",
        args.iter()
            .map(|(n, t)| match t.strip_prefix(&fn_parameter_head(&ctx.current_module, ctx)) {
                // A function argument may end up in an `Rc<dyn Fn>` too.
                Some(rest) if with_static => format!(
                    "{n}: impl {} + 'static + {}{rest}",
                    std_trait("Clone", &ctx.current_module, ctx),
                    std_trait("Fn", &ctx.current_module, ctx)
                ),
                _ => format!("{n}: {t}"),
            })
            .collect::<Vec<_>>()
            .join(", ")
    ));
    {
        let _indent = out.indent();
        let body = body.finish();
        if loops {
            let names = args.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>();
            let tuple = format!("({},)", names.join(", "));
            out.push_line(format!("let mut __args = {tuple};"));
            out.push_line("loop {");
            out.push_line(format!("let {tuple} = __args;"));
            out.push_line("return {");
            out.push_line(body);
            out.push_line("};");
            out.push_line("}");
        } else if !body.is_empty() {
            out.push_line(body);
        }
    }
    out.push_line("}");
    Ok(())
}

/// Record in `calls` the offset of each call to `function` (of module
/// `module`, with `arity` arguments) that is in tail position in `body`:
/// the last expression, through `case` arms and blocks, never inside a
/// closure or a `use` callback.
fn collect_tail_calls(
    body: &[TypedStatement],
    function: &str,
    module: &str,
    arity: usize,
    calls: &mut HashSet<u32>,
) {
    if let Some(Statement::Expression(last)) = body.last() {
        collect_tail_call(last, function, module, arity, calls);
    }
}

fn collect_tail_call(
    expr: &TypedExpr,
    function: &str,
    module: &str,
    arity: usize,
    calls: &mut HashSet<u32>,
) {
    match expr {
        TypedExpr::Call {
            fun,
            arguments,
            location,
            ..
        } => {
            if is_self_call(fun, arguments.len(), function, module, arity) {
                calls.insert(location.start);
            }
            // `acc |> go(rest, _)` applies the capture `fn(_capture) {
            // go(rest, _capture) }` to the piped value.
            if captured_self_call(fun, arguments.len(), function, module, arity).is_some() {
                calls.insert(location.start);
            }
        }
        TypedExpr::Case { clauses, .. } => {
            for clause in clauses {
                collect_tail_call(&clause.then, function, module, arity, calls);
            }
        }
        TypedExpr::Block { statements, .. } => {
            collect_tail_calls(statements, function, module, arity, calls)
        }
        // `acc |> go(rest, _)`: the last step of a pipeline is the call; the
        // earlier steps are `let`s in the block that ends with it.
        TypedExpr::Pipeline { finally, .. } => {
            collect_tail_call(finally, function, module, arity, calls)
        }
        _ => {}
    }
}

fn is_self_call(fun: &TypedExpr, given: usize, function: &str, module: &str, arity: usize) -> bool {
    let TypedExpr::Var { constructor, .. } = fun else {
        return false;
    };
    let gleam_core::type_::ValueConstructorVariant::ModuleFn { module: m, name: n, .. } =
        &constructor.variant
    else {
        return false;
    };
    m.as_str() == module && n.as_str() == function && given == arity
}

/// For a capture applied to one value, `fn(_capture) { go(a, _capture) }`
/// where `go` is the function itself: the capture's parameter name and the
/// inner call's arguments.
fn captured_self_call<'a>(
    fun: &'a TypedExpr,
    given: usize,
    function: &str,
    module: &str,
    arity: usize,
) -> Option<(&'a str, &'a [CallArg<TypedExpr>])> {
    let TypedExpr::Fn {
        kind: gleam_core::ast::FunctionLiteralKind::Capture { .. },
        arguments: params,
        body,
        ..
    } = fun
    else {
        return None;
    };
    if given != 1 || params.len() != 1 || body.len() != 1 {
        return None;
    }
    let Statement::Expression(TypedExpr::Call { fun: inner, arguments, .. }) = body.first() else {
        return None;
    };
    if !is_self_call(inner, arguments.len(), function, module, arity) {
        return None;
    }
    let param = params[0].get_variable_name()?;
    Some((param.as_str(), arguments.as_slice()))
}

/// A tail call of the function to itself: compute every argument first
/// (they may read the current ones), then refill `__args` and go round the
/// loop again. Arguments are passed as they are, so their types stay those
/// of the parameters.
fn tail_jump(
    arguments: &[CallArg<TypedExpr>],
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    let mut out = Emitter::new();
    out.push_line("{");
    let mut names = Vec::new();
    for (i, argument) in arguments.iter().enumerate() {
        let value = render_arg(argument, generics, ctx)?;
        out.push_line(format!("let __next{i} = {value};"));
        names.push(format!("__next{i}"));
    }
    out.push_line(format!("__args = ({},);", names.join(", ")));
    out.push_line("continue;");
    out.push_line("}");
    Ok(out.finish_inline())
}

/// Collect the generic type-variable ids mentioned in a function's signature,
/// in deterministic (traversal) order.
fn collect_signature_ids(function: &TypedFunction, ctx: &Context) -> Vec<u64> {
    let mut ids = Vec::new();
    for arg in &function.arguments {
        collect_type_ids(&arg.type_, &mut ids, ctx, &mut Vec::new());
    }
    collect_type_ids(&function.return_type, &mut ids, ctx, &mut Vec::new());
    ids
}

/// Push the generic/unbound type-variable ids in `ty` onto `ids` (no dupes).
/// The arguments of a custom type's phantom parameters are left out, because
/// the Rust type drops them (see [`phantom_parameters`]). `seen` holds the
/// types already being looked at, with their assumed answer.
fn collect_type_ids(ty: &Type, ids: &mut Vec<u64>, ctx: &Context, seen: &mut Assumed) {
    match ty {
        Type::Named {
            module,
            name,
            arguments,
            ..
        } => {
            for argument in kept_arguments_seen(module, name, arguments, ctx, seen) {
                collect_type_ids(argument, ids, ctx, seen);
            }
        }
        Type::Fn {
            arguments, return_, ..
        } => {
            for argument in arguments {
                collect_type_ids(argument, ids, ctx, seen);
            }
            collect_type_ids(return_, ids, ctx, seen);
        }
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Generic { id } | TypeVar::Unbound { id } => {
                if !ids.contains(id) {
                    ids.push(*id);
                }
            }
            TypeVar::Link { type_ } => collect_type_ids(type_, ids, ctx, seen),
        },
        Type::Tuple { elements, .. } => {
            for element in elements {
                collect_type_ids(element, ids, ctx, seen);
            }
        }
    }
}

/// Which type parameters of the custom type `module.name` are phantom: used
/// by no field of any variant, as `stage` in
/// `type Text(stage) { Text(body: String) }`. Rust rejects a type parameter
/// that no field uses (E0392), and Gleam's typer has already checked every
/// use of it, so the Rust type drops it: `Text(Draft)` is `Text`. An empty
/// result means none is phantom (also for a type with no variants, such as
/// an external one).
fn phantom_parameters(module: &str, name: &str, ctx: &Context, seen: &mut Assumed) -> Vec<bool> {
    let Some(constructors) = ctx
        .interfaces
        .get(module)
        .and_then(|interface| interface.types_value_constructors.get(name))
    else {
        return Vec::new();
    };
    if constructors.variants.is_empty() || constructors.type_parameters_ids.is_empty() {
        return Vec::new();
    }
    let key = (module.to_string(), name.to_string());
    if let Some((_, mask)) = seen.iter().find(|(k, _)| *k == key) {
        return mask.clone();
    }
    // A type that refers to itself (`type P(a) { P(next: Option(P(a))) }`)
    // is worked out by starting from "every parameter is phantom" and
    // keeping each parameter some field then uses, until nothing changes.
    // A parameter used only by the type's own recursive fields stays
    // phantom, as Rust requires.
    let mut mask = vec![true; constructors.type_parameters_ids.len()];
    loop {
        seen.push((key.clone(), mask.clone()));
        let mut used = Vec::new();
        for variant in &constructors.variants {
            for field in &variant.parameters {
                collect_type_ids(&field.type_, &mut used, ctx, seen);
            }
        }
        seen.pop();
        let next: Vec<bool> = constructors
            .type_parameters_ids
            .iter()
            .map(|id| !used.contains(id))
            .collect();
        if next == mask {
            return mask;
        }
        mask = next;
    }
}

/// The custom types whose phantom parameters are being worked out, with the
/// answer assumed for each so far (see [`phantom_parameters`]).
type Assumed = Vec<((String, String), Vec<bool>)>;

/// The type arguments of `module.name` that its Rust type keeps: all but
/// those in phantom positions (see [`phantom_parameters`]).
fn kept_arguments<'a>(module: &str, name: &str, arguments: &'a [Arc<Type>], ctx: &Context) -> Vec<&'a Arc<Type>> {
    kept_arguments_seen(module, name, arguments, ctx, &mut Vec::new())
}

fn kept_arguments_seen<'a>(
    module: &str,
    name: &str,
    arguments: &'a [Arc<Type>],
    ctx: &Context,
    seen: &mut Assumed,
) -> Vec<&'a Arc<Type>> {
    let phantom = phantom_parameters(module, name, ctx, seen);
    arguments
        .iter()
        .enumerate()
        .filter(|(i, _)| !phantom.get(*i).copied().unwrap_or(false))
        .map(|(_, argument)| argument)
        .collect()
}

fn emit_statements(
    out: &mut Emitter,
    statements: &[TypedStatement],
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<()> {
    let last = statements.len().saturating_sub(1);
    // A `let` binds owned values that hide outer pattern borrows of the
    // same names until the block ends.
    let mut shadowed = Vec::new();
    let result = emit_statements_in(out, statements, last, &mut shadowed, generics, ctx);
    for saved in shadowed.into_iter().rev() {
        leave_clause(ctx, saved);
    }
    result
}

fn emit_statements_in(
    out: &mut Emitter,
    statements: &[TypedStatement],
    last: usize,
    shadowed: &mut Vec<Vec<(String, bool)>>,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<()> {
    for (i, statement) in statements.iter().enumerate() {
        match statement {
            Statement::Expression(expr) => {
                if i != last && holds_result(&expr.type_()) {
                    ctx.discards_result.set(true);
                }
                let code = match ctx.block_start.get() {
                    Some(start) if i == last => block_result(expr, start, generics, ctx)?,
                    _ => expr_to_rust(expr, generics, ctx)?,
                };
                let sep = if i == last { "" } else { ";" };
                out.push_line(format!("{code}{sep}"));
            }
            Statement::Assignment(assignment) => {
                // `let assert pattern = value` needs refutable-pattern handling
                // and consumes the rest of the block into a `match` arm.
                if assignment.kind.is_assert() {
                    emit_assert(out, assignment, &statements[i + 1..], generics, ctx)?;
                    break;
                }
                let mut renderer = PatternRender::new(ctx);
                let pattern = renderer.render(&assignment.pattern)?;
                // `let t = a.title` must leave `a` whole for later use.
                let value = bound_value(&assignment.value, generics, ctx)?;
                if i == last {
                    // A `let` that ends a block evaluates to its value.
                    out.push_line("{");
                    out.push_line(format!("let __value = {value};"));
                    out.push_line(format!("let {pattern} = __value.clone();"));
                    let unbox = renderer.let_statements();
                    if !unbox.is_empty() {
                        out.push_line(unbox);
                    }
                    out.push_line("__value");
                    out.push_line("}");
                } else {
                    out.push_line(format!("let {pattern} = {value};"));
                    let unbox = renderer.let_statements();
                    if !unbox.is_empty() {
                        out.push_line(unbox);
                    }
                    shadowed.push(enter_clause(ctx, &[(&assignment.pattern, false)]));
                }
            }
            Statement::Use(use_) => {
                // In the typed AST `use` is already desugared into a call whose
                // last argument is an `Fn` closure holding the rest of the block.
                let TypedExpr::Call {
                    fun,
                    arguments,
                    type_,
                    ..
                } = use_.call.as_ref()
                else {
                    bail!("unexpected `use` shape: expected a function call");
                };
                let code = render_call(fun, arguments, type_, generics, ctx)?;
                let sep = if i == last { "" } else { ";" };
                out.push_line(format!("{code}{sep}"));
            }
            Statement::Assert(assert) => {
                // `assert bool_expr` — a plain boolean assertion.
                let value = expr_to_rust(&assert.value, generics, ctx)?;
                let fail = crash_code(
                    "assert",
                    assert.message.as_ref(),
                    assert.location.start,
                    None,
                    generics,
                    ctx,
                )?;
                let sep = if i == last { "" } else { ";" };
                out.push_line(format!("if !({value}) {{ {fail} }}{sep}"));
            }
        }
    }
    Ok(())
}

/// A Gleam crash (`panic`, `todo`, `assert`, `let assert`): a call to the
/// runtime's `crash`, which reports it as `gleam run` does, with the Gleam
/// file, module, function and line (Gleam's `gleam@@main.erl`). A message
/// is a `String` expression, evaluated only when the program crashes.
/// `value` is Rust code for the Gleam text of a `let assert`'s unmatched
/// value.
fn crash_code(
    kind: &str,
    message: Option<&TypedExpr>,
    offset: u32,
    value: Option<String>,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    let message = match message {
        Some(TypedExpr::String { value, .. }) => {
            format!("Some({}.to_string())", escape_string(value))
        }
        Some(message) => format!(
            "Some(std::string::String::from({}))",
            expr_to_rust(message, generics, ctx)?
        ),
        None => "None".to_string(),
    };
    let value = match value {
        Some(code) => format!("Some({code})"),
        None => "None".to_string(),
    };
    Ok(format!(
        "crate::gleam_inspect::crash({}, {}, {}, {}, {}, {message}, {value})",
        escape_string(kind),
        escape_string(&ctx.echo_file),
        escape_string(&ctx.current_module),
        escape_string(&ctx.current_function.borrow()),
        line_of(&ctx.line_starts, offset),
    ))
}

/// Render `let assert pattern = value`, restructuring the rest of the block
/// into the successful `match` arm so the pattern's bindings stay in scope.
fn emit_assert(
    out: &mut Emitter,
    assignment: &Assignment<Arc<Type>, TypedExpr>,
    rest: &[TypedStatement],
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<()> {
    // A list is matched by reference; anything else is moved into the
    // `match`, so `let assert "x" = a.title` must not move out of `a`.
    let value = if is_list_pattern(&assignment.pattern) {
        expr_to_rust(&assignment.value, generics, ctx)?
    } else {
        bound_value(&assignment.value, generics, ctx)?
    };
    let message = match &assignment.kind {
        AssignmentKind::Assert { message, .. } => message,
        _ => unreachable!("called for a non-assert assignment"),
    };
    // The report shows the value that did not match, as Gleam's does. The
    // failing arm binds it by reference (`ref __unmatched`); a list subject
    // is a slice there, so it is made a `Vec` again to be printed.
    let unmatched = if is_list_pattern(&assignment.pattern) {
        "&__unmatched.to_vec()"
    } else {
        "__unmatched"
    };
    let shown = inspect_code(unmatched, &assignment.value.type_(), &HashMap::new(), 0, ctx).ok();
    let fail = crash_code(
        "let assert",
        message.as_ref(),
        assignment.location.start,
        shown,
        generics,
        ctx,
    )?;
    let mut renderer = PatternRender::new(ctx);

    // A list pattern matches a `Vec` via slice patterns, which require a
    // borrowed subject; its bindings are then references.
    // Its other bindings are owned and hide outer borrows of their names.
    let borrow_subject = is_list_pattern(&assignment.pattern);
    let saved = enter_clause(ctx, &[(&assignment.pattern, borrow_subject)]);

    let pattern = renderer.render_top(&assignment.pattern, borrow_subject)?;
    let string_guard = renderer.guard_with(None);
    let unbox = renderer.let_statements();
    let guard = match string_guard {
        Some(extra) => format!(" if {extra}"),
        None => String::new(),
    };

    // As the last statement, `let assert` evaluates to the asserted value
    // (Gleam's `let` returns its value). Keep the value, check a clone.
    let tail = rest.is_empty();
    let (value, subject) = if tail {
        out.push_line("{");
        out.push_line(format!("let __asserted = {value};"));
        ("__asserted.clone()".to_string(), "__asserted".to_string())
    } else {
        (value, String::new())
    };

    // Irrefutable patterns are plain `let` bindings.
    if pattern_is_irrefutable(&assignment.pattern) {
        out.push_line(format!("let {pattern} = {value};"));
        if !unbox.is_empty() {
            out.push_line(unbox);
        }
        if tail {
            out.push_line(subject);
            out.push_line("}");
        }
        let result = emit_statements(out, rest, generics, ctx);
        leave_clause(ctx, saved);
        return result;
    }

    // Refutable patterns: `match` on the value, panicking on failure.
    out.push_line(if borrow_subject {
        format!("match {}.as_slice() {{", match_subject(&value))
    } else {
        format!("match {} {{", match_subject(&value))
    });
    {
        let _indent = out.indent();
        if rest.is_empty() {
            out.push_line(format!("{pattern}{guard} => {{}},"));
        } else {
            let mut body = Emitter::new();
            if let Err(error) = emit_statements(&mut body, rest, generics, ctx) {
                leave_clause(ctx, saved);
                return Err(error);
            }
            let body = renderer.wrap(body.finish_inline());
            let mut arm = Emitter::new();
            arm.push_line(format!("{pattern}{guard} => {{"));
            arm.push_line_indented(body);
            arm.push_line("},");
            out.push_line(arm.finish_inline());
        }
        out.push_line(format!("#[allow(unused_variables)] ref __unmatched => {fail},"));
    }
    out.push_line("}");
    if tail {
        out.push_line(subject);
        out.push_line("}");
    }

    leave_clause(ctx, saved);
    Ok(())
}

/// Whether a pattern binds without the possibility of failing.
fn pattern_is_irrefutable(pattern: &Pattern<Arc<Type>>) -> bool {
    match pattern {
        Pattern::Variable { .. } | Pattern::Discard { .. } => true,
        Pattern::Assign { pattern, .. } => pattern_is_irrefutable(pattern),
        Pattern::Tuple { elements, .. } => elements.iter().all(pattern_is_irrefutable),
        _ => false,
    }
}

/// An error from inside an expression carries that expression's place
/// (`SourceSpan`). The innermost expression wins, so the CLI points at the
/// exact expression Glust could not generate, not only at its definition.
fn expr_to_rust(
    expr: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    expr_code(expr, generics, ctx).map_err(|err| at_span(err, expr.location().start))
}

/// `err` with the place `offset` attached, unless a deeper place already is.
fn at_span(err: anyhow::Error, offset: u32) -> anyhow::Error {
    if err.downcast_ref::<SourceSpan>().is_some() {
        err
    } else {
        err.context(SourceSpan { offset })
    }
}

fn expr_code(
    expr: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    // A named function that returns a function, used as a value: a closure
    // that boxes what it returns, as the function type says (see
    // `rust_type`). Called directly, it is just itself.
    let as_callee = ctx.callee.replace(false);
    if !as_callee {
        if let Some(code) = boxing_function_value(expr, generics, ctx)? {
            return Ok(code);
        }
    }
    // `string.inspect` or `io.debug` passed as a function value
    // (`list.map(xs, string.inspect)`): a closure that knows the type.
    if let Some(printer) = inspecting_function(expr) {
        return inspecting_closure(printer, &expr.type_(), generics, ctx);
    }
    match expr {
        TypedExpr::Int { value, .. } => Ok(format!("{value}i64")),
        TypedExpr::Float { value, .. } => Ok(value.to_string()),
        TypedExpr::String { value, type_, .. } => {
            let literal = escape_string(value);
            if is_string_ty(type_) {
                Ok(format!("{literal}.to_string()"))
            } else {
                Ok(literal)
            }
        }
        TypedExpr::Var {
            name, constructor, ..
        } => {
            if name.as_str() == "None"
                && matches!(
                    constructor.variant,
                    gleam_core::type_::ValueConstructorVariant::Record { .. }
                )
            {
                if let Some(code) = typed_none(&constructor.type_, generics, ctx) {
                    return Ok(code);
                }
            }
            // A function imported by name (`import shapes.{double}`, also
            // `double as twice`): Rust only knows the module, so give the path.
            if let gleam_core::type_::ValueConstructorVariant::ModuleFn {
                module,
                name: function,
                ..
            } = &constructor.variant
            {
                if module.as_str() != ctx.current_module {
                    return Ok(format!(
                        "crate::{}::{}",
                        rust_module_name(module),
                        crate::rust_ident(function)
                    ));
                }
            }
            if ctx.borrowed_bindings.borrow().contains(name.as_str()) {
                let name = crate::rust_ident(name);
                if type_is_copy(&constructor.type_) {
                    Ok(format!("*({name})"))
                } else if is_list_type(&constructor.type_) {
                    // A list bound inside a slice pattern is `&[T]` (a tail) or
                    // `&Vec<T>`; either way `to_vec` gives the owned list back.
                    Ok(format!("{name}.to_vec()"))
                } else {
                    Ok(format!("{name}.clone()"))
                }
            } else if let Some(path) = imported_record_path(name, constructor, ctx) {
                Ok(path)
            } else if let Some(code) = local_constructor_value(name, constructor, ctx) {
                Ok(code)
            } else if let gleam_core::type_::ValueConstructorVariant::ModuleConstant {
                literal,
                module,
                name: constant,
                ..
            } = &constructor.variant
            {
                // See `generate_constant`: a string constant is a `&'static
                // str` and a constant holding heap values is a function. One
                // imported by name (`import config.{limit}`) needs its path.
                let path = if module.as_str() == ctx.current_module {
                    match constant_form(literal) {
                        ConstantForm::Function => var_to_rust(name, ctx),
                        _ => constant_ident(constant, literal),
                    }
                } else {
                    format!("crate::{}::{}", rust_module_name(module), constant_ident(constant, literal))
                };
                Ok(constant_use(path, literal))
            } else if let Some(code) = narrowed_constant(name, constructor, ctx) {
                Ok(code)
            } else if ctx.captured_bindings.borrow().contains(name.as_str())
                && !type_is_copy(&constructor.type_)
            {
                Ok(format!("{}.clone()", var_to_rust(name, ctx)))
            } else {
                Ok(var_to_rust(name, ctx))
            }
        }
        TypedExpr::Block {
            statements,
            location,
            ..
        } => {
            let mut out = Emitter::new();
            out.push_line("{");
            let outer = ctx.block_start.replace(Some(location.start));
            let result = {
                let _indent = out.indent();
                emit_statements(&mut out, statements, generics, ctx)
            };
            ctx.block_start.set(outer);
            result?;
            out.push_line("}");
            Ok(out.finish_inline())
        }
        TypedExpr::Pipeline {
            first_value,
            assignments,
            finally,
            ..
        } => {
            let mut out = Emitter::new();
            out.push_line("{");
            {
                let _indent = out.indent();
                // Like a `let`: `xs |> f` must leave `xs` (or `p.items`)
                // whole for a later use.
                let first = bound_value(&first_value.value, generics, ctx)?;
                out.push_line(format!("let {} = {first};", first_value.name));
                let mut previous = first_value.name.to_string();
                for (assignment, _) in assignments {
                    let value = pipe_step_to_rust(&assignment.value, &previous, generics, ctx)?;
                    out.push_line(format!("let {} = {value};", assignment.name));
                    previous = assignment.name.to_string();
                }
                let tail = pipe_step_to_rust(finally, &previous, generics, ctx)?;
                out.push_line(tail);
            }
            out.push_line("}");
            Ok(out.finish_inline())
        }
        TypedExpr::Fn {
            arguments, body, type_, ..
        } => {
            // A closure that returns a function returns it boxed, as its
            // type says (see `rust_type`): `-> Rc<dyn Fn..>` and `Rc::new`.
            let boxed_return = match returned_function(type_) {
                Some(returned) => {
                    ctx.uses_dyn_fn.set(true);
                    let rendered = rust_type(&returned, generics, false, &ctx.current_module, ctx)?;
                    Some(boxed_function(&rendered, &ctx.current_module, ctx))
                }
                None => None,
            };
            let params = arguments
                .iter()
                .map(|arg| {
                    let name = arg
                        .get_variable_name()
                        .map(|n| crate::rust_ident(n))
                        .unwrap_or_else(|| "_".to_string());
                    let ty = rust_type(&arg.type_, generics, false, &ctx.current_module, ctx)?;
                    Ok(format!("{name}: {ty}"))
                })
                .collect::<Result<Vec<_>>>()?;
            // Gleam values are immutable, so a closure may own a copy of every
            // local it captures. Clone the captures into a block and make the
            // closure `move`: it can then be returned or stored (E0373), and
            // the originals stay usable after the closure is built.
            // A local is defined inside the closure if it is an argument or
            // lies within the closure or its body. (`use` callbacks have a
            // span that does not cover their own arguments.)
            let span = expr.location();
            let mut inside = vec![(span.start, span.end)];
            inside.extend(arguments.iter().map(|a| (a.location.start, a.location.end)));
            inside.push((body.first().location().start, body.last().location().end));
            let captures = closure_captures(body, &inside);
            let mut out = Emitter::new();
            let header = match &boxed_return {
                Some(ret) => format!("move |{}| -> {ret} {{ std::rc::Rc::new({{", params.join(", ")),
                None => format!("move |{}| {{", params.join(", ")),
            };
            if captures.is_empty() {
                out.push_line(header.clone());
            } else {
                out.push_line("{");
            }
            let _outer = (!captures.is_empty()).then(|| out.indent());
            let mut unborrowed = Vec::new();
            if !captures.is_empty() {
                for (name, type_) in &captures {
                    let ident = crate::rust_ident(name);
                    let value = if ctx.borrowed_bindings.borrow().contains(name.as_str()) {
                        unborrowed.push(name.clone());
                        if type_is_copy(type_) {
                            format!("*({ident})")
                        } else if is_list_type(type_) {
                            format!("{ident}.to_vec()")
                        } else {
                            format!("{ident}.clone()")
                        }
                    } else {
                        format!("{ident}.clone()")
                    };
                    out.push_line(format!("let {ident} = {value};"));
                }
                out.push_line(header);
            }
            // Inside the closure the captures are owned values, not pattern
            // borrows.
            for name in &unborrowed {
                ctx.borrowed_bindings.borrow_mut().remove(name.as_str());
            }
            // A parameter is an owned value too, and it hides any outer
            // pattern borrow of the same name (`[_, cost] -> ... fn(cost)`).
            let shadowed: Vec<String> = arguments
                .iter()
                .filter_map(|arg| arg.get_variable_name())
                .filter(|name| ctx.borrowed_bindings.borrow_mut().remove(name.as_str()))
                .map(|name| name.to_string())
                .collect();
            let newly_captured: Vec<_> = captures
                .iter()
                .filter(|(name, _)| ctx.captured_bindings.borrow_mut().insert(name.to_string()))
                .map(|(name, _)| name.to_string())
                .collect();
            // A closure returns its last expression, like a function.
            let outer = ctx.block_start.replace(None);
            let result = {
                let _indent = out.indent();
                emit_statements(&mut out, body, generics, ctx)
            };
            ctx.block_start.set(outer);
            for name in &newly_captured {
                ctx.captured_bindings.borrow_mut().remove(name.as_str());
            }
            for name in unborrowed.iter().chain(&shadowed) {
                ctx.borrowed_bindings.borrow_mut().insert(name.clone());
            }
            result?;
            out.push_line(if boxed_return.is_some() { "}) }" } else { "}" });
            drop(_outer);
            if !captures.is_empty() {
                out.push_line("}");
            }
            Ok(out.finish_inline())
        }
        TypedExpr::List { elements, tail, .. } => {
            let items = elements
                .iter()
                .map(|e| owned_expr(e, generics, ctx))
                .collect::<Result<Vec<_>>>()?;
            match tail {
                // `[1, 2, ..rest]` cons the tail onto the built list.
                Some(tail) => {
                    let rest = owned_expr(tail, generics, ctx)?;
                    let mut out = Emitter::new();
                    out.push_line("{");
                    {
                        let _indent = out.indent();
                        out.push_line(format!("let mut __cons = vec![{}];", items.join(", ")));
                        out.push_line(format!("__cons.extend({rest});"));
                        out.push_line("__cons");
                    }
                    out.push_line("}");
                    Ok(out.finish_inline())
                }
                // `[]` alone leaves Rust nothing to infer its element type
                // from (as in `rest != []`), so name it: `Vec::<String>::new()`.
                None if items.is_empty() => {
                    let mut known = generics.clone();
                    default_unbound_to_unit(&expr.type_(), &mut known);
                    match rust_type_params(&expr.type_(), &known, &ctx.current_module, ctx) {
                        Ok(ty) => Ok(format!("<{ty}>::new()")),
                        Err(_) => Ok("vec![]".to_string()),
                    }
                }
                None => Ok(format!("vec![{}]", items.join(", "))),
            }
        }
        TypedExpr::Call {
            fun,
            arguments,
            type_,
            location,
            ..
        } => {
            if ctx.tail_calls.borrow().contains(&location.start) {
                if let TypedExpr::Fn {
                    kind: gleam_core::ast::FunctionLiteralKind::Capture { .. },
                    arguments: params,
                    body,
                    ..
                } = fun.as_ref()
                {
                    // The capture's own parameter is bound to the piped
                    // value; the inner call's arguments then read it.
                    if let (Some(param), Statement::Expression(TypedExpr::Call { arguments: inner, .. })) =
                        (params.first().and_then(|p| p.get_variable_name()), body.first())
                    {
                        let value = render_arg(&arguments[0], generics, ctx)?;
                        let jump = tail_jump(inner, generics, ctx)?;
                        return Ok(format!(
                            "{{ let {} = {value}; {jump} }}",
                            crate::rust_ident(param)
                        ));
                    }
                }
                return tail_jump(arguments, generics, ctx);
            }
            let call = render_call(fun, arguments, type_, generics, ctx)?;
            Ok(match free_call_type(type_, generics, ctx) {
                Some(ty) => format!("std::convert::identity::<{ty}>({call})"),
                None => call,
            })
        }
        TypedExpr::BinOp {
            operator,
            left,
            right,
            location,
            ..
        } => binop_to_rust(operator, left, right, location.start, generics, ctx),
        TypedExpr::Case {
            subjects, clauses, type_, ..
        } => {
            let clauses = expand_alternatives(clauses);
            let code = if subjects.len() == 1 {
                case_to_rust(&subjects[0], &clauses, generics, ctx)?
            } else {
                case_multi_to_rust(subjects, &clauses, generics, ctx)?
            };
            if is_fn_type(type_) {
                fn_case(&code, type_, generics, ctx)
            } else {
                Ok(code)
            }
        }
        TypedExpr::RecordAccess { label, record, .. } => {
            let code = expr_to_rust(record, generics, ctx)?;
            match enum_variants(&record.type_(), ctx) {
                // A field of a type with several variants (`pet.name` with
                // `Dog(name:)` and `Cat(name:)`, or a field that only the
                // matched variant has) is read by matching on the variant.
                Some(variants) => Ok(variant_field_access(&code, label, &variants)),
                // A boxed field is read through its box.
                None if struct_field_is_boxed(&record.type_(), label, ctx) => {
                    Ok(format!("(*{code}.{label})"))
                }
                None => Ok(format!("{code}.{label}")),
            }
        }
        TypedExpr::PositionalAccess { index, record, .. } => {
            Ok(format!("{}.{index}", expr_to_rust(record, generics, ctx)?))
        }
        TypedExpr::ModuleSelect {
            module_alias,
            module_name,
            label,
            type_,
            constructor,
            ..
        } => {
            if module_name.as_str() == "gleam/option" && label.as_str() == "None" {
                if let Some(code) = typed_none(type_, generics, ctx) {
                    return Ok(code);
                }
            }
            let module_alias = crate::rust_ident(module_alias);
            // An imported record constructor used as a value: `p.Red` (a bare
            // variant) or `p.Point` passed to a function (`list.map(xs,
            // p.Point)`), whose type is the constructor function.
            if let Some(info) = record_info(label, constructed_type(type_), ctx) {
                Ok(constructor_value(&info))
            } else if let gleam_core::type_::ModuleValueConstructor::Constant { literal, .. } =
                constructor
            {
                Ok(constant_use(
                    format!("{module_alias}::{}", constant_ident(label, literal)),
                    literal,
                ))
            } else {
                Ok(format!("{module_alias}::{}", crate::rust_ident(label)))
            }
        }
        TypedExpr::Tuple { elements, .. } => {
            check_tuple_size(elements.len())?;
            let items = elements
                .iter()
                .map(|e| owned_expr(e, generics, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
        TypedExpr::TupleIndex { index, tuple, .. } => {
            Ok(format!("{}.{index}", expr_to_rust(tuple, generics, ctx)?))
        }
        TypedExpr::Todo {
            message, location, ..
        } => crash_code("todo", message.as_deref(), location.start, None, generics, ctx),
        TypedExpr::Panic {
            message, location, ..
        } => crash_code("panic", message.as_deref(), location.start, None, generics, ctx),
        TypedExpr::Echo {
            expression,
            message,
            type_,
            location,
            ..
        } => {
            // `echo` hands its value back, so a variable or field it names
            // is moved into it. Gleam may use that variable again
            // (`echo names` then `list.length(names)`), so it is cloned as
            // a call argument would be.
            let value = match expression {
                Some(expr) => Some(owned_expr(expr, generics, ctx)?),
                None => None,
            };
            echo_to_rust(value, type_, message.as_deref(), *location, generics, ctx)
        }
        TypedExpr::RecordUpdate {
            updated_record,
            updated_record_assigned_name,
            constructor,
            arguments,
            type_,
            ..
        } => match updated_record_assigned_name {
            // When the typer assigned the record to a fresh variable, emit the
            // surrounding block so the implicit fields can reference it.
            Some(name) => {
                let mut out = Emitter::new();
                out.push_line("{");
                {
                    let _indent = out.indent();
                    let record = expr_to_rust(updated_record, generics, ctx)?;
                    // `Details(..a.details, ...)`: binding the field by value
                    // would move it out of `a`, which Gleam may use again. The
                    // implicit fields are cloned one by one, so a borrow is enough.
                    let borrow = if is_field_access(updated_record) { "&" } else { "" };
                    out.push_line(format!("let {name} = {borrow}{record};"));
                    let call = render_call(constructor, arguments, type_, generics, ctx)?;
                    out.push_line(call);
                }
                out.push_line("}");
                Ok(out.finish_inline())
            }
            None => render_call(constructor, arguments, type_, generics, ctx),
        },
        TypedExpr::NegateBool { value, .. } => {
            Ok(format!("!({})", expr_to_rust(value, generics, ctx)?))
        }
        TypedExpr::NegateInt { value, .. } => {
            Ok(format!("-({})", expr_to_rust(value, generics, ctx)?))
        }
        TypedExpr::BitArray { segments, .. } => {
            let parts = segments
                .iter()
                .map(|seg| {
                    let kind = bit_segment_kind(&seg.options, |v: &TypedExpr| match v {
                        TypedExpr::Int { int_value, .. } => i64::try_from(int_value).ok(),
                        _ => None,
                    })?;
                    Ok((expr_to_rust(&seg.value, generics, ctx)?, kind))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(render_bit_array(&parts))
        }
        TypedExpr::Invalid { .. } => {
            bail!("invalid expression should never reach code generation")
        }
    }
}

fn render_call(
    fun: &TypedExpr,
    arguments: &[CallArg<TypedExpr>],
    call_type: &Type,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    // `string.inspect(x)` and `io.debug(x)` print `x` as Gleam does, which
    // needs its type: build the text here, as `echo` does.
    if let (Some(printer), [argument]) = (inspecting_function(fun), arguments) {
        let value = render_arg(argument, generics, ctx)?;
        let text = inspect_code("&__inspected", &argument.value.type_(), &HashMap::new(), 0, ctx)?;
        return Ok(match printer {
            Printer::Inspect => format!("{{\nlet __inspected = {value};\n{text}\n}}"),
            Printer::Debug => format!(
                "{{\nlet __inspected = {value};\neprintln!(\"{{}}\", {text});\n__inspected\n}}"
            ),
        });
    }
    // Constructor calls: `User(id: 5)`, `Green(5)`, `Ok(value)`.
    if let TypedExpr::Var { name, .. } = fun {
        if let Some(prelude) = typed_prelude_constructor(name, call_type) {
            let args = arguments
                .iter()
                .map(|arg| render_arg(arg, generics, ctx))
                .collect::<Result<Vec<_>>>()?;
            // For Ok/Error constructors on Result types, add a type annotation
            // to help Rust infer both generic parameters
            // (e.g. `Ok::<i64, ()>(value)`).
            if matches!(name.as_str(), "Ok" | "Error") {
                if let Type::Named { arguments, .. } = call_type {
                    if arguments.len() == 2 {
                        // A side that nothing constrains (`Error(e)` whose
                        // `Ok` type is never used) can be any type: use `()`.
                        let mut known = generics.clone();
                        for argument in arguments.iter() {
                            default_unbound_to_unit(argument, &mut known);
                        }
                        let tys: Result<Vec<String>> = arguments
                            .iter()
                            .map(|a| rust_type_params(a, &known, &ctx.current_module, ctx))
                            .collect();
                        if let Ok(tys) = tys {
                            return Ok(format!(
                                "{prelude}::<{}, {}>({})",
                                tys[0],
                                tys[1],
                                args.join(", ")
                            ));
                        }
                    }
                }
            }
            return Ok(format!("{prelude}({})", args.join(", ")));
        }
        if let Some(info) = record_info(name, call_type, ctx) {
            return record_call_to_rust(&info, arguments, generics, ctx);
        }
    }

    // An imported constructor call, e.g. `p.Point(x, y)`.
    if let TypedExpr::ModuleSelect { label, .. } = fun {
        if let Some(info) = record_info(label, call_type, ctx) {
            return record_call_to_rust(&info, arguments, generics, ctx);
        }
    }

    let named_callee = is_named_function(fun);
    // `rule.check(text)` calls a function kept in a field; Rust reads
    // `a.b(c)` as a method call, so the field needs parentheses.
    let field_callee = is_field_access(fun);
    ctx.callee.set(true);
    let fun = expr_to_rust(fun, generics, ctx);
    ctx.callee.set(false);
    let fun = fun?;
    let args = arguments
        .iter()
        .map(|arg| {
            let code = render_arg(arg, generics, ctx)?;
            if named_callee {
                function_argument(code, &arg.value, generics, ctx)
            } else {
                Ok(code)
            }
        })
        .collect::<Result<Vec<_>>>()?;
    // An immediately-invoked closure (`a |> f(_, ...)` desugars to one) needs
    // parentheses: `(move |x| { ... })(_pipe)`, also when it is the block
    // that clones its captures (`({ let a = a.clone(); move |x| ... })(_pipe)`).
    let fun = if field_callee
        || fun.starts_with('|')
        || fun.starts_with("move |")
        || fun.starts_with('{')
    {
        format!("({fun})")
    } else {
        fun
    };
    Ok(format!("{fun}({})", args.join(", ")))
}

/// Render a call argument, cloning a variable that would otherwise be moved
/// out of the current scope. Gleam values are immutable so cloning is always
/// semantically sound; only non-Copy concrete types are cloned, so generated
/// functions need no `Clone` bounds on their type parameters.
fn render_arg(
    arg: &CallArg<TypedExpr>,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    owned_expr(&arg.value, generics, ctx)
}

/// The value of a `let`: a variable or a field read is cloned so the value
/// stays whole (`let #(a, b) = state`, `let t = a.title`); anything else is
/// moved as before.
fn bound_value(
    expr: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    match expr {
        // A variable is cloned too: `let #(a, b) = state` must leave `state`
        // whole when it is used again later.
        TypedExpr::Var { .. }
        | TypedExpr::RecordAccess { .. }
        | TypedExpr::PositionalAccess { .. }
        | TypedExpr::TupleIndex { .. } => owned_expr(expr, generics, ctx),
        _ => expr_to_rust(expr, generics, ctx),
    }
}

/// An expression whose value is moved into something new (a call argument,
/// a list or tuple element). A non-Copy variable is cloned, because Gleam
/// values are immutable and the variable may be used again, as in `[t, t]`.
fn owned_expr(
    expr: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    let code = expr_to_rust(expr, generics, ctx)?;
    if arg_needs_clone(expr, ctx) {
        Ok(format!("{code}.clone()"))
    } else {
        Ok(code)
    }
}

/// Whether a call argument must be cloned: a variable whose type is a
/// non-Copy concrete type (`String`, `Vec`, `Result`, `Option`, user types).
/// Variables bound by a list pattern of a borrowed subject are already cloned
/// (or dereferenced, for Copy types) when the variable expression is rendered.
fn is_owned_constant_ref(constructor: &gleam_core::type_::ValueConstructor) -> bool {
    matches!(
        &constructor.variant,
        gleam_core::type_::ValueConstructorVariant::ModuleConstant { literal, .. }
            if constant_form(literal) != ConstantForm::Plain
    )
}

/// A struct field in a pattern: `name` when it binds a variable of the same
/// name (Rust warns about `name: name`), `label: pattern` otherwise.
fn field_pattern(label: &str, code: &str) -> String {
    if code == label {
        code.to_string()
    } else {
        format!("{label}: {code}")
    }
}

/// Whether an expression reads a field out of a record or tuple.
fn is_field_access(expr: &TypedExpr) -> bool {
    matches!(
        expr,
        TypedExpr::RecordAccess { .. }
            | TypedExpr::PositionalAccess { .. }
            | TypedExpr::TupleIndex { .. }
    )
}

/// One step of a pipeline. `a |> echo` is an `echo` with no expression: it
/// prints the previous step's value and passes it on.
fn pipe_step_to_rust(
    step: &TypedExpr,
    previous: &str,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    match step {
        TypedExpr::Echo {
            expression: None,
            message,
            type_,
            location,
            ..
        } => echo_to_rust(Some(previous.to_string()), type_, message.as_deref(), *location, generics, ctx),
        _ => expr_to_rust(step, generics, ctx),
    }
}

/// `echo value` prints the value to standard error and returns it, as Gleam
/// does: the place (`src/app.gleam:12`) in grey and the message, then the
/// value in Gleam's own text form (see `inspect_code`).
/// The stdlib functions that print a value in Gleam's form.
#[derive(Clone, Copy)]
enum Printer {
    /// `gleam/string.inspect`: the text.
    Inspect,
    /// `gleam/io.debug`: print the text to standard error, return the value.
    Debug,
}

/// Whether `fun` is `string.inspect` or `io.debug`, called qualified
/// (`string.inspect`) or imported by name (`inspect`).
fn inspecting_function(fun: &TypedExpr) -> Option<Printer> {
    let (module, name) = match fun {
        TypedExpr::ModuleSelect {
            module_name, label, ..
        } => (module_name.as_str(), label.as_str()),
        TypedExpr::Var { constructor, .. } => match &constructor.variant {
            gleam_core::type_::ValueConstructorVariant::ModuleFn { module, name, .. } => {
                (module.as_str(), name.as_str())
            }
            _ => return None,
        },
        _ => return None,
    };
    match (module, name) {
        ("gleam/string", "inspect") => Some(Printer::Inspect),
        ("gleam/io", "debug") => Some(Printer::Debug),
        _ => None,
    }
}

/// Whether `expr` names a function defined with `fn` (here, imported by
/// name, or qualified), not a local variable or a constructor.
fn is_named_function(expr: &TypedExpr) -> bool {
    match expr {
        TypedExpr::Var { constructor, .. } => matches!(
            constructor.variant,
            gleam_core::type_::ValueConstructorVariant::ModuleFn { .. }
        ),
        TypedExpr::ModuleSelect { constructor, .. } => matches!(
            constructor,
            gleam_core::type_::ModuleValueConstructor::Fn { .. }
        ),
        _ => false,
    }
}

/// A function value passed to a named function, whose parameter is
/// `impl Fn`. A local function value may be an `Rc<dyn Fn>` (one returned
/// by a function, see `rust_type`), which is not `Fn` itself, so it is
/// called through a closure: `{ let __f = next; move || __f() }`. A closure
/// literal, a named function or a parameter of the enclosing function is
/// passed as it is.
fn function_argument(
    code: String,
    value: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    let parameter = matches!(value, TypedExpr::Var { name, .. }
        if ctx.function_params.borrow().contains(name.as_str()));
    if matches!(value, TypedExpr::Fn { .. })
        || is_named_function(value)
        || inspecting_function(value).is_some()
        || parameter
    {
        return Ok(code);
    }
    let type_ = value.type_();
    let Some((arguments, _)) = fn_parts(&type_) else {
        return Ok(code);
    };
    let mut params = Vec::new();
    let mut names = Vec::new();
    for (i, argument) in arguments.iter().enumerate() {
        let name = format!("__a{i}");
        // A function-typed parameter is left for Rust to infer from the
        // callee's `impl Fn` bound; a `fn` pointer type could be wrong.
        if fn_parts(argument).is_some() {
            params.push(name.clone());
        } else {
            let ty = rust_type(argument, generics, false, &ctx.current_module, ctx)?;
            params.push(format!("{name}: {ty}"));
        }
        names.push(name);
    }
    Ok(format!(
        "{{\nlet __f = {code};\nmove |{}| __f({})\n}}",
        params.join(", "),
        names.join(", ")
    ))
}

/// A named function whose type returns a function, used as a value
/// (`apply(make_adder)`), as a closure that calls it and boxes the result:
/// `move |__a0: i64| -> Rc<dyn Fn(i64) -> i64> { Rc::new(make_adder(__a0)) }`.
/// Called directly, such a function returns `impl Fn`; a value of its type
/// must return `Rc<dyn Fn>`, as closures of that type do.
fn boxing_function_value(
    expr: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<Option<String>> {
    let named = is_named_function(expr);
    let type_ = expr.type_();
    let Some(returned) = named.then(|| returned_function(&type_)).flatten() else {
        return Ok(None);
    };
    let Some((arguments, _)) = fn_parts(&type_) else {
        return Ok(None);
    };
    ctx.callee.set(true);
    let path = expr_code(expr, generics, ctx);
    ctx.callee.set(false);
    let path = path?;
    let params = arguments
        .iter()
        .enumerate()
        .map(|(i, a)| {
            rust_type(a, generics, false, &ctx.current_module, ctx).map(|t| format!("__a{i}: {t}"))
        })
        .collect::<Result<Vec<_>>>()?;
    let names = (0..arguments.len()).map(|i| format!("__a{i}")).collect::<Vec<_>>();
    let ret = boxed_function(
        &rust_type(&returned, generics, false, &ctx.current_module, ctx)?,
        &ctx.current_module,
        ctx,
    );
    ctx.uses_dyn_fn.set(true);
    Ok(Some(format!(
        "move |{}| -> {ret} {{ std::rc::Rc::new({path}({})) }}",
        params.join(", "),
        names.join(", ")
    )))
}

/// `string.inspect` or `io.debug` as a value of type `fn(t) -> ..`.
fn inspecting_closure(
    printer: Printer,
    type_: &Type,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    let Some((arguments, _)) = fn_parts(type_) else {
        bail!("string.inspect and io.debug as values need a known function type");
    };
    let [argument] = arguments.as_slice() else {
        bail!("string.inspect and io.debug take one argument");
    };
    let rust_type = rust_type_params(argument, generics, &ctx.current_module, ctx)?;
    let text = inspect_code("&__inspected", argument, &HashMap::new(), 0, ctx)?;
    Ok(match printer {
        Printer::Inspect => format!("move |__inspected: {rust_type}| {text}"),
        Printer::Debug => format!(
            "move |__inspected: {rust_type}| {{\neprintln!(\"{{}}\", {text});\n__inspected\n}}"
        ),
    })
}

fn echo_to_rust(
    value: Option<String>,
    type_: &Type,
    message: Option<&TypedExpr>,
    location: src_span::SrcSpan,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    let message = match message {
        Some(message) => format!("Some(&{})", expr_to_rust(message, generics, ctx)?),
        None => "None".to_string(),
    };
    let file = escape_string(&ctx.echo_file);
    let line = line_of(&ctx.line_starts, location.start);
    let Some(value) = value else {
        return Ok(format!("crate::gleam_inspect::echo({file}, {line}, {message}, \"\")"));
    };
    let text = inspect_code("&__echo", type_, &HashMap::new(), 0, ctx)?;
    Ok(format!(
        "{{\nlet __echo = {value};\ncrate::gleam_inspect::echo({file}, {line}, {message}, &{text});\n__echo\n}}"
    ))
}

/// The source file as Gleam's `echo` names it: relative to the project
/// (`src/app.gleam`, `test/app_test.gleam`).
fn echo_file(module: &TypedModule) -> String {
    let path = module.type_info.src_path.as_str().replace('\\', "/");
    for dir in ["src", "test", "dev"] {
        if let Some(at) = path.rfind(&format!("/{dir}/")) {
            return path[at + 1..].to_string();
        }
        if path.starts_with(&format!("{dir}/")) {
            return path;
        }
    }
    format!("src/{}.gleam", module.name)
}

/// The 1-based line of a byte offset, from the offsets where lines start.
fn line_of(line_starts: &[u32], offset: u32) -> u32 {
    match line_starts.binary_search(&offset) {
        Ok(index) => index as u32 + 1,
        Err(index) => index.max(1) as u32,
    }
}

/// Rust code for a `String`: Gleam's text form of the value that `value`
/// (an expression of type `&R`, `R` the Rust type of `ty`) refers to, as
/// `echo` prints it. Glust keeps a `Dict` and a list of pairs in the same
/// Rust type, so the Gleam type decides. `inspectors` gives, for a type
/// parameter in scope, the name of a `&dyn Fn(&T) -> String`; any other type
/// variable, and any type with no Gleam form here, prints its Rust debug
/// form as `//rust(...)`.
fn inspect_code(
    value: &str,
    ty: &Type,
    inspectors: &HashMap<u64, String>,
    depth: usize,
    ctx: &Context,
) -> Result<String> {
    const RT: &str = "crate::gleam_inspect";
    let inner = |value: &str, ty: &Type| inspect_code(value, ty, inspectors, depth + 1, ctx);
    let x = format!("__x{depth}");
    match ty {
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => inspect_code(value, type_, inspectors, depth, ctx),
            TypeVar::Generic { id } | TypeVar::Unbound { id } => Ok(match inspectors.get(id) {
                Some(inspector) => format!("{inspector}({value})"),
                None => format!("{RT}::rust({value})"),
            }),
        },
        Type::Fn { arguments, .. } => Ok(format!("{RT}::function({})", arguments.len())),
        Type::Tuple { elements, .. } => {
            let items = elements
                .iter()
                .enumerate()
                .map(|(i, element)| inner(&format!("&({value}).{i}"), element))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("{RT}::tuple(vec![{}])", items.join(", ")))
        }
        Type::Named {
            name,
            module,
            arguments,
            ..
        } => {
            if let Some(alias) = ctx.resolve_type_alias(name, module) {
                return inspect_code(value, &alias.type_, inspectors, depth, ctx);
            }
            let argument = |i: usize| arguments.get(i).cloned().ok_or_else(|| anyhow::anyhow!("{name} needs a type argument"));
            match (module.as_str(), name.as_str()) {
                ("gleam", "Int") => Ok(format!("({value}).to_string()")),
                ("gleam", "Float") => Ok(format!("{RT}::float(*({value}))")),
                ("gleam", "String") => Ok(format!("{RT}::string({value})")),
                ("gleam", "Bool") => Ok(format!("{RT}::bool(*({value}))")),
                ("gleam", "Nil") => Ok("\"Nil\".to_string()".to_string()),
                ("gleam", "BitArray") => Ok(format!("{RT}::bit_array({value})")),
                ("gleam", "UtfCodepoint") => Ok(format!("({value}).to_string()")),
                ("gleam", "List") => {
                    let item = argument(0)?;
                    if is_named(&item, "gleam", "Int") {
                        return Ok(format!("{RT}::int_list({value})"));
                    }
                    let each = inner(&x, &item)?;
                    Ok(format!("{RT}::list(({value}).iter().map(|{x}| {each}).collect())"))
                }
                ("gleam/set", "Set") => {
                    let member = argument(0)?;
                    let numeric = is_named(&member, "gleam", "Int") || is_named(&member, "gleam", "Float");
                    let each = inner(&x, &member)?;
                    Ok(format!("{RT}::set(({value}).iter().map(|{x}| {each}).collect(), {numeric})"))
                }
                ("gleam/dict", "Dict") => {
                    let (key, item) = (argument(0)?, argument(1)?);
                    let numeric = is_named(&key, "gleam", "Int") || is_named(&key, "gleam", "Float");
                    let (k, v) = (format!("__k{depth}"), format!("__v{depth}"));
                    let key_text = inner(&k, &key)?;
                    let item_text = inner(&v, &item)?;
                    Ok(format!(
                        "{RT}::dict(({value}).iter().map(|({k}, {v})| ({key_text}, {item_text})).collect(), {numeric})"
                    ))
                }
                ("gleam", "Result") => {
                    let ok = inner(&x, &*argument(0)?)?;
                    let error = inner(&x, &*argument(1)?)?;
                    Ok(format!(
                        "match {value} {{ Ok({x}) => format!(\"Ok({{}})\", {ok}), Err({x}) => format!(\"Error({{}})\", {error}) }}"
                    ))
                }
                ("gleam", "Option") | ("gleam/option", "Option") => {
                    let some = inner(&x, &*argument(0)?)?;
                    Ok(format!(
                        "match {value} {{ Some({x}) => format!(\"Some({{}})\", {some}), None => \"None\".to_string() }}"
                    ))
                }
                // Its variants print as Gleam's do (`Lt`, `Eq`, `Gt`).
                ("gleam/order", "Order") => Ok(format!("format!(\"{{:?}}\", {value})")),
                (m, _) if m == "gleam" || m.starts_with("gleam/") => Ok(format!("{RT}::rust({value})")),
                // A custom type of a Gleam module: its own `__inspect_` function,
                // given one inspector for each of its type arguments.
                (m, n) => {
                    let path = if m == ctx.current_module {
                        format!("__inspect_{n}")
                    } else {
                        format!("crate::{}::__inspect_{n}", rust_module_name(m))
                    };
                    let mut call = format!("{path}({value}");
                    for type_argument in kept_arguments(m, n, arguments, ctx) {
                        let text = inner(&x, type_argument)?;
                        call.push_str(&format!(", &|{x}| {text}"));
                    }
                    call.push(')');
                    Ok(call)
                }
            }
        }
    }
}

/// Whether `ty` is the named type `module.name`, through type links.
fn is_named(ty: &Type, module: &str, name: &str) -> bool {
    match ty {
        Type::Named { module: m, name: n, .. } => m.as_str() == module && n.as_str() == name,
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => is_named(type_, module, name),
            _ => false,
        },
        _ => false,
    }
}

/// `fn __inspect_Tree<T>(v: &Tree<T>, i_t: &dyn Fn(&T) -> String) -> String`:
/// Gleam's text form of a custom type (see `inspect_code`). As on Erlang, a
/// record prints its fields without labels: `Node(Leaf, 1)`.
fn generate_inspect_function(
    out: &mut Emitter,
    ty: &gleam_core::ast::TypedCustomType,
    ctx: &Context,
) -> Result<()> {
    let current_module = ctx.current_module.as_str();
    let kept = kept_arguments(current_module, &ty.name, &ty.typed_parameters, ctx)
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    let params = typed_params(&kept);
    let letters = ordered_params(&kept, &params);
    let inspectors: HashMap<u64, String> = params
        .iter()
        .map(|(id, letter)| (*id, format!("__i_{letter}")))
        .collect();
    let generic = if letters.is_empty() {
        String::new()
    } else {
        format!("<{}>", letters.join(", "))
    };
    let mut arguments = vec![format!("__v: &{}{generic}", ty.name)];
    for letter in &letters {
        arguments.push(format!(
            "__i_{letter}: &dyn {}(&{letter}) -> String",
            std_trait("Fn", &ctx.current_module, ctx)
        ));
    }
    let publicity = rust_visibility(ty.publicity);
    out.push_line("#[allow(non_snake_case, dead_code, unused_variables)]");
    out.push_line(format!(
        "{publicity}fn __inspect_{}{generic}({}) -> String {{",
        ty.name,
        arguments.join(", ")
    ));
    {
        let _indent = out.indent();
        // A field read through a binding is a reference; a boxed field is a
        // `&Box<T>`, read as `&**`.
        let fields_of = |constructor: &gleam_core::ast::RecordConstructor<Arc<Type>>| -> Result<String> {
            let boxing = constructor_boxing(current_module, &ty.name, &constructor.name, ctx);
            let texts = constructor
                .arguments
                .iter()
                .enumerate()
                .map(|(i, arg)| {
                    let binding = if boxing.get(i).copied().unwrap_or(false) {
                        format!("&**__f{i}")
                    } else {
                        format!("__f{i}")
                    };
                    inspect_code(&binding, &arg.type_, &inspectors, 0, ctx)
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(format!(
                "crate::gleam_inspect::record({}, vec![{}])",
                escape_string(&constructor.name),
                texts.join(", ")
            ))
        };
        let bindings = |constructor: &gleam_core::ast::RecordConstructor<Arc<Type>>, labelled: bool| {
            let names = constructor
                .arguments
                .iter()
                .enumerate()
                .map(|(i, arg)| match (&arg.label, labelled) {
                    (Some((_, label)), true) => format!("{label}: __f{i}"),
                    _ => format!("__f{i}"),
                })
                .collect::<Vec<_>>();
            if labelled {
                format!(" {{ {} }}", names.join(", "))
            } else {
                format!("({})", names.join(", "))
            }
        };
        let all_labelled = |constructor: &gleam_core::ast::RecordConstructor<Arc<Type>>| {
            constructor.arguments.iter().all(|arg| arg.label.is_some())
        };
        match ty.constructors.as_slice() {
            // A struct (see `generate_custom_type`).
            [constructor] if !constructor.arguments.is_empty() => {
                let shape = if constructor.arguments.iter().all(|arg| arg.label.is_none()) {
                    bindings(constructor, false)
                } else {
                    bindings(constructor, true)
                };
                out.push_line(format!("let {}{shape} = __v;", ty.name));
                out.push_line(fields_of(constructor)?);
            }
            // An external type has no constructors.
            [] => out.push_line("match *__v {}"),
            constructors => {
                out.push_line("match __v {");
                {
                    let _indent = out.indent();
                    let units = constructors.iter().all(|c| c.arguments.is_empty());
                    for constructor in constructors {
                        let pattern = if constructor.arguments.is_empty() {
                            String::new()
                        } else if !units && all_labelled(constructor) {
                            bindings(constructor, true)
                        } else {
                            bindings(constructor, false)
                        };
                        out.push_line(format!(
                            "{}::{}{pattern} => {},",
                            ty.name,
                            constructor.name,
                            fields_of(constructor)?
                        ));
                    }
                }
                out.push_line("}");
            }
        }
    }
    out.push_line("}");
    Ok(())
}

/// A `match` subject. Rust reads `{` after a path in that place as the
/// start of the arms, so a struct literal there needs parentheses:
/// `match (Point { x: 1i64 }) {`.
fn match_subject(code: &str) -> String {
    // A block or a nested `match` as the subject is fine as it is.
    let trimmed = code.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with("match ") {
        return code.to_string();
    }
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut last = ' ';
    for c in code.chars() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            // `{` right after a path, outside any brackets: a struct literal.
            '{' if depth == 0 && (last.is_alphanumeric() || last == '_') => {
                return format!("({code})");
            }
            _ => {}
        }
        if !c.is_whitespace() {
            last = c;
        }
    }
    code.to_string()
}

/// The Rust type to name a call's result with, when the result's type has
/// a part nothing fixes: `dict.is_empty(dict.new())` leaves the key and
/// value free, and Rust cannot infer them. The free parts become `()`, as
/// for `None` and `[]`. Function types are left alone, since a closure is
/// not a `fn` pointer.
fn free_call_type(type_: &Type, generics: &HashMap<u64, String>, ctx: &Context) -> Option<String> {
    if mentions_function(type_) {
        return None;
    }
    let mut known = generics.clone();
    default_unbound_to_unit(type_, &mut known);
    if known.len() == generics.len() {
        return None;
    }
    rust_type_params(type_, &known, &ctx.current_module, ctx).ok()
}

fn mentions_function(type_: &Type) -> bool {
    match type_ {
        Type::Fn { .. } => true,
        Type::Named { arguments, .. } => arguments.iter().any(|a| mentions_function(a)),
        Type::Tuple { elements, .. } => elements.iter().any(|e| mentions_function(e)),
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => mentions_function(type_),
            _ => false,
        },
    }
}

/// `None` whose element type nothing fixes, as in
/// `option.to_result(None, "missing")`, leaves Rust nothing to infer, so it
/// is named, with `()` for the free part: `None::<()>`. `None` with a known
/// type stays bare.
fn typed_none(type_: &Type, generics: &HashMap<u64, String>, ctx: &Context) -> Option<String> {
    let mut known = generics.clone();
    default_unbound_to_unit(type_, &mut known);
    if known.len() == generics.len() {
        return None;
    }
    let ty = rust_type_params(type_, &known, &ctx.current_module, ctx).ok()?;
    let inner = ty.strip_prefix("Option<")?.strip_suffix('>')?;
    Some(format!("None::<{inner}>"))
}

fn arg_needs_clone(expr: &TypedExpr, ctx: &Context) -> bool {
    match expr {
        TypedExpr::Var {
            name, constructor, ..
        } => {
            // A use of a string or function constant, or a constructor such
            // as `None`, is already a fresh value.
            !is_owned_constant_ref(constructor)
                && !matches!(
                    constructor.variant,
                    gleam_core::type_::ValueConstructorVariant::Record { .. }
                )
                && !ctx.borrowed_bindings.borrow().contains(name.as_str())
                && !type_is_copy(&constructor.type_)
        }
        // `a.title` moves the field out of `a`, which Gleam may use again,
        // as in `Artifact(..a, title: a.title)` or `f(a.title, a)`.
        TypedExpr::RecordAccess { type_, .. }
        | TypedExpr::PositionalAccess { type_, .. }
        | TypedExpr::TupleIndex { type_, .. } => !type_is_copy(type_),
        _ => false,
    }
}

/// Whether a Rust type is `Copy`, following type variable links.
fn type_is_copy(ty: &Type) -> bool {
    match ty {
        Type::Named { module, name, .. } => matches!(
            (name.as_str(), module.as_str()),
            ("Int" | "Float" | "Bool" | "Nil", "gleam")
        ),
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => type_is_copy(type_),
            TypeVar::Unbound { .. } | TypeVar::Generic { .. } => false,
        },
        _ => false,
    }
}

/// How a record constructor must be rendered in Rust: its full path and the
/// ordered labels of its fields.
struct RecordInfo {
    /// `Point`, `crate::point::Point`, or `crate::point::Color::Red`.
    path: String,
    /// Field labels in declaration order; `None` for tuple-style fields.
    fields: Vec<Option<String>>,
    /// Which fields are `Box`ed (see [`constructor_boxing`]). May be
    /// shorter than `fields` (prelude constructors), meaning not boxed.
    boxed: Vec<bool>,
}

impl RecordInfo {
    fn is_boxed(&self, index: usize) -> bool {
        self.boxed.get(index).copied().unwrap_or(false)
    }

    fn any_boxed(&self) -> bool {
        self.boxed.iter().any(|boxed| *boxed)
    }
}

/// Which fields of the constructor `constructor` of `module.type_name` Rust
/// must hold in a `Box`: those whose type leads back to `type_name` (directly,
/// or through options, tuples and other types of the same module) without
/// passing through a list or a dict, which are already on the heap. Without
/// the box, `type Tree { Branch(left: Tree, right: Tree) }` has infinite
/// size (rustc E0072). Two types that hold each other both box the field.
/// Recursion never crosses modules, because Gleam imports cannot form a
/// cycle.
fn constructor_boxing(module: &str, type_name: &str, constructor: &str, ctx: &Context) -> Vec<bool> {
    let Some(variants) = ctx
        .interfaces
        .get(module)
        .and_then(|interface| interface.types_value_constructors.get(type_name))
    else {
        return Vec::new();
    };
    let Some(variant) = variants.variants.iter().find(|v| v.name == constructor) else {
        return Vec::new();
    };
    variant
        .parameters
        .iter()
        .map(|field| leads_back(&field.type_, module, type_name, ctx, &mut Vec::new()))
        .collect()
}

/// Whether a value of `ty` can hold a `module.owner` inline (see
/// [`constructor_boxing`]). `seen` stops the walk at types already visited.
fn leads_back(ty: &Type, module: &str, owner: &str, ctx: &Context, seen: &mut Vec<String>) -> bool {
    match ty {
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => leads_back(type_, module, owner, ctx, seen),
            _ => false,
        },
        Type::Tuple { elements } => elements.iter().any(|e| leads_back(e, module, owner, ctx, seen)),
        Type::Fn { .. } => false,
        Type::Named {
            module: m,
            name,
            arguments,
            ..
        } => {
            let heap = matches!(
                (m.as_str(), name.as_str()),
                ("gleam", "List") | ("gleam/dict", "Dict") | ("gleam/set", "Set")
            );
            if heap {
                return false;
            }
            if m.as_str() == module && name.as_str() == owner {
                return true;
            }
            if arguments.iter().any(|a| leads_back(a, module, owner, ctx, seen)) {
                return true;
            }
            if m.as_str() != module || seen.iter().any(|s| s == name.as_str()) {
                return false;
            }
            seen.push(name.to_string());
            let Some(variants) = ctx
                .interfaces
                .get(module)
                .and_then(|interface| interface.types_value_constructors.get(name.as_str()))
            else {
                return false;
            };
            variants.variants.iter().any(|variant| {
                variant
                    .parameters
                    .iter()
                    .any(|field| leads_back(&field.type_, module, owner, ctx, seen))
            })
        }
    }
}

/// Resolve a record constructor to its Rust path and field labels.
///
/// Local constructors come from the module's own type definitions; imported
/// ones are resolved through the package's module interfaces.
fn record_info(constructor_name: &str, type_: &Type, ctx: &Context) -> Option<RecordInfo> {
    let Type::Named { module, name, .. } = type_ else {
        return None;
    };
    if module.as_str() == ctx.current_module {
        return local_record_info(constructor_name, ctx);
    }
    // `gleam/option.Option` is Rust's own `Option`, so `option.Some(x)` and
    // `option.None` map to the prelude variants like the unqualified forms.
    if module.as_str() == "gleam/option" && name.as_str() == "Option" {
        let path = prelude_constructor(constructor_name)?;
        let arity = usize::from(constructor_name == "Some");
        return Some(RecordInfo {
            path: path.to_string(),
            fields: vec![None; arity],
            boxed: Vec::new(),
        });
    }
    let interface = ctx.interfaces.get(module.as_str())?;
    let constructors = interface.types_value_constructors.get(name.as_str())?;
    let rust_module = rust_module_name(module);

    if constructors.variants.len() == 1 {
        let variant = &constructors.variants[0];
        (variant.name == constructor_name).then(|| RecordInfo {
            path: format!("crate::{rust_module}::{name}"),
            fields: variant
                .parameters
                .iter()
                .map(|p| p.label.as_ref().map(|l| l.to_string()))
                .collect(),
            boxed: constructor_boxing(module, name, constructor_name, ctx),
        })
    } else {
        let variant = constructors
            .variants
            .iter()
            .find(|variant| variant.name == constructor_name)?;
        Some(RecordInfo {
            path: format!("crate::{rust_module}::{name}::{constructor_name}"),
            fields: variant
                .parameters
                .iter()
                .map(|p| p.label.as_ref().map(|l| l.to_string()))
                .collect(),
            boxed: constructor_boxing(module, name, constructor_name, ctx),
        })
    }
}

/// The variants of a custom type that Glust renders as a Rust enum with more
/// than one variant, or `None` for structs and other types.
fn enum_variants(type_: &Type, ctx: &Context) -> Option<Vec<RecordInfo>> {
    match type_ {
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => enum_variants(type_, ctx),
            _ => None,
        },
        Type::Named { module, name, .. } if module.as_str() == ctx.current_module => {
            let mut variants: Vec<RecordInfo> = ctx
                .constructors
                .values()
                .filter_map(|ref_| match ref_ {
                    ConstructorRef::Variant {
                        type_name,
                        variant,
                        fields,
                    } if type_name.as_str() == name.as_str() => Some(RecordInfo {
                        path: format!("{type_name}::{variant}"),
                        fields: fields.clone(),
                        boxed: constructor_boxing(&ctx.current_module, type_name, variant, ctx),
                    }),
                    _ => None,
                })
                .collect();
            variants.sort_by(|a, b| a.path.cmp(&b.path));
            (variants.len() > 1).then_some(variants)
        }
        Type::Named { module, name, .. } => {
            let interface = ctx.interfaces.get(module.as_str())?;
            let constructors = interface.types_value_constructors.get(name.as_str())?;
            if constructors.variants.len() < 2 {
                return None;
            }
            let rust_module = rust_module_name(module);
            Some(
                constructors
                    .variants
                    .iter()
                    .map(|variant| RecordInfo {
                        path: format!("crate::{rust_module}::{name}::{}", variant.name),
                        fields: variant
                            .parameters
                            .iter()
                            .map(|p| p.label.as_ref().map(|l| l.to_string()))
                            .collect(),
                        boxed: constructor_boxing(module, name, &variant.name, ctx),
                    })
                    .collect(),
            )
        }
        _ => None,
    }
}

/// `match &(pet) { Pet::Cat { name, .. } => name.clone(), ... }`. Variants
/// without the field can only appear when the typer has narrowed the
/// variant, so they are unreachable.
fn variant_field_access(code: &str, label: &str, variants: &[RecordInfo]) -> String {
    let mut arms: Vec<String> = variants
        .iter()
        .filter_map(|v| {
            let index = v.fields.iter().position(|f| f.as_deref() == Some(label))?;
            // `label` is a reference to the field; a boxed one is `&Box<T>`.
            Some(if v.is_boxed(index) {
                format!("{} {{ {label}, .. }} => (**{label}).clone()", v.path)
            } else {
                format!("{} {{ {label}, .. }} => {label}.clone()", v.path)
            })
        })
        .collect();
    if arms.len() < variants.len() {
        arms.push("_ => unreachable!(\"the typer narrowed the variant\")".to_string());
    }
    // In a block with a `let`, so that `.clone()` after it, or a statement
    // position, still parses, and rustc sees no unneeded parentheses.
    format!(
        "{{ let __field = match &({code}) {{ {} }}; __field }}",
        arms.join(", ")
    )
}

/// Whether `label` is a boxed field of a type Glust renders as a struct
/// (one constructor with fields).
fn struct_field_is_boxed(type_: &Type, label: &str, ctx: &Context) -> bool {
    let type_ = match type_ {
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => return struct_field_is_boxed(type_, label, ctx),
            _ => return false,
        },
        other => other,
    };
    let Type::Named { module, name, .. } = type_ else {
        return false;
    };
    let Some(variants) = ctx
        .interfaces
        .get(module.as_str())
        .and_then(|interface| interface.types_value_constructors.get(name.as_str()))
    else {
        return false;
    };
    let [variant] = variants.variants.as_slice() else {
        return false;
    };
    let Some(index) = variant
        .parameters
        .iter()
        .position(|p| p.label.as_deref() == Some(label))
    else {
        return false;
    };
    constructor_boxing(module, name, &variant.name, ctx)
        .get(index)
        .copied()
        .unwrap_or(false)
}

fn local_record_info(constructor_name: &str, ctx: &Context) -> Option<RecordInfo> {
    let ref_ = ctx.constructors.get(constructor_name)?;
    Some(match ref_ {
        ConstructorRef::Struct { type_name, fields } => RecordInfo {
            path: type_name.clone(),
            fields: fields.clone(),
            boxed: constructor_boxing(&ctx.current_module, type_name, constructor_name, ctx),
        },
        ConstructorRef::Variant {
            type_name,
            variant,
            fields,
        } => RecordInfo {
            path: format!("{type_name}::{variant}"),
            fields: fields.clone(),
            boxed: constructor_boxing(&ctx.current_module, type_name, variant, ctx),
        },
    })
}

/// Render a record construction. Positional arguments are paired with the
/// field labels in declaration order, so `Point(1, 2)` becomes
/// `Point { x: 1i64, y: 2i64 }`.
fn record_call_to_rust(
    info: &RecordInfo,
    arguments: &[CallArg<TypedExpr>],
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    // Constructors without field labels (tuple structs, unlabelled variants,
    // `option.Some(x)`) are called positionally.
    // A boxed field (see `constructor_boxing`) takes `Box::new(value)`.
    let field_value = |i: usize, arg: &CallArg<TypedExpr>, generics: &mut HashMap<u64, String>| {
        let code = render_arg(arg, generics, ctx)?;
        Ok::<_, anyhow::Error>(if info.is_boxed(i) {
            format!("std::boxed::Box::new({code})")
        } else {
            code
        })
    };
    if info.fields.iter().all(|field| field.is_none()) {
        let args = arguments
            .iter()
            .enumerate()
            .map(|(i, arg)| field_value(i, arg, generics))
            .collect::<Result<Vec<_>>>()?;
        return Ok(format!("{}({})", info.path, args.join(", ")));
    }
    // The typer puts the arguments in field order, so `Point(1, label: "a",
    // y: 2)` arrives as `x, y, label`; a label, when given, names its field.
    let named = arguments
        .iter()
        .enumerate()
        .map(|(i, arg)| {
            let code = field_value(i, arg, generics)?;
            let label = match &arg.label {
                Some(label) => label.to_string(),
                None => match info.fields.get(i).cloned().flatten() {
                    Some(label) => label,
                    None => bail!("unlabelled argument to a record with unlabelled fields"),
                },
            };
            Ok(format!("{label}: {code}"))
        })
        .collect::<Result<Vec<_>>>()?;

    if info.fields.iter().any(|field| field.is_some()) {
        Ok(format!("{} {{ {} }}", info.path, named.join(", ")))
    } else {
        let args = arguments
            .iter()
            .enumerate()
            .map(|(i, arg)| field_value(i, arg, generics))
            .collect::<Result<Vec<_>>>()?;
        Ok(format!("{}({})", info.path, args.join(", ")))
    }
}

fn binop_to_rust(
    operator: &BinOp,
    left: &TypedExpr,
    right: &TypedExpr,
    offset: u32,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    if matches!(operator, BinOp::Concatenate) {
        return concatenate_to_rust(left, right, generics, ctx);
    }

    let left = operand(expr_to_rust(left, generics, ctx)?);
    let right = operand(expr_to_rust(right, generics, ctx)?);
    Ok(binop_code_with(operator, &left, &right, &float_overflow_code(operator, offset, ctx)))
}

/// A Float operator whose result is too large raises `badarith` on Erlang;
/// stop with the report `gleam run` prints for it, at the operator's line.
fn float_overflow_code(operator: &BinOp, offset: u32, ctx: &Context) -> String {
    let erlang_operator = match operator {
        BinOp::AddFloat => "+",
        BinOp::SubFloat => "-",
        BinOp::MultFloat => "*",
        _ => "/",
    };
    format!(
        "crate::gleam_inspect::float_overflow({}, {}, {}, {}, {})",
        escape_string(erlang_operator),
        escape_string(&ctx.echo_file),
        escape_string(&ctx.current_module),
        escape_string(&ctx.current_function.borrow()),
        line_of(&ctx.line_starts, offset),
    )
}

/// A Gleam block (`{ a && b } || c`) or `case` used as an operand is a Rust
/// block or `match`. At the start of a statement Rust would end the
/// expression there and read `|| c` as a closure, so parenthesise it.
fn operand(code: String) -> String {
    let trimmed = code.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with("match ") || trimmed.starts_with("if ") {
        format!("({code})")
    } else {
        code
    }
}

/// Flatten a nested `<>` chain into a single `format!` call. Every operand is
/// guaranteed to be a `String` by the type checker.
fn concatenate_to_rust(
    left: &TypedExpr,
    right: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    let mut operands = Vec::new();
    collect_concatenation(left, generics, ctx, &mut operands);
    collect_concatenation(right, generics, ctx, &mut operands);
    Ok(format!(
        "format!(\"{}\", {})",
        "{}".repeat(operands.len()),
        operands.join(", ")
    ))
}

fn collect_concatenation(
    expr: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
    operands: &mut Vec<String>,
) {
    if let TypedExpr::BinOp {
        operator: BinOp::Concatenate,
        left,
        right,
        ..
    } = expr
    {
        collect_concatenation(left, generics, ctx, operands);
        collect_concatenation(right, generics, ctx, operands);
    } else if let Ok(code) = expr_to_rust(expr, generics, ctx) {
        operands.push(code);
    }
}

/// `[] | ["help"] -> body` becomes one clause per pattern, each with the
/// same guard and body. Gleam requires every alternative to bind the same
/// variables with the same types, so the copies are equivalent. (Rust's own
/// `|` cannot be used: string and list patterns render as guards, which
/// differ between alternatives.)
fn expand_alternatives(
    clauses: &[gleam_core::ast::Clause<TypedExpr, Arc<Type>>],
) -> Vec<gleam_core::ast::Clause<TypedExpr, Arc<Type>>> {
    let mut out = Vec::with_capacity(clauses.len());
    for clause in clauses {
        let mut first = clause.clone();
        first.alternative_patterns = Vec::new();
        out.push(first);
        for alternative in &clause.alternative_patterns {
            let mut copy = clause.clone();
            copy.pattern = alternative.clone();
            copy.alternative_patterns = Vec::new();
            out.push(copy);
        }
    }
    out
}

fn case_to_rust(
    subject: &TypedExpr,
    clauses: &[gleam_core::ast::Clause<TypedExpr, Arc<Type>>],
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    // A boolean case with True/False clauses becomes an if/else chain.
    if let Some(if_else) = try_bool_case(subject, clauses, generics, ctx)? {
        return Ok(if_else);
    }

    let mut out = Emitter::new();
    // A non-list subject is moved into the `match`, and the arms may use the
    // variable again, so it is owned (a cloned variable).
    let subject_code = if is_list_type(&subject.type_()) {
        expr_to_rust(subject, generics, ctx)?
    } else {
        owned_expr(subject, generics, ctx)?
    };

    // A `List` subject is matched with slice patterns (`[a, b]`), which Rust
    // only allows against a reference, so the subject is borrowed and the
    // variables bound by list patterns become references that must be
    // dereferenced/cloned on use.
    let borrow_subject = is_list_type(&subject.type_());

    out.push_line(if borrow_subject {
        format!("match {}.as_slice() {{", match_subject(&subject_code))
    } else {
        format!("match {} {{", match_subject(&subject_code))
    });
    {
        let _indent = out.indent();
        let mut guarded = false;
        for clause in clauses {
            let saved = enter_clause(ctx, &[(&clause.pattern[0], borrow_subject)]);
            let mut renderer = PatternRender::new(ctx);
            let arm = (|| {
                let pattern = renderer.render_top(&clause.pattern[0], borrow_subject)?;
                let guard = case_guard(&clause.guard, &renderer, ctx)?;
                let then = renderer.wrap(arm_result(&clause.then, subject.location().start, generics, ctx)?);
                Ok::<_, anyhow::Error>((pattern, guard, then))
            })();
            leave_clause(ctx, saved);
            let (pattern, guard, then) = arm?;
            guarded |= !guard.is_empty();
            out.push_line(format!("{pattern}{guard} => {then},"));
        }
        push_exhaustive_arm(&mut out, guarded);
    }
    out.push_line("}");
    Ok(out.finish_inline())
}

/// The value of one branch of a `case`. A variable from outside the `case`
/// (bound before its subject) is cloned, because the code after the `case`
/// may use it again, as in `let d = case x { _ -> s }` followed by `d <> s`.
/// Variables bound by the branch's own pattern live only in the branch, so
/// they are moved.
fn branch_result(
    then: &TypedExpr,
    case_start: u32,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    // A field read (`True -> l.to`) moves the field out of a record that the
    // code after the case may still read, so it is cloned, as in a `let`.
    if is_field_access(then) {
        return owned_expr(then, generics, ctx);
    }
    if let TypedExpr::Var { constructor, .. } = then {
        if let gleam_core::type_::ValueConstructorVariant::LocalVariable { location, .. } =
            &constructor.variant
        {
            if location.start < case_start {
                return owned_expr(then, generics, ctx);
            }
        }
    }
    expr_to_rust(then, generics, ctx)
}

/// The value of one arm of a `case`. In a `case` of function type each arm
/// is a different Rust closure type (or an `impl Fn` from a call), which
/// `match` cannot join, so each arm is put in an `Rc<dyn Fn>` and `fn_case`
/// turns the result back into one closure.
fn arm_result(
    then: &TypedExpr,
    case_start: u32,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    let code = branch_result(then, case_start, generics, ctx)?;
    if is_fn_type(&then.type_()) {
        Ok(format!("std::rc::Rc::new({code})"))
    } else {
        Ok(code)
    }
}

/// A `case` of function type, whose arms are `Rc<dyn Fn>` (see
/// `arm_result`): a closure that calls the chosen arm. The closure owns the
/// `Rc`, so it is `Clone` like every Glust closure.
fn fn_case(code: &str, type_: &Type, generics: &mut HashMap<u64, String>, ctx: &Context) -> Result<String> {
    let Some((arguments, _)) = fn_parts(type_) else {
        return Ok(code.to_string());
    };
    let args = arguments
        .iter()
        .map(|a| rust_type(a, generics, false, &ctx.current_module, ctx))
        .collect::<Result<Vec<_>>>()?;
    // The whole type, so a returned function is boxed in it as well.
    let boxed = boxed_function(
        &rust_type(type_, generics, false, &ctx.current_module, ctx)?,
        &ctx.current_module,
        ctx,
    );
    ctx.uses_dyn_fn.set(true);
    let names = (0..args.len()).map(|i| format!("__a{i}")).collect::<Vec<_>>();
    let params = names
        .iter()
        .zip(&args)
        .map(|(n, t)| format!("{n}: {t}"))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "{{\nlet __arm: {boxed} = {code};\nmove |{params}| (*__arm)({})\n}}",
        names.join(", ")
    ))
}

/// The argument and return types of a function type, through type links.
fn fn_parts(ty: &Type) -> Option<(Vec<Arc<Type>>, Arc<Type>)> {
    match ty {
        Type::Fn { arguments, return_, .. } => Some((arguments.clone(), return_.clone())),
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => fn_parts(type_),
            _ => None,
        },
        _ => None,
    }
}

/// The last expression of a nested block, which is the block's value. A
/// field read (`{ x.0 }.facet`) is cloned so the record stays whole, and a
/// variable from before the block is cloned as in `branch_result`.
fn block_result(
    expr: &TypedExpr,
    block_start: u32,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    branch_result(expr, block_start, generics, ctx)
}

/// A clause's `if` guard joined with the checks its pattern needs (string
/// literals, lifted lists), or an empty string when there are none.
fn case_guard(
    guard: &Option<ClauseGuard<Arc<Type>>>,
    renderer: &PatternRender,
    ctx: &Context,
) -> Result<String> {
    let marks = renderer.enter_guard();
    let user = match guard {
        Some(guard) => guard_to_rust(guard, ctx).map(Some),
        None => Ok(None),
    };
    renderer.leave_guard(marks);
    Ok(match renderer.guard_with(user?) {
        Some(guard) => format!(" if {guard}"),
        None => String::new(),
    })
}

/// Attempt to render a `case` on booleans as an `if/else` chain.
fn try_bool_case(
    subject: &TypedExpr,
    clauses: &[gleam_core::ast::Clause<TypedExpr, Arc<Type>>],
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<Option<String>> {
    if clauses.len() != 2 {
        return Ok(None);
    }

    let p0 = classify_bool_pattern(&clauses[0].pattern);
    let p1 = classify_bool_pattern(&clauses[1].pattern);

    let condition = match (p0, p1) {
        (BoolPattern::True, BoolPattern::False) => expr_to_rust(subject, generics, ctx)?,
        (BoolPattern::False, BoolPattern::True) => {
            format!("!({})", expr_to_rust(subject, generics, ctx)?)
        }
        (BoolPattern::True, BoolPattern::Discard) | (BoolPattern::Discard, BoolPattern::True) => {
            expr_to_rust(subject, generics, ctx)?
        }
        (BoolPattern::False, BoolPattern::Discard) | (BoolPattern::Discard, BoolPattern::False) => {
            format!("!({})", expr_to_rust(subject, generics, ctx)?)
        }
        _ => return Ok(None),
    };

    let start = subject.location().start;
    let then = arm_result(&clauses[0].then, start, generics, ctx)?;
    let otherwise = arm_result(&clauses[1].then, start, generics, ctx)?;

    let mut out = Emitter::new();
    out.push_line(format!("if {condition} {{"));
    out.push_line_indented(then);
    out.push_line("} else {");
    out.push_line_indented(otherwise);
    out.push_line("}");
    Ok(Some(out.finish_inline()))
}

/// Handle multi-subject `case` by matching on a tuple of subjects.
fn case_multi_to_rust(
    subjects: &[TypedExpr],
    clauses: &[gleam_core::ast::Clause<TypedExpr, Arc<Type>>],
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    let mut out = Emitter::new();

    // List-typed subjects are borrowed (slice patterns need a reference); the
    // variables bound by their list patterns are tracked as borrowed.
    let subject_exprs = subjects
        .iter()
        .map(|s| {
            if is_list_type(&s.type_()) {
                Ok(format!("{}.as_slice()", expr_to_rust(s, generics, ctx)?))
            } else {
                // Owned like any tuple element: the arms may use the
                // variable again, as in `case from, to { _, _ -> from != to }`.
                owned_expr(s, generics, ctx)
            }
        })
        .collect::<Result<Vec<_>>>()?;

    // Build the tuple subject expression
    let subject = if subject_exprs.len() == 1 {
        subject_exprs[0].clone()
    } else {
        format!("({})", subject_exprs.join(", "))
    };

    out.push_line(format!("match {} {{", match_subject(&subject)));
    {
        let _indent = out.indent();
        let mut guarded = false;
        for clause in clauses {
            // Each clause's pattern is a MultiPattern (one pattern per
            // subject), rendered as a tuple pattern.
            let parts = clause
                .pattern
                .iter()
                .zip(subjects)
                .map(|(p, s)| (p, is_list_type(&s.type_())))
                .collect::<Vec<_>>();
            let saved = enter_clause(ctx, &parts);
            let mut renderer = PatternRender::new(ctx);
            let arm = (|| {
                let items = parts
                    .iter()
                    .map(|(p, borrow)| renderer.render_top(p, *borrow))
                    .collect::<Result<Vec<_>>>()?;
                let pattern = if items.len() == 1 {
                    items[0].clone()
                } else {
                    format!("({})", items.join(", "))
                };
                let guard = case_guard(&clause.guard, &renderer, ctx)?;
                let then = renderer.wrap(arm_result(&clause.then, subjects[0].location().start, generics, ctx)?);
                Ok::<_, anyhow::Error>((pattern, guard, then))
            })();
            leave_clause(ctx, saved);
            let (pattern, guard, then) = arm?;
            guarded |= !guard.is_empty();
            out.push_line(format!("{pattern}{guard} => {then},"));
        }
        push_exhaustive_arm(&mut out, guarded);
    }
    out.push_line("}");
    Ok(out.finish_inline())
}

/// Marks the bindings of one `case` clause before its pattern, guard and body
/// are rendered. Variables bound inside list patterns are references (slices
/// are matched by reference), so they are marked borrowed; every other
/// variable the clause binds is an owned value and shadows any outer borrowed
/// variable of the same name. Each clause gets its own marks: two clauses may
/// bind the same name, one inside a list and one outside it. Returns the
/// previous marks, for `leave_clause`.
fn enter_clause(ctx: &Context, parts: &[(&Pattern<Arc<Type>>, bool)]) -> Vec<(String, bool)> {
    let mut borrowed = Vec::new();
    let mut bound = Vec::new();
    for (pattern, borrow_subject) in parts {
        if *borrow_subject {
            collect_list_subject_bindings(pattern, &mut borrowed);
        } else {
            collect_list_bindings(pattern, &mut borrowed);
        }
        collect_all_vars(pattern, &mut bound);
    }
    let mut set = ctx.borrowed_bindings.borrow_mut();
    let mut saved: Vec<(String, bool)> = Vec::new();
    for name in bound.iter().chain(&borrowed) {
        if saved.iter().any(|(seen, _)| seen == name) {
            continue;
        }
        saved.push((name.clone(), set.contains(name.as_str())));
        set.remove(name.as_str());
    }
    for name in borrowed {
        set.insert(name);
    }
    saved
}

/// Restores the marks that `enter_clause` changed.
fn leave_clause(ctx: &Context, saved: Vec<(String, bool)>) {
    let mut set = ctx.borrowed_bindings.borrow_mut();
    for (name, was_borrowed) in saved {
        if was_borrowed {
            set.insert(name);
        } else {
            set.remove(name.as_str());
        }
    }
}

/// Gleam has already proved the `case` exhaustive, but Rust does not count
/// arms with guards (string literals and nested lists become guards), so a
/// guarded `match` gets a final arm Rust can accept.
fn push_exhaustive_arm(out: &mut Emitter, guarded: bool) {
    if guarded {
        out.push_line("#[allow(unreachable_patterns)]");
        out.push_line("_ => unreachable!(\"the case is exhaustive\"),");
    }
}

enum BoolPattern {
    True,
    False,
    Discard,
    NotBool,
}

fn classify_bool_pattern(patterns: &MultiPattern<Arc<Type>>) -> BoolPattern {
    if patterns.len() != 1 {
        return BoolPattern::NotBool;
    }
    match &patterns[0] {
        Pattern::Constructor { name, .. } if name == "True" => BoolPattern::True,
        Pattern::Constructor { name, .. } if name == "False" => BoolPattern::False,
        Pattern::Discard { .. } => BoolPattern::Discard,
        _ => BoolPattern::NotBool,
    }
}

/// Renders patterns for a `case` clause, turning `Pattern::String` into a
/// fresh variable plus an equality guard (a `&str` literal pattern cannot match
/// an owned `String` directly in Rust).
struct PatternRender<'a> {
    ctx: &'a Context,
    counter: usize,
    guards: Vec<String>,
    lifts: Vec<Lift>,
    /// Whether the pattern being rendered matches a reference (inside a
    /// slice pattern, or below a borrowed `as`), so its bindings are
    /// references.
    borrowed: bool,
    /// Variables bound at a boxed field: `(Rust name, Gleam name, borrowed)`.
    /// The body starts by taking each out of its box.
    unboxed: Vec<(String, String, bool)>,
    /// Variables bound inside a pattern below an owned boxed field. The body
    /// owns them, but the guard sees them through a borrow.
    guard_borrowed: Vec<String>,
}

/// A list pattern below a constructor, tuple or another list (`Ok([a])`,
/// `[[a]]`). Rust slice patterns only match a slice, never a `Vec` inside
/// another value, so the list is bound to `binder`, checked in the guard with
/// `matches!(binder.as_slice(), pattern)`, and matched again around the arm's
/// body to bind its variables.
struct Lift {
    /// The expression the lifted pattern is matched against: a binder's
    /// slice (`__l0.as_slice()`) or a string's remainder after a prefix
    /// (`__s0.as_str().strip_prefix("~")`).
    view: String,
    pattern: String,
    /// Statements that turn the pattern's bindings into the values the body
    /// expects (bit array bytes become `Int`s).
    prelude: String,
    /// The expression the guard checks instead of `view`, when the two
    /// differ: a boxed field is moved out of its box in the body (`*__bx0`)
    /// but only borrowed in the guard (`__unbox(&__bx0)`).
    guard_view: Option<String>,
    /// A pattern below a boxed field (see `PatternRender::render_boxed`).
    boxed: bool,
}

impl<'a> PatternRender<'a> {
    fn new(ctx: &'a Context) -> Self {
        Self {
            ctx,
            counter: 0,
            guards: Vec::new(),
            lifts: Vec::new(),
            borrowed: false,
            unboxed: Vec::new(),
            guard_borrowed: Vec::new(),
        }
    }

    /// Statements that take each variable bound at a boxed field out of its
    /// box: `let left = *left;`, or `let left = __unbox(&left);` when the
    /// pattern matched a reference.
    fn unbox_statements(&self) -> String {
        self.unboxed
            .iter()
            .map(|(name, _, borrowed)| {
                if *borrowed {
                    self.ctx.uses_unbox.set(true);
                    format!("#[allow(unused_variables)] let {name} = __unbox(&{name}); ")
                } else {
                    // A variable used only by the guard is unused here.
                    format!("#[allow(unused_variables)] let {name} = *{name}; ")
                }
            })
            .collect()
    }

    /// For a plain `let`, which has no arm to wrap: the statements that bind
    /// the patterns below boxed fields, then `unbox_statements`.
    fn let_statements(&self) -> String {
        let mut out: String = self
            .lifts
            .iter()
            .filter(|lift| lift.boxed)
            .map(|lift| format!("let {} = {}; {}", lift.pattern, lift.view, lift.prelude))
            .collect();
        out.push_str(&self.unbox_statements());
        out
    }

    /// Mark, for the rendering of a guard, the variables of this pattern
    /// that are boxed or borrowed only there. Returns what to undo with
    /// [`PatternRender::leave_guard`].
    fn enter_guard(&self) -> (Vec<String>, Vec<String>) {
        let mut boxed = Vec::new();
        let mut borrowed = Vec::new();
        for (_, name, _) in &self.unboxed {
            if self.ctx.boxed_bindings.borrow_mut().insert(name.clone()) {
                boxed.push(name.clone());
            }
        }
        for name in &self.guard_borrowed {
            if self.ctx.borrowed_bindings.borrow_mut().insert(name.clone()) {
                borrowed.push(name.clone());
            }
        }
        (boxed, borrowed)
    }

    fn leave_guard(&self, (boxed, borrowed): (Vec<String>, Vec<String>)) {
        for name in boxed {
            self.ctx.boxed_bindings.borrow_mut().remove(&name);
        }
        for name in borrowed {
            self.ctx.borrowed_bindings.borrow_mut().remove(&name);
        }
    }

    /// Render the pattern of a boxed field (see `constructor_boxing`). A
    /// variable binds the `Box`, which the body opens (`unbox_statements`);
    /// any other pattern cannot look inside a `Box` in Rust, so the box is
    /// bound to a fresh `__bxN` and the pattern is lifted (see [`Lift`]),
    /// matched against `*__bxN` in the body and `__unbox(&__bxN)` in the
    /// guard.
    fn render_boxed(&mut self, pattern: &Pattern<Arc<Type>>) -> Result<String> {
        match pattern {
            Pattern::Discard { .. } => Ok("_".to_string()),
            Pattern::Variable { name, .. } => {
                let ident = crate::rust_ident(name);
                self.unboxed.push((ident.clone(), name.to_string(), self.borrowed));
                Ok(ident)
            }
            _ => {
                let binder = format!("__bx{}", self.counter);
                self.counter += 1;
                self.ctx.uses_unbox.set(true);
                let view = if self.borrowed {
                    format!("__unbox(&{binder})")
                } else {
                    format!("*{binder}")
                };
                if !self.borrowed {
                    collect_all_vars(pattern, &mut self.guard_borrowed);
                }
                let slot = self.lifts.len();
                self.lifts.push(Lift {
                    guard_view: Some(format!("__unbox(&{binder})")),
                    boxed: true,
                    view,
                    pattern: String::new(),
                    prelude: String::new(),
                });
                self.lifts[slot].pattern = self.render(pattern)?;
                Ok(binder)
            }
        }
    }

    /// The checks the pattern needs beyond its shape, followed by `extra`
    /// (a clause's own `if`), or `None` when there are none.
    ///
    /// Lifted lists are checked one inside the other, in the order their
    /// binders are bound, and the other checks go innermost, where every
    /// variable of the pattern is bound:
    /// `matches!(__l0.as_slice(), [a] if a.as_str() == "x" && extra)`.
    fn guard_with(&self, extra: Option<String>) -> Option<String> {
        let innermost: Vec<String> = self.guards.iter().cloned().chain(extra).collect();
        let innermost = (!innermost.is_empty()).then(|| innermost.join(" && "));
        let checked = self.lifts.iter().rev().fold(innermost, |inner, lift| {
            // Checks inside see the converted bindings (bit array bytes).
            let inner = inner.map(|inner| match lift.prelude.as_str() {
                "" => inner,
                prelude => format!("{{ {prelude}{inner} }}"),
            });
            let view = lift.guard_view.as_deref().unwrap_or(&lift.view);
            Some(match inner {
                Some(inner) => format!("matches!({view}, {} if {inner})", lift.pattern),
                None => format!("matches!({view}, {})", lift.pattern),
            })
        });
        // The check only tests the shape; the variables it binds are bound
        // again by `wrap`, so here they are often unused. `allow` needs a
        // statement, hence the block.
        match checked {
            Some(check) if !self.lifts.is_empty() => Some(format!(
                "{{ #[allow(unused_variables)] let __matched = {check}; __matched }}"
            )),
            other => other,
        }
    }

    /// Wrap an arm's body so that variables inside lifted list patterns are
    /// bound. Without lifts the body is unchanged.
    fn wrap(&self, body: String) -> String {
        let unbox = self.unbox_statements();
        let body = if unbox.is_empty() {
            body
        } else {
            format!("{{ {unbox}{body} }}")
        };
        self.lifts.iter().rev().fold(body, |body, lift| {
            // A variable may serve only the guard, which `guard_with` has
            // already checked (`#([a, ..], [b, ..]) if a == b`).
            format!(
                "match {} {{ #[allow(unused_variables)] {} => {{ {}{body} }}, #[allow(unreachable_patterns)] _ => unreachable!() }}",
                lift.view, lift.pattern, lift.prelude
            )
        })
    }

    /// Render a pattern matched against the subject itself. `slice` says the
    /// subject is a borrowed list (`match xs.as_slice()`), where a list
    /// pattern is a plain slice pattern.
    fn render_top(&mut self, pattern: &Pattern<Arc<Type>>, slice: bool) -> Result<String> {
        match pattern {
            Pattern::List { .. } if slice => self.render_slice(pattern),
            Pattern::Assign { name, pattern, .. } if slice && is_list_pattern(pattern) => {
                Ok(format!(
                    "{} @ {}",
                    crate::rust_ident(name),
                    self.render_slice(pattern)?
                ))
            }
            _ => self.render(pattern),
        }
        .map_err(|err| at_span(err, pattern.location().start))
    }

    /// Render a list pattern as a slice pattern. Its elements are values, so
    /// a list among them is lifted.
    fn render_slice(&mut self, pattern: &Pattern<Arc<Type>>) -> Result<String> {
        let Pattern::List { elements, tail, .. } = pattern else {
            bail!("expected a list pattern");
        };
        let outer = std::mem::replace(&mut self.borrowed, true);
        let items = self.render_slice_items(elements, tail);
        self.borrowed = outer;
        items
    }

    fn render_slice_items(
        &mut self,
        elements: &[Pattern<Arc<Type>>],
        tail: &Option<Box<gleam_core::ast::TailPattern<Arc<Type>>>>,
    ) -> Result<String> {
        let mut items = elements
            .iter()
            .map(|p| self.render(p))
            .collect::<Result<Vec<_>>>()?;
        // Gleam `[a, ..rest]` is the Rust slice pattern `[a, rest @ ..]`;
        // a discarded tail (`[a, .._]`) is a bare `..`.
        if let Some(tail) = tail {
            let inner = self.render(&tail.pattern)?;
            if inner.starts_with('_') {
                items.push("..".to_string());
            } else {
                items.push(format!("{inner} @ .."));
            }
        }
        Ok(format!("[{}]", items.join(", ")))
    }

    /// Bind a list pattern in value position to `binder` and check it in
    /// the guard (see [`Lift`]).
    fn lift(&mut self, binder: String, pattern: &Pattern<Arc<Type>>) -> Result<String> {
        // Reserve the slot first: lists inside this one are lifted while it
        // renders, and their binders are bound by this pattern.
        let slot = self.lifts.len();
        self.lifts.push(Lift {
            guard_view: None,
            boxed: false,
            view: format!("{binder}.as_slice()"),
            pattern: String::new(),
            prelude: String::new(),
        });
        self.lifts[slot].pattern = self.render_slice(pattern)?;
        Ok(binder)
    }

    /// A bit array pattern is a byte slice pattern on a lifted binder:
    /// `<<1, x, rest:bytes>>` checks `[1u8, __byte_x, __bytes_rest @ ..]`
    /// and starts the body with `let x = *__byte_x as i64;` and
    /// `let rest = __bytes_rest.to_vec();`.
    ///
    /// A `utf8_codepoint` segment has no fixed length, so it ends the slice
    /// pattern with a rest binder and the next segments become a second,
    /// chained lift on `__utf8_split(rest)`: `<<c:utf8_codepoint,
    /// r:bytes>>` is `[__cpr0 @ ..]`, then `Some((__cp_c, [__bytes_r @
    /// ..]))`.
    fn lift_bit_array(
        &mut self,
        segments: &[gleam_core::ast::BitArraySegment<Pattern<Arc<Type>>, Arc<Type>>],
    ) -> Result<String> {
        let binder = format!("__b{}", self.counter);
        self.counter += 1;
        let mut items = Vec::new();
        let mut prelude = String::new();
        // The current lift's view, and its pattern's text around the slice.
        let mut view = format!("{binder}.as_slice()");
        let (mut open, mut close) = (String::new(), String::new());
        let last = segments.len().saturating_sub(1);
        for (i, segment) in segments.iter().enumerate() {
            let unsupported = || {
                anyhow::anyhow!(
                    "this bit array pattern segment is not supported yet (only bytes, \
                     sized integers, floats, utf8, utf16 and utf32 string literals and code \
                     points, `bytes-size(n)` and a final `:bytes` or `:bits` rest)"
                )
            };
            let size_of = |v: &Pattern<Arc<Type>>| match v {
                Pattern::Int { int_value, .. }
                | Pattern::BitArraySize(gleam_core::ast::BitArraySize::Int { int_value, .. }) => {
                    i64::try_from(int_value).ok()
                }
                _ => None,
            };
            if let Some(bytes) = sized_bytes(&segment.options, size_of) {
                // `x:bytes-size(2)`: that many single-byte binders.
                match segment.value.as_ref() {
                    Pattern::Variable { name, .. } => {
                        let name = crate::rust_ident(name);
                        let parts: Vec<String> =
                            (0..bytes).map(|k| format!("__sb_{name}_{k}")).collect();
                        items.extend(parts.iter().cloned());
                        let values: Vec<String> = parts.iter().map(|p| format!("*{p}")).collect();
                        prelude.push_str(&format!("let {name}: std::vec::Vec<u8> = vec![{}]; ", values.join(", ")));
                    }
                    Pattern::Discard { .. } => items.extend(std::iter::repeat_n("_".to_string(), bytes)),
                    _ => return Err(unsupported()),
                }
                continue;
            }
            if let Some(size) = variable_byte_size(&segment.options) {
                // `x:bytes-size(n)` with `n` known only when matching, often
                // read earlier in the same pattern (`<<len, x:bytes-size(len),
                // rest:bytes>>`). The bytes so far end this lift; the next
                // one splits the rest at `n` bytes. The size is computed in
                // the next lift's view, after this lift's prelude bound `len`.
                let rest = format!("__vsr{}", self.counter);
                self.counter += 1;
                items.push(format!("{rest} @ .."));
                self.lifts.push(Lift {
                    guard_view: None,
                    boxed: false,
                    view: std::mem::replace(&mut view, format!("__bytes_split({rest}, {size})")),
                    pattern: format!("{open}[{}]{close}", std::mem::take(&mut items).join(", ")),
                    prelude: std::mem::take(&mut prelude),
                });
                self.ctx.uses_bytes_split.set(true);
                let part = match segment.value.as_ref() {
                    Pattern::Variable { name, .. } => {
                        let name = crate::rust_ident(name);
                        prelude.push_str(&format!("let {name}: std::vec::Vec<u8> = __vsb_{name}.to_vec(); "));
                        format!("__vsb_{name}")
                    }
                    Pattern::Discard { .. } => "_".to_string(),
                    _ => return Err(unsupported()),
                };
                open = format!("Some(({part}, ");
                close = "))".to_string();
                continue;
            }
            if matches!(segment.options.as_slice(), [gleam_core::ast::BitArrayOption::Utf8Codepoint { .. }]) {
                let rest = format!("__cpr{}", self.counter);
                self.counter += 1;
                items.push(format!("{rest} @ .."));
                self.lifts.push(Lift {
                    guard_view: None,
                    boxed: false,
                    view: std::mem::replace(&mut view, format!("__utf8_split({rest})")),
                    pattern: format!("{open}[{}]{close}", std::mem::take(&mut items).join(", ")),
                    prelude: std::mem::take(&mut prelude),
                });
                self.ctx.uses_utf8_split.set(true);
                let codepoint = match segment.value.as_ref() {
                    Pattern::Variable { name, .. } => {
                        let name = crate::rust_ident(name);
                        prelude.push_str(&format!("let {name}: u32 = __cp_{name}; "));
                        format!("__cp_{name}")
                    }
                    Pattern::Discard { .. } => "_".to_string(),
                    _ => return Err(unsupported()),
                };
                open = format!("Some(({codepoint}, ");
                close = "))".to_string();
                continue;
            }
            let kind = bit_segment_kind(&segment.options, size_of)?;
            if let BitSegment::Utf16Or32Codepoint { wide, little } = kind {
                // As for `utf8_codepoint`: no fixed length, so the bytes so
                // far end this lift and the next one reads the code point.
                let rest = format!("__wcr{}", self.counter);
                self.counter += 1;
                items.push(format!("{rest} @ .."));
                self.lifts.push(Lift {
                    guard_view: None,
                    boxed: false,
                    view: std::mem::replace(&mut view, format!("__utf_wide_split({rest}, {wide}, {little})")),
                    pattern: format!("{open}[{}]{close}", std::mem::take(&mut items).join(", ")),
                    prelude: std::mem::take(&mut prelude),
                });
                self.ctx.uses_utf_wide_split.set(true);
                let codepoint = match segment.value.as_ref() {
                    Pattern::Variable { name, .. } => {
                        let name = crate::rust_ident(name);
                        prelude.push_str(&format!("let {name}: u32 = __wcp_{name}; "));
                        format!("__wcp_{name}")
                    }
                    Pattern::Discard { .. } => "_".to_string(),
                    _ => return Err(unsupported()),
                };
                open = format!("Some(({codepoint}, ");
                close = "))".to_string();
                continue;
            }
            if let BitSegment::Float { bytes, little } = kind {
                // Reading a float can fail (NaN and the infinities do not
                // match), so, as for `utf8_codepoint`, the bytes so far end
                // this lift and the next one reads the float.
                let rest = format!("__flr{}", self.counter);
                self.counter += 1;
                items.push(format!("{rest} @ .."));
                self.lifts.push(Lift {
                    guard_view: None,
                    boxed: false,
                    view: std::mem::replace(&mut view, format!("__float_split({rest}, {bytes}, {little})")),
                    pattern: format!("{open}[{}]{close}", std::mem::take(&mut items).join(", ")),
                    prelude: std::mem::take(&mut prelude),
                });
                self.ctx.uses_float_split.set(true);
                let part = match segment.value.as_ref() {
                    Pattern::Variable { name, .. } => {
                        let name = crate::rust_ident(name);
                        prelude.push_str(&format!("let {name}: f64 = __fl_{name}; "));
                        format!("__fl_{name}")
                    }
                    Pattern::Discard { .. } => "_".to_string(),
                    // `<<1.5:float>>`: Erlang builds the literal's bytes at
                    // the segment's size and compares them, so a 32-bit
                    // segment compares the literal rounded to 32 bits.
                    Pattern::Float { value, .. } => {
                        let binder = format!("__fll{}", self.counter);
                        self.counter += 1;
                        let literal = match bytes {
                            2 => format!("crate::gleam_inspect::f16_bits({value}).map_or(f64::NAN, crate::gleam_inspect::f16_value)"),
                            4 => format!("(({value}) as f32 as f64)"),
                            _ => format!("({value})"),
                        };
                        self.guards.push(format!("{binder} == {literal}"));
                        binder
                    }
                    _ => return Err(unsupported()),
                };
                open = format!("Some(({part}, ");
                close = "))".to_string();
                continue;
            }
            match (kind, segment.value.as_ref()) {
                (BitSegment::Int { bytes, little, signed }, Pattern::Int { int_value, .. }) => {
                    let literal = int_segment_bytes(i128::try_from(int_value).ok(), bytes, little, signed)
                        .ok_or_else(unsupported)?;
                    items.extend(literal.iter().map(|b| format!("{b}u8")));
                }
                (BitSegment::Int { bytes, little, signed }, Pattern::Variable { name, .. }) => {
                    let name = crate::rust_ident(name);
                    let parts: Vec<String> =
                        (0..bytes).map(|k| format!("__int_{name}_{k}")).collect();
                    items.extend(parts.iter().cloned());
                    let mut order = parts.clone();
                    if little {
                        order.reverse();
                    }
                    let unsigned = order
                        .iter()
                        .fold("0u64".to_string(), |acc, part| format!("(({acc}) << 8) | (*{part} as u64)"));
                    let value = if signed && bytes < 8 {
                        let shift = 64 - 8 * bytes;
                        format!("((({unsigned}) << {shift}) as i64) >> {shift}")
                    } else {
                        format!("({unsigned}) as i64")
                    };
                    prelude.push_str(&format!("let {name} = {value}; "));
                }
                (BitSegment::Int { bytes, .. }, Pattern::Discard { .. }) => {
                    items.extend(std::iter::repeat_n("_".to_string(), bytes));
                }
                (BitSegment::Byte, Pattern::Int { int_value, .. }) => {
                    let byte = u8::try_from(int_value).map_err(|_| unsupported())?;
                    items.push(format!("{byte}u8"));
                }
                (BitSegment::Byte, Pattern::Variable { name, .. }) => {
                    let name = crate::rust_ident(name);
                    items.push(format!("__byte_{name}"));
                    prelude.push_str(&format!("let {name} = *__byte_{name} as i64; "));
                }
                (BitSegment::Byte, Pattern::Discard { .. }) => items.push("_".to_string()),
                (BitSegment::Utf16Or32 { wide, little }, Pattern::String { value, .. }) => {
                    let text = crate::unescape_string(value).ok_or_else(unsupported)?;
                    let units: Vec<Vec<u8>> = if wide {
                        text.chars().map(|c| (c as u32).to_be_bytes().to_vec()).collect()
                    } else {
                        text.encode_utf16().map(|u| u.to_be_bytes().to_vec()).collect()
                    };
                    for mut unit in units {
                        if little {
                            unit.reverse();
                        }
                        items.extend(unit.iter().map(|b| format!("{b}u8")));
                    }
                }
                (BitSegment::Utf8, Pattern::String { value, .. }) => {
                    // gleam-core keeps the literal's escapes raw.
                    let text = crate::unescape_string(value).ok_or_else(unsupported)?;
                    items.extend(text.bytes().map(|b| format!("{b}u8")));
                }
                (BitSegment::Bytes, Pattern::Variable { name, .. }) if i == last => {
                    let name = crate::rust_ident(name);
                    items.push(format!("__bytes_{name} @ .."));
                    prelude.push_str(&format!("let {name} = __bytes_{name}.to_vec(); "));
                }
                (BitSegment::Bytes, Pattern::Discard { .. }) if i == last => {
                    items.push("..".to_string())
                }
                _ => return Err(unsupported()),
            }
        }
        self.lifts.push(Lift {
            guard_view: None,
            boxed: false,
            view,
            pattern: format!("{open}[{}]{close}", items.join(", ")),
            prelude,
        });
        Ok(binder)
    }

    /// A string prefix pattern `"~" as p <> rest` binds the subject to a
    /// fresh `__sN` and matches `__sN.as_str().strip_prefix("~")` against
    /// `Some(__str_rest)`; the body starts with `let rest =
    /// __str_rest.to_string();` and `let p = String::from("~");`.
    fn lift_string_prefix(
        &mut self,
        prefix_name: Option<&str>,
        prefix: &str,
        rest: &gleam_core::ast::AssignName,
    ) -> String {
        let binder = format!("__s{}", self.counter);
        self.counter += 1;
        let lit = escape_string(prefix);
        let mut prelude = String::new();
        let pattern = match rest {
            gleam_core::ast::AssignName::Variable(name) => {
                let name = crate::rust_ident(name);
                prelude.push_str(&format!("let {name} = __str_{name}.to_string(); "));
                format!("Some(__str_{name})")
            }
            gleam_core::ast::AssignName::Discard(_) => "Some(_)".to_string(),
        };
        if let Some(name) = prefix_name {
            let name = crate::rust_ident(name);
            prelude.push_str(&format!("let {name} = String::from({lit}); "));
        }
        self.lifts.push(Lift {
            guard_view: None,
            boxed: false,
            view: format!("{binder}.as_str().strip_prefix({lit})"),
            pattern,
            prelude,
        });
        binder
    }

    fn fresh_list_binder(&mut self) -> String {
        let name = format!("__l{}", self.counter);
        self.counter += 1;
        name
    }

    /// Like `expr_to_rust`, an error names the innermost pattern it came
    /// from (`SourceSpan`).
    fn render(&mut self, pattern: &Pattern<Arc<Type>>) -> Result<String> {
        self.render_pattern(pattern).map_err(|err| at_span(err, pattern.location().start))
    }

    fn render_pattern(&mut self, pattern: &Pattern<Arc<Type>>) -> Result<String> {
        match pattern {
            Pattern::String { value, .. } => {
                let name = format!("__s{}", self.counter);
                self.counter += 1;
                let lit = escape_string(value);
                // `__sN` may be an owned `String` or a borrowed `&String`
                // (from a list pattern); `.as_str()` works for both.
                self.guards.push(format!("{name}.as_str() == {lit}"));
                Ok(name)
            }
            Pattern::Int { value, .. } => Ok(format!("{value}i64")),
            Pattern::Float { value, .. } => Ok(value.to_string()),
            Pattern::Variable { name, .. } => Ok(crate::rust_ident(name)),
            Pattern::Discard { .. } => Ok("_".to_string()),
            Pattern::Assign { name, pattern, .. } if is_list_pattern(pattern) => {
                self.lift(crate::rust_ident(name), pattern)
            }
            // `"big" as label`: a string literal is matched by a guard on a
            // fresh binder, and `label @ binder` would move one `String`
            // twice. Bind the name alone and put the guard on it.
            Pattern::Assign { name, pattern, .. }
                if matches!(pattern.as_ref(), Pattern::String { .. }) =>
            {
                let Pattern::String { value, .. } = pattern.as_ref() else {
                    unreachable!("matched above")
                };
                let name = crate::rust_ident(name);
                self.guards
                    .push(format!("{name}.as_str() == {}", escape_string(value)));
                Ok(name)
            }
            // `Rect(label: l, ..) as r`: Rust cannot bind `r` by move and
            // also move `l` out of it, so the inner pattern is checked and
            // bound on `&r` instead (its variables are references).
            Pattern::Assign { name, pattern, .. } if assign_is_lifted(pattern) => {
                let name = crate::rust_ident(name);
                let slot = self.lifts.len();
                self.lifts.push(Lift {
                    guard_view: None,
                    boxed: false,
                    view: format!("&{name}"),
                    pattern: String::new(),
                    prelude: String::new(),
                });
                let outer = std::mem::replace(&mut self.borrowed, true);
                let inner = self.render(pattern);
                self.borrowed = outer;
                self.lifts[slot].pattern = inner?;
                Ok(name)
            }
            Pattern::Assign { name, pattern, .. } => Ok(format!(
                "{} @ {}",
                crate::rust_ident(name),
                self.render(pattern)?
            )),
            Pattern::Tuple { elements, .. } => {
                let items = elements
                    .iter()
                    .map(|p| self.render(p))
                    .collect::<Result<Vec<_>>>()?;
                Ok(format!("({})", items.join(", ")))
            }
            Pattern::List { .. } => {
                let binder = self.fresh_list_binder();
                self.lift(binder, pattern)
            }
            Pattern::BitArray { segments, .. } => self.lift_bit_array(segments),
            Pattern::StringPrefix {
                left_side_assignment,
                left_side_string,
                right_side_assignment,
                ..
            } => Ok(self.lift_string_prefix(
                left_side_assignment.as_ref().map(|(name, _)| name.as_str()),
                left_side_string,
                right_side_assignment,
            )),
            Pattern::Constructor {
                name,
                arguments,
                type_,
                ..
            } => {
                if let Some(prelude) = typed_prelude_constructor(name.as_str(), type_) {
                    if arguments.is_empty() {
                        return Ok(prelude.to_string());
                    }
                    let args = arguments
                        .iter()
                        .map(|arg| self.render(&arg.value))
                        .collect::<Result<Vec<_>>>()?;
                    return Ok(format!("{prelude}({})", args.join(", ")));
                }

                let Some(info) = record_info(name.as_str(), type_, self.ctx) else {
                    bail!("unknown constructor in pattern: {name}");
                };

                // Render each argument once: rendering has side effects (string
                // guards, list lifts, binder counters), so a second render would
                // leave guards that name binders no longer in the pattern.
                let args = arguments
                    .iter()
                    .enumerate()
                    .map(|(i, arg)| {
                        // With `..`, a labelled argument's place is its field's.
                        let field = arg
                            .label
                            .as_ref()
                            .and_then(|label| {
                                info.fields.iter().position(|f| f.as_deref() == Some(label.as_str()))
                            })
                            .unwrap_or(i);
                        if info.is_boxed(field) {
                            self.render_boxed(&arg.value)
                        } else {
                            self.render(&arg.value)
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;

                if args.is_empty() {
                    Ok(info.path)
                } else if info.fields.iter().any(|field| field.is_some()) {
                    // The typer puts the arguments in field order; a positional
                    // argument has no label of its own, so it takes the label of
                    // the field at its position.
                    let named = arguments
                        .iter()
                        .zip(args)
                        .enumerate()
                        .map(|(i, (arg, code))| {
                            let label = match &arg.label {
                                Some(label) => label.to_string(),
                                None => info.fields.get(i).cloned().flatten().ok_or_else(|| {
                                    anyhow::anyhow!("unlabelled field in record pattern")
                                })?.to_string(),
                            };
                            Ok(field_pattern(&label, &code))
                        })
                        .collect::<Result<Vec<_>>>()?;
                    Ok(format!("{} {{ {} }}", info.path, named.join(", ")))
                } else {
                    Ok(format!("{}({})", info.path, args.join(", ")))
                }
            }
            other => bail!("pattern not supported in Milestone 2: {other:?}"),
        }
    }
}

/// Bindings of a clause whose subject is a borrowed list (`match xs.as_slice()`):
/// a bare variable (`lines -> ...`) binds the whole slice, so it is borrowed
/// too, as are the variables inside list patterns.
fn collect_list_subject_bindings(pattern: &Pattern<Arc<Type>>, out: &mut Vec<String>) {
    match pattern {
        Pattern::Variable { name, .. } => out.push(name.to_string()),
        Pattern::Assign { name, pattern, .. } => {
            out.push(name.to_string());
            collect_list_subject_bindings(pattern, out);
        }
        other => collect_list_bindings(other, out),
    }
}

/// Collect every variable bound anywhere inside a `Pattern::List` subtree.
/// Such variables are matched against a borrowed subject (`match &vec`), so
/// they are Rust references at runtime.
/// Whether a pattern is a list pattern (possibly behind `as`), which matches a
/// `Vec` only through `as_slice()`.
fn is_list_pattern(pattern: &Pattern<Arc<Type>>) -> bool {
    match pattern {
        Pattern::List { .. } => true,
        Pattern::Assign { pattern, .. } => is_list_pattern(pattern),
        _ => false,
    }
}

fn collect_list_bindings(pattern: &Pattern<Arc<Type>>, out: &mut Vec<String>) {
    match pattern {
        Pattern::List { elements, tail, .. } => {
            for element in elements {
                collect_all_vars(element, out);
            }
            if let Some(tail) = tail {
                collect_all_vars(&tail.pattern, out);
            }
        }
        Pattern::Tuple { elements, .. } => {
            for element in elements {
                collect_list_bindings(element, out);
            }
        }
        Pattern::Constructor { arguments, .. } => {
            for arg in arguments {
                collect_list_bindings(&arg.value, out);
            }
        }
        Pattern::Assign { pattern, .. } if assign_is_lifted(pattern) => {
            collect_all_vars(pattern, out)
        }
        Pattern::Assign { pattern, .. } => collect_list_bindings(pattern, out),
        _ => {}
    }
}

/// Whether the inner pattern of `inner as name` binds variables of its own
/// (outside a list, which is lifted anyway). Such an `as` pattern is matched
/// on a borrow of `name`, so those variables are references.
fn assign_is_lifted(inner: &Pattern<Arc<Type>>) -> bool {
    if is_list_pattern(inner) || matches!(inner, Pattern::String { .. }) {
        return false;
    }
    let mut vars = Vec::new();
    collect_all_vars(inner, &mut vars);
    !vars.is_empty()
}

/// Collect all variable and assignment names in a pattern subtree.
fn collect_all_vars(pattern: &Pattern<Arc<Type>>, out: &mut Vec<String>) {
    match pattern {
        Pattern::Variable { name, .. } => out.push(name.to_string()),
        Pattern::Assign { name, pattern, .. } => {
            out.push(name.to_string());
            collect_all_vars(pattern, out);
        }
        Pattern::Tuple { elements, .. } => {
            for element in elements {
                collect_all_vars(element, out);
            }
        }
        Pattern::List { elements, tail, .. } => {
            for element in elements {
                collect_all_vars(element, out);
            }
            if let Some(tail) = tail {
                collect_all_vars(&tail.pattern, out);
            }
        }
        Pattern::Constructor { arguments, .. } => {
            for arg in arguments {
                collect_all_vars(&arg.value, out);
            }
        }
        // Bit array bindings are owned values (see `lift_bit_array`).
        _ => {}
    }
}

/// Whether a type is `gleam.List`, following type-variable links.
fn is_list_type(ty: &Type) -> bool {
    match ty {
        Type::Named { name, module, .. } => name == "List" && module == "gleam",
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => is_list_type(type_),
            TypeVar::Unbound { .. } | TypeVar::Generic { .. } => false,
        },
        _ => false,
    }
}

fn guard_to_rust(guard: &ClauseGuard<Arc<Type>>, ctx: &Context) -> Result<String> {
    match guard {
        ClauseGuard::Var { name, type_, .. } => {
            if ctx.boxed_bindings.borrow().contains(name.as_str()) {
                // Bound at a boxed field: a `Box`, or a reference to one.
                ctx.uses_unbox.set(true);
                return Ok(format!("__unbox(&{}).clone()", crate::rust_ident(name)));
            }
            if ctx.borrowed_bindings.borrow().contains(name.as_str()) {
                let name = crate::rust_ident(name);
                if type_is_copy(type_) {
                    Ok(format!("*({name})"))
                } else if is_list_type(type_) {
                    Ok(format!("{name}.to_vec()"))
                } else {
                    Ok(format!("{name}.clone()"))
                }
            } else {
                Ok(var_to_rust(name, ctx))
            }
        }
        ClauseGuard::Not { expression, .. } => {
            Ok(format!("!({})", guard_to_rust(expression, ctx)?))
        }
        ClauseGuard::BinaryOperator {
            operator,
            left,
            right,
            ..
        } => {
            let left = guard_to_rust(left, ctx)?;
            let right = guard_to_rust(right, ctx)?;
            Ok(binop_code(operator, &left, &right))
        }
        // The typer puts a constant's value into the guard. A bare string
        // compares as `&str`; anything else is built like a Gleam value, so
        // a record's string fields are `String`s.
        ClauseGuard::Constant(constant @ Constant::String { .. }) => {
            constant_to_rust(constant, ctx)
        }
        ClauseGuard::Constant(constant) => owned_constant_to_rust(constant, ctx),
        ClauseGuard::TupleIndex { index, tuple, .. } => {
            Ok(format!("{}.{index}", guard_to_rust(tuple, ctx)?))
        }
        ClauseGuard::FieldAccess {
            label, container, ..
        } => Ok(format!("{}.{label}", guard_to_rust(container, ctx)?)),
        ClauseGuard::Block { value, .. } => guard_to_rust(value, ctx),
        ClauseGuard::ModuleSelect {
            module_alias,
            label,
            literal,
            ..
        } => {
            let path = format!("{}::{}", crate::rust_ident(module_alias), constant_ident(label, literal));
            // As in `constant_to_rust`: a string constant compares as `&str`.
            match constant_form(literal) {
                ConstantForm::Str => Ok(path),
                _ => Ok(constant_use(path, literal)),
            }
        }
        other => bail!("guard not supported in Milestone 2: {other:?}"),
    }
}

/// A constant as a Rust constant expression: string literals stay `&str`.
/// Used for `const` items and in guards.
fn constant_to_rust(constant: &Constant<Arc<Type>>, ctx: &Context) -> Result<String> {
    constant_to_rust_as(constant, false, ctx)
}

/// A constant as an owned Gleam value (`"a".to_string()`, `vec![...]`), for
/// the body of a constant rendered as a function.
fn owned_constant_to_rust(constant: &Constant<Arc<Type>>, ctx: &Context) -> Result<String> {
    constant_to_rust_as(constant, true, ctx)
}

fn constant_to_rust_as(
    constant: &Constant<Arc<Type>>,
    owned: bool,
    ctx: &Context,
) -> Result<String> {
    let constant_to_rust = |constant: &Constant<Arc<Type>>, ctx: &Context| {
        constant_to_rust_as(constant, owned, ctx)
    };
    match constant {
        Constant::Int { value, .. } => Ok(format!("{value}i64")),
        Constant::Float { value, .. } => Ok(value.to_string()),
        Constant::String { value, .. } if owned => Ok(format!("{}.to_string()", escape_string(value))),
        Constant::String { value, .. } => Ok(escape_string(value)),
        Constant::Var {
            name,
            module,
            constructor,
            ..
        } => {
            let path = match module {
                Some((alias, _)) => {
                    format!("{}::{}", crate::rust_ident(alias), crate::rust_ident(name))
                }
                None => var_to_rust(name, ctx),
            };
            match constructor.as_deref().map(|c| &c.variant) {
                Some(gleam_core::type_::ValueConstructorVariant::ModuleConstant {
                    literal,
                    module: defined_in,
                    name: constant,
                    ..
                }) => {
                    let path = match constant_form(literal) {
                        ConstantForm::Function => path,
                        _ if defined_in.as_str() == ctx.current_module => {
                            constant_ident(constant, literal)
                        }
                        _ => format!(
                            "crate::{}::{}",
                            rust_module_name(defined_in),
                            constant_ident(constant, literal)
                        ),
                    };
                    match constant_form(literal) {
                        // In a `const` or a guard a string constant stays `&str`.
                        ConstantForm::Str if !owned => Ok(path),
                        _ => Ok(constant_use(path, literal)),
                    }
                }
                _ => Ok(path),
            }
        }
        Constant::Record {
            name,
            arguments,
            type_,
            ..
        } => {
            // The same paths and labels as a record built in an expression.
            let info = record_info(name, type_, ctx).or_else(|| {
                prelude_constructor(name).map(|path| RecordInfo {
                    path: path.to_string(),
                    fields: vec![None; arguments.as_ref().map_or(0, Vec::len)],
                    boxed: Vec::new(),
                })
            });
            let Some(info) = info else {
                bail!("constant record `{name}` could not be resolved");
            };
            let Some(arguments) = arguments else {
                return Ok(info.path);
            };
            let args = arguments
                .iter()
                .enumerate()
                .map(|(i, arg)| {
                    let code = constant_to_rust(&arg.value, ctx)?;
                    Ok(if info.is_boxed(i) { format!("std::boxed::Box::new({code})") } else { code })
                })
                .collect::<Result<Vec<_>>>()?;
            if info.fields.iter().all(Option::is_none) {
                return Ok(format!("{}({})", info.path, args.join(", ")));
            }
            // The typer puts the arguments in field order; a label, when
            // given, names its field directly.
            let named = arguments
                .iter()
                .zip(args)
                .enumerate()
                .map(|(i, (arg, code))| {
                    let label = match &arg.label {
                        Some(label) => label.to_string(),
                        None => info.fields.get(i).cloned().flatten().ok_or_else(|| {
                            anyhow::anyhow!("unlabelled argument to a record with labels")
                        })?,
                    };
                    Ok(field_pattern(&label, &code))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("{} {{ {} }}", info.path, named.join(", ")))
        }
        Constant::Tuple { elements, .. } => {
            check_tuple_size(elements.len())?;
            let items = elements
                .iter()
                .map(|element| constant_to_rust(element, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
        Constant::List {
            elements,
            tail: None,
            type_,
            ..
        } if elements.is_empty() => {
            // As for the expression `[]`: name the element type.
            let mut known = HashMap::new();
            default_unbound_to_unit(type_, &mut known);
            match rust_type_params(type_, &known, &ctx.current_module, ctx) {
                Ok(ty) => Ok(format!("<{ty}>::new()")),
                Err(_) => Ok("vec![]".to_string()),
            }
        }
        Constant::List { elements, tail, .. } => {
            let items = elements
                .iter()
                .map(|element| constant_to_rust(element, ctx))
                .collect::<Result<Vec<_>>>()?;
            match tail {
                Some(tail) => {
                    let inner = constant_to_rust(tail, ctx)?;
                    Ok(format!(
                        "{{ let mut __list = vec![{}]; __list.extend({inner}); __list }}",
                        items.join(", ")
                    ))
                }
                None => Ok(format!("vec![{}]", items.join(", "))),
            }
        }
        Constant::BitArray { segments, .. } => {
            let parts = segments
                .iter()
                .map(|seg| {
                    let kind = bit_segment_kind(&seg.options, |v| match v {
                        Constant::Int { int_value, .. } => i64::try_from(int_value).ok(),
                        _ => None,
                    })?;
                    Ok((constant_to_rust(&seg.value, ctx)?, kind))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(render_bit_array(&parts))
        }
        Constant::RecordUpdate { .. } => bail!("record update constants are not supported yet"),
        // `const greeting = "hello" <> name`: Gleam allows only `<>` in
        // constants. Such a constant is a function (see `constant_form`), so
        // its operands may call other constants.
        Constant::BinaryOperator {
            operator,
            left,
            right,
            ..
        } => {
            let left = constant_to_rust_as(left, true, ctx)?;
            let right = constant_to_rust_as(right, true, ctx)?;
            Ok(binop_code(operator, &left, &right))
        }
        Constant::Todo { message, .. } => match message {
            Some(boxed) => {
                if let Constant::String { value, .. } = boxed.as_ref() {
                    Ok(format!("todo!({})", escape_string(value)))
                } else {
                    bail!("dynamic `todo` messages are not supported yet")
                }
            }
            None => Ok("todo!()".to_string()),
        },
        Constant::Invalid { .. } => {
            bail!("invalid constant should never reach code generation")
        }
    }
}

/// The prelude constructor that `name` is, checked against the type it
/// builds: Gleam lets a module define its own `Ok`, `Some` or `None`
/// (`pub type Answer { Yes No Some Ok }`), which shadows the prelude's.
fn typed_prelude_constructor(name: &str, type_: &Type) -> Option<&'static str> {
    let built = match type_ {
        Type::Var { type_: var } => match &*var.borrow() {
            TypeVar::Link { type_ } => return typed_prelude_constructor(name, type_),
            _ => return None,
        },
        _ => constructed_type(type_),
    };
    let Type::Named { module, name: type_name, .. } = built else {
        return None;
    };
    let expected = match name {
        "True" | "False" => ("gleam", "Bool"),
        "Nil" => ("gleam", "Nil"),
        "Ok" | "Error" => ("gleam", "Result"),
        "Some" | "None" => ("gleam/option", "Option"),
        _ => return None,
    };
    if (module.as_str(), type_name.as_str()) == expected {
        prelude_constructor(name)
    } else {
        None
    }
}

/// Prelude constructors that map to Rust's std types directly.
fn prelude_constructor(name: &str) -> Option<&'static str> {
    match name {
        "True" => Some("true"),
        "False" => Some("false"),
        "Nil" => Some("()"),
        "Ok" => Some("Ok"),
        "Error" => Some("Err"),
        "Some" => Some("Some"),
        "None" => Some("None"),
        _ => None,
    }
}

/// Whether a typed node's `Arc<Type>` is `String`.
fn is_string_ty(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Named {
            name,
            module,
            ..
        } if name == "String" && module == "gleam"
    )
}

/// Render a labelled constructor argument as `label: RustType`.
fn labelled_arg_type(
    arg: &gleam_core::ast::RecordConstructorArg<Arc<Type>>,
    generics: &HashMap<u64, String>,
    current_module: &str,
    ctx: &Context,
) -> Result<(String, String)> {
    let label = arg
        .label
        .as_ref()
        .map(|(_, name)| name.to_string())
        .ok_or_else(|| anyhow::anyhow!("unlabelled struct field is not supported"))?;
    let ty = rust_type_params(&arg.type_, generics, current_module, ctx)?;
    Ok((label, ty))
}

/// Map a custom type's typed generic parameters to Rust generic names.
fn typed_params(parameters: &[Arc<Type>]) -> HashMap<u64, String> {
    let mut map = HashMap::new();
    for parameter in parameters {
        if let Type::Var { type_ } = parameter.as_ref() {
            if let TypeVar::Generic { id } = *type_.borrow() {
                generic_letter(map.len(), &mut map, id);
            }
        }
    }
    map
}

/// The Rust letters of a custom type's parameters, in declaration order.
fn ordered_params(parameters: &[Arc<Type>], params: &HashMap<u64, String>) -> Vec<String> {
    parameters
        .iter()
        .filter_map(|parameter| match parameter.as_ref() {
            Type::Var { type_ } => match *type_.borrow() {
                TypeVar::Generic { id } => params.get(&id).cloned(),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Allocate a fresh generic letter for a type variable id.
fn generic_letter(index: usize, map: &mut HashMap<u64, String>, id: u64) {
    const LETTERS: [&str; 7] = ["T", "U", "V", "W", "X", "Y", "Z"];
    let letter = if index < LETTERS.len() {
        LETTERS[index].to_string()
    } else {
        format!("T{}", index - LETTERS.len())
    };
    map.insert(id, letter);
}

/// Local variables a closure body uses but does not define: every `Var` that
/// names a local whose definition lies outside every `inside` span (the
/// closure, its arguments and its body). Returned once per name, in
/// first-use order.
fn closure_captures(body: &[TypedStatement], inside: &[(u32, u32)]) -> Vec<(String, Arc<Type>)> {
    use gleam_core::ast::visit::{self, Visit};
    use gleam_core::type_::{ValueConstructor, ValueConstructorVariant};
    use src_span::SrcSpan;

    struct Captures<'a> {
        inside: &'a [(u32, u32)],
        found: Vec<(String, Arc<Type>)>,
    }
    impl<'ast> Visit<'ast> for Captures<'_> {
        fn visit_typed_expr_var(
            &mut self,
            _location: &'ast SrcSpan,
            constructor: &'ast ValueConstructor,
            name: &'ast ecow::EcoString,
        ) {
            if let ValueConstructorVariant::LocalVariable { location, .. } = &constructor.variant {
                let inside = self
                    .inside
                    .iter()
                    .any(|(start, end)| location.start >= *start && location.end <= *end);
                if !inside && !self.found.iter().any(|(n, _)| n == name.as_str()) {
                    self.found
                        .push((name.to_string(), constructor.type_.clone()));
                }
            }
        }
    }
    let mut captures = Captures {
        inside,
        found: Vec::new(),
    };
    for statement in body {
        visit::Visit::visit_typed_statement(&mut captures, statement);
    }
    captures.found
}

/// Render a `Type` as a Rust type annotation, allocating generic letters as
/// they are first encountered. `as_param` marks a top-level function parameter
/// so function types become `impl Fn`, allowing capturing closures.
/// The function type that a function type returns, if it returns one:
/// `fn(Int) -> fn() -> Int` gives `fn() -> Int`.
fn returned_function(ty: &Type) -> Option<Arc<Type>> {
    match ty {
        Type::Fn { return_, .. } => {
            let resolved = resolved_type(return_);
            matches!(&*resolved, Type::Fn { .. }).then_some(resolved)
        }
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => returned_function(type_),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a value of this type is a `Result` or a tuple holding one, at
/// any depth. rustc's `unused_must_use` looks inside tuples, so a discarded
/// `#(int.parse(a), int.parse(b))` warned once per element, where Gleam
/// says nothing (it warns only for a bare `Result`, see 0086).
fn holds_result(ty: &Arc<Type>) -> bool {
    let ty = resolved_type(ty);
    match &*ty {
        Type::Tuple { elements, .. } => elements.iter().any(holds_result),
        _ => ty.is_result(),
    }
}

/// Follow type variable links to the type they stand for.
fn resolved_type(ty: &Arc<Type>) -> Arc<Type> {
    if let Type::Var { type_ } = &**ty {
        if let TypeVar::Link { type_ } = &*type_.borrow() {
            return resolved_type(type_);
        }
    }
    ty.clone()
}

/// `fn(A) -> R` (as `rust_type` renders a function type that is not a
/// parameter) as `std::rc::Rc<dyn Fn(A) -> R>`.
fn boxed_function(rendered: &str, current_module: &str, ctx: &Context) -> String {
    let signature = rendered.strip_prefix("fn").unwrap_or(rendered);
    format!("std::rc::Rc<dyn {}{signature}>", std_trait("Fn", current_module, ctx))
}

fn rust_type(
    ty: &Type,
    generics: &mut HashMap<u64, String>,
    as_param: bool,
    current_module: &str,
    ctx: &Context,
) -> Result<String> {
    match ty {
        Type::Named {
            name,
            module,
            arguments,
            ..
        } => {
            // Resolve type aliases recursively
            if let Some(alias) = ctx.resolve_type_alias(name, module) {
                return rust_type(&alias.type_, generics, as_param, current_module, ctx);
            }

            let base = match (name.as_str(), module.as_str()) {
                ("Int", "gleam") => "i64",
                ("Float", "gleam") => "f64",
                ("String", "gleam") => std_type("String", current_module, ctx),
                ("Bool", "gleam") => "bool",
                ("Nil", "gleam") => "()",
                ("List", "gleam") => std_type("Vec", current_module, ctx),
                ("Result", "gleam") => std_type("Result", current_module, ctx),
                ("Option", "gleam") | ("Option", "gleam/option") => {
                    std_type("Option", current_module, ctx)
                }
                ("BitArray", "gleam") if std_type("Vec", current_module, ctx) != "Vec" => {
                    "std::vec::Vec<u8>"
                }
                ("BitArray", "gleam") => "Vec<u8>",
                // On Erlang a codepoint is a plain integer.
                ("UtfCodepoint", "gleam") => "u32",
                (other, _) if module.as_str() == current_module => other,
                // Types from other modules are referenced by their original
                // module path (`my/mod` → `crate::my_mod`), which is how the
                // `mod` items are named in the generated `main.rs`.
                (other, _) => {
                    let rust_module = rust_module_name(module);
                    let arguments = kept_arguments(module, name, arguments, ctx);
                    return if arguments.is_empty() {
                        Ok(format!("crate::{rust_module}::{other}"))
                    } else {
                        let args = arguments
                            .into_iter()
                            .map(|a| rust_type(a, generics, false, current_module, ctx))
                            .collect::<Result<Vec<_>>>()?;
                        Ok(format!(
                            "crate::{rust_module}::{other}<{}>",
                            args.join(", ")
                        ))
                    };
                }
            };
            let arguments = kept_arguments(module, name, arguments, ctx);
            if arguments.is_empty() {
                Ok(base.to_string())
            } else {
                let args = arguments
                    .into_iter()
                    .map(|a| rust_type(a, generics, false, current_module, ctx))
                    .collect::<Result<Vec<_>>>()?;
                Ok(format!("{base}<{}>", args.join(", ")))
            }
        }
        Type::Fn {
            arguments, return_, ..
        } => {
            let args = arguments
                .iter()
                .map(|a| rust_type(a, generics, false, current_module, ctx))
                .collect::<Result<Vec<_>>>()?;
            let ret = rust_type(return_, generics, false, current_module, ctx)?;
            // A function returned by a function is boxed: it may be a
            // capturing closure, which is no `fn` pointer, and Rust allows
            // no `impl Fn` in the return of an `impl Fn` (E0562). Closures
            // of this type wrap their result in `Rc::new` (`TypedExpr::Fn`).
            let ret = if returned_function(ty).is_some() {
                boxed_function(&ret, current_module, ctx)
            } else {
                ret
            };
            // `Clone` lets a closure that captures this function be cloned
            // in turn (closures clone their captures, see `TypedExpr::Fn`).
            let head = if as_param {
                fn_parameter_head(current_module, ctx)
            } else {
                "fn".to_string()
            };
            Ok(format!("{head}({}) -> {ret}", args.join(", ")))
        }
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Generic { id } | TypeVar::Unbound { id } => {
                if let Some(letter) = generics.get(id) {
                    Ok(letter.clone())
                } else {
                    let index = generics.len();
                    generic_letter(index, generics, *id);
                    Ok(generics[id].clone())
                }
            }
            TypeVar::Link { type_ } => rust_type(type_, generics, as_param, current_module, ctx),
        },
        Type::Tuple { elements, .. } => {
            check_tuple_size(elements.len())?;
            let items = elements
                .iter()
                .map(|a| rust_type(a, generics, false, current_module, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
    }
}

/// The most fields a Gleam tuple may have here. Rust implements `Debug`,
/// `PartialEq` and the other traits the generated code needs only for
/// tuples of up to 12 fields, so a bigger one used to pass Glust and fail
/// in rustc (E0277, E0369) with Rust's types in the message.
const MAX_TUPLE_SIZE: usize = 12;

fn check_tuple_size(size: usize) -> Result<()> {
    if size > MAX_TUPLE_SIZE {
        bail!(
            "tuples of more than {MAX_TUPLE_SIZE} elements are not supported yet (this one has \
             {size}): Rust compares and prints tuples of up to {MAX_TUPLE_SIZE}. Put some of the \
             elements in a nested tuple or a record"
        );
    }
    Ok(())
}

/// Render a `Type` using a pre-computed generic map (custom type definitions
/// and constants), without allocating new generic letters.
/// Map every unbound type variable in `ty` that has no name yet to `()`.
/// After inference an unbound variable is one nothing constrains, so any
/// type is correct; Rust still needs one.
fn default_unbound_to_unit(ty: &Type, generics: &mut HashMap<u64, String>) {
    match ty {
        Type::Named { arguments, .. } => {
            for argument in arguments.iter() {
                default_unbound_to_unit(argument, generics);
            }
        }
        Type::Fn {
            arguments, return_, ..
        } => {
            for argument in arguments.iter() {
                default_unbound_to_unit(argument, generics);
            }
            default_unbound_to_unit(return_, generics);
        }
        Type::Tuple { elements, .. } => {
            for element in elements.iter() {
                default_unbound_to_unit(element, generics);
            }
        }
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Unbound { id } => {
                generics.entry(*id).or_insert_with(|| "()".to_string());
            }
            TypeVar::Generic { .. } => {}
            TypeVar::Link { type_ } => default_unbound_to_unit(type_, generics),
        },
    }
}

/// The Rust name for one of the standard types Glust maps Gleam's to
/// (`Vec`, `Option`, `Result`, `String`). A module that defines a type of
/// the same name (`pub type Vec { Vec(x: Float, y: Float) }`) hides the
/// standard one in Rust, so there the full path is used.
/// The Rust name for one of the standard traits Glust writes in bounds
/// (`Clone`, `PartialEq`, `Fn`). As with `std_type`, a module that defines
/// a type of the same name (`pub type Clone { Clone(of: String) }`) hides
/// the trait, so there the full path is used.
fn std_trait(name: &'static str, current_module: &str, ctx: &Context) -> &'static str {
    let defined_here = ctx
        .interfaces
        .get(current_module)
        .is_some_and(|interface| interface.types.contains_key(name));
    if !defined_here {
        return name;
    }
    match name {
        "Clone" => "std::clone::Clone",
        "PartialEq" => "std::cmp::PartialEq",
        "Fn" => "std::ops::Fn",
        other => other,
    }
}

/// How a function-typed parameter starts: `impl Clone + Fn`.
fn fn_parameter_head(current_module: &str, ctx: &Context) -> String {
    format!(
        "impl {} + {}",
        std_trait("Clone", current_module, ctx),
        std_trait("Fn", current_module, ctx)
    )
}

fn std_type(name: &'static str, current_module: &str, ctx: &Context) -> &'static str {
    let defined_here = ctx
        .interfaces
        .get(current_module)
        .is_some_and(|interface| interface.types.contains_key(name));
    if !defined_here {
        return name;
    }
    match name {
        "Vec" => "std::vec::Vec",
        "Option" => "std::option::Option",
        "Result" => "std::result::Result",
        "String" => "std::string::String",
        other => other,
    }
}

fn rust_type_params(
    ty: &Type,
    generics: &HashMap<u64, String>,
    current_module: &str,
    ctx: &Context,
) -> Result<String> {
    match ty {
        Type::Named {
            name,
            module,
            arguments,
            ..
        } => {
            // Resolve type aliases recursively
            if let Some(alias) = ctx.resolve_type_alias(name, module) {
                return rust_type_params(&alias.type_, generics, current_module, ctx);
            }

            let base = match (name.as_str(), module.as_str()) {
                ("Int", "gleam") => "i64",
                ("Float", "gleam") => "f64",
                ("String", "gleam") => std_type("String", current_module, ctx),
                ("Bool", "gleam") => "bool",
                ("Nil", "gleam") => "()",
                ("List", "gleam") => std_type("Vec", current_module, ctx),
                ("Result", "gleam") => std_type("Result", current_module, ctx),
                ("Option", "gleam") | ("Option", "gleam/option") => {
                    std_type("Option", current_module, ctx)
                }
                ("BitArray", "gleam") if std_type("Vec", current_module, ctx) != "Vec" => {
                    "std::vec::Vec<u8>"
                }
                ("BitArray", "gleam") => "Vec<u8>",
                // On Erlang a codepoint is a plain integer.
                ("UtfCodepoint", "gleam") => "u32",
                (other, _) if module.as_str() == current_module => other,
                (other, _) => {
                    let rust_module = rust_module_name(module);
                    let arguments = kept_arguments(module, name, arguments, ctx);
                    return if arguments.is_empty() {
                        Ok(format!("crate::{rust_module}::{other}"))
                    } else {
                        let args = arguments
                            .into_iter()
                            .map(|a| rust_type_params(a, generics, current_module, ctx))
                            .collect::<Result<Vec<_>>>()?;
                        Ok(format!(
                            "crate::{rust_module}::{other}<{}>",
                            args.join(", ")
                        ))
                    };
                }
            };
            let arguments = kept_arguments(module, name, arguments, ctx);
            if arguments.is_empty() {
                Ok(base.to_string())
            } else {
                let args = arguments
                    .into_iter()
                    .map(|a| rust_type_params(a, generics, current_module, ctx))
                    .collect::<Result<Vec<_>>>()?;
                Ok(format!("{base}<{}>", args.join(", ")))
            }
        }
        Type::Fn {
            arguments, return_, ..
        } => {
            let args = arguments
                .iter()
                .map(|a| rust_type_params(a, generics, current_module, ctx))
                .collect::<Result<Vec<_>>>()?;
            let ret = rust_type_params(return_, generics, current_module, ctx)?;
            Ok(format!("fn({}) -> {ret}", args.join(", ")))
        }
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Generic { id } | TypeVar::Unbound { id } => match generics.get(id) {
                Some(letter) => Ok(letter.clone()),
                None => bail!("generic type variable {id} is not in scope for this definition"),
            },
            TypeVar::Link { type_ } => rust_type_params(type_, generics, current_module, ctx),
        },
        Type::Tuple { elements, .. } => {
            let items = elements
                .iter()
                .map(|a| rust_type_params(a, generics, current_module, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
    }
}

/// The Rust-visible contract of one `@external(erlang, MODULE, FN)` function:
/// its Gleam name, where it points, and its argument/return types rendered
/// with the same mapping the transpiler uses for regular code.
#[derive(Debug, Clone)]
pub struct FfiSignature {
    /// The Gleam function name as declared in the module.
    pub gleam_name: String,
    /// The `MODULE` part of the `@external` attribute.
    pub external_module: String,
    /// The `FN` part of the `@external` attribute.
    pub external_function: String,
    /// `(argument name, Rust type)` pairs, in declaration order.
    pub args: Vec<(String, String)>,
    /// The Rust return type.
    pub return_type: String,
}

impl FfiSignature {
    /// The signature as a Rust-ish string, for prompts and error messages.
    pub fn to_display_string(&self) -> String {
        let args = self
            .args
            .iter()
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("fn {}({}) -> {}", self.gleam_name, args, self.return_type)
    }
}

/// Extract every `@external(erlang, ...)` binding of a module with its
/// signature rendered in Rust types. Used by the LLM port generator so the
/// generated wrappers line up exactly with what codegen will call.
pub fn external_ffi_signatures(module: &TypedModule) -> Result<Vec<FfiSignature>> {
    let ctx = Context::from_typed(
        module.name.as_str(),
        &module.definitions.imports,
        &module.definitions.custom_types,
        &HashMap::new(),
    );

    let mut signatures = Vec::new();
    for function in &module.definitions.functions {
        let Some((external_module, external_function, _)) = &function.external_erlang else {
            continue;
        };
        let mut generics = HashMap::new();
        let mut args = Vec::new();
        for argument in &function.arguments {
            // Prefer the variable name; labelled-only args fall back to their
            // label. Discards (`_`) keep the placeholder — the LLM harness
            // synthesizes a valid identifier for those.
            let name = argument
                .names
                .get_variable_name()
                .or_else(|| argument.names.get_label())
                .map(|n| n.to_string())
                .unwrap_or_else(|| "_".to_string());
            let ty = rust_type(
                &argument.type_,
                &mut generics,
                true,
                module.name.as_str(),
                &ctx,
            )?;
            args.push((name, ty));
        }
        let return_type = rust_type(
            &function.return_type,
            &mut generics,
            false,
            module.name.as_str(),
            &ctx,
        )?;
        signatures.push(FfiSignature {
            gleam_name: function
                .name
                .as_ref()
                .map(|(_, n)| n.to_string())
                .unwrap_or_default(),
            external_module: external_module.to_string(),
            external_function: external_function.to_string(),
            args,
            return_type,
        });
    }
    Ok(signatures)
}

#[cfg(test)]
mod tests {
    use camino::Utf8PathBuf;

    /// Infer and transpile a Gleam source string; the test writes it to a
    /// temporary file (module analysis needs a real path).
    fn compile(src: &str) -> String {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let path =
            Utf8PathBuf::from_path_buf(dir.path().join("src/main.gleam")).expect("utf-8 temp path");
        std::fs::create_dir_all(dir.path().join("src")).expect("create src dir");
        std::fs::write(&path, src).expect("write source");
        let module = glust_parser::parse_and_infer(&path).expect("inference succeeded");
        super::generate_typed_module(&module).expect("typed codegen succeeded")
    }

    #[test]
    fn top_level_modules_named_after_rust_keywords_are_renamed() {
        assert_eq!(super::rust_module_name("box"), "crate_box");
        assert_eq!(super::rust_module_name("match"), "crate_match");
        assert_eq!(super::rust_module_name("shapes/box"), "shapes_box");
        assert_eq!(super::rust_module_name("boxes"), "boxes");
    }

    #[test]
    fn infers_unannotated_signatures() {
        let code = compile("pub fn add(a, b) { a + b }\n");
        assert_eq!(
            code,
            "pub fn add(a: i64, b: i64) -> i64 {\n    a + b\n}\n\n"
        );
    }

    #[test]
    fn coerces_strings_by_type() {
        let code = compile(
            "pub fn sign(n: Int) -> String {\n  case n {\n    0 -> \"zero\"\n    _ -> \"other\"\n  }\n}\n",
        );
        assert!(code.contains("=> \"zero\".to_string()"), "{code}");
    }

    #[test]
    fn desugars_use_into_closure_call() {
        let code = compile(
            "fn with_default(x, default: fn(Int) -> Int) -> Int {\n  default(x)\n}\n\npub fn main() -> Int {\n  use y <- with_default(3)\n  y * 2\n}\n",
        );
        assert!(code.contains("with_default(3i64, move |y: i64|"), "{code}");
    }

    #[test]
    fn closures_clone_their_captures_and_move() {
        let code = compile("pub fn adder(x: Int) -> fn(Int) -> Int {\n  fn(y) { x + y }\n}\n");
        assert!(code.contains("-> impl Clone + Fn(i64) -> i64"), "{code}");
        assert!(code.contains("let x = x.clone();"), "{code}");
        assert!(code.contains("move |y: i64|"), "{code}");
    }

    #[test]
    fn a_function_returned_by_a_function_is_boxed() {
        let code = compile(
            "pub fn make_counter() -> fn(Int) -> fn() -> Int {\n  fn(start) { fn() { start + 1 } }\n}\n",
        );
        assert!(
            code.contains("-> impl Clone + Fn(i64) -> std::rc::Rc<dyn Fn() -> i64>"),
            "{code}"
        );
        assert!(
            code.contains("move |start: i64| -> std::rc::Rc<dyn Fn() -> i64> { std::rc::Rc::new({"),
            "{code}"
        );
    }

    #[test]
    fn a_recursive_call_passes_its_function_parameter_as_it_is() {
        // Wrapping `check` in a closure would make each recursive call
        // instantiate `each_ok` with a new closure type, without end. Only
        // `cargo build` sees that (monomorphization), not `cargo check`.
        let code = compile(
            "pub fn each_ok(items: List(a), check: fn(a) -> Bool) -> Bool {\n  case items {\n    [] -> True\n    [x, ..rest] -> check(x) && each_ok(rest, check)\n  }\n}\n",
        );
        assert!(!code.contains("let __f = check"), "{code}");
    }

    #[test]
    fn a_self_tail_call_becomes_a_loop() {
        let code = compile(
            "pub fn count(n: Int, acc: Int) -> Int {\n  case n {\n    0 -> acc\n    _ -> count(n - 1, acc + 1)\n  }\n}\n",
        );
        assert!(code.contains("let mut __args = (n, acc,);"), "{code}");
        assert!(code.contains("__args = (__next0, __next1,);"), "{code}");
        assert!(code.contains("continue;"), "{code}");
    }

    #[test]
    fn a_call_that_is_not_in_tail_position_stays_a_call() {
        let code = compile(
            "pub fn depth(n: Int) -> Int {\n  case n {\n    0 -> 0\n    _ -> 1 + depth(n - 1)\n  }\n}\n",
        );
        assert!(!code.contains("loop {"), "{code}");
        assert!(code.contains("depth(n - 1i64)"), "{code}");
    }

    #[test]
    fn a_variable_used_only_by_a_guard_on_a_list_alternative_is_allowed() {
        let code = compile(
            "pub fn same(pair: #(List(Int), List(Int))) -> Bool {\n  case pair {\n    #([], []) -> True\n    #([a, ..], [b, ..]) if a == b -> True\n    _ -> False\n  }\n}\n",
        );
        assert!(code.contains("{ #[allow(unused_variables)] [a, ..] => {"), "{code}");
    }

    #[test]
    fn string_prefix_patterns_strip_the_prefix() {
        let code = compile(
            "pub fn f(s: String) -> String {\n  case s {\n    \"~\" as p <> rest -> p <> rest\n    _ -> s\n  }\n}\n",
        );
        assert!(code.contains(".as_str().strip_prefix(\"~\")"), "{code}");
        assert!(code.contains("let rest = __str_rest.to_string();"), "{code}");
        assert!(code.contains("let p = String::from(\"~\");"), "{code}");
    }

    #[test]
    fn field_reads_are_cloned_when_moved() {
        let code = compile(
            "pub type A {\n  A(t: String)\n}\n\nfn g(t: String, a: A) -> String {\n  t\n}\n\npub fn f(a: A) -> String {\n  g(a.t, a)\n}\n",
        );
        assert!(code.contains("g(a.t.clone(), a.clone())"), "{code}");
    }

    #[test]
    fn case_subjects_stay_usable_in_arms() {
        let code = compile(
            "pub fn f(a: String, b: String) -> Bool {\n  case a, b {\n    _, _ -> a != b\n  }\n}\n",
        );
        assert!(code.contains("match (a.clone(), b.clone())"), "{code}");
    }

    #[test]
    fn block_operands_are_parenthesised() {
        let code = compile("pub fn f(y: Int) -> Bool {\n  { y % 4 == 0 && y % 100 != 0 } || y % 400 == 0\n}\n");
        assert!(code.contains("({"), "{code}");
    }

    #[test]
    fn constants_have_their_type_written_out() {
        let code = compile("pub const limit = 200\n");
        assert!(code.contains("pub const CONST_LIMIT: i64 = 200i64;"), "{code}");
    }

    #[test]
    fn empty_lists_name_their_element_type() {
        let code = compile(
            "pub fn f(xs: List(String)) -> Bool {\n  case xs {\n    [_, ..rest] if rest != [] -> True\n    _ -> xs != []\n  }\n}\n",
        );
        assert!(code.contains("<Vec<String>>::new()"), "{code}");
        assert!(!code.contains("vec![]"), "{code}");
    }

    #[test]
    fn let_bindings_of_fields_leave_the_record_whole() {
        let code = compile(
            "pub type A {\n  A(t: String)\n}\n\npub fn f(a: A) -> A {\n  let t = a.t\n  let assert \"x\" = a.t\n  a\n}\n",
        );
        assert!(code.contains("let t = a.t.clone();"), "{code}");
        assert!(code.contains("match a.t.clone()"), "{code}");
    }

    #[test]
    fn closures_may_return_a_capture_many_times() {
        let code = compile(
            "fn twice(f: fn(Int) -> String) -> String {\n  f(1) <> f(2)\n}\n\npub fn f(s: String) -> String {\n  twice(fn(_) { s })\n}\n",
        );
        assert!(code.contains("s.clone()\n"), "{code}");
    }

    #[test]
    fn string_constants_are_strings_where_used() {
        let code = compile(
            "const sep = \", \"\n\npub fn f(a: String) -> String {\n  a <> sep\n}\n",
        );
        assert!(code.contains("CONST_SEP.to_string()"), "{code}");
    }

    #[test]
    fn closures_may_capture_function_parameters() {
        let code = compile(
            "fn twice(f: fn(Int) -> Int) -> fn(Int) -> Int {\n  fn(x) { f(f(x)) }\n}\n\npub fn main() -> Int {\n  twice(fn(x) { x + 1 })(1)\n}\n",
        );
        assert!(code.contains("f: impl Clone + Fn(i64) -> i64"), "{code}");
    }

    #[test]
    fn renders_record_update() {
        let code = compile(
            "pub type User {\n  User(name: String, age: Int)\n}\n\npub fn birthday(user: User) -> User {\n  User(..user, age: user.age + 1)\n}\n",
        );
        assert!(
            code.contains("User { name: user.name.clone(), age: user.age + 1i64 }"),
            "{code}"
        );
    }

    #[test]
    fn record_update_of_a_field_leaves_the_owner_whole() {
        let code = compile(
            "pub type Inner {\n  Inner(name: String, age: Int)\n}\n\npub type Outer {\n  Outer(inner: Inner, tag: String)\n}\n\npub fn older(o: Outer) -> #(Inner, Outer) {\n  let i = Inner(..o.inner, age: 1)\n  #(i, o)\n}\n",
        );
        assert!(code.contains("= &o.inner;"), "{code}");
    }

    #[test]
    fn alternative_patterns_each_get_a_branch() {
        let code = compile(
            "pub fn word(words: List(String)) -> Int {\n  case words {\n    [] | [\"help\"] -> 0\n    [\"a\", _] | [_, \"a\"] -> 1\n    _ -> 2\n  }\n}\n",
        );
        assert!(code.contains("== \"help\""), "{code}");
        assert_eq!(code.matches("=> 1i64").count(), 2, "{code}");
    }

    #[test]
    fn keyword_names_from_list_patterns_stay_raw() {
        let code = compile(
            "pub fn second(words: List(String)) -> String {\n  case words {\n    [_, ref] if ref != \"\" -> ref\n    _ -> \"\"\n  }\n}\n",
        );
        assert!(code.contains("r#ref.clone()"), "{code}");
        assert!(!code.contains(" ref.clone()"), "{code}");
    }

    #[test]
    fn recursive_fields_are_boxed() {
        let code = compile(
            "pub type Tree {\n  Leaf\n  Node(left: Tree, value: Int, right: List(Tree))\n}\n\npub type Chain {\n  Chain(head: Int, next: Result(Chain, Nil))\n}\n\npub fn grow(t: Tree) -> Tree {\n  Node(t, 1, [])\n}\n\npub fn left(t: Tree) -> Int {\n  case t {\n    Node(Node(_, v, _), _, _) -> v\n    Node(l, _, _) if l == Leaf -> 0\n    _ -> 1\n  }\n}\n\npub fn next(c: Chain) -> Result(Chain, Nil) {\n  c.next\n}\n",
        );
        // A field that leads back to its type is boxed; a list is not.
        assert!(code.contains("Node { left: std::boxed::Box<Tree>, value: i64, right: Vec<Tree> }"), "{code}");
        assert!(code.contains("next: std::boxed::Box<Result<Chain, ()>>"), "{code}");
        assert!(code.contains("left: std::boxed::Box::new(t"), "{code}");
        // A nested pattern below a box is lifted; a variable is unboxed.
        assert!(code.contains("matches!(__unbox(&__bx0), Tree::Node"), "{code}");
        assert!(code.contains("match *__bx0 {"), "{code}");
        assert!(code.contains("__unbox(&l).clone() == Tree::Leaf"), "{code}");
        assert!(code.contains("let l = *l;"), "{code}");
        assert!(code.contains("(*c.next)"), "{code}");
        assert!(code.contains("fn __unbox<T>(boxed: &std::boxed::Box<T>) -> &T"), "{code}");
    }

    #[test]
    fn a_case_of_function_type_joins_its_arms() {
        let code = compile(
            "pub fn adder(n: Int) -> fn(Int) -> Int {\n  case n > 0 {\n    True -> fn(x) { x + n }\n    False -> fn(x) { x }\n  }\n}\n\npub fn keep(flag: Bool, v: a) -> fn(a) -> a {\n  case flag {\n    True -> fn(_) { v }\n    False -> fn(x) { x }\n  }\n}\n\npub fn same(n: Int) -> Int {\n  case n {\n    0 -> 1\n    _ -> n\n  }\n}\n",
        );
        // Each arm is put in an `Rc<dyn Fn>`, and one closure calls it.
        assert!(code.contains("let __arm: std::rc::Rc<dyn Fn(i64) -> i64> = if n > 0i64"), "{code}");
        assert!(code.contains("std::rc::Rc::new({"), "{code}");
        assert!(code.contains("move |__a0: i64| (*__arm)(__a0)"), "{code}");
        // Type parameters of such a function are `'static`; others are not.
        assert!(code.contains("fn keep<T: Clone + std::fmt::Debug + PartialEq + 'static>"), "{code}");
        assert!(!code.contains("fn same<"), "{code}");
        assert_eq!(code.matches("__arm").count(), 4, "{code}");
    }

    #[test]
    fn type_parameters_keep_their_order() {
        // A `HashMap` gave the letters in a random order; ten runs make a
        // lucky pass of the old code all but impossible.
        for _ in 0..10 {
            let code = compile(
                "pub type Three(a, b, c) {\n  Three(first: a, second: b, third: c)\n}\n\npub type Either(l, r) {\n  Left(l)\n  Right(r)\n}\n",
            );
            assert!(code.contains("pub struct Three<T, U, V> {"), "{code}");
            assert!(code.contains("pub enum Either<T, U> {"), "{code}");
        }
    }

    #[test]
    fn echo_prints_gleam_text() {
        let code = compile(
            "pub type Tree(a) {\n  Leaf\n  Node(left: Tree(a), value: a)\n}\n\npub fn show(t: Tree(String), xs: List(#(Int, Bool))) -> Tree(String) {\n  echo xs\n  echo t as \"tree\"\n}\n",
        );
        // The place as Gleam names it, and the value through Gleam's rules.
        assert!(code.contains("crate::gleam_inspect::echo(\"src/main.gleam\", 7, None, &crate::gleam_inspect::list((&__echo).iter()"), "{code}");
        assert!(code.contains("crate::gleam_inspect::tuple(vec![(&(__x0).0).to_string(), crate::gleam_inspect::bool(*(&(__x0).1))])"), "{code}");
        assert!(code.contains("crate::gleam_inspect::echo(\"src/main.gleam\", 8, Some(&\"tree\".to_string()), &__inspect_Tree(&__echo, &|__x0| crate::gleam_inspect::string(__x0)));"), "{code}");
        // Each custom type gets its own inspect function; a field that leads
        // back to the type is boxed and read through the box.
        assert!(code.contains("pub fn __inspect_Tree<T>(__v: &Tree<T>, __i_T: &dyn Fn(&T) -> String) -> String {"), "{code}");
        assert!(code.contains("Tree::Leaf => crate::gleam_inspect::record(\"Leaf\", vec![]),"), "{code}");
        assert!(code.contains("Tree::Node { left: __f0, value: __f1 } => crate::gleam_inspect::record(\"Node\", vec![__inspect_Tree(&**__f0, &|__x0| __i_T(__x0)), __i_T(__f1)]),"), "{code}");
    }

    #[test]
    fn generated_code_avoids_style_warnings() {
        let code = compile(
            "pub const limit = 3\n\npub type Who {\n  Agent(name: String)\n}\n\npub fn name(w: Who) -> String {\n  let Agent(name: name) = w\n  name\n}\n",
        );
        assert!(code.contains("#[allow(dead_code)]\npub const CONST_LIMIT"), "{code}");
        assert!(!code.contains("name: name"), "{code}");
    }

    #[test]
    fn fields_of_enums_are_read_by_matching() {
        let code = compile(
            "pub type Pet {\n  Dog(name: String, bark: Bool)\n  Cat(name: String, lives: Int)\n}\n\npub fn name(p: Pet) -> String {\n  p.name\n}\n\npub fn lives(p: Pet) -> Int {\n  case p {\n    Cat(..) as c -> c.lives\n    _ -> 0\n  }\n}\n",
        );
        assert!(code.contains("Pet::Cat { name, .. } => name.clone(), Pet::Dog { name, .. } => name.clone()"), "{code}");
        assert!(code.contains("Pet::Cat { lives, .. } => lives.clone(), _ => unreachable!"), "{code}");
    }

    #[test]
    fn constants_holding_heap_values_are_functions() {
        let code = compile(
            "pub type Point {\n  Point(x: Int, label: String)\n}\n\npub type Mode {\n  Draft\n  Final(version: Int)\n}\n\npub const home = Point(1, \"home\")\n\npub const modes = [Draft, Final(2)]\n\npub const limit = 3\n\npub fn label() -> String {\n  home.label\n}\n\npub fn is_home(p: Point) -> Bool {\n  case p {\n    q if q == home -> True\n    _ -> False\n  }\n}\n",
        );
        assert!(code.contains("pub fn home() -> Point {"), "{code}");
        assert!(code.contains("Point { x: 1i64, label: \"home\".to_string() }"), "{code}");
        assert!(code.contains("vec![Mode::Draft, Mode::Final { version: 2i64 }]"), "{code}");
        assert!(code.contains("pub const CONST_LIMIT: i64 = 3i64;"), "{code}");
        assert!(code.contains("home().label"), "{code}");
        assert!(!code.contains("home().clone()"), "{code}");
    }

    #[test]
    fn echo_in_a_pipeline_passes_the_value_on() {
        let code = compile("pub fn f(x: Int) -> Int {\n  x\n  |> echo\n  |> fn(n) { n + 1 }\n}\n");
        assert!(code.contains("let __echo = _pipe;"), "{code}");
        assert!(!code.contains("eprintln!(\"\");"), "{code}");
    }

    #[test]
    fn mixed_labelled_record_arguments_keep_every_field() {
        let code = compile(
            "pub type Point {\n  Point(x: Int, y: Int, label: String)\n}\n\npub fn make() -> Point {\n  Point(7, label: \"a\", y: 8)\n}\n",
        );
        assert!(code.contains("Point { x: 7i64, y: 8i64, label: \"a\".to_string() }"), "{code}");
    }

    #[test]
    fn record_literal_case_subject_is_parenthesised() {
        let code = compile(
            "pub type Point {\n  Point(x: Int, label: String)\n}\n\npub fn f() -> Int {\n  case Point(1, \"a\") {\n    Point(x, _) -> x\n  }\n}\n",
        );
        assert!(code.contains("match (Point { x: 1i64, label: \"a\".to_string() }) {"), "{code}");
    }

    #[test]
    fn constructors_as_arguments_are_not_cloned() {
        let code = compile(
            "pub type Tone {\n  Dark\n  Light\n}\n\nfn keep(t: Tone) -> Tone {\n  t\n}\n\npub fn f() -> Tone {\n  keep(Dark)\n}\n",
        );
        assert!(code.contains("keep(Tone::Dark)"), "{code}");
    }

    #[test]
    fn internal_definitions_stay_public() {
        let code = compile(
            "@internal\npub type Unit {\n  Metre\n}\n\n@internal\npub const unit = Metre\n\n@internal\npub const step = 2\n\n@internal\npub fn half(x: Int) -> Int {\n  x / 2\n}\n\nfn hidden() -> Int {\n  1\n}\n",
        );
        assert!(code.contains("pub enum Unit"), "{code}");
        assert!(code.contains("pub fn unit()"), "{code}");
        assert!(code.contains("pub const CONST_STEP"), "{code}");
        assert!(code.contains("pub fn half("), "{code}");
        assert!(code.contains("\nfn hidden("), "{code}");
    }

    #[test]
    fn labelled_constructor_as_value_is_a_closure() {
        let code = compile(
            "pub type Local {\n  Local(name: String, size: Int)\n}\n\npub type Wrap {\n  Wrap(Int)\n}\n\npub fn f() -> #(fn(String, Int) -> Local, fn(Int) -> Wrap) {\n  #(Local, Wrap)\n}\n",
        );
        assert!(code.contains("|__c0, __c1| Local { name: __c0, size: __c1 }"), "{code}");
        // Rust can call a tuple struct, so it stays a path.
        assert!(code.contains(", Wrap)"), "{code}");
    }

    #[test]
    fn field_read_as_branch_value_is_cloned() {
        let code = compile(
            "pub type L {\n  L(from: String, to: String)\n}\n\npub fn f(l: L, me: String) -> String {\n  let other = case l.from == me {\n    True -> l.to\n    False -> l.from\n  }\n  other <> l.from\n}\n",
        );
        assert!(code.contains("l.to.clone()"), "{code}");
        assert!(code.contains("l.from.clone()\n"), "{code}");
    }

    #[test]
    fn division_by_zero_follows_gleam() {
        let code = compile(
            "pub fn f(a: Int, b: Int, x: Float, y: Float) -> #(Int, Int, Float, Int) {\n  #(a / b, a % b, x /. y, a / 2)\n}\n",
        );
        assert!(code.contains("if __d == 0 { 0 } else { __n.wrapping_div(__d) }"), "{code}");
        assert!(code.contains("if __d == 0 { 0 } else { __n.wrapping_rem(__d) }"), "{code}");
        assert!(code.contains("if __d == 0.0 { 0.0 } else { { let __f: f64 = __n / __d;"), "{code}");
        // A literal divisor that is not 0 or -1 needs no check.
        assert!(code.contains("a / 2i64"), "{code}");
    }

    #[test]
    fn generic_type_renders_type_parameter() {
        let code = compile(
            "pub type Boxed(a) {\n  Boxed(value: a)\n}\n\npub fn unbox(b: Boxed(Int)) -> Int {\n  b.value\n}\n",
        );
        assert!(code.contains("pub struct Boxed<T>"), "{code}");
        assert!(code.contains("Boxed<i64>"), "{code}");
    }

    #[test]
    fn higher_order_parameter_is_impl_fn() {
        let code = compile("pub fn twice(x: Int, f: fn(Int) -> Int) -> Int {\n  f(f(x))\n}\n");
        assert!(code.contains("f: impl Clone + Fn(i64) -> i64"), "{code}");
    }

    #[test]
    fn module_constant_string_is_static_str() {
        let code = compile("pub const greeting: String = \"hi\"\n");
        assert!(
            code.contains("pub const CONST_GREETING: &'static str = \"hi\";"),
            "{code}"
        );
    }

    #[test]
    fn asserts_refutable_pattern_with_panic() {
        let code = compile(
            "pub fn get(pair: #(Int, Int)) -> Int {\n  let assert #(1, b) = pair\n  b\n}\n",
        );
        // The subject is cloned, so `pair` can still be used afterwards.
        assert!(code.contains("match pair.clone() {"), "{code}");
        assert!(code.contains("(1i64, b) => {"), "{code}");
        // A failed match crashes as Gleam does, naming the Gleam place and
        // showing the unmatched value.
        assert!(
            code.contains("#[allow(unused_variables)] ref __unmatched => crate::gleam_inspect::crash(\"let assert\", \"src/main.gleam\", \"main\", \"get\", 2, None, Some(crate::gleam_inspect::tuple(vec!["),
            "{code}"
        );
        assert!(code.contains("        b"), "{code}");
    }

    #[test]
    fn irrefutable_assert_is_plain_let() {
        let code = compile(
            "pub fn get(pair: #(Int, Int)) -> Int {\n  let assert #(a, b) = pair\n  b\n}\n",
        );
        assert!(code.contains("let (a, b) = pair.clone();"), "{code}");
        assert!(!code.contains("panic!"), "{code}");
    }

    #[test]
    fn a_destructured_variable_stays_usable() {
        // `let #(n, _) = state` used to move `state`, so returning it later
        // failed with E0382 (borrow of partially moved value).
        let code = compile(
            "pub fn keep(state: #(Int, String)) -> #(Int, String) {\n  let #(n, _) = state\n  case n > 0 {\n    True -> state\n    False -> #(0, \"\")\n  }\n}\n",
        );
        assert!(code.contains("let (n, _) = state.clone();"), "{code}");
    }

    #[test]
    fn a_pipeline_leaves_its_first_variable_usable() {
        // `xs |> list.length` used to move `xs`, so a second use failed with
        // E0382 (use of moved value).
        let code = compile(
            "fn size(xs: List(Int)) -> Int {\n  case xs {\n    [] -> 0\n    _ -> 1\n  }\n}\npub fn twice(xs: List(Int)) -> Int {\n  let a = xs |> size\n  let b = xs |> size\n  a + b\n}\n",
        );
        assert!(code.contains("let _pipe = xs.clone();"), "{code}");
    }

    #[test]
    fn generic_function_declares_type_parameters() {
        let code = compile("pub fn identity(x) {\n  x\n}\n");
        assert_eq!(
            code,
            "pub fn identity<T: Clone + std::fmt::Debug + PartialEq>(x: T) -> T {\n    x\n}\n\n"
        );
    }

    #[test]
    fn outer_variables_returned_by_a_branch_are_cloned() {
        let code = compile(
            "pub fn f(s: String, short: Bool) -> String {\n  let c = case short {\n    True -> \"x\"\n    False -> s\n  }\n  c <> s\n}\n\npub fn g(r: Result(String, Nil), s: String) -> String {\n  let c = case r {\n    Ok(v) -> v\n    Error(_) -> s\n  }\n  c <> s\n}\n",
        );
        assert!(code.contains("} else {\n        s.clone()"), "{code}");
        assert!(code.contains("Err(_) => s.clone(),"), "{code}");
        // A variable bound by the branch's own pattern is still moved.
        assert!(code.contains("Ok(v) => v,"), "{code}");
    }

    #[test]
    fn nested_block_results_leave_their_sources_whole() {
        let code = compile(
            "pub fn f(x: #(String, Int)) -> String {\n  let a = { x.0 }\n  a <> x.0\n}\n\npub fn g(s: String) -> String {\n  let t = {\n    let n = 1\n    s\n  }\n  t <> s\n}\n",
        );
        assert!(code.contains("x.0.clone()\n    };"), "{code}");
        assert!(code.contains("s.clone()\n    };"), "{code}");
    }

    #[test]
    fn type_parameters_can_be_compared() {
        let code = compile("pub fn same(a, b) -> Bool {\n  a == b\n}\n");
        assert!(
            code.contains("pub fn same<T: Clone + std::fmt::Debug + PartialEq>(a: T, b: T) -> bool"),
            "{code}"
        );
    }

    #[test]
    fn list_cons_appends_tail() {
        let code = compile("pub fn cons(x: Int, xs: List(Int)) -> List(Int) {\n  [x, ..xs]\n}\n");
        assert!(code.contains("let mut __cons = vec![x];"), "{code}");
        assert!(code.contains("__cons.extend(xs.clone());"), "{code}");
    }

    #[test]
    fn variables_in_lists_and_tuples_are_cloned() {
        let code =
            compile("pub fn twice(s: String) -> #(List(String), String) {\n  #([s, s], s)\n}\n");
        assert!(code.contains("vec![s.clone(), s.clone()]"), "{code}");
    }

    #[test]
    fn bit_array_literals_are_bytes() {
        let code = compile("pub fn b(n: String) -> BitArray {\n  <<1, n:utf8>>\n}\n");
        assert!(code.contains("__bits.push((1i64) as u8);"), "{code}");
        assert!(
            code.contains("__bits.extend_from_slice((n).as_bytes());"),
            "{code}"
        );
    }

    #[test]
    fn lists_inside_other_patterns_are_lifted() {
        let code = compile(
            "pub fn first(r: Result(List(List(Int)), Nil)) -> Int {\n  case r {\n    Ok([[x], ..]) if x > 0 -> x\n    _ -> 0\n  }\n}\n",
        );
        assert!(code.contains("Ok(__l0) if { #[allow(unused_variables)] let __matched = matches!(__l0.as_slice(), [__l1, ..] if matches!(__l1.as_slice(), [x] if *(x) > 0i64)); __matched } =>"), "{code}");
        assert!(
            code.contains(
                "match __l0.as_slice() { #[allow(unused_variables)] [__l1, ..] => { match __l1.as_slice() { #[allow(unused_variables)] [x] => {"
            ),
            "{code}"
        );
        assert!(
            code.contains("_ => unreachable!(\"the case is exhaustive\"),"),
            "{code}"
        );
    }

    #[test]
    fn unconstrained_result_side_is_unit() {
        let code = compile(
            "pub fn run(f: fn() -> Result(a, Int)) -> Bool {\n  case f() {\n    Ok(_) -> True\n    Error(_) -> False\n  }\n}\n\npub fn never_ok() -> Bool {\n  run(fn() { Error(1) })\n}\n",
        );
        assert!(code.contains("Err::<(), i64>(1i64)"), "{code}");
    }

    #[test]
    fn bit_array_patterns_are_byte_slices() {
        let code = compile(
            "pub fn f(b: BitArray) -> Int {\n  case b {\n    <<1, x, rest:bytes>> if x > 2 -> x\n    _ -> 0\n  }\n}\n",
        );
        assert!(
            code.contains("matches!(__b0.as_slice(), [1u8, __byte_x, __bytes_rest @ ..] if { let x = *__byte_x as i64; let rest = __bytes_rest.to_vec(); x > 2i64 })"),
            "{code}"
        );
        assert!(code.contains("let x = *__byte_x as i64;"), "{code}");
    }

    #[test]
    fn sized_int_segments_are_whole_bytes() {
        let code = compile(
            "pub fn f(b: BitArray) -> Int {\n  case b {\n    <<300:16, n:16-little, s:signed, _:24, rest:bytes>> -> n + s\n    _ -> 0\n  }\n}\n\npub fn g(n: Int) -> BitArray {\n  <<n:32, n:16-little>>\n}\n",
        );
        assert!(
            code.contains("[1u8, 44u8, __int_n_0, __int_n_1, __int_s_0, _, _, _, __bytes_rest @ ..]"),
            "{code}"
        );
        assert!(
            code.contains("let n = (((((0u64) << 8) | (*__int_n_1 as u64)) << 8) | (*__int_n_0 as u64)) as i64;"),
            "{code}"
        );
        assert!(
            code.contains("let s = (((((0u64) << 8) | (*__int_s_0 as u64)) << 56) as i64) >> 56;"),
            "{code}"
        );
        assert!(code.contains("__bits.extend_from_slice(&(((n) as i64).to_be_bytes())[4..]);"), "{code}");
        assert!(code.contains("__bits.extend_from_slice(&(((n) as i64).to_le_bytes())[..2]);"), "{code}");
    }

    #[test]
    fn utf16_and_utf32_segments_encode_strings() {
        let code = compile(
            "pub fn f(s: String) -> BitArray {\n  <<s:utf16, s:utf32-little>>\n}\n\npub fn g(b: BitArray) -> Int {\n  case b {\n    <<\"a\":utf16-little, _:bytes>> -> 1\n    <<\"a\":utf32>> -> 2\n    _ -> 0\n  }\n}\n",
        );
        assert!(code.contains("for __u in (s).encode_utf16() { __bits.extend_from_slice(&__u.to_be_bytes()); }"), "{code}");
        assert!(code.contains("for __c in (s).chars() { __bits.extend_from_slice(&(__c as u32).to_le_bytes()); }"), "{code}");
        assert!(code.contains("[97u8, 0u8, ..]"), "{code}");
        assert!(code.contains("[0u8, 0u8, 0u8, 97u8]"), "{code}");
    }

    #[test]
    fn float_segments_are_written_and_read() {
        let code = compile(
            "pub fn f(x: Float) -> BitArray {\n  <<x:float, x:float-little-size(32)>>\n}\n\npub fn g(b: BitArray) -> Float {\n  case b {\n    <<1, y:float-size(32), _:bytes>> -> y\n    _ -> 0.0\n  }\n}\n",
        );
        assert!(code.contains("let __f = (x) as f64;"), "{code}");
        assert!(code.contains("__f.to_be_bytes()"), "{code}");
        assert!(code.contains("let __f = (x) as f32;"), "{code}");
        assert!(code.contains("__f.to_le_bytes()"), "{code}");
        assert!(code.contains("__float_split(__flr1, 4, false)"), "{code}");
        assert!(code.contains("Some((__fl_y, [..]))"), "{code}");
        assert!(code.contains("fn __float_split(bytes: &[u8], size: usize, little: bool) -> Option<(f64, &[u8])> {"), "{code}");
    }

    #[test]
    fn bytes_segments_sized_at_run_time_split_the_rest() {
        let code = compile(
            "pub fn first(b: BitArray) -> BitArray {\n  case b {\n    <<len, text:bytes-size(len), _:bytes>> -> text\n    <<n, _:bytes-size(n * 2 - 1), rest:bytes>> -> rest\n    _ -> <<>>\n  }\n}\n",
        );
        assert!(code.contains("fn __bytes_split(bytes: &[u8], n: i64) -> Option<(&[u8], &[u8])> {"), "{code}");
        assert!(
            code.contains("let len = *__byte_len as i64; matches!(__bytes_split(__vsr1, *std::borrow::Borrow::<i64>::borrow(&len)), Some((__vsb_text, [..])))"),
            "{code}"
        );
        assert!(code.contains("__bytes_split(__vsr1, (*std::borrow::Borrow::<i64>::borrow(&n) * 2i64) - 1i64)"), "{code}");
    }

    /// G0.18: 16-bit float segments and the `native` option were refused.
    #[test]
    fn sixteen_bit_floats_and_native_segments() {
        let code = compile(
            "pub fn f(x: Float) -> BitArray {\n  <<x:float-size(16), 1:size(16)-native>>\n}\n\npub fn g(b: BitArray) -> Float {\n  case b {\n    <<y:float-size(16)-little, _:bytes>> -> y\n    _ -> 0.0\n  }\n}\n",
        );
        assert!(code.contains("crate::gleam_inspect::f16_bits((x) as f64)"), "{code}");
        assert!(code.contains("__float_split(__flr"), "{code}");
        assert!(code.contains(", 2, true)"), "{code}");
        assert!(code.contains("2 => crate::gleam_inspect::f16_value("), "{code}");
        let native = if cfg!(target_endian = "little") { "to_le_bytes())[..2]" } else { "to_be_bytes())[6..]" };
        assert!(code.contains(native), "{code}");
    }

    /// G0.18: a float literal in a bit array pattern was refused. It
    /// matches through a guard; at 32 bits the literal is first rounded to
    /// 32 bits, as Erlang builds the literal's bytes at the segment's size.
    #[test]
    fn float_literals_in_bit_array_patterns() {
        let code = compile(
            "pub fn f(b: BitArray) -> Int {\n  case b {\n    <<1.5:float, _:bytes>> -> 1\n    <<0.1:float-size(32)-little>> -> 2\n    _ -> 0\n  }\n}\n",
        );
        assert!(code.contains("== (1.5)"), "{code}");
        assert!(code.contains("== ((0.1) as f32 as f64)"), "{code}");
    }

    /// G0.18: `utf16_codepoint` and `utf32_codepoint` in a pattern were
    /// refused; they read one code point, as `utf8_codepoint` does.
    #[test]
    fn utf16_and_utf32_codepoint_segments_in_patterns() {
        let code = compile(
            "pub fn f(b: BitArray) -> Int {\n  case b {\n    <<c:utf16_codepoint, rest:bytes>> -> 1\n    <<0, c:utf32_codepoint-little, _:bytes>> -> 2\n    _ -> 0\n  }\n}\n",
        );
        assert!(code.contains("__utf_wide_split(__wcr1, false, false)"), "{code}");
        assert!(code.contains("__utf_wide_split(__wcr"), "{code}");
        assert!(code.contains(", true, true)"), "{code}");
        assert!(code.contains("fn __utf_wide_split(bytes: &[u8], wide: bool, little: bool) -> Option<(u32, &[u8])> {"), "{code}");
    }

    #[test]
    fn utf8_codepoint_and_sized_bytes_segments_in_patterns() {
        let code = compile(
            "pub fn f(b: BitArray) -> Int {\n  case b {\n    <<1, c:utf8_codepoint, rest:bytes>> -> 1\n    <<t:bytes-size(2), _:bytes>> -> 2\n    _ -> 0\n  }\n}\n\npub fn g(c: UtfCodepoint) -> BitArray {\n  <<c:utf8_codepoint>>\n}\n",
        );
        // The slice pattern ends where the character starts; the rest is a
        // chained match on `__utf8_split`.
        assert!(code.contains("[1u8, __cpr"), "{code}");
        assert!(code.contains("Some((__cp_c, [__bytes_rest @ ..]))"), "{code}");
        assert!(code.contains("fn __utf8_split(bytes: &[u8]) -> Option<(u32, &[u8])>"), "{code}");
        assert!(code.contains("[__sb_t_0, __sb_t_1, ..]"), "{code}");
        assert!(code.contains("let t: std::vec::Vec<u8> = vec![*__sb_t_0, *__sb_t_1];"), "{code}");
        assert!(code.contains("encode_utf8"), "{code}");
    }

    #[test]
    fn escapes_in_utf8_pattern_segments_are_decoded() {
        let code = compile(
            "pub fn f(b: BitArray) -> Int {\n  case b {\n    <<\"\\n\":utf8, _:bytes>> -> 1\n    <<\"\\u{E9}\\\"\":utf8>> -> 2\n    _ -> 0\n  }\n}\n",
        );
        assert!(code.contains("[10u8, ..]"), "{code}");
        assert!(code.contains("[195u8, 169u8, 34u8]"), "{code}");
    }

    #[test]
    fn a_piped_self_tail_call_becomes_a_loop() {
        let code = compile(
            "pub fn count(n: Int, acc: Int) -> Int {\n  case n {\n    0 -> acc\n    _ -> acc + 1 |> count(n - 1, _)\n  }\n}\n",
        );
        assert!(code.contains("loop {"), "{code}");
        assert!(code.contains("continue;"), "{code}");
        assert!(!code.contains("count(n - 1i64"), "{code}");
    }

    #[test]
    fn a_self_call_piped_into_its_first_argument_becomes_a_loop() {
        let code = compile(
            "pub fn go(acc: Int, n: Int) -> Int {\n  case n {\n    0 -> acc\n    _ -> acc + n |> go(n - 1)\n  }\n}\n",
        );
        assert!(code.contains("loop {"), "{code}");
        assert!(code.contains("continue;"), "{code}");
        assert!(!code.contains("go(_pipe"), "{code}");
    }

    #[test]
    fn a_call_whose_result_type_is_free_is_named() {
        let code = compile(
            "fn fresh() -> Result(a, b) {\n  todo\n}\n\nfn known(r: Result(a, b)) -> Bool {\n  case r {\n    Ok(_) -> True\n    Error(_) -> False\n  }\n}\n\npub fn f() -> Bool {\n  known(fresh())\n}\n",
        );
        assert!(code.contains("std::convert::identity::<Result<(), ()>>(fresh())"), "{code}");
    }

    #[test]
    fn a_constant_matched_by_a_pattern_is_still_the_constant() {
        let code = compile(
            "pub type Scene {\n  Scene(title: String, words: Int)\n}\n\nconst opening = Scene(title: \"Dawn\", words: 120)\n\npub fn f() -> Int {\n  let Scene(title: _, ..) = opening\n  opening.words\n}\n\npub fn g() -> String {\n  case opening {\n    Scene(words:, ..) if words > 0 -> opening.title\n    _ -> \"\"\n  }\n}\n",
        );
        assert!(code.contains("opening().words"), "{code}");
        assert!(code.contains("opening().title"), "{code}");
        assert!(!code.contains("opening.words") && !code.contains("opening.title"), "{code}");
    }

    #[test]
    fn a_user_type_named_box_does_not_hide_rusts_box() {
        let code = compile(
            "pub type Box(a) {\n  Box(value: a)\n}\n\npub type Tree {\n  Leaf\n  Node(left: Tree, value: Box(Int), right: Tree)\n}\n\npub fn grow(t: Tree) -> Tree {\n  Node(t, Box(1), Leaf)\n}\n",
        );
        assert!(code.contains("pub struct Box<T>"), "{code}");
        assert!(code.contains("left: std::boxed::Box<Tree>, value: Box<i64>"), "{code}");
        assert!(code.contains("left: std::boxed::Box::new(t"), "{code}");
    }

    #[test]
    fn a_user_type_named_vec_does_not_hide_rusts_vec() {
        let code = compile(
            "pub type Vec {\n  Vec(x: Float, y: Float)\n}\n\npub fn first_x(ps: List(Vec)) -> Float {\n  case ps {\n    [Vec(x, _), ..] -> x\n    [] -> 0.0\n  }\n}\n",
        );
        assert!(code.contains("pub struct Vec {"), "{code}");
        assert!(code.contains("pub fn first_x(ps: std::vec::Vec<Vec>) -> f64"), "{code}");
    }

    #[test]
    fn a_function_in_a_field_is_called_through_parentheses() {
        let code = compile(
            "pub type Rule {\n  Rule(name: String, check: fn(String) -> Bool)\n}\n\npub fn passes(rule: Rule, text: String) -> Bool {\n  rule.check(text)\n}\n\npub fn first(pair: #(fn(Int) -> Int, Int)) -> Int {\n  pair.0(pair.1)\n}\n",
        );
        assert!(code.contains("(rule.check)(text"), "{code}");
        assert!(code.contains("(pair.0)(pair.1"), "{code}");
    }

    #[test]
    fn a_type_with_a_function_field_allows_comparing_it() {
        let code = compile(
            "pub type Rule {\n  Rule(name: String, check: fn(String) -> Bool)\n}\n\npub type Plain {\n  Plain(name: String)\n}\n",
        );
        let allow = "#[allow(unpredictable_function_pointer_comparisons)]";
        assert_eq!(code.matches(allow).count(), 1, "{code}");
        let at = code.find(allow).unwrap();
        assert!(code[at..].trim_start_matches(allow).trim_start().starts_with("pub struct Rule"), "{code}");
    }

    #[test]
    fn an_echoed_variable_can_be_used_again() {
        let code = compile(
            "pub fn twice(names: List(String), pair: #(List(Int), Int)) -> Int {\n  echo names\n  echo pair.0\n  case names {\n    [] -> pair.1\n    _ -> pair.1 + 1\n  }\n}\n",
        );
        assert!(code.contains("let __echo = names.clone();"), "{code}");
        assert!(code.contains("let __echo = pair.0.clone();"), "{code}");
    }

    #[test]
    fn phantom_type_parameters_are_dropped() {
        let code = compile(
            "pub type Draft\n\npub type Text(stage) {\n  Text(body: String)\n}\n\npub type Id(kind, extra) {\n  Id(value: Int, extra: extra)\n}\n\npub fn draft(body: String) -> Text(Draft) {\n  Text(body)\n}\n\npub fn body(text: Text(stage)) -> String {\n  text.body\n}\n\npub fn id(i: Id(Draft, Int)) -> Id(Draft, Int) {\n  i\n}\n",
        );
        assert!(code.contains("pub struct Text {"), "{code}");
        assert!(code.contains("pub struct Id<T> {"), "{code}");
        assert!(code.contains("-> Text {"), "{code}");
        assert!(code.contains("pub fn body(text: Text) -> String"), "{code}");
        assert!(code.contains("pub fn id(i: Id<i64>) -> Id<i64>"), "{code}");
    }

    #[test]
    fn a_parameter_used_only_by_its_own_type_is_phantom() {
        let code = compile(
            "pub type Chain(a) {\n  Chain(n: Int, next: Result(Chain(a), Nil))\n}\n\npub type Swapped(a, c) {\n  Swapped(value: a, next: Result(Swapped(c, a), Nil))\n}\n",
        );
        assert!(code.contains("pub struct Chain {"), "{code}");
        assert!(code.contains("pub struct Swapped<T, U> {"), "{code}");
    }

    #[test]
    fn string_literals_keep_line_breaks_form_feeds_and_braces() {
        let code = compile(
            "pub fn text() -> String {\n  \"one\ntwo\\f\"\n}\n\npub fn get(r: Result(Int, Nil)) -> Int {\n  let assert Ok(n) = r as \"need {n} 100%\"\n  n\n}\n",
        );
        assert!(code.contains(r#""one\ntwo\u{0C}".to_string()"#), "{code}");
        assert!(code.contains(r#""get", 7, Some("need {n} 100%".to_string()), "#), "{code}");
    }

    #[test]
    fn an_unused_result_is_warned_about_once() {
        let code = compile(
            "fn check(x: Int) -> Result(Int, Nil) {\n  case x > 0 {\n    True -> Ok(x)\n    False -> Error(Nil)\n  }\n}\n\npub fn main() -> Int {\n  check(1)\n  let f = fn() {\n    check(2)\n    3\n  }\n  f()\n}\n\npub fn last() -> Result(Int, Nil) {\n  check(4)\n}\n",
        );
        assert!(code.contains("#[allow(unused_must_use)]\npub fn main"), "{code}");
        assert!(!code.contains("#[allow(unused_must_use)]\nfn check"), "{code}");
        assert!(!code.contains("#[allow(unused_must_use)]\npub fn last"), "{code}");
    }

    #[test]
    fn a_local_variable_may_take_a_constants_name() {
        let code = compile(
            "const text = \"module\"\n\nconst limit = 3\n\nconst both = limit\n\npub fn shadow(text: String, limit: Int) -> #(String, Int) {\n  #(text, limit + both)\n}\n\npub fn use_them() -> #(String, Int) {\n  shadow(text, limit)\n}\n",
        );
        assert!(code.contains("const CONST_TEXT: &'static str = \"module\";"), "{code}");
        assert!(code.contains("const CONST_BOTH: i64 = CONST_LIMIT;"), "{code}");
        assert!(code.contains("fn shadow(text: String, limit: i64)"), "{code}");
        assert!(code.contains("shadow(CONST_TEXT.to_string(), CONST_LIMIT)"), "{code}");
    }

    #[test]
    fn a_user_type_named_like_a_trait_does_not_hide_it() {
        let code = compile(
            "pub type Clone {\n  Clone(of: String)\n}\n\npub type Fn {\n  Fn(arity: Int)\n}\n\npub fn first(xs: List(a), default: a) -> a {\n  case xs {\n    [x, ..] -> x\n    [] -> default\n  }\n}\n\npub fn apply(f: fn(Int) -> Int, x: Int) -> Int {\n  f(x)\n}\n",
        );
        assert!(code.contains("pub struct Clone {"), "{code}");
        assert!(code.contains("T: std::clone::Clone + std::fmt::Debug + PartialEq"), "{code}");
        assert!(code.contains("f: impl std::clone::Clone + std::ops::Fn(i64) -> i64"), "{code}");
    }

    #[test]
    fn a_constructor_named_like_the_preludes_is_the_modules_own() {
        let code = compile(
            "pub type Answer {\n  Yes\n  Some\n  Ok\n}\n\npub type Wrapped {\n  None\n  Error(String)\n}\n\npub fn answer(n: Int) -> Answer {\n  case n {\n    0 -> Yes\n    1 -> Some\n    _ -> Ok\n  }\n}\n\npub fn unwrap(w: Wrapped) -> String {\n  case w {\n    Error(text) -> text\n    None -> \"\"\n  }\n}\n\npub fn wrap(text: String) -> Wrapped {\n  Error(text)\n}\n",
        );
        assert!(code.contains("1i64 => Answer::Some,"), "{code}");
        assert!(code.contains("_ => Answer::Ok,"), "{code}");
        assert!(code.contains("Wrapped::Error(text) =>"), "{code}");
        assert!(code.contains("Wrapped::None =>"), "{code}");
        assert!(code.contains("Wrapped::Error(text"), "{code}");
        assert!(!code.contains("Err("), "{code}");
    }

    #[test]
    fn a_discarded_tuple_of_results_gets_no_rustc_warning() {
        let code = compile(
            "fn check(x: Int) -> Result(Int, Nil) {\n  case x > 0 {\n    True -> Ok(x)\n    False -> Error(Nil)\n  }\n}\n\npub fn main() -> Int {\n  #(check(1), #(2, check(3)))\n  4\n}\n\npub fn plain() -> Int {\n  #(1, 2)\n  3\n}\n",
        );
        assert!(code.contains("#[allow(unused_must_use)]\npub fn main"), "{code}");
        assert!(!code.contains("#[allow(unused_must_use)]\npub fn plain"), "{code}");
    }

    #[test]
    fn a_closure_parameter_hides_a_pattern_borrow_of_the_same_name() {
        // `n` is first a slice-pattern binding (a reference), then the
        // closure's own Int parameter. The inner closure captures the
        // parameter, which must not be dereferenced.
        let code = compile(
            "pub fn f(xs: List(Int)) -> Int {\n  case xs {\n    [n] -> apply(n, fn(n) { apply(1, fn(m) { m + n }) })\n    _ -> 0\n  }\n}\n\nfn apply(x: Int, f: fn(Int) -> Int) -> Int {\n  f(x)\n}\n",
        );
        assert!(!code.contains("let n = *(n);"), "{code}");
    }

    #[test]
    fn a_let_hides_a_pattern_borrow_of_the_same_name() {
        // `a` is a slice-pattern reference, then an owned Int from `let`
        // (plain and with a tuple pattern). Closures capture the Int.
        let code = compile(
            "pub fn f(xs: List(Int)) -> Int {\n  case xs {\n    [a, b] -> {\n      let a = a * 10\n      let #(b, c) = #(b + 1, 2)\n      apply(1, fn(m) { m + a + b + c })\n    }\n    _ -> 0\n  }\n}\n\nfn apply(x: Int, f: fn(Int) -> Int) -> Int {\n  f(x)\n}\n",
        );
        assert!(!code.contains("let a = *(a);"), "{code}");
        assert!(!code.contains("let b = *(b);"), "{code}");
    }

    #[test]
    fn list_tail_pattern_is_a_slice_binding() {
        let code = compile(
            "pub fn sum(xs: List(Int)) -> Int {\n  case xs {\n    [] -> 0\n    [x, ..rest] -> x + sum(rest)\n  }\n}\n",
        );
        assert!(code.contains("[x, rest @ ..] =>"), "{code}");
        assert!(code.contains("sum(rest.to_vec())"), "{code}");
    }

    #[test]
    fn discarded_list_tail_is_bare_rest() {
        let code = compile(
            "pub fn two(xs: List(Int)) -> Int {\n  case xs {\n    [a, _, .._] -> a\n    _ -> 0\n  }\n}\n",
        );
        assert!(code.contains("[a, _, ..] =>"), "{code}");
    }

    #[test]
    fn whole_list_binding_is_owned_again() {
        let code = compile(
            "pub fn n(xs: List(Int)) -> List(Int) {\n  case xs {\n    [] -> []\n    all -> all\n  }\n}\n",
        );
        assert!(code.contains("all => all.to_vec()"), "{code}");
    }

    #[test]
    fn labelled_variants_are_struct_variants() {
        let code = compile(
            "pub type K {\n  A\n  B(weight: Int)\n}\npub fn w(k: K) -> Int {\n  case k {\n    B(weight: w) -> w\n    A -> 0\n  }\n}\n",
        );
        assert!(code.contains("B { weight: i64 },"), "{code}");
        assert!(code.contains("K::B { weight: w } =>"), "{code}");
    }

    #[test]
    fn unlabelled_single_constructor_is_tuple_struct() {
        let code =
            compile("pub type P {\n  P(Int, String)\n}\npub fn mk() -> P {\n  P(1, \"a\")\n}\n");
        assert!(
            code.contains("pub struct P(pub i64, pub String);"),
            "{code}"
        );
        assert!(code.contains("P(1i64, \"a\".to_string())"), "{code}");
    }

    #[test]
    fn rust_keywords_become_raw_identifiers() {
        let code = compile(
            "fn try(match: Int) -> Int {\n  match + 1\n}\npub fn go() -> Int {\n  try(1)\n}\n",
        );
        assert!(code.contains("fn r#try(r#match: i64) -> i64"), "{code}");
        assert!(code.contains("r#try(1i64)"), "{code}");
    }

    #[test]
    fn dynamic_messages_are_values() {
        let code = compile(
            "pub fn f(n: Int, why: String) -> Int {\n  assert n > 0 as why\n  let assert 1 = n as { \"bad \" <> why }\n  echo n as why\n  todo as why\n}\n",
        );
        assert!(
            code.contains("crate::gleam_inspect::crash(\"assert\", \"src/main.gleam\", \"main\", \"f\", 2, Some(std::string::String::from(why)), None)"),
            "{code}"
        );
        assert!(code.contains("crate::gleam_inspect::echo(\"src/main.gleam\", 4, Some(&why), &(&__echo).to_string());"), "{code}");
        assert!(code.contains("crate::gleam_inspect::crash(\"todo\", \"src/main.gleam\", \"main\", \"f\", 5, Some(std::string::String::from(why)), None)"), "{code}");
    }

    #[test]
    fn string_escapes_pass_through() {
        let code = compile("pub fn nl() -> String {\n  \"a\\nb\\t\\\"q\\\"\"\n}\n");
        assert!(code.contains("\"a\\nb\\t\\\"q\\\"\".to_string()"), "{code}");
    }
}

/// How one bit array segment becomes bytes. `BitArray` is `Vec<u8>`.
#[derive(Clone, Copy, PartialEq)]
enum BitSegment {
    /// An `Int` with the default size of 8 bits: one byte.
    Byte,
    /// A `String` with `utf8`: its UTF-8 bytes.
    Utf8,
    /// A `UtfCodepoint` with `utf8_codepoint`: its UTF-8 bytes.
    Utf8Codepoint,
    /// A `BitArray` with `bytes` or `bits`: its bytes.
    Bytes,
    /// Any other `Int` whose constant size is a whole number of bytes, up to
    /// 8: `x:16`, `x:size(32)-little`, `x:signed`. Big-endian unless
    /// `little`.
    Int { bytes: usize, little: bool, signed: bool },
    /// A `Float` with `float`: 8 bytes, or 4 with `size(32)`. Big-endian
    /// unless `little`.
    Float { bytes: usize, little: bool },
    /// A `String` with `utf16` (`wide` false) or `utf32` (`wide` true): its
    /// characters in that encoding. Big-endian unless `little`.
    Utf16Or32 { wide: bool, little: bool },
    /// A `UtfCodepoint` with `utf16_codepoint` or `utf32_codepoint`.
    Utf16Or32Codepoint { wide: bool, little: bool },
}

/// The byte count of a `bytes` or `bits` segment with a constant `size`
/// that is a whole number of bytes (`bytes-size(2)`, `bits-size(16)`), or
/// `None` for any other segment.
fn sized_bytes<V>(
    options: &[gleam_core::ast::BitArrayOption<V>],
    size_of: impl Fn(&V) -> Option<i64>,
) -> Option<usize> {
    use gleam_core::ast::BitArrayOption;
    let (mut unit, mut size, mut explicit_unit) = (None, None, None);
    for option in options {
        match option {
            BitArrayOption::Bytes { .. } => unit = Some(8),
            BitArrayOption::Bits { .. } => unit = Some(1),
            BitArrayOption::Size { value, .. } => size = Some(size_of(value)?),
            BitArrayOption::Unit { value, .. } => explicit_unit = Some(i64::from(*value)),
            _ => return None,
        }
    }
    let bits = size? * explicit_unit.unwrap_or(unit?);
    (bits > 0 && bits % 8 == 0).then(|| (bits / 8) as usize)
}

/// Rust code (an `i64`) for the size of a `bytes` segment whose size is not
/// a constant: a variable, `+`, `-` or `*` of sizes, or a block. `None` for
/// any other segment, including a constant size (see `sized_bytes`).
fn variable_byte_size(options: &[gleam_core::ast::BitArrayOption<Pattern<Arc<Type>>>]) -> Option<String> {
    use gleam_core::ast::{BitArrayOption, BitArraySize};
    let mut bytes = false;
    let mut size = None;
    for option in options {
        match option {
            BitArrayOption::Bytes { .. } => bytes = true,
            BitArrayOption::Size { value, .. } => match value.as_ref() {
                Pattern::BitArraySize(size_value @ (BitArraySize::Variable { .. }
                | BitArraySize::BinaryOperator { .. }
                | BitArraySize::Block { .. })) => size = Some(size_value),
                _ => return None,
            },
            _ => return None,
        }
    }
    fn code(size: &BitArraySize<Arc<Type>>) -> Option<String> {
        use gleam_core::ast::IntOperator;
        Some(match size {
            BitArraySize::Int { int_value, .. } => format!("{}i64", i64::try_from(int_value).ok()?),
            // The variable may be a Gleam `Int` or a borrowed one.
            BitArraySize::Variable { name, .. } => format!("*std::borrow::Borrow::<i64>::borrow(&{})", crate::rust_ident(name)),
            BitArraySize::BinaryOperator { operator, left, right, .. } => {
                let op = match operator {
                    IntOperator::Add => "+",
                    IntOperator::Subtract => "-",
                    IntOperator::Multiply => "*",
                    _ => return None,
                };
                let operand = |side: &BitArraySize<Arc<Type>>| -> Option<String> {
                    let text = code(side)?;
                    Some(match side {
                        BitArraySize::BinaryOperator { .. } => format!("({text})"),
                        _ => text,
                    })
                };
                format!("{} {op} {}", operand(left)?, operand(right)?)
            }
            BitArraySize::Block { inner, .. } => code(inner)?,
        })
    }
    if !bytes {
        return None;
    }
    code(size?)
}

/// The kind of a bit array segment. `size_of` reads a constant `size`
/// value; a size that is not a constant is not supported.
fn bit_segment_kind<V>(
    options: &[gleam_core::ast::BitArrayOption<V>],
    size_of: impl Fn(&V) -> Option<i64>,
) -> Result<BitSegment> {
    use gleam_core::ast::BitArrayOption;
    match options {
        [] | [BitArrayOption::Int { .. }] => return Ok(BitSegment::Byte),
        [BitArrayOption::Utf8 { .. }] => return Ok(BitSegment::Utf8),
        [BitArrayOption::Utf8Codepoint { .. }] => return Ok(BitSegment::Utf8Codepoint),
        [BitArrayOption::Bytes { .. }] | [BitArrayOption::Bits { .. }] => {
            return Ok(BitSegment::Bytes);
        }
        _ => {}
    }
    // `utf16` and `utf32` take only an endianness (the Gleam typer checks).
    // `native` is the endianness of the machine that runs the program;
    // Glust builds for the machine it runs on.
    let native_little = cfg!(target_endian = "little");
    let little = options.iter().any(|o| {
        matches!(o, BitArrayOption::Little { .. }) || (native_little && matches!(o, BitArrayOption::Native { .. }))
    });
    for option in options {
        match option {
            BitArrayOption::Utf16 { .. } => return Ok(BitSegment::Utf16Or32 { wide: false, little }),
            BitArrayOption::Utf32 { .. } => return Ok(BitSegment::Utf16Or32 { wide: true, little }),
            BitArrayOption::Utf16Codepoint { .. } => {
                return Ok(BitSegment::Utf16Or32Codepoint { wide: false, little });
            }
            BitArrayOption::Utf32Codepoint { .. } => {
                return Ok(BitSegment::Utf16Or32Codepoint { wide: true, little });
            }
            _ => {}
        }
    }
    let unsupported = || {
        anyhow::anyhow!(
            "bit array segments with a size that is not a constant whole number of bytes \
             (up to 64 bits) are not supported yet"
        )
    };
    let (mut size, mut unit, mut little, mut signed) = (8i64, 1i64, false, false);
    let float = options.iter().any(|o| matches!(o, BitArrayOption::Float { .. }));
    if float {
        size = 64;
    }
    for option in options {
        match option {
            BitArrayOption::Float { .. } => {}
            BitArrayOption::Int { .. } | BitArrayOption::Big { .. } | BitArrayOption::Unsigned { .. } => {}
            BitArrayOption::Little { .. } => little = true,
            BitArrayOption::Native { .. } => little = native_little,
            BitArrayOption::Signed { .. } => signed = true,
            BitArrayOption::Size { value, .. } => size = size_of(value).ok_or_else(unsupported)?,
            BitArrayOption::Unit { value, .. } => unit = i64::from(*value),
            _ => return Err(unsupported()),
        }
    }
    let bits = size * unit;
    if bits <= 0 || bits > 64 || bits % 8 != 0 {
        return Err(unsupported());
    }
    let bytes = (bits / 8) as usize;
    if float {
        return match bytes {
            2 | 4 | 8 => Ok(BitSegment::Float { bytes, little }),
            _ => Err(unsupported()),
        };
    }
    if bytes == 1 && !signed {
        return Ok(BitSegment::Byte);
    }
    Ok(BitSegment::Int { bytes, little, signed })
}

/// The bytes of an `Int` literal in a sized segment, or `None` when it
/// does not fit the segment.
fn int_segment_bytes(value: Option<i128>, bytes: usize, little: bool, signed: bool) -> Option<Vec<u8>> {
    let value = value?;
    let bits = 8 * bytes as u32;
    let (low, high) = if signed {
        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
    } else {
        (0, (1i128 << bits) - 1)
    };
    if value < low || value > high {
        return None;
    }
    let mut out = value.to_be_bytes()[16 - bytes..].to_vec();
    if little {
        out.reverse();
    }
    Some(out)
}

fn render_bit_array(parts: &[(String, BitSegment)]) -> String {
    if parts.iter().all(|(_, kind)| *kind == BitSegment::Byte) {
        let items = parts
            .iter()
            .map(|(value, _)| format!("({value}) as u8"))
            .collect::<Vec<_>>();
        return format!("vec![{}]", items.join(", "));
    }
    let mut out = String::from("{ let mut __bits: std::vec::Vec<u8> = std::vec::Vec::new(); ");
    for (value, kind) in parts {
        match kind {
            BitSegment::Byte => out.push_str(&format!("__bits.push(({value}) as u8); ")),
            BitSegment::Utf8 => {
                out.push_str(&format!("__bits.extend_from_slice(({value}).as_bytes()); "))
            }
            BitSegment::Bytes => out.push_str(&format!("__bits.extend_from_slice(&({value})); ")),
            BitSegment::Utf8Codepoint => out.push_str(&format!(
                "__bits.extend_from_slice(char::from_u32(({value}) as u32).expect(\"a UtfCodepoint is a valid char\").encode_utf8(&mut [0u8; 4]).as_bytes()); "
            )),
            // Truncated to the segment's size, as on Erlang.
            BitSegment::Int { bytes, little: false, .. } => out.push_str(&format!(
                "__bits.extend_from_slice(&((({value}) as i64).to_be_bytes())[{}..]); ",
                8 - bytes
            )),
            BitSegment::Int { bytes, little: true, .. } => out.push_str(&format!(
                "__bits.extend_from_slice(&((({value}) as i64).to_le_bytes())[..{bytes}]); "
            )),
            BitSegment::Utf16Or32 { wide, little } => {
                let order = if *little { "le" } else { "be" };
                out.push_str(&if *wide {
                    format!("for __c in ({value}).chars() {{ __bits.extend_from_slice(&(__c as u32).to_{order}_bytes()); }} ")
                } else {
                    format!("for __u in ({value}).encode_utf16() {{ __bits.extend_from_slice(&__u.to_{order}_bytes()); }} ")
                });
            }
            BitSegment::Utf16Or32Codepoint { wide, little } => {
                let order = if *little { "le" } else { "be" };
                out.push_str(&if *wide {
                    format!("__bits.extend_from_slice(&(({value}) as u32).to_{order}_bytes()); ")
                } else {
                    format!("for __u in char::from_u32(({value}) as u32).expect(\"a UtfCodepoint is a valid char\").encode_utf16(&mut [0u16; 2]) {{ __bits.extend_from_slice(&__u.to_{order}_bytes()); }} ")
                });
            }
            // A 32-bit float that does not fit is an error on Erlang.
            BitSegment::Float { bytes: 2, little } => {
                let order = if *little { "le" } else { "be" };
                out.push_str(&format!(
                    "{{ let __h = crate::gleam_inspect::f16_bits(({value}) as f64).unwrap_or_else(|| panic!(\"the float does not fit a 16 bit segment\")); __bits.extend_from_slice(&__h.to_{order}_bytes()); }} "
                ));
            }
            BitSegment::Float { bytes, little } => {
                let (ty, order) = (if *bytes == 4 { "f32" } else { "f64" }, if *little { "le" } else { "be" });
                out.push_str(&format!(
                    "{{ let __f = ({value}) as {ty}; if !__f.is_finite() {{ panic!(\"the float does not fit a {} bit segment\") }} __bits.extend_from_slice(&__f.to_{order}_bytes()); }} ",
                    bytes * 8
                ));
            }
        }
    }
    out.push_str("__bits }");
    out
}

/// A module constant that Gleam's variant inference turned into a local
/// variable. After `let Scene(title:, ..) = opening` (or a `case` on
/// `opening`), the Gleam typer puts `opening` back in scope as a local with
/// a generated origin, so that later uses know its variant. Rust still has
/// the constant (`fn opening() -> Scene` for one holding heap values), so
/// such a use is rendered as the constant again: `opening()`.
fn narrowed_constant(
    name: &str,
    constructor: &gleam_core::type_::ValueConstructor,
    ctx: &Context,
) -> Option<String> {
    use gleam_core::type_::error::VariableSyntax;
    use gleam_core::type_::ValueConstructorVariant;
    let ValueConstructorVariant::LocalVariable { origin, .. } = &constructor.variant else {
        return None;
    };
    if origin.syntax != VariableSyntax::Generated {
        return None;
    }
    let (module, value) = match ctx.unqualified_values.get(name) {
        Some((module, value)) => (module.as_str(), value.as_str()),
        None => (ctx.current_module.as_str(), name),
    };
    let found = ctx.interfaces.get(module)?.values.get(value)?;
    let ValueConstructorVariant::ModuleConstant { literal, .. } = &found.variant else {
        return None;
    };
    let path = if module == ctx.current_module {
        match constant_form(literal) {
            ConstantForm::Function => var_to_rust(name, ctx),
            _ => constant_ident(value, literal),
        }
    } else {
        format!("crate::{}::{}", rust_module_name(module), constant_ident(value, literal))
    };
    Some(constant_use(path, literal))
}

/// The Rust path of a record constructor used by its bare name, such as
/// `Null` after `import glust_json.{Null}`. Local constructors and the
/// prelude's are left to `var_to_rust`.
fn imported_record_path(
    name: &str,
    constructor: &gleam_core::type_::ValueConstructor,
    ctx: &Context,
) -> Option<String> {
    use gleam_core::type_::ValueConstructorVariant;
    let ValueConstructorVariant::Record { module, .. } = &constructor.variant else {
        return None;
    };
    // The prelude's own constructors (module `gleam`) are left to
    // `var_to_rust`; another module may define its own `Ok` or `Some`.
    if module.as_str() == ctx.current_module || module.as_str() == "gleam" {
        return None;
    }
    record_info(name, constructed_type(&constructor.type_), ctx).map(|info| constructor_value(&info))
}

/// A local constructor with labelled fields used as a value, as in
/// `list.map2(names, sizes, Local)`. Rust cannot call a struct with named
/// fields, so it becomes a closure; other local constructors stay as they
/// are (`var_to_rust`), since Rust can call tuple structs and variants.
fn local_constructor_value(
    name: &str,
    constructor: &gleam_core::type_::ValueConstructor,
    ctx: &Context,
) -> Option<String> {
    use gleam_core::type_::ValueConstructorVariant;
    let ValueConstructorVariant::Record { module, .. } = &constructor.variant else {
        return None;
    };
    if module.as_str() != ctx.current_module || !matches!(constructor.type_.as_ref(), Type::Fn { .. }) {
        return None;
    }
    let info = local_record_info(name, ctx)?;
    (info.fields.iter().any(|field| field.is_some()) || info.any_boxed())
        .then(|| constructor_value(&info))
}

/// The type a constructor builds: the return type of a constructor that
/// takes arguments, or the type itself for one that takes none.
fn constructed_type(type_: &Type) -> &Type {
    match type_ {
        Type::Fn { return_, .. } => return_.as_ref(),
        _ => type_,
    }
}

/// A record constructor as a value. A bare variant, a tuple struct or an
/// unlabelled variant is its path, which Rust can call; a constructor with
/// labelled fields becomes a closure, `|__c0, __c1| Path { a: __c0, b: __c1 }`.
fn constructor_value(info: &RecordInfo) -> String {
    if info.fields.iter().all(|field| field.is_none()) && !info.any_boxed() {
        return info.path.clone();
    }
    let params = (0..info.fields.len()).map(|i| format!("__c{i}")).collect::<Vec<_>>();
    let value = |i: usize| {
        if info.is_boxed(i) {
            format!("std::boxed::Box::new(__c{i})")
        } else {
            format!("__c{i}")
        }
    };
    let fields = info
        .fields
        .iter()
        .enumerate()
        .map(|(i, field)| match field {
            Some(label) => format!("{}: {}", crate::rust_ident(label), value(i)),
            None => format!("{i}: {}", value(i)),
        })
        .collect::<Vec<_>>();
    format!("|{}| {} {{ {} }}", params.join(", "), info.path, fields.join(", "))
}
