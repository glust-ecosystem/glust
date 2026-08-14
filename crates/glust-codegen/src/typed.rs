//! Milestone 2: type-driven code generation from the typed AST.
//!
//! Walks `TypedModule` (produced by gleam-core's `infer_module`) and emits
//! idiomatic Rust. Unlike the Milestone 1 untyped backend this has exact
//! types on every node, so unannotated functions work and `String` coercion
//! never needs a heuristic hint. `use` also arrives here pre-desugared into a
//! `Call` whose final argument is an `Fn` closure.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{bail, Result};
use gleam_core::ast::{
    BinOp, CallArg, ClauseGuard, Constant, MultiPattern, Pattern, Publicity, Statement, TypedExpr,
    TypedFunction, TypedModule, TypedStatement,
};
use gleam_core::type_::{Type, TypeVar};

use crate::{binop_symbol, escape_string, var_to_rust, ConstructorRef, Context, Emitter};

/// Generate Rust source for a fully typed Gleam module.
pub fn generate_typed_module(module: &TypedModule) -> Result<String> {
    let ctx = Context::from_typed(
        &module.definitions.imports,
        &module.definitions.custom_types,
    );

    let mut out = Emitter::new();

    for ty in &module.definitions.custom_types {
        generate_custom_type(&mut out, ty)?;
        out.newline();
    }

    for constant in &module.definitions.constants {
        generate_constant(&mut out, constant, &ctx)?;
        out.newline();
    }

    for function in &module.definitions.functions {
        generate_function(&mut out, function, &ctx)?;
        out.newline();
    }

    Ok(out.finish())
}

fn generate_custom_type(out: &mut Emitter, ty: &gleam_core::ast::TypedCustomType) -> Result<()> {
    let publicity = match ty.publicity {
        Publicity::Public => "pub ",
        Publicity::Private | Publicity::Internal { .. } => "",
    };

    let params = typed_params(&ty.typed_parameters);
    let generic = if params.is_empty() {
        String::new()
    } else {
        format!(
            "<{}>",
            params.values().cloned().collect::<Vec<_>>().join(", ")
        )
    };

    // `type User { User(id: Int, name: String) }` → a Rust struct.
    if let [constructor] = ty.constructors.as_slice() {
        if !constructor.arguments.is_empty() {
            out.push_line(format!("{publicity}struct {}{generic} {{", ty.name));
            {
                let _indent = out.indent();
                for arg in &constructor.arguments {
                    let (label, ty) = labelled_arg_type(arg, &params)?;
                    out.push_line(format!("{publicity}{label}: {ty},"));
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
            let fields = constructor
                .arguments
                .iter()
                .map(|arg| rust_type_params(&arg.type_, &params))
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
    let publicity = match constant.publicity {
        Publicity::Public => "pub ",
        Publicity::Private | Publicity::Internal { .. } => "",
    };

    // Gleam strings are immutable and `const` cannot own a `String` in Rust,
    // so a String constant becomes a `&'static str`.
    let code = constant_to_rust(&constant.value, ctx)?;
    if is_string_constant(&constant.value) {
        out.push_line(format!(
            "{publicity}const {}: &'static str = {code};",
            constant.name
        ));
    } else {
        out.push_line(format!("{publicity}const {} = {code};", constant.name));
    }
    Ok(())
}

fn generate_function(out: &mut Emitter, function: &TypedFunction, ctx: &Context) -> Result<()> {
    let publicity = match function.publicity {
        Publicity::Public => "pub ",
        Publicity::Private | Publicity::Internal { .. } => "",
    };
    let name = function
        .name
        .as_ref()
        .map(|(_, n)| n.to_string())
        .unwrap_or_default();

    // Generic type variables are renamed `T`, `U`, ... in order of first
    // appearance while rendering the signature, and the same map is reused for
    // the body so closure argument types stay consistent.
    let mut generics = HashMap::new();

    let args = function
        .arguments
        .iter()
        .map(|arg| {
            let name = arg
                .get_variable_name()
                .map(|n| n.to_string())
                .unwrap_or_else(|| "_".to_string());
            let ty = rust_type(&arg.type_, &mut generics, true)?;
            Ok(format!("{name}: {ty}"))
        })
        .collect::<Result<Vec<_>>>()?;

    let return_ty = rust_type(&function.return_type, &mut generics, false)?;

    out.push_line(format!(
        "{publicity}fn {name}({}) -> {return_ty} {{",
        args.join(", ")
    ));
    {
        let _indent = out.indent();
        emit_statements(out, &function.body, &mut generics, ctx)?;
    }
    out.push_line("}");
    Ok(())
}

fn emit_statements(
    out: &mut Emitter,
    statements: &[TypedStatement],
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<()> {
    let last = statements.len().saturating_sub(1);
    for (i, statement) in statements.iter().enumerate() {
        match statement {
            Statement::Expression(expr) => {
                let code = expr_to_rust(expr, generics, ctx)?;
                let sep = if i == last { "" } else { ";" };
                out.push_line(format!("{code}{sep}"));
            }
            Statement::Assignment(assignment) => {
                let pattern = pattern_to_rust(&assignment.pattern, ctx)?;
                let value = expr_to_rust(&assignment.value, generics, ctx)?;
                let sep = if i == last { "" } else { ";" };
                out.push_line(format!("let {pattern} = {value}{sep}"));
            }
            Statement::Use(use_) => {
                // In the typed AST `use` is already desugared into a call whose
                // last argument is an `Fn` closure holding the rest of the block.
                let TypedExpr::Call { fun, arguments, .. } = use_.call.as_ref() else {
                    bail!("unexpected `use` shape: expected a function call");
                };
                let code = render_call(fun, arguments, generics, ctx)?;
                let sep = if i == last { "" } else { ";" };
                out.push_line(format!("{code}{sep}"));
            }
            Statement::Assert(_) => {
                bail!("`let assert` is not supported in Milestone 2 yet")
            }
        }
    }
    Ok(())
}

fn expr_to_rust(
    expr: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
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
        TypedExpr::Var { name, .. } => Ok(var_to_rust(name, ctx)),
        TypedExpr::Block { statements, .. } => {
            let mut out = Emitter::new();
            out.push_line("{");
            {
                let _indent = out.indent();
                emit_statements(&mut out, statements, generics, ctx)?;
            }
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
                let first = expr_to_rust(&first_value.value, generics, ctx)?;
                out.push_line(format!("let {} = {first};", first_value.name));
                for (assignment, _) in assignments {
                    let value = expr_to_rust(&assignment.value, generics, ctx)?;
                    out.push_line(format!("let {} = {value};", assignment.name));
                }
                let tail = expr_to_rust(finally, generics, ctx)?;
                out.push_line(tail);
            }
            out.push_line("}");
            Ok(out.finish_inline())
        }
        TypedExpr::Fn {
            arguments, body, ..
        } => {
            let params = arguments
                .iter()
                .map(|arg| {
                    let name = arg
                        .get_variable_name()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "_".to_string());
                    let ty = rust_type(&arg.type_, generics, false)?;
                    Ok(format!("{name}: {ty}"))
                })
                .collect::<Result<Vec<_>>>()?;
            let mut out = Emitter::new();
            out.push_line(format!("|{}| {{", params.join(", ")));
            {
                let _indent = out.indent();
                emit_statements(&mut out, body, generics, ctx)?;
            }
            out.push_line("}");
            Ok(out.finish_inline())
        }
        TypedExpr::List { elements, tail, .. } => {
            if tail.is_some() {
                bail!("list cons `[head, ..tail]` is not supported yet");
            }
            let items = elements
                .iter()
                .map(|e| expr_to_rust(e, generics, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("vec![{}]", items.join(", ")))
        }
        TypedExpr::Call { fun, arguments, .. } => render_call(fun, arguments, generics, ctx),
        TypedExpr::BinOp {
            operator,
            left,
            right,
            ..
        } => binop_to_rust(operator, left, right, generics, ctx),
        TypedExpr::Case {
            subjects, clauses, ..
        } => {
            if subjects.len() != 1 {
                bail!("multi-subject `case` is not supported yet");
            }
            case_to_rust(&subjects[0], clauses, generics, ctx)
        }
        TypedExpr::RecordAccess { label, record, .. } => {
            Ok(format!("{}.{label}", expr_to_rust(record, generics, ctx)?))
        }
        TypedExpr::PositionalAccess { index, record, .. } => {
            Ok(format!("{}.{index}", expr_to_rust(record, generics, ctx)?))
        }
        TypedExpr::ModuleSelect {
            module_alias,
            label,
            ..
        } => Ok(format!("{module_alias}::{label}")),
        TypedExpr::Tuple { elements, .. } => {
            let items = elements
                .iter()
                .map(|e| expr_to_rust(e, generics, ctx))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
        TypedExpr::TupleIndex { index, tuple, .. } => {
            Ok(format!("{}.{index}", expr_to_rust(tuple, generics, ctx)?))
        }
        TypedExpr::Todo { message, .. } => match message {
            Some(boxed) => {
                if let TypedExpr::String { value, .. } = boxed.as_ref() {
                    Ok(format!("todo!({})", escape_string(value)))
                } else {
                    bail!("dynamic `todo` messages are not supported yet")
                }
            }
            None => Ok("todo!()".to_string()),
        },
        TypedExpr::Panic { message, .. } => match message {
            Some(message) => Ok(format!("panic!({})", expr_to_rust(message, generics, ctx)?)),
            None => Ok("panic!()".to_string()),
        },
        TypedExpr::Echo {
            expression,
            message,
            ..
        } => {
            let text = match message {
                Some(boxed) => {
                    if let TypedExpr::String { value, .. } = boxed.as_ref() {
                        format!(" {}", value)
                    } else {
                        bail!("dynamic `echo` messages are not supported yet")
                    }
                }
                None => String::new(),
            };
            match expression {
                Some(expr) => {
                    let value = expr_to_rust(expr, generics, ctx)?;
                    Ok(format!(
                        "{{\nlet __echo = {value};\neprintln!(\"__echo = {{__echo:?}}{text}\");\n__echo\n}}"
                    ))
                }
                None => Ok(format!("{{\neprintln!(\"{text}\");\n}}")),
            }
        }
        TypedExpr::RecordUpdate {
            updated_record,
            updated_record_assigned_name,
            constructor,
            arguments,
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
                    out.push_line(format!("let {name} = {record};"));
                    let call = render_call(constructor, arguments, generics, ctx)?;
                    out.push_line(call);
                }
                out.push_line("}");
                Ok(out.finish_inline())
            }
            None => render_call(constructor, arguments, generics, ctx),
        },
        TypedExpr::NegateBool { value, .. } => {
            Ok(format!("!({})", expr_to_rust(value, generics, ctx)?))
        }
        TypedExpr::NegateInt { value, .. } => {
            Ok(format!("-({})", expr_to_rust(value, generics, ctx)?))
        }
        TypedExpr::BitArray { .. } => bail!("bit arrays are not supported yet"),
        TypedExpr::Invalid { .. } => {
            bail!("invalid expression should never reach code generation")
        }
    }
}

fn render_call(
    fun: &TypedExpr,
    arguments: &[CallArg<TypedExpr>],
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    // Constructor calls: `User(id: 5)`, `Green(5)`, `Ok(value)`.
    if let TypedExpr::Var { name, .. } = fun {
        if let Some(prelude) = prelude_constructor(name) {
            let args = arguments
                .iter()
                .map(|arg| expr_to_rust(&arg.value, generics, ctx))
                .collect::<Result<Vec<_>>>()?;
            return Ok(format!("{prelude}({})", args.join(", ")));
        }
        if let Some(ref_) = ctx.constructors.get(name.as_str()) {
            return constructor_call_to_rust(ref_, arguments, generics, ctx);
        }
    }

    let fun = expr_to_rust(fun, generics, ctx)?;
    let args = arguments
        .iter()
        .map(|arg| expr_to_rust(&arg.value, generics, ctx))
        .collect::<Result<Vec<_>>>()?;
    Ok(format!("{fun}({})", args.join(", ")))
}

fn constructor_call_to_rust(
    ref_: &ConstructorRef,
    arguments: &[CallArg<TypedExpr>],
    generics: &mut HashMap<u64, String>,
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

    if arguments.iter().all(|arg| arg.label.is_none()) {
        let args = arguments
            .iter()
            .map(|arg| expr_to_rust(&arg.value, generics, ctx))
            .collect::<Result<Vec<_>>>()?;
        return Ok(format!("{path}({})", args.join(", ")));
    }

    let named = arguments
        .iter()
        .filter(|arg| arg.label.is_some())
        .map(|arg| {
            let label = arg.label.as_ref().expect("filtered above");
            let code = expr_to_rust(&arg.value, generics, ctx)?;
            Ok(format!("{label}: {code}"))
        })
        .collect::<Result<Vec<_>>>()?;

    if fields.iter().any(|f| f.is_some()) {
        Ok(format!("{path} {{ {} }}", named.join(", ")))
    } else {
        Ok(format!("{path}({})", named.join(", ")))
    }
}

fn binop_to_rust(
    operator: &BinOp,
    left: &TypedExpr,
    right: &TypedExpr,
    generics: &mut HashMap<u64, String>,
    ctx: &Context,
) -> Result<String> {
    if matches!(operator, BinOp::Concatenate) {
        return concatenate_to_rust(left, right, generics, ctx);
    }

    let left = expr_to_rust(left, generics, ctx)?;
    let right = expr_to_rust(right, generics, ctx)?;
    Ok(format!("{left} {} {right}", binop_symbol(operator)))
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
    let subject = expr_to_rust(subject, generics, ctx)?;
    out.push_line(format!("match {subject} {{"));
    {
        let _indent = out.indent();
        for clause in clauses {
            let pattern = pattern_to_rust(&clause.pattern[0], ctx)?;
            let guard = match &clause.guard {
                Some(guard) => format!(" if {}", guard_to_rust(guard, ctx)?),
                None => String::new(),
            };
            let then = expr_to_rust(&clause.then, generics, ctx)?;
            out.push_line(format!("{pattern}{guard} => {then},"));
        }
    }
    out.push_line("}");
    Ok(out.finish_inline())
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

    let then = expr_to_rust(&clauses[0].then, generics, ctx)?;
    let otherwise = expr_to_rust(&clauses[1].then, generics, ctx)?;

    let mut out = Emitter::new();
    out.push_line(format!("if {condition} {{"));
    out.push_line_indented(then);
    out.push_line("} else {");
    out.push_line_indented(otherwise);
    out.push_line("}");
    Ok(Some(out.finish_inline()))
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

fn pattern_to_rust(pattern: &Pattern<Arc<Type>>, ctx: &Context) -> Result<String> {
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
        other => bail!("pattern not supported in Milestone 2: {other:?}"),
    }
}

fn guard_to_rust(guard: &ClauseGuard<Arc<Type>>, ctx: &Context) -> Result<String> {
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
            Ok(format!("{left} {} {right}", binop_symbol(operator)))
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
            module_alias,
            label,
            ..
        } => Ok(format!("{module_alias}::{label}")),
        other => bail!("guard not supported in Milestone 2: {other:?}"),
    }
}

fn constant_to_rust(constant: &Constant<Arc<Type>>, ctx: &Context) -> Result<String> {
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
        Constant::BitArray { .. } => bail!("bit array constants are not supported yet"),
        Constant::RecordUpdate { .. } => bail!("record update constants are not supported yet"),
        Constant::BinaryOperator { .. } => bail!("binary operator constants are not supported yet"),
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

/// Prelude constructors that map to Rust's std types directly.
fn prelude_constructor(name: &str) -> Option<&'static str> {
    match name {
        "True" => Some("true"),
        "False" => Some("false"),
        "Ok" => Some("Ok"),
        "Error" => Some("Err"),
        "Some" => Some("Some"),
        "None" => Some("None"),
        _ => None,
    }
}

/// Whether a `Constant` is a String (used for the `&'static str` const rule).
fn is_string_constant(constant: &Constant<Arc<Type>>) -> bool {
    matches!(constant, Constant::String { .. })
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
) -> Result<(String, String)> {
    let label = arg
        .label
        .as_ref()
        .map(|(_, name)| name.to_string())
        .ok_or_else(|| anyhow::anyhow!("unlabelled struct field is not supported"))?;
    let ty = rust_type_params(&arg.type_, generics)?;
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

/// Render a `Type` as a Rust type annotation, allocating generic letters as
/// they are first encountered. `as_param` marks a top-level function parameter
/// so function types become `impl Fn`, allowing capturing closures.
fn rust_type(ty: &Type, generics: &mut HashMap<u64, String>, as_param: bool) -> Result<String> {
    match ty {
        Type::Named {
            name,
            module,
            arguments,
            ..
        } => {
            let base = match (name.as_str(), module.as_str()) {
                ("Int", "gleam") => "i64",
                ("Float", "gleam") => "f64",
                ("String", "gleam") => "String",
                ("Bool", "gleam") => "bool",
                ("Nil", "gleam") => "()",
                ("List", "gleam") => "Vec",
                ("Result", "gleam") => "Result",
                ("Option", "gleam") => "Option",
                ("BitArray", "gleam") => bail!("bit arrays are not supported yet"),
                // User-defined types; cross-module qualification is a
                // limitation for now.
                (other, _) => other,
            };
            if arguments.is_empty() {
                Ok(base.to_string())
            } else {
                let args = arguments
                    .iter()
                    .map(|a| rust_type(a, generics, false))
                    .collect::<Result<Vec<_>>>()?;
                Ok(format!("{base}<{}>", args.join(", ")))
            }
        }
        Type::Fn {
            arguments, return_, ..
        } => {
            let args = arguments
                .iter()
                .map(|a| rust_type(a, generics, false))
                .collect::<Result<Vec<_>>>()?;
            let ret = rust_type(return_, generics, false)?;
            let head = if as_param { "impl Fn" } else { "fn" };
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
            TypeVar::Link { type_ } => rust_type(type_, generics, as_param),
        },
        Type::Tuple { elements, .. } => {
            let items = elements
                .iter()
                .map(|a| rust_type(a, generics, false))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
    }
}

/// Render a `Type` using a pre-computed generic map (custom type definitions
/// and constants), without allocating new generic letters.
fn rust_type_params(ty: &Type, generics: &HashMap<u64, String>) -> Result<String> {
    match ty {
        Type::Named {
            name,
            module,
            arguments,
            ..
        } => {
            let base = match (name.as_str(), module.as_str()) {
                ("Int", "gleam") => "i64",
                ("Float", "gleam") => "f64",
                ("String", "gleam") => "String",
                ("Bool", "gleam") => "bool",
                ("Nil", "gleam") => "()",
                ("List", "gleam") => "Vec",
                ("Result", "gleam") => "Result",
                ("Option", "gleam") => "Option",
                ("BitArray", "gleam") => bail!("bit arrays are not supported yet"),
                (other, _) => other,
            };
            if arguments.is_empty() {
                Ok(base.to_string())
            } else {
                let args = arguments
                    .iter()
                    .map(|a| rust_type_params(a, generics))
                    .collect::<Result<Vec<_>>>()?;
                Ok(format!("{base}<{}>", args.join(", ")))
            }
        }
        Type::Fn {
            arguments, return_, ..
        } => {
            let args = arguments
                .iter()
                .map(|a| rust_type_params(a, generics))
                .collect::<Result<Vec<_>>>()?;
            let ret = rust_type_params(return_, generics)?;
            Ok(format!("fn({}) -> {ret}", args.join(", ")))
        }
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Generic { id } | TypeVar::Unbound { id } => match generics.get(id) {
                Some(letter) => Ok(letter.clone()),
                None => bail!("generic type variable {id} is not in scope for this definition"),
            },
            TypeVar::Link { type_ } => rust_type_params(type_, generics),
        },
        Type::Tuple { elements, .. } => {
            let items = elements
                .iter()
                .map(|a| rust_type_params(a, generics))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
    }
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
    fn infers_unannotated_signatures() {
        let code = compile("pub fn add(a, b) { a + b }\n");
        assert_eq!(
            code,
            "pub fn add(a: i64, b: i64) -> i64 {\n    a + b\n}\n\n"
        );
    }

    #[test]
    fn coerces_strings_by_type() {
        let code = compile("pub fn sign(n: Int) -> String {\n  case n {\n    0 -> \"zero\"\n    _ -> \"other\"\n  }\n}\n");
        assert!(code.contains("=> \"zero\".to_string()"), "{code}");
    }

    #[test]
    fn desugars_use_into_closure_call() {
        let code = compile(
            "fn with_default(x, default: fn(Int) -> Int) -> Int {\n  default(x)\n}\n\npub fn main() -> Int {\n  use y <- with_default(3)\n  y * 2\n}\n",
        );
        assert!(code.contains("with_default(3i64, |y: i64|"), "{code}");
    }

    #[test]
    fn renders_record_update() {
        let code = compile(
            "pub type User {\n  User(name: String, age: Int)\n}\n\npub fn birthday(user: User) -> User {\n  User(..user, age: user.age + 1)\n}\n",
        );
        assert!(
            code.contains("User { name: user.name, age: user.age + 1i64 }"),
            "{code}"
        );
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
        assert!(code.contains("f: impl Fn(i64) -> i64"), "{code}");
    }

    #[test]
    fn module_constant_string_is_static_str() {
        let code = compile("pub const greeting: String = \"hi\"\n");
        assert!(
            code.contains("pub const greeting: &'static str = \"hi\";"),
            "{code}"
        );
    }
}
