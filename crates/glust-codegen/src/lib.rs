//! Glust Rust Code Generation Backend
//!
//! Walks the upstream Gleam AST and emits idiomatic Rust source text.
//!
//! Milestone 1 operates on the **untyped** AST (`gleam_core::ast::UntypedModule`)
//! for a well-annotated subset of Gleam. The typed path (`typed` module,
//! type-driven codegen) lands in Milestone 2.

use std::collections::{HashMap, HashSet};

use anyhow::{bail, Result};
use gleam_core::ast::{
    Assignment, BinOp, Clause, Definition, MultiPattern, Pattern, Publicity, Statement, TypeAst,
    TypeAstConstructor, TypeAstConstructorName, UntypedExpr, UntypedModule, UntypedStatement,
};
use gleam_core::type_::TypeAliasConstructor;

/// Per-module information needed to render qualified names correctly.
///
/// The untyped AST makes `module.Function` and `record.field` look identical
/// (`FieldAccess`), and bare constructor names are just `Var`s. We resolve the
/// ambiguity from the module's imports and type definitions.
pub(crate) struct Context {
    /// Names used to qualify members of imported modules (module name or alias).
    pub(crate) modules: HashSet<String>,
    /// Bare constructor name -> how to render it (struct or enum variant).
    pub(crate) constructors: HashMap<String, ConstructorRef>,
    /// The name of the module being generated, to distinguish local types
    /// from imported ones when rendering qualified names.
    pub(crate) current_module: String,
    /// Type interfaces of every module in the package, keyed by Gleam module
    /// name (`my/mod`), used to resolve imported record fields and variants.
    pub(crate) interfaces: HashMap<String, gleam_core::type_::ModuleInterface>,
    /// Variable names bound inside a list pattern of a `case` whose subject is
    /// a `List`. Such patterns match a borrowed subject (`match &vec`), so the
    /// bindings are Rust references and must be dereferenced (Copy types) or
    /// cloned (everything else) on use.
    pub(crate) borrowed_bindings: std::cell::RefCell<HashSet<String>>,
    /// Variables a closure captured, while its body is rendered. The closure
    /// owns them and may run many times (`Fn`), so a use that would move one
    /// out (`fn(_) { fixed }`) clones it instead.
    pub(crate) captured_bindings: std::cell::RefCell<HashSet<String>>,
    /// While the statements of a nested block (`{ ... }` inside an
    /// expression) are rendered: where the block starts. Its last expression
    /// is the block's value, and code after the block may still use what that
    /// expression reads, so a field read or a variable from before the block
    /// is cloned there. `None` in function and closure bodies, whose last
    /// expression is returned.
    pub(crate) block_start: std::cell::Cell<Option<u32>>,
    /// Routing for `@external(erlang, MODULE, FN)` bindings whose `MODULE`
    /// names neither `std` nor a `ports_*` port. Maps the Gleam-side module
    /// string to the crate-local port module that implements it
    /// (`"crypto"` → `"ports_crypto"`), so the emitted wrapper calls
    /// `crate::ports_crypto::FN`. Populated from `[ffi.mappings]` entries
    /// that carry a `module` (port) target.
    pub(crate) external_routing: HashMap<String, String>,
    /// While a clause guard is rendered: variables a pattern bound at a
    /// boxed field (a field that leads back to its own type, see
    /// `typed::constructor_boxing`). They are still `Box`es there, so a use
    /// reads through the box.
    pub(crate) boxed_bindings: std::cell::RefCell<HashSet<String>>,
    /// Whether the module's code calls `__unbox`, which is then emitted.
    pub(crate) uses_unbox: std::cell::Cell<bool>,
    /// Whether the module's code calls `__utf8_split` (a `utf8_codepoint`
    /// segment in a bit array pattern), which is then emitted.
    pub(crate) uses_utf8_split: std::cell::Cell<bool>,
    pub(crate) uses_float_split: std::cell::Cell<bool>,
    /// Whether `__utf_wide_split` is used (a `utf16_codepoint` or
    /// `utf32_codepoint` segment in a bit array pattern).
    pub(crate) uses_utf_wide_split: std::cell::Cell<bool>,
    /// Whether `__bytes_split` is used (a `bytes-size(n)` segment whose
    /// size is not a constant, in a bit array pattern).
    pub(crate) uses_bytes_split: std::cell::Cell<bool>,
    /// Whether the function being generated holds a `case` of function
    /// type, whose arms are `Rc<dyn Fn>`; its type parameters are then
    /// `'static` (see `typed::fn_case`).
    pub(crate) uses_dyn_fn: std::cell::Cell<bool>,
    /// Whether the function being generated drops a `Result` value as a
    /// statement. Gleam warns about that itself, so rustc's own
    /// `unused_must_use` warning on the generated code is turned off there.
    pub(crate) discards_result: std::cell::Cell<bool>,
    /// Set while a call renders its callee, so a named function that
    /// returns a function is called as itself, not through the boxing
    /// closure it becomes as a value (see `typed::boxing_function_value`).
    pub(crate) callee: std::cell::Cell<bool>,
    /// The parameters of the function being generated. They are
    /// `impl Fn`, never `Rc<dyn Fn>`, so they are passed on as they are
    /// (see `typed::function_argument`); a recursive call that wrapped one
    /// would never stop instantiating.
    pub(crate) function_params: std::cell::RefCell<HashSet<String>>,
    /// Where the function being generated calls itself in tail position
    /// (call offsets). Such a call becomes a jump to the top of a loop
    /// (see `typed::tail_jump`), so deep Gleam recursion needs no stack.
    pub(crate) tail_calls: std::cell::RefCell<HashSet<u32>>,
    /// Where `echo` says it is: the module's source file as Gleam names it
    /// (`src/app.gleam`) and the byte offset where each of its lines starts.
    pub(crate) echo_file: String,
    pub(crate) line_starts: Vec<u32>,
    /// The Gleam function being generated, for the place a crash report
    /// names (`panic`, `todo`, `assert`, `let assert`).
    pub(crate) current_function: std::cell::RefCell<String>,
    /// Values imported by name (`import config.{limit as max}`): the name
    /// used here, mapped to the module and the value's own name. Used to
    /// find a constant again after Gleam's variant inference has turned it
    /// into a local variable (see `typed::narrowed_constant`).
    pub(crate) unqualified_values: HashMap<String, (String, String)>,
}

/// How a constructor must be rendered in expressions and patterns.
pub(crate) enum ConstructorRef {
    /// A single-constructor type rendered as a Rust struct.
    Struct {
        type_name: String,
        fields: Vec<Option<String>>,
    },
    /// A variant of a Rust enum.
    Variant {
        type_name: String,
        variant: String,
        fields: Vec<Option<String>>,
    },
}

impl Context {
    pub(crate) fn from_module(module: &UntypedModule) -> Self {
        let mut ctx = Self {
            modules: HashSet::new(),
            constructors: HashMap::new(),
            current_module: String::new(),
            interfaces: HashMap::new(),
            borrowed_bindings: std::cell::RefCell::new(HashSet::new()),
            captured_bindings: std::cell::RefCell::new(HashSet::new()),
            block_start: std::cell::Cell::new(None),
            external_routing: HashMap::new(),
            boxed_bindings: std::cell::RefCell::new(HashSet::new()),
            uses_unbox: std::cell::Cell::new(false),
            uses_utf8_split: std::cell::Cell::new(false),
            uses_float_split: std::cell::Cell::new(false),
            uses_utf_wide_split: std::cell::Cell::new(false),
            uses_bytes_split: std::cell::Cell::new(false),
            uses_dyn_fn: std::cell::Cell::new(false),
            discards_result: std::cell::Cell::new(false),
            callee: std::cell::Cell::new(false),
            function_params: std::cell::RefCell::new(HashSet::new()),
            tail_calls: std::cell::RefCell::new(HashSet::new()),
            echo_file: String::new(),
            line_starts: Vec::new(),
            current_function: std::cell::RefCell::new(String::new()),
            unqualified_values: HashMap::new(),
        };

        for targeted in &module.definitions {
            if let Definition::Import(import) = &targeted.definition {
                if let Some(name) = import.used_name() {
                    ctx.modules.insert(name.to_string());
                }
            }
        }

        for targeted in &module.definitions {
            let Definition::CustomType(ty) = &targeted.definition else {
                continue;
            };
            ctx.register_type(ty);
        }

        ctx
    }

    /// Build a context from a typed module's name, imports, custom types and
    /// the package's module interfaces.
    pub(crate) fn from_typed(
        module_name: &str,
        imports: &[gleam_core::ast::TypedImport],
        custom_types: &[gleam_core::ast::TypedCustomType],
        interfaces: &HashMap<String, gleam_core::type_::ModuleInterface>,
    ) -> Self {
        let mut ctx = Self {
            modules: HashSet::new(),
            constructors: HashMap::new(),
            current_module: module_name.to_string(),
            interfaces: interfaces.clone(),
            borrowed_bindings: std::cell::RefCell::new(HashSet::new()),
            captured_bindings: std::cell::RefCell::new(HashSet::new()),
            block_start: std::cell::Cell::new(None),
            external_routing: HashMap::new(),
            boxed_bindings: std::cell::RefCell::new(HashSet::new()),
            uses_unbox: std::cell::Cell::new(false),
            uses_utf8_split: std::cell::Cell::new(false),
            uses_float_split: std::cell::Cell::new(false),
            uses_utf_wide_split: std::cell::Cell::new(false),
            uses_bytes_split: std::cell::Cell::new(false),
            uses_dyn_fn: std::cell::Cell::new(false),
            discards_result: std::cell::Cell::new(false),
            callee: std::cell::Cell::new(false),
            function_params: std::cell::RefCell::new(HashSet::new()),
            tail_calls: std::cell::RefCell::new(HashSet::new()),
            echo_file: String::new(),
            line_starts: Vec::new(),
            current_function: std::cell::RefCell::new(String::new()),
            unqualified_values: HashMap::new(),
        };

        for import in imports {
            if let Some(name) = import.used_name() {
                ctx.modules.insert(name.to_string());
            }
            for value in &import.unqualified_values {
                ctx.unqualified_values.insert(
                    value.used_name().to_string(),
                    (import.module.to_string(), value.name.to_string()),
                );
            }
        }

        for ty in custom_types {
            ctx.register_type(ty);
        }

        ctx
    }

    pub(crate) fn register_type<T>(&mut self, ty: &gleam_core::ast::CustomType<T>) {
        let type_name = ty.name.to_string();
        let fields = |constructor: &gleam_core::ast::RecordConstructor<T>| {
            constructor
                .arguments
                .iter()
                .map(|arg| arg.label.as_ref().map(|(_, name)| name.to_string()))
                .collect::<Vec<_>>()
        };

        // A single-constructor type with at least one argument is rendered as
        // a Rust struct; everything else becomes an enum.
        if let [constructor] = ty.constructors.as_slice() {
            if !constructor.arguments.is_empty() {
                let ref_ = ConstructorRef::Struct {
                    fields: fields(constructor),
                    type_name: type_name.clone(),
                };
                self.constructors.insert(constructor.name.to_string(), ref_);
                return;
            }
        }

        for constructor in &ty.constructors {
            let ref_ = ConstructorRef::Variant {
                fields: fields(constructor),
                type_name: type_name.clone(),
                variant: constructor.name.to_string(),
            };
            self.constructors.insert(constructor.name.to_string(), ref_);
        }
    }

    /// Resolve a type alias to its underlying type by looking through the
    /// module interfaces. Returns `None` if not a type alias.
    pub fn resolve_type_alias(&self, name: &str, module: &str) -> Option<&TypeAliasConstructor> {
        if module == "gleam" {
            return None;
        }
        let rust_module = if module == self.current_module {
            module.to_string()
        } else {
            crate::typed::rust_module_name(module)
        };
        self.interfaces
            .get(&rust_module)
            .and_then(|iface| iface.type_aliases.get(name))
    }
}

mod typed;

pub use typed::{
    external_ffi_signatures, generate_typed_module, generate_typed_package,
    generate_typed_package_with, generate_typed_package_with_routing, rust_module_name, SourceItem, SourceSpan,
    FfiSignature,
};

/// Generate Rust source for an entire Gleam module.
///
/// Custom types are emitted as Rust enums (or structs for single-constructor
/// types), then functions. Definitions must be fully type-annotated;
/// unannotated parameters and returns are rejected with a clear error.
pub fn generate_module(module: &UntypedModule) -> Result<String> {
    let ctx = Context::from_module(module);
    let mut out = Emitter::new();
    let mut first = true;

    // `import util` → `use crate::util;` so `util::double` resolves.
    for targeted in &module.definitions {
        let Definition::Import(import) = &targeted.definition else {
            continue;
        };
        let used = import.used_name().unwrap_or_default();
        let rust_module = import.module.replace("/", "_");
        if used.is_empty() {
            continue;
        }
        if used != rust_module {
            out.push_line(format!("use crate::{rust_module} as {used};"));
        } else {
            out.push_line(format!("use crate::{rust_module};"));
        }
        first = false;
    }

    for targeted in &module.definitions {
        let Definition::CustomType(ty) = &targeted.definition else {
            continue;
        };
        if !first {
            out.newline();
        }
        first = false;
        generate_custom_type(&mut out, ty)?;
    }

    for targeted in &module.definitions {
        let Definition::ModuleConstant(constant) = &targeted.definition else {
            continue;
        };
        let Some(annotation) = &constant.annotation else {
            bail!(
                "module constant `{}` is missing a type annotation \
                 (Milestone 1 requires annotated constants)",
                constant.name
            );
        };
        // Rust `const` values cannot own a heap `String`; Gleam strings are
        // immutable, so a `String` constant becomes a `&'static str`.
        let ty = if is_string_type(annotation) {
            "&'static str".to_string()
        } else {
            type_to_rust(annotation, &HashMap::new())?
        };
        let value = constant_to_rust(&constant.value, &ctx)?;
        let publicity = rust_visibility(constant.publicity);
        if !first {
            out.newline();
        }
        first = false;
        out.push_line(format!(
            "{publicity}const {}: {ty} = {value};",
            constant.name
        ));
    }

    for targeted in &module.definitions {
        let Definition::Function(f) = &targeted.definition else {
            continue;
        };
        if !first {
            out.newline();
        }
        first = false;
        generate_function(&mut out, f, &ctx)?;
    }

    Ok(out.finish())
}

/// The Rust visibility for a Gleam definition. `@internal` values are public
/// to the rest of the package (they are only hidden from documentation), so
/// they must stay `pub`; other modules call them.
pub(crate) fn rust_visibility(publicity: Publicity) -> &'static str {
    match publicity {
        Publicity::Public | Publicity::Internal { .. } => "pub ",
        Publicity::Private => "",
    }
}

fn generate_custom_type(out: &mut Emitter, ty: &gleam_core::ast::CustomType<()>) -> Result<()> {
    let publicity = rust_visibility(ty.publicity);

    // For opaque types, the type is public but constructors/fields are not exported.
    let is_opaque = ty.opaque;
    let field_publicity = if is_opaque { "" } else { publicity };

    let params = type_params(&ty.parameters);
    let generic = if params.is_empty() {
        String::new()
    } else {
        // In the order of the type's parameters (a `HashMap` has none).
        let letters = ty
            .parameters
            .iter()
            .filter_map(|(_, name)| params.get(name.as_str()).cloned())
            .collect::<Vec<_>>();
        format!("<{}>", letters.join(", "))
    };

    // `type User { User(id: Int, name: String) }` → a Rust struct.
    if let [constructor] = ty.constructors.as_slice() {
        if !constructor.arguments.is_empty() {
            out.push_line(format!("{publicity}struct {}{generic} {{", ty.name));
            {
                let _indent = out.indent();
                for arg in &constructor.arguments {
                    let field = type_to_rust(&arg.ast, &params)?;
                    match &arg.label {
                        Some((_, name)) => {
                            out.push_line(format!("{field_publicity}{name}: {field},"));
                        }
                        None => {
                            out.push_line(format!("{field_publicity}{field},"));
                        }
                    }
                }
            }
            out.push_line("}");
            return Ok(());
        }
    }

    out.push_line(format!("{publicity}enum {}{generic} {{", ty.name));
    {
        let _indent = out.indent();
        for constructor in &ty.constructors {
            let args = constructor
                .arguments
                .iter()
                .map(|arg| type_to_rust(&arg.ast, &params))
                .collect::<Result<Vec<_>>>()?;

            // Named fields become a struct variant: `Foo { id: i64, ... }`.
            if !constructor.arguments.is_empty()
                && constructor.arguments.iter().all(|arg| arg.label.is_some())
            {
                out.push_line(format!("{} {{", constructor.name));
                {
                    let _indent = out.indent();
                    for (arg, field) in constructor.arguments.iter().zip(&args) {
                        let Some((_, name)) = &arg.label else {
                            unreachable!("checked above");
                        };
                        out.push_line(format!("{field_publicity}{name}: {field},"));
                    }
                }
                out.push_line("},");
            } else if args.is_empty() {
                out.push_line(format!("{},", constructor.name));
            } else {
                out.push_line(format!("{}({}),", constructor.name, args.join(", ")));
            }
        }
    }
    out.push_line("}");

    Ok(())
}

/// Map Gleam type parameter names (`a`, `b`, ...) to Rust generic names.
fn type_params(parameters: &[gleam_core::parse::SpannedString]) -> HashMap<String, String> {
    const LETTERS: [&str; 7] = ["T", "U", "V", "W", "X", "Y", "Z"];
    parameters
        .iter()
        .enumerate()
        .map(|(i, (_, name))| {
            let generic = LETTERS.get(i).copied().unwrap_or("T");
            (
                name.to_string(),
                if i < LETTERS.len() {
                    generic.to_string()
                } else {
                    format!("{generic}{}", i - LETTERS.len() + 1)
                },
            )
        })
        .collect()
}

fn generate_function(
    out: &mut Emitter,
    f: &gleam_core::ast::Function<(), UntypedExpr>,
    ctx: &Context,
) -> Result<()> {
    let Some((_, name)) = &f.name else {
        bail!("anonymous top-level functions are not supported");
    };

    let publicity = rust_visibility(f.publicity);

    out.push_line(format!("{publicity}fn {name}("));
    {
        let _indent = out.indent();

        for (i, arg) in f.arguments.iter().enumerate() {
            let Some(var) = arg.names.get_variable_name() else {
                bail!("discard parameters are not supported yet");
            };
            let Some(annotation) = &arg.annotation else {
                bail!(
                    "parameter `{}` of `{name}` is missing a type annotation \
                     (Milestone 1 requires fully annotated functions)",
                    var
                );
            };
            let ty = type_to_rust(annotation, &HashMap::new())?;
            let sep = if i + 1 == f.arguments.len() { "" } else { "," };
            out.push_line(format!("{var}: {ty}{sep}"));
        }
    }
    let Some(return_annotation) = &f.return_annotation else {
        bail!(
            "function `{name}` is missing a return type annotation \
             (Milestone 1 requires fully annotated functions)"
        );
    };
    let ret = type_to_rust(return_annotation, &HashMap::new())?;
    let ret_is_string = is_string_type(return_annotation);

    out.push_line(format!(") -> {ret} {{"));
    {
        let _indent = out.indent();
        emit_statements(out, &f.body, ret_is_string, ctx)?;
    }
    out.push_line("}");

    Ok(())
}

fn emit_statements(
    out: &mut Emitter,
    statements: &[UntypedStatement],
    expected_string: bool,
    ctx: &Context,
) -> Result<()> {
    let last = statements.len().saturating_sub(1);
    for (i, statement) in statements.iter().enumerate() {
        match statement {
            Statement::Expression(expr) => {
                let code = expr_to_rust_ctx(expr, i == last && expected_string, ctx)?;
                // The tail expression of a block/function body has no semicolon.
                let sep = if i == last { "" } else { ";" };
                out.push_line(format!("{code}{sep}"));
            }
            Statement::Assignment(assignment) => {
                emit_assignment(out, assignment, i == last, ctx)?;
            }
            Statement::Use(_) | Statement::Assert(_) => {
                bail!("`use` and `assert` are not supported in Milestone 1");
            }
        }
    }
    Ok(())
}

fn emit_assignment(
    out: &mut Emitter,
    assignment: &Assignment<(), UntypedExpr>,
    is_tail: bool,
    ctx: &Context,
) -> Result<()> {
    let pattern = pattern_to_rust(&assignment.pattern, ctx)?;
    let value = expr_to_rust(&assignment.value, ctx)?;
    let sep = if is_tail { "" } else { ";" };
    out.push_line(format!("let {pattern} = {value}{sep}"));
    Ok(())
}

/// Convert an expression to Rust, with a hint about whether a `String` is
/// expected (used to coerce string literals to `String`).
fn expr_to_rust_ctx(expr: &UntypedExpr, expected_string: bool, ctx: &Context) -> Result<String> {
    match expr {
        // Gleam integer literals may be radix-prefixed (`0xFF`) or decorated
        // with underscores (`1_000`), all of which are valid Rust with an `i64`
        // suffix. Out-of-range literals are caught by rustc.
        UntypedExpr::Int { value, .. } => Ok(format!("{value}i64")),
        UntypedExpr::Float { value, .. } => Ok(value.to_string()),
        UntypedExpr::String { value, .. } => {
            let literal = escape_string(value);
            if expected_string {
                Ok(format!("{literal}.to_string()"))
            } else {
                Ok(literal)
            }
        }
        UntypedExpr::Var { name, .. } => Ok(var_to_rust(name, ctx)),
        UntypedExpr::Block { statements, .. } => {
            let mut out = Emitter::new();
            out.push_line("{");
            {
                let _indent = out.indent();
                emit_statements(&mut out, statements, expected_string, ctx)?;
            }
            out.push_line("}");
            Ok(out.finish())
        }
        UntypedExpr::NegateInt { value, .. } => {
            Ok(format!("-{}", expr_to_rust_ctx(value, false, ctx)?))
        }
        UntypedExpr::NegateBool { value, .. } => {
            Ok(format!("!{}", expr_to_rust_ctx(value, false, ctx)?))
        }
        UntypedExpr::BinOp {
            operator,
            left,
            right,
            ..
        } => binop_to_rust(operator, left, right, ctx),
        UntypedExpr::Call { fun, arguments, .. } => call_to_rust(fun, arguments, ctx),
        UntypedExpr::Case {
            subjects, clauses, ..
        } => {
            if subjects.len() != 1 {
                bail!("multi-subject `case` is not supported yet");
            }
            let Some(clauses) = clauses else {
                bail!("`case` expression is missing clauses");
            };
            case_to_rust(&subjects[0], clauses, expected_string, ctx)
        }
        UntypedExpr::List { elements, .. } => {
            let items = elements
                .iter()
                .map(|e| expr_to_rust_ctx(e, false, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("vec![{}]", items.join(", ")))
        }
        UntypedExpr::PipeLine { expressions, .. } => {
            pipeline_to_rust(expressions, expected_string, ctx)
        }
        UntypedExpr::FieldAccess {
            container, label, ..
        } => {
            // `module.function` (module imported under `module` or an alias)
            // becomes `module::function`; field access on a record is
            // `value.field`. The untyped AST is ambiguous between the two, so
            // the distinction comes from the module's imports.
            let module_qualified = matches!(
                container.as_ref(),
                UntypedExpr::Var { name, .. } if ctx.modules.contains(name.as_str())
            );
            let container = expr_to_rust_ctx(container, false, ctx)?;
            let sep = if module_qualified { "::" } else { "." };
            Ok(format!("{container}{sep}{label}"))
        }
        UntypedExpr::Tuple { elements, .. } => {
            let items = elements
                .iter()
                .map(|e| expr_to_rust_ctx(e, false, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
        UntypedExpr::Todo { message, .. } => todo_to_rust(message.as_deref()),
        UntypedExpr::Panic { message, .. } => match message {
            Some(message) => {
                let message = expr_to_rust_ctx(message, false, ctx)?;
                Ok(format!("panic!({message})"))
            }
            None => Ok("panic!()".to_string()),
        },
        UntypedExpr::Echo {
            expression,
            message,
            ..
        } => echo_to_rust(expression.as_deref(), message.as_deref(), ctx),
        other => bail!(
            "expression not supported in Milestone 1: {}",
            variant_name(other)
        ),
    }
}

/// Render a pipe `x |> f(a) |> g` as `g(f(a, x))`.
///
/// The untyped AST holds the pipeline as a flat list of expressions; each
/// step receives the value accumulated so far as its **last** argument.
fn pipeline_to_rust(
    expressions: &[UntypedExpr],
    expected_string: bool,
    ctx: &Context,
) -> Result<String> {
    let Some((first, steps)) = expressions.split_first() else {
        bail!("empty pipe expression");
    };
    let mut acc = expr_to_rust_ctx(first, false, ctx)?;

    for step in steps {
        let step_code = match step {
            UntypedExpr::Call { fun, arguments, .. } => {
                let fun = expr_to_rust_ctx(fun, false, ctx)?;
                let args = arguments
                    .iter()
                    .map(|arg| expr_to_rust_ctx(&arg.value, false, ctx))
                    .collect::<Result<Vec<_>>>()?;
                // The piped value is appended as the final argument.
                format!("{fun}({}, {acc})", args.join(", "))
            }
            UntypedExpr::Var { name, .. } => {
                let name = var_to_rust(name, ctx);
                format!("{name}({acc})")
            }
            // `x |> util.double` — a module function used as a pipe step.
            UntypedExpr::FieldAccess {
                container, label, ..
            } => {
                let module_qualified = matches!(
                    container.as_ref(),
                    UntypedExpr::Var { name, .. } if ctx.modules.contains(name.as_str())
                );
                let container = expr_to_rust_ctx(container, false, ctx)?;
                let sep = if module_qualified { "::" } else { "." };
                format!("{container}{sep}{label}({acc})")
            }
            // `x |> echo` prints the value and passes it through.
            UntypedExpr::Echo {
                expression: None,
                message,
                ..
            } => {
                let text = match message.as_deref() {
                    Some(UntypedExpr::String { value, .. }) => format!(" {}", value),
                    _ => String::new(),
                };
                format!(
                    "{{ let __echo = {acc}; eprintln!(\"__echo = {{__echo:?}}{text}\"); __echo }}"
                )
            }
            other => bail!(
                "pipe step not supported in Milestone 1: {}",
                variant_name(other)
            ),
        };
        acc = step_code;
    }

    // The whole pipe is the final step's value; a literal tail may need the
    // `String` coercion.
    if expected_string && acc.starts_with('"') {
        acc = format!("{acc}.to_string()");
    }
    Ok(acc)
}

fn todo_to_rust(message: Option<&UntypedExpr>) -> Result<String> {
    match message {
        Some(UntypedExpr::String { value, .. }) => Ok(format!("todo!({})", escape_string(value))),
        Some(other) => bail!(
            "dynamic `todo` messages are not supported in Milestone 1: {}",
            variant_name(other)
        ),
        None => Ok("todo!()".to_string()),
    }
}

fn echo_to_rust(
    expression: Option<&UntypedExpr>,
    message: Option<&UntypedExpr>,
    ctx: &Context,
) -> Result<String> {
    let text = match message {
        Some(UntypedExpr::String { value, .. }) => format!(" {}", value),
        Some(other) => {
            bail!(
                "dynamic `echo` messages are not supported in Milestone 1: {}",
                variant_name(other)
            )
        }
        None => String::new(),
    };

    match expression {
        Some(expr) => {
            let value = expr_to_rust_ctx(expr, false, ctx)?;
            Ok(format!(
                "{{\nlet __echo = {value};\neprintln!(\"__echo = {{__echo:?}}{text}\");\n__echo\n}}"
            ))
        }
        None => Ok(format!("{{\neprintln!(\"{text}\");\n}}")),
    }
}

fn expr_to_rust(expr: &UntypedExpr, ctx: &Context) -> Result<String> {
    expr_to_rust_ctx(expr, false, ctx)
}

fn binop_to_rust(
    operator: &BinOp,
    left: &UntypedExpr,
    right: &UntypedExpr,
    ctx: &Context,
) -> Result<String> {
    // `a <> b` maps to format!, since Rust has no String `+`. Handle it before
    // shadowing `left`/`right` with their converted string forms.
    if matches!(operator, BinOp::Concatenate) {
        return Ok(concatenate_to_rust(left, right, ctx));
    }

    let left = expr_to_rust_ctx(left, false, ctx)?;
    let right = expr_to_rust_ctx(right, false, ctx)?;
    Ok(binop_code(operator, &left, &right))
}

/// Rust code for a binary operator on two rendered operands. Gleam defines
/// division and remainder by zero: `x / 0`, `x % 0` and `x /. 0.0` are all
/// zero, where Rust would panic or give infinity. Those three get a check,
/// unless the divisor is a literal that cannot be zero (or -1, whose integer
/// division can overflow). The tuple keeps Gleam's left-to-right evaluation.
/// The check is a block; a caller that uses it as an operand wraps it in
/// parentheses (`operand`).
pub(crate) fn binop_code(operator: &BinOp, left: &str, right: &str) -> String {
    binop_code_with(operator, left, right, FLOAT_OVERFLOW_PANIC)
}

/// The panic for a Float overflow where no source position is known
/// (guards and constants).
const FLOAT_OVERFLOW_PANIC: &str = "panic!(\"float overflow: the result is too large for a Float\")";

/// `binop_code`, with `overflow` as the code that stops the program when a
/// Float operator's result is too large (it must have type `!`).
pub(crate) fn binop_code_with(operator: &BinOp, left: &str, right: &str, overflow: &str) -> String {
    let safe_int_divisor = || {
        let digits = right.trim_end_matches("i64").replace('_', "");
        digits.parse::<i64>().is_ok_and(|n| n != 0 && n != -1)
    };
    let safe_float_divisor = || {
        let digits = right.replace('_', "");
        digits.parse::<f64>().is_ok_and(|n| n != 0.0)
    };
    match operator {
        BinOp::Concatenate => format!("format!(\"{{}}{{}}\", {left}, {right})"),
        BinOp::DivInt | BinOp::RemainderInt if !safe_int_divisor() => {
            let method = if matches!(operator, BinOp::DivInt) {
                "wrapping_div"
            } else {
                "wrapping_rem"
            };
            format!(
                "{{ let (__n, __d): (i64, i64) = ({left}, {right}); \
                 if __d == 0 {{ 0 }} else {{ __n.{method}(__d) }} }}"
            )
        }
        BinOp::DivFloat if !safe_float_divisor() => format!(
            "{{ let (__n, __d): (f64, f64) = ({left}, {right}); \
             if __d == 0.0 {{ 0.0 }} else {{ {} }} }}",
            finite_float("__n / __d", overflow)
        ),
        BinOp::AddFloat | BinOp::SubFloat | BinOp::MultFloat | BinOp::DivFloat => {
            finite_float(&format!("{left} {} {right}", binop_symbol(operator)), overflow)
        }
        _ => format!("{left} {} {right}", binop_symbol(operator)),
    }
}

/// Gleam on Erlang has no infinite Float: an arithmetic result too large
/// to represent raises `badarith`. Rust gives `inf` and goes on, so the
/// program would print `inf` or a wrong number. Stop instead, as Erlang
/// does. Finite operands never give NaN with these four operators.
fn finite_float(code: &str, overflow: &str) -> String {
    format!("{{ let __f: f64 = {code}; if __f.is_finite() {{ __f }} else {{ {overflow} }} }}")
}

pub(crate) fn binop_symbol(operator: &BinOp) -> &'static str {
    match operator {
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::Eq => "==",
        BinOp::NotEq => "!=",
        BinOp::LtInt | BinOp::LtFloat => "<",
        BinOp::LtEqInt | BinOp::LtEqFloat => "<=",
        BinOp::GtInt | BinOp::GtFloat => ">",
        BinOp::GtEqInt | BinOp::GtEqFloat => ">=",
        BinOp::AddInt | BinOp::AddFloat => "+",
        BinOp::SubInt | BinOp::SubFloat => "-",
        BinOp::MultInt | BinOp::MultFloat => "*",
        BinOp::DivInt | BinOp::DivFloat => "/",
        BinOp::RemainderInt => "%",
        BinOp::Concatenate => unreachable!("handled before the operator is rendered"),
    }
}

/// Flatten a nested `<>` chain into a single `format!` call.
///
/// `format!` takes the operands as separate arguments; nested concatenation
/// is flattened so `"a" <> b <> "c"` becomes `format!("{}{}{}", "a", b, "c")`
/// instead of nested `format!` calls.
fn concatenate_to_rust(left: &UntypedExpr, right: &UntypedExpr, ctx: &Context) -> String {
    let mut operands = Vec::new();
    collect_concatenation(left, ctx, &mut operands);
    collect_concatenation(right, ctx, &mut operands);

    // Emit the format string with one `{}` placeholder per operand.
    let format_string = vec!["{}"; operands.len()].join("");
    let args = operands.join(", ");
    format!("format!(\"{format_string}\", {args})")
}

fn collect_concatenation(expr: &UntypedExpr, ctx: &Context, operands: &mut Vec<String>) {
    match expr {
        UntypedExpr::BinOp {
            operator: BinOp::Concatenate,
            left,
            right,
            ..
        } => {
            collect_concatenation(left, ctx, operands);
            collect_concatenation(right, ctx, operands);
        }
        other => {
            if let Ok(code) = expr_to_rust_ctx(other, false, ctx) {
                operands.push(code);
            }
        }
    }
}

/// Render a call, distinguishing ordinary functions, prelude constructors,
/// record constructors (registry), and module-qualified functions.
fn call_to_rust(
    fun: &UntypedExpr,
    arguments: &[gleam_core::ast::CallArg<UntypedExpr>],
    ctx: &Context,
) -> Result<String> {
    // Constructor calls: `Green(5)`, `User(id: 5)`, `Red`.
    if let UntypedExpr::Var { name, .. } = fun {
        if let Some(prelude) = prelude_constructor(name) {
            let args = arguments
                .iter()
                .map(|arg| expr_to_rust_ctx(&arg.value, false, ctx))
                .collect::<Result<Vec<_>>>()?;
            return Ok(format!("{prelude}({})", args.join(", ")));
        }
        if let Some(ref_) = ctx.constructors.get(name.as_str()) {
            return constructor_call_to_rust(ref_, arguments, ctx);
        }
    }

    let fun = expr_to_rust_ctx(fun, false, ctx)?;
    let args = arguments
        .iter()
        .map(|arg| expr_to_rust_ctx(&arg.value, false, ctx))
        .collect::<Result<Vec<_>>>()?;
    Ok(format!("{fun}({})", args.join(", ")))
}

/// Render `Green(5)`, `User(id: 5, name: "x")`, `User(5, "x")` and friends.
fn constructor_call_to_rust(
    ref_: &ConstructorRef,
    arguments: &[gleam_core::ast::CallArg<UntypedExpr>],
    ctx: &Context,
) -> Result<String> {
    let (path, fields) = match ref_ {
        ConstructorRef::Struct { type_name, fields } => (type_name.clone(), fields),
        ConstructorRef::Variant {
            type_name,
            variant,
            fields,
        } => (format!("{type_name}::{variant}"), fields),
    };

    // Positional arguments keep their order.
    if arguments.iter().all(|arg| arg.label.is_none()) {
        let args = arguments
            .iter()
            .map(|arg| expr_to_rust_ctx(&arg.value, false, ctx))
            .collect::<Result<Vec<_>>>()?;
        return Ok(format!("{path}({})", args.join(", ")));
    }

    // Labeled arguments become named fields: `User { id: 5, name: "x" }`.
    let named = arguments
        .iter()
        .filter(|arg| arg.label.is_some())
        .map(|arg| {
            let label = arg.label.as_ref().expect("filtered above");
            let code = expr_to_rust_ctx(&arg.value, false, ctx)?;
            Ok(format!("{label}: {code}"))
        })
        .collect::<Result<Vec<_>>>()?;

    if fields.iter().any(|f| f.is_some()) {
        Ok(format!("{path} {{ {} }}", named.join(", ")))
    } else {
        Ok(format!("{path}({})", named.join(", ")))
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

fn case_to_rust(
    subject: &UntypedExpr,
    clauses: &[Clause<UntypedExpr, ()>],
    expected_string: bool,
    ctx: &Context,
) -> Result<String> {
    // A boolean case with True/False clauses becomes an if/else chain.
    if let Some(if_else) = try_bool_case(subject, clauses, expected_string, ctx)? {
        return Ok(if_else);
    }

    let mut out = Emitter::new();
    let subject = expr_to_rust_ctx(subject, false, ctx)?;
    out.push_line(format!("match {subject} {{"));
    {
        let _indent = out.indent();
        for clause in clauses {
            let pattern = pattern_to_rust(&clause.pattern[0], ctx)?;
            let guard = match &clause.guard {
                Some(guard) => format!(" if {}", guard_to_rust(guard, ctx)?),
                None => String::new(),
            };
            let then = expr_to_rust_ctx(&clause.then, expected_string, ctx)?;
            out.push_line(format!("{pattern}{guard} => {then},"));
        }
    }
    out.push_line("}");
    Ok(out.finish())
}

/// Attempt to render a `case` on booleans as an `if/else` chain.
///
/// Returns `None` if this is not a boolean case. Handles the standard shapes:
/// `True -> A; False -> B` and any of the four `True`/`False`/`_` pairings
/// where one clause is the construct and the other a catch-all.
fn try_bool_case(
    subject: &UntypedExpr,
    clauses: &[Clause<UntypedExpr, ()>],
    expected_string: bool,
    ctx: &Context,
) -> Result<Option<String>> {
    if clauses.len() != 2 {
        return Ok(None);
    }

    let p0 = classify_bool_pattern(&clauses[0].pattern);
    let p1 = classify_bool_pattern(&clauses[1].pattern);

    // `case x { True -> a; False -> b }` → `if x { a } else { b }`.
    let condition = match (p0, p1) {
        (BoolPattern::True, BoolPattern::False) => expr_to_rust_ctx(subject, false, ctx)?,
        (BoolPattern::False, BoolPattern::True) => {
            format!("!({})", expr_to_rust_ctx(subject, false, ctx)?)
        }
        (BoolPattern::True, BoolPattern::Discard) | (BoolPattern::Discard, BoolPattern::True) => {
            expr_to_rust_ctx(subject, false, ctx)?
        }
        (BoolPattern::False, BoolPattern::Discard) | (BoolPattern::Discard, BoolPattern::False) => {
            format!("!({})", expr_to_rust_ctx(subject, false, ctx)?)
        }
        _ => return Ok(None),
    };

    let then = expr_to_rust_ctx(&clauses[0].then, expected_string, ctx)?;
    let otherwise = expr_to_rust_ctx(&clauses[1].then, expected_string, ctx)?;

    let mut out = Emitter::new();
    out.push_line(format!("if {condition} {{"));
    out.push_line_indented(then);
    out.push_line("} else {");
    out.push_line_indented(otherwise);
    out.push_line("}");
    Ok(Some(out.finish()))
}

enum BoolPattern {
    True,
    False,
    Discard,
    NotBool,
}

fn classify_bool_pattern(patterns: &MultiPattern<()>) -> BoolPattern {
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

/// Render a `case` clause guard (`pattern if guard -> ...`).
fn guard_to_rust(guard: &gleam_core::ast::ClauseGuard<()>, ctx: &Context) -> Result<String> {
    use gleam_core::ast::ClauseGuard;
    match guard {
        ClauseGuard::Var { name, .. } => Ok(var_to_rust(name, ctx)),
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
        ClauseGuard::Constant(constant) => constant_to_rust(constant, ctx),
        ClauseGuard::TupleIndex { index, tuple, .. } => {
            Ok(format!("{}.{index}", guard_to_rust(tuple, ctx)?))
        }
        ClauseGuard::FieldAccess {
            label, container, ..
        } => Ok(format!("{}.{label}", guard_to_rust(container, ctx)?)),
        ClauseGuard::Block { value, .. } => guard_to_rust(value, ctx),
        ClauseGuard::ModuleSelect {
            module_name, label, ..
        } => Ok(format!("{module_name}::{label}")),
        other => bail!("guard not supported in Milestone 1: {other:?}"),
    }
}

/// Render a constant (guard literal, module constant value).
fn constant_to_rust(constant: &gleam_core::ast::Constant<()>, ctx: &Context) -> Result<String> {
    use gleam_core::ast::Constant;
    match constant {
        Constant::Int { value, .. } => Ok(format!("{value}i64")),
        Constant::Float { value, .. } => Ok(value.to_string()),
        Constant::String { value, .. } => Ok(escape_string(value)),
        Constant::Var { name, .. } => Ok(var_to_rust(name, ctx)),
        Constant::Record {
            name, arguments, ..
        } => {
            let path = match ctx.constructors.get(name.as_str()) {
                Some(ConstructorRef::Struct { type_name, .. }) => type_name.clone(),
                Some(ConstructorRef::Variant {
                    type_name, variant, ..
                }) => format!("{type_name}::{variant}"),
                None => name.to_string(),
            };
            match arguments {
                Some(arguments) => {
                    let args = arguments
                        .iter()
                        .map(|arg| constant_to_rust(&arg.value, ctx))
                        .collect::<Result<Vec<_>>>()?;
                    Ok(format!("{path}({})", args.join(", ")))
                }
                None => Ok(path),
            }
        }
        Constant::Tuple { elements, .. } => {
            let items = elements
                .iter()
                .map(|element| constant_to_rust(element, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
        Constant::List { elements, tail, .. } => {
            let items = elements
                .iter()
                .map(|element| constant_to_rust(element, ctx))
                .collect::<Result<Vec<_>>>()?;
            let rest = match tail {
                Some(tail) => {
                    let inner = constant_to_rust(tail, ctx)?;
                    format!(", {inner}")
                }
                None => String::new(),
            };
            Ok(format!("vec![{}]{rest}", items.join(", ")))
        }
        other => bail!("constant not supported in Milestone 1: {other:?}"),
    }
}

fn pattern_to_rust(pattern: &Pattern<()>, ctx: &Context) -> Result<String> {
    match pattern {
        Pattern::Int { value, .. } => Ok(format!("{value}i64")),
        Pattern::Float { value, .. } => Ok(value.to_string()),
        Pattern::String { value, .. } => Ok(escape_string(value)),
        Pattern::Variable { name, .. } => Ok(name.to_string()),
        Pattern::Discard { .. } => Ok("_".to_string()),
        Pattern::Assign { name, pattern, .. } => {
            Ok(format!("{name} @ {}", pattern_to_rust(pattern, ctx)?))
        }
        Pattern::Tuple { elements, .. } => {
            let items = elements
                .iter()
                .map(|p| pattern_to_rust(p, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
        Pattern::List { elements, tail, .. } => {
            let items = elements
                .iter()
                .map(|p| pattern_to_rust(p, ctx))
                .collect::<Result<Vec<_>>>()?;
            let rest = match tail {
                Some(tail) => {
                    let inner = pattern_to_rust(&tail.pattern, ctx)?;
                    format!(", ..{inner}")
                }
                None => String::new(),
            };
            Ok(format!("[{}]{rest}", items.join(", ")))
        }
        Pattern::Constructor {
            name, arguments, ..
        } => {
            // The prelude Bool constructors are emitted as Rust booleans.
            if let Some(prelude) = prelude_constructor(name) {
                if arguments.is_empty() {
                    return Ok(prelude.to_string());
                }
                let args = arguments
                    .iter()
                    .map(|arg| pattern_to_rust(&arg.value, ctx))
                    .collect::<Result<Vec<_>>>()?;
                return Ok(format!("{prelude}({})", args.join(", ")));
            }

            let args = arguments
                .iter()
                .map(|arg| pattern_to_rust(&arg.value, ctx))
                .collect::<Result<Vec<_>>>()?;

            let path = match ctx.constructors.get(name.as_str()) {
                Some(ConstructorRef::Struct { type_name, .. }) => type_name.clone(),
                Some(ConstructorRef::Variant {
                    type_name, variant, ..
                }) => format!("{type_name}::{variant}"),
                None => name.to_string(),
            };

            // Labeled arguments become struct-style patterns: `User { id }`.
            if arguments.iter().any(|arg| arg.label.is_some()) {
                let named = arguments
                    .iter()
                    .filter(|arg| arg.label.is_some())
                    .map(|arg| {
                        let label = arg.label.as_ref().expect("filtered above");
                        Ok(format!("{label}: {}", pattern_to_rust(&arg.value, ctx)?))
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(format!("{path} {{ {} }}", named.join(", ")))
            } else if args.is_empty() {
                Ok(path)
            } else {
                Ok(format!("{path}({})", args.join(", ")))
            }
        }
        other => bail!("pattern not supported in Milestone 1: {other:?}"),
    }
}

fn type_to_rust(ty: &TypeAst, params: &HashMap<String, String>) -> Result<String> {
    match ty {
        TypeAst::Constructor(TypeAstConstructor {
            name, arguments, ..
        }) => {
            let type_name = match name {
                TypeAstConstructorName::Unqualified { name, .. } => name.as_str(),
                TypeAstConstructorName::Qualified { .. } => {
                    bail!("qualified types are not supported in Milestone 1")
                }
            };
            let args = arguments
                .iter()
                .map(|a| type_to_rust(a, params))
                .collect::<Result<Vec<_>>>()?;

            let (base, arity) = match type_name {
                "Int" => ("i64", 0),
                "Float" => ("f64", 0),
                "String" => ("String", 0),
                "Bool" => ("bool", 0),
                "Nil" => ("()", 0),
                "List" => ("Vec", 1),
                "Result" => ("Result", 2),
                "Option" => ("Option", 1),
                other => (other, arguments.len()),
            };

            if args.len() != arity {
                bail!(
                    "type `{type_name}` expects {arity} argument(s), got {}",
                    args.len()
                );
            }
            if args.is_empty() {
                Ok(base.to_string())
            } else {
                Ok(format!("{base}<{}>", args.join(", ")))
            }
        }
        TypeAst::Var(var) => match params.get(var.name.as_str()) {
            Some(generic) => Ok(generic.clone()),
            None => bail!(
                "type parameter `{}` is not declared; \
                 generic functions are not supported in Milestone 1",
                var.name
            ),
        },
        TypeAst::Tuple(tuple) => {
            let elements = tuple
                .elements
                .iter()
                .map(|element| type_to_rust(element, params))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", elements.join(", ")))
        }
        other => bail!("type not supported in Milestone 1: {other:?}"),
    }
}

/// True when the type annotation is the prelude `String` type.
fn is_string_type(ty: &TypeAst) -> bool {
    matches!(
        ty,
        TypeAst::Constructor(TypeAstConstructor {
            name: TypeAstConstructorName::Unqualified { name, .. },
            arguments,
            ..
        }) if name == "String" && arguments.is_empty()
    )
}

/// `Var` expressions: prelude constructors become Rust values, constructors of
/// local types become qualified (`Color::Red`), anything else is a variable.
fn var_to_rust(name: &str, ctx: &Context) -> String {
    // A module's own constructor shadows the prelude's of the same name
    // (`pub type Answer { Yes No Some Ok }`), as in Gleam.
    if let Some(ref_) = ctx.constructors.get(name) {
        return match ref_ {
            ConstructorRef::Struct { type_name, .. } => type_name.clone(),
            ConstructorRef::Variant {
                type_name, variant, ..
            } => format!("{type_name}::{variant}"),
        };
    }
    if let Some(prelude) = prelude_constructor(name) {
        return prelude.to_string();
    }
    rust_ident(name)
}

/// A Gleam name as a Rust identifier: names that are Rust keywords but legal
/// in Gleam (`try`, `match`, `loop`, `ref`, ...) become raw identifiers
/// (`r#try`); the few that cannot be raw (`self`, `super`, `crate`, `Self`)
/// get a trailing underscore.
pub(crate) fn rust_ident(name: &str) -> String {
    const RAW: &[&str] = &[
        "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do",
        "dyn", "else", "enum", "extern", "final", "fn", "for", "gen", "if", "impl", "in", "loop",
        "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return",
        "static", "struct", "trait", "try", "typeof", "unsafe", "unsized", "use", "virtual",
        "where", "while", "yield",
    ];
    if RAW.contains(&name) {
        format!("r#{name}")
    } else if matches!(name, "self" | "super" | "crate" | "Self") {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

/// Escape a Gleam string literal body as a Rust string literal body.
pub(crate) fn escape_string(value: &str) -> String {
    // gleam-core keeps escapes raw (`\n` stays two chars). Gleam's escapes
    // are Rust's (`\n`, `\r`, `\t`, `\"`, `\\`, `\u{..}`) but for `\f`,
    // which Rust lacks and is written `\u{0C}`. A line break typed inside
    // the literal is written `\n` (and `\r`), because the emitter indents
    // every line it writes, which would add spaces to the string.
    let mut escaped = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('f') => escaped.push_str("\\u{0C}"),
                Some(next) => {
                    escaped.push('\\');
                    escaped.push(next);
                }
                None => escaped.push_str("\\\\"),
            },
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            _ => escaped.push(c),
        }
    }
    format!("\"{escaped}\"")
}

/// The text a Gleam string literal stands for, with its escapes (kept raw
/// by gleam-core) decoded: `\n`, `\r`, `\t`, `\f`, `\"`, `\\` and
/// `\u{..}`. `None` for any other escape.
pub(crate) fn unescape_string(value: &str) -> Option<String> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'f' => out.push('\u{0C}'),
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            'u' => {
                if chars.next()? != '{' {
                    return None;
                }
                let hex: String = chars.by_ref().take_while(|&c| c != '}').collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

fn variant_name(expr: &UntypedExpr) -> String {
    match expr {
        UntypedExpr::Int { .. } => "Int",
        UntypedExpr::Float { .. } => "Float",
        UntypedExpr::String { .. } => "String",
        UntypedExpr::Block { .. } => "Block",
        UntypedExpr::Var { .. } => "Var",
        UntypedExpr::Fn { .. } => "Fn",
        UntypedExpr::List { .. } => "List",
        UntypedExpr::Call { .. } => "Call",
        UntypedExpr::BinOp { .. } => "BinOp",
        UntypedExpr::PipeLine { .. } => "PipeLine",
        UntypedExpr::Case { .. } => "Case",
        UntypedExpr::FieldAccess { .. } => "FieldAccess",
        UntypedExpr::Tuple { .. } => "Tuple",
        UntypedExpr::TupleIndex { .. } => "TupleIndex",
        UntypedExpr::Todo { .. } => "Todo",
        UntypedExpr::Panic { .. } => "Panic",
        UntypedExpr::Echo { .. } => "Echo",
        UntypedExpr::BitArray { .. } => "BitArray",
        UntypedExpr::RecordUpdate { .. } => "RecordUpdate",
        UntypedExpr::NegateBool { .. } => "NegateBool",
        UntypedExpr::NegateInt { .. } => "NegateInt",
    }
    .to_string()
}

/// A small indentation-aware source buffer.
pub(crate) struct Emitter {
    output: String,
    depth: std::rc::Rc<std::cell::Cell<usize>>,
}

impl Emitter {
    pub(crate) fn new() -> Self {
        Self {
            output: String::new(),
            depth: std::rc::Rc::new(std::cell::Cell::new(0)),
        }
    }

    pub(crate) fn push_line(&mut self, line: impl AsRef<str>) {
        let indent = "    ".repeat(self.depth.get());
        let body = line
            .as_ref()
            .strip_suffix('\n')
            .unwrap_or_else(|| line.as_ref());
        let mut first = true;
        for part in body.split('\n') {
            if !first {
                self.output.push('\n');
            }
            if !part.is_empty() {
                self.output.push_str(&indent);
                self.output.push_str(part);
            }
            first = false;
        }
        self.output.push('\n');
    }

    pub(crate) fn push_line_indented(&mut self, line: impl AsRef<str>) {
        for _ in 0..(self.depth.get() + 1) {
            self.output.push_str("    ");
        }
        self.output.push_str(line.as_ref());
        self.output.push('\n');
    }

    pub(crate) fn newline(&mut self) {
        self.output.push('\n');
    }

    pub(crate) fn indent(&self) -> IndentGuard {
        self.depth.set(self.depth.get() + 1);
        IndentGuard {
            depth: std::rc::Rc::clone(&self.depth),
        }
    }

    pub(crate) fn finish(self) -> String {
        self.output
    }

    /// Like [`finish`](Self::finish) but without the trailing newline, for
    /// expressions embedded inside another line (e.g. a closure argument).
    pub(crate) fn finish_inline(self) -> String {
        self.output
            .strip_suffix('\n')
            .unwrap_or(&self.output)
            .to_string()
    }
}

struct IndentGuard {
    depth: std::rc::Rc<std::cell::Cell<usize>>,
}

impl Drop for IndentGuard {
    fn drop(&mut self) {
        self.depth.set(self.depth.get() - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use camino::Utf8PathBuf;
    use gleam_core::parse::parse_module;
    use gleam_core::warning::WarningEmitter;

    fn compile(src: &str) -> Result<String> {
        let path = Utf8PathBuf::from("test.gleam");
        let parsed = parse_module(path, src, &WarningEmitter::null()).unwrap();
        generate_module(&parsed.module)
    }

    #[test]
    fn generates_function_with_arithmetic() {
        let code = compile(
            r#"
pub fn add(a: Int, b: Int) -> Int {
  a + b
}
"#,
        )
        .unwrap();
        assert_eq!(
            code,
            "pub fn add(\n    a: i64,\n    b: i64\n) -> i64 {\n    a + b\n}\n"
        );
    }

    #[test]
    fn generates_let_binding_and_string_concat() {
        let code = compile(
            r#"
pub fn greet(name: String) -> String {
  let greeting = "Hello, " <> name
  greeting <> "!"
}
"#,
        )
        .unwrap();
        let expected = "pub fn greet(\n    name: String\n) -> String {\n    let greeting = format!(\"{}{}\", \"Hello, \", name);\n    format!(\"{}{}\", greeting, \"!\")\n}\n";
        assert_eq!(code, expected);
    }

    #[test]
    fn generates_bool_case_as_if_else() {
        let code = compile(
            r#"
pub fn sign(n: Int) -> String {
  case n > 0 {
    True -> "positive"
    False -> "non-positive"
  }
}
"#,
        )
        .unwrap();
        let expected = "pub fn sign(\n    n: i64\n) -> String {\n    if n > 0i64 {\n        \"positive\".to_string()\n    } else {\n        \"non-positive\".to_string()\n    }\n}\n";
        assert_eq!(code, expected);
    }

    #[test]
    fn rejects_missing_annotation() {
        let err = compile("pub fn add(a: Int, b) -> Int { a + b }").unwrap_err();
        assert!(err.to_string().contains("missing a type annotation"));
    }

    #[test]
    fn handles_bool_literals_and_negation() {
        let code = compile(
            r#"
pub fn flip(b: Bool) -> Bool {
  !b
}
"#,
        )
        .unwrap();
        assert_eq!(code, "pub fn flip(\n    b: bool\n) -> bool {\n    !b\n}\n");
    }

    #[test]
    fn handles_radix_and_underscored_integers() {
        let code = compile(
            r#"
pub fn mask() -> Int {
  0xFF
}

pub fn thousand() -> Int {
  1_000
}
"#,
        )
        .unwrap();
        assert!(code.contains("0xFFi64"));
        assert!(code.contains("1_000i64"));
    }

    #[test]
    fn generates_enum_and_match() {
        let code = compile(
            r##"
pub type Color {
  Red
  Green
}

pub fn hex(color: Color) -> String {
  case color {
    Red -> "#f00"
    Green -> "#0f0"
  }
}
"##,
        )
        .unwrap();
        assert_eq!(
            code,
            "pub enum Color {\n    Red,\n    Green,\n}\n\npub fn hex(\n    color: Color\n) -> String {\n    match color {\n        Color::Red => \"#f00\".to_string(),\n        Color::Green => \"#0f0\".to_string(),\n    }\n}\n"
        );
    }

    #[test]
    fn generates_struct_with_named_construction_and_field_access() {
        let code = compile(
            r#"
pub type User {
  User(id: Int, name: String)
}

pub fn rename(user: User, new_name: String) -> User {
  User(id: user.id, name: new_name)
}
"#,
        )
        .unwrap();
        assert_eq!(
            code,
            "pub struct User {\n    pub id: i64,\n    pub name: String,\n}\n\npub fn rename(\n    user: User,\n    new_name: String\n) -> User {\n    User { id: user.id, name: new_name }\n}\n"
        );
    }

    #[test]
    fn generates_generic_type() {
        let code = compile(
            r#"
pub type Box(a) {
  Box(value: a)
}

pub fn double(boxed: Box(Int)) -> Box(Int) {
  Box(value: boxed.value * 2)
}
"#,
        )
        .unwrap();
        assert_eq!(
            code,
            "pub struct Box<T> {\n    pub value: T,\n}\n\npub fn double(\n    boxed: Box<i64>\n) -> Box<i64> {\n    Box { value: boxed.value * 2i64 }\n}\n"
        );
    }

    #[test]
    fn matches_enum_variant_with_data() {
        let code = compile(
            r#"
pub type Shape {
  Circle(Float)
  Rectangle(Float, Float)
}

pub fn area(shape: Shape) -> Float {
  case shape {
    Circle(radius) -> 3.14 *. radius
    Rectangle(w, h) -> w *. h
  }
}
"#,
        )
        .unwrap();
        assert_eq!(
            code,
            "pub enum Shape {\n    Circle(f64),\n    Rectangle(f64, f64),\n}\n\npub fn area(\n    shape: Shape\n) -> f64 {\n    match shape {\n        Shape::Circle(radius) => { let __f: f64 = 3.14 * radius; if __f.is_finite() { __f } else { panic!(\"float overflow: the result is too large for a Float\") } },\n        Shape::Rectangle(w, h) => { let __f: f64 = w * h; if __f.is_finite() { __f } else { panic!(\"float overflow: the result is too large for a Float\") } },\n    }\n}\n"
        );
    }

    #[test]
    fn generates_pipeline() {
        let code = compile(
            r#"
pub fn double(x: Int) -> Int {
  x * 2
}

pub fn chain(x: Int) -> Int {
  x |> double |> add(10)
}
"#,
        )
        .unwrap();
        assert!(code.contains("add(10i64, double(x))"));
    }

    #[test]
    fn generates_guards() {
        let code = compile(
            r#"
pub fn classify(n: Int) -> String {
  case n {
    x if x > 0 -> "positive"
    x if x < 0 -> "negative"
    _ -> "zero"
  }
}
"#,
        )
        .unwrap();
        assert_eq!(
            code,
            "pub fn classify(\n    n: i64\n) -> String {\n    match n {\n        x if x > 0i64 => \"positive\".to_string(),\n        x if x < 0i64 => \"negative\".to_string(),\n        _ => \"zero\".to_string(),\n    }\n}\n"
        );
    }

    #[test]
    fn handles_todo_and_panic() {
        let code = compile(
            r#"
pub fn not_implemented() -> Int {
  todo
}

pub fn crash() -> Int {
  panic as "boom"
}
"#,
        )
        .unwrap();
        assert!(code.contains("todo!()"));
        assert!(code.contains("panic!(\"boom\")"));
    }

    #[test]
    fn generates_module_constants() {
        let code = compile(
            r#"
pub const answer: Int = 42
pub const greeting: String = "hi"
"#,
        )
        .unwrap();
        assert_eq!(
            code,
            "pub const answer: i64 = 42i64;\n\npub const greeting: &'static str = \"hi\";\n"
        );
    }
}
