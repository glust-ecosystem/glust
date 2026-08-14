//! Glust Rust Code Generation Backend
//!
//! Walks the upstream Gleam AST and emits idiomatic Rust source text.
//!
//! Milestone 1 operates on the **untyped** AST (`gleam_core::ast::UntypedModule`)
//! for a well-annotated subset of Gleam. The typed path (type-driven codegen)
//! lands in Milestone 2.

use anyhow::{bail, Result};
use gleam_core::ast::{
    Assignment, BinOp, Clause, Definition, MultiPattern, Pattern, Publicity, Statement, TypeAst,
    TypeAstConstructor, TypeAstConstructorName, UntypedExpr, UntypedModule, UntypedStatement,
};

/// Generate Rust source for an entire Gleam module.
///
/// For now all definitions must be fully type-annotated; unannotated
/// parameters and returns are rejected with a clear error.
pub fn generate_module(module: &UntypedModule) -> Result<String> {
    let mut out = Emitter::new();
    let mut first = true;

    for targeted in &module.definitions {
        let def = match &targeted.definition {
            Definition::Function(f) => f,
            // Imports, custom types, aliases and constants land in later milestones.
            Definition::Import(_)
            | Definition::CustomType(_)
            | Definition::TypeAlias(_)
            | Definition::ModuleConstant(_) => continue,
        };

        if !first {
            out.newline();
        }
        first = false;
        generate_function(&mut out, def)?;
    }

    Ok(out.finish())
}

fn generate_function(
    out: &mut Emitter,
    f: &gleam_core::ast::Function<(), UntypedExpr>,
) -> Result<()> {
    let Some((_, name)) = &f.name else {
        bail!("anonymous top-level functions are not supported");
    };

    let publicity = match f.publicity {
        Publicity::Public => "pub ",
        Publicity::Private | Publicity::Internal { .. } => "",
    };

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
            let ty = type_to_rust(annotation)?;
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
    let ret = type_to_rust(return_annotation)?;
    let ret_is_string = is_string_type(return_annotation);

    out.push_line(format!(") -> {ret} {{"));
    {
        let _indent = out.indent();
        emit_statements(out, &f.body, ret_is_string)?;
    }
    out.push_line("}");

    Ok(())
}

fn emit_statements(
    out: &mut Emitter,
    statements: &[UntypedStatement],
    expected_string: bool,
) -> Result<()> {
    let last = statements.len().saturating_sub(1);
    for (i, statement) in statements.iter().enumerate() {
        match statement {
            Statement::Expression(expr) => {
                let code = expr_to_rust_ctx(expr, i == last && expected_string)?;
                // The tail expression of a block/function body has no semicolon.
                let sep = if i == last { "" } else { ";" };
                out.push_line(format!("{code}{sep}"));
            }
            Statement::Assignment(assignment) => {
                emit_assignment(out, assignment, i == last)?;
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
) -> Result<()> {
    let pattern = pattern_to_rust(&assignment.pattern)?;
    let value = expr_to_rust(&assignment.value)?;
    let sep = if is_tail { "" } else { ";" };
    out.push_line(format!("let {pattern} = {value}{sep}"));
    Ok(())
}

/// Convert an expression to Rust, with a hint about whether a `String` is
/// expected (used to coerce string literals to `String`).
fn expr_to_rust_ctx(expr: &UntypedExpr, expected_string: bool) -> Result<String> {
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
        UntypedExpr::Var { name, .. } => Ok(var_to_rust(name)),
        UntypedExpr::Block { statements, .. } => {
            let mut out = Emitter::new();
            out.push_line("{");
            {
                let _indent = out.indent();
                emit_statements(&mut out, statements, expected_string)?;
            }
            out.push_line("}");
            Ok(out.finish())
        }
        UntypedExpr::NegateInt { value, .. } => Ok(format!("-{}", expr_to_rust(value)?)),
        UntypedExpr::NegateBool { value, .. } => Ok(format!("!{}", expr_to_rust(value)?)),
        UntypedExpr::BinOp {
            operator,
            left,
            right,
            ..
        } => binop_to_rust(operator, left, right),
        UntypedExpr::Call { fun, arguments, .. } => {
            let fun = expr_to_rust(fun)?;
            let args = arguments
                .iter()
                .map(|arg| expr_to_rust(&arg.value))
                .collect::<Result<Vec<_>>>()?
                .join(", ");
            Ok(format!("{fun}({args})"))
        }
        UntypedExpr::Case {
            subjects, clauses, ..
        } => {
            if subjects.len() != 1 {
                bail!("multi-subject `case` is not supported yet");
            }
            let Some(clauses) = clauses else {
                bail!("`case` expression is missing clauses");
            };
            case_to_rust(&subjects[0], clauses, expected_string)
        }
        UntypedExpr::List { elements, .. } => {
            let items = elements
                .iter()
                .map(expr_to_rust)
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("vec![{}]", items.join(", ")))
        }
        UntypedExpr::FieldAccess {
            container, label, ..
        } => {
            // `module.function` used as a value or a call target becomes
            // `module::function` in Rust. Field access on records lands with
            // custom types in Milestone 1.3.
            let container = expr_to_rust(container)?;
            Ok(format!("{container}::{label}"))
        }
        other => bail!(
            "expression not supported in Milestone 1: {}",
            variant_name(other)
        ),
    }
}

fn expr_to_rust(expr: &UntypedExpr) -> Result<String> {
    expr_to_rust_ctx(expr, false)
}

fn binop_to_rust(operator: &BinOp, left: &UntypedExpr, right: &UntypedExpr) -> Result<String> {
    // `a <> b` maps to format!, since Rust has no String `+`. Handle it before
    // shadowing `left`/`right` with their converted string forms.
    if matches!(operator, BinOp::Concatenate) {
        return Ok(concatenate_to_rust(left, right));
    }

    let left = expr_to_rust(left)?;
    let right = expr_to_rust(right)?;

    let symbol = match operator {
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
        BinOp::Concatenate => unreachable!("handled above"),
    };

    // Division and remainder on Int must be careful with Gleam semantics,
    // but for the Milestone 1 subset `a / b` maps directly.
    Ok(format!("{left} {symbol} {right}"))
}

/// Flatten a nested `<>` chain into a single `format!` call.
///
/// `format!` takes the operands as separate arguments; nested concatenation
/// is flattened so `"a" <> b <> "c"` becomes `format!("{}{}{}", "a", b, "c")`
/// instead of nested `format!` calls.
fn concatenate_to_rust(left: &UntypedExpr, right: &UntypedExpr) -> String {
    let mut operands = Vec::new();
    collect_concatenation(left, &mut operands);
    collect_concatenation(right, &mut operands);

    // Emit the format string with one `{}` placeholder per operand.
    let format_string = vec!["{}"; operands.len()].join("");
    let args = operands.join(", ");
    format!("format!(\"{format_string}\", {args})")
}

fn collect_concatenation(expr: &UntypedExpr, operands: &mut Vec<String>) {
    match expr {
        UntypedExpr::BinOp {
            operator: BinOp::Concatenate,
            left,
            right,
            ..
        } => {
            collect_concatenation(left, operands);
            collect_concatenation(right, operands);
        }
        other => {
            if let Ok(code) = expr_to_rust(other) {
                operands.push(code);
            }
        }
    }
}

fn case_to_rust(
    subject: &UntypedExpr,
    clauses: &[Clause<UntypedExpr, ()>],
    expected_string: bool,
) -> Result<String> {
    // A boolean case with True/False clauses becomes an if/else chain.
    if let Some(if_else) = try_bool_case(subject, clauses, expected_string)? {
        return Ok(if_else);
    }

    let mut out = Emitter::new();
    let subject = expr_to_rust(subject)?;
    out.push_line(format!("match {subject} {{"));
    {
        let _indent = out.indent();
        for clause in clauses {
            let pattern = pattern_to_rust(&clause.pattern[0])?;
            let then = expr_to_rust_ctx(&clause.then, expected_string)?;
            out.push_line(format!("{pattern} => {then},"));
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
) -> Result<Option<String>> {
    if clauses.len() != 2 {
        return Ok(None);
    }

    let p0 = classify_bool_pattern(&clauses[0].pattern);
    let p1 = classify_bool_pattern(&clauses[1].pattern);

    // `case x { True -> a; False -> b }` → `if x { a } else { b }`.
    let condition = match (p0, p1) {
        (BoolPattern::True, BoolPattern::False) => expr_to_rust(subject)?,
        (BoolPattern::False, BoolPattern::True) => format!("!({})", expr_to_rust(subject)?),
        (BoolPattern::True, BoolPattern::Discard) | (BoolPattern::Discard, BoolPattern::True) => {
            expr_to_rust(subject)?
        }
        (BoolPattern::False, BoolPattern::Discard) | (BoolPattern::Discard, BoolPattern::False) => {
            format!("!({})", expr_to_rust(subject)?)
        }
        _ => return Ok(None),
    };

    let then = expr_to_rust_ctx(&clauses[0].then, expected_string)?;
    let otherwise = expr_to_rust_ctx(&clauses[1].then, expected_string)?;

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

fn pattern_to_rust(pattern: &Pattern<()>) -> Result<String> {
    match pattern {
        Pattern::Int { value, .. } => Ok(format!("{value}i64")),
        Pattern::Float { value, .. } => Ok(value.to_string()),
        Pattern::String { value, .. } => Ok(escape_string(value)),
        Pattern::Variable { name, .. } => Ok(name.to_string()),
        Pattern::Discard { .. } => Ok("_".to_string()),
        Pattern::Assign { name, pattern, .. } => {
            Ok(format!("{name} @ {}", pattern_to_rust(pattern)?))
        }
        Pattern::Tuple { elements, .. } => {
            let items = elements
                .iter()
                .map(pattern_to_rust)
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("({})", items.join(", ")))
        }
        Pattern::List { elements, tail, .. } => {
            let items = elements
                .iter()
                .map(pattern_to_rust)
                .collect::<Result<Vec<_>>>()?;
            let rest = match tail {
                Some(tail) => {
                    let inner = pattern_to_rust(&tail.pattern)?;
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
            if name == "True" {
                return Ok("true".to_string());
            }
            if name == "False" {
                return Ok("false".to_string());
            }
            let args = arguments
                .iter()
                .map(|arg| pattern_to_rust(&arg.value))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("{name}({})", args.join(", ")))
        }
        other => bail!("pattern not supported in Milestone 1: {other:?}"),
    }
}

fn type_to_rust(ty: &TypeAst) -> Result<String> {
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
                .map(type_to_rust)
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

/// True/False prelude constructors used as expressions become Rust booleans.
fn var_to_rust(name: &str) -> String {
    match name {
        "True" => "true".to_string(),
        "False" => "false".to_string(),
        other => other.to_string(),
    }
}

/// Escape a Gleam string literal body as a Rust string literal body.
fn escape_string(value: &str) -> String {
    let escaped = value
        .chars()
        .flat_map(|c| match c {
            '"' => "\\\"".chars().collect::<Vec<_>>(),
            '\\' => "\\\\".chars().collect::<Vec<_>>(),
            _ => vec![c],
        })
        .collect::<String>();
    format!("\"{escaped}\"")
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
struct Emitter {
    output: String,
    depth: std::rc::Rc<std::cell::Cell<usize>>,
}

impl Emitter {
    fn new() -> Self {
        Self {
            output: String::new(),
            depth: std::rc::Rc::new(std::cell::Cell::new(0)),
        }
    }

    fn push_line(&mut self, line: impl AsRef<str>) {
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

    fn push_line_indented(&mut self, line: impl AsRef<str>) {
        for _ in 0..(self.depth.get() + 1) {
            self.output.push_str("    ");
        }
        self.output.push_str(line.as_ref());
        self.output.push('\n');
    }

    fn newline(&mut self) {
        self.output.push('\n');
    }

    fn indent(&self) -> IndentGuard {
        self.depth.set(self.depth.get() + 1);
        IndentGuard {
            depth: std::rc::Rc::clone(&self.depth),
        }
    }

    fn finish(self) -> String {
        self.output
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
}
