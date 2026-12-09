//! Pure-Rust `oxc` static AST fast-path for simple declarative TS author files
//! (`file.<kind>({...})`, `defineProject({...})`, `defineModule({...})`, `ref("...")`).
//! Produces byte-identical `OGAV` IR to QuickJS without creating a JS runtime;
//! any dynamic construct (functions, helper imports, `input.*`, `rng`, typed
//! arrays, binary ops, spread, etc.) returns `None` and falls back to QuickJS.

#[cfg(test)]
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingPattern, Declaration, ExportDefaultDeclarationKind,
    Expression, ImportDeclarationSpecifier, ImportOrExportKind, ObjectPropertyKind, PropertyKey,
    Statement, UnaryOperator, VariableDeclarationKind,
};
#[cfg(test)]
use oxc_parser::Parser;
#[cfg(test)]
use oxc_span::SourceType;
use serde_json::{Map, Number, Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

use super::author::MODULE as AUTHOR_MODULE;

struct Env<'a> {
    file_bindings: BTreeSet<String>,
    ref_bindings: BTreeSet<String>,
    identity_bindings: BTreeSet<String>,
    namespace_bindings: BTreeSet<String>,
    consts: BTreeMap<String, Json>,
    valid_kinds: &'a [&'a str],
}

/// Attempts to evaluate a self-contained declarative TS module statically from source text.
/// Returns `None` if anything requires full JS execution in QuickJS.
#[cfg(test)]
pub(super) fn try_eval(source: &str, path: &str, valid_kinds: &[&str]) -> Option<Json> {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).ok()?;
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    try_eval_program(&parsed.program, valid_kinds)
}

/// Attempts to evaluate an already-parsed OXC `Program` statically without a second parse
/// or `SemanticBuilder`/`Transformer`/`Codegen` pass.
pub(super) fn try_eval_program(
    program: &oxc_ast::ast::Program<'_>,
    valid_kinds: &[&str],
) -> Option<Json> {
    let mut env = Env {
        file_bindings: BTreeSet::new(),
        ref_bindings: BTreeSet::new(),
        identity_bindings: BTreeSet::new(),
        namespace_bindings: BTreeSet::new(),
        consts: BTreeMap::new(),
        valid_kinds,
    };
    let mut exported: Option<Json> = None;

    for stmt in &program.body {
        match stmt {
            Statement::ImportDeclaration(decl) => {
                if decl.import_kind == ImportOrExportKind::Type {
                    continue;
                }
                if decl.source.value.as_str() != Some(AUTHOR_MODULE) {
                    return None;
                }
                for spec in decl.specifiers.iter().flatten() {
                    match spec {
                        ImportDeclarationSpecifier::ImportSpecifier(s) => {
                            if s.import_kind == ImportOrExportKind::Type {
                                continue;
                            }
                            let local = s.local.name.as_str().to_owned();
                            match s.imported.name().as_str() {
                                "file" => {
                                    env.file_bindings.insert(local);
                                }
                                "ref" => {
                                    env.ref_bindings.insert(local);
                                }
                                "defineProject" | "defineModule" => {
                                    env.identity_bindings.insert(local);
                                }
                                _ => return None,
                            }
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                            env.namespace_bindings
                                .insert(s.local.name.as_str().to_owned());
                        }
                        _ => return None,
                    }
                }
            }
            Statement::TSTypeAliasDeclaration(_) | Statement::TSInterfaceDeclaration(_) => {}
            Statement::VariableDeclaration(decl) if decl.kind == VariableDeclarationKind::Const => {
                for d in &decl.declarations {
                    let BindingPattern::BindingIdentifier(id) = &d.id else {
                        return None;
                    };
                    let init = d.init.as_ref()?;
                    let val = eval_expr(init, &env)?;
                    env.consts.insert(id.name.as_str().to_owned(), val);
                }
            }
            Statement::ExportDefaultDeclaration(decl) => {
                if exported.is_some() {
                    return None;
                }
                let expr = match &decl.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(_)
                    | ExportDefaultDeclarationKind::ClassDeclaration(_)
                    | ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => return None,
                    other => other.as_expression()?,
                };
                exported = Some(eval_expr(expr, &env)?);
            }
            Statement::ExportDeclaration(decl) => match &decl.declaration {
                Declaration::TSTypeAliasDeclaration(_) | Declaration::TSInterfaceDeclaration(_) => {
                    continue;
                }
                _ => return None,
            },
            Statement::ExportNamedDeclaration(decl)
                if decl.export_kind == ImportOrExportKind::Type =>
            {
                continue;
            }
            Statement::ExportFromDeclaration(decl)
                if decl.export_kind == ImportOrExportKind::Type =>
            {
                continue;
            }
            _ => return None,
        }
    }
    exported
}

fn eval_expr(expr: &Expression<'_>, env: &Env<'_>) -> Option<Json> {
    match expr.get_inner_expression() {
        Expression::NullLiteral(_) => Some(Json::Null),
        Expression::BooleanLiteral(b) => Some(Json::Bool(b.value)),
        Expression::NumericLiteral(n) => {
            if !n.value.is_finite() {
                return None;
            }
            let v = if n.value == 0.0 { 0.0 } else { n.value };
            Some(Json::Number(Number::from_f64(v)?))
        }
        Expression::StringLiteral(s) => Some(Json::String(s.value.as_str()?.to_owned())),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
            let cooked = t.quasis.first()?.value.cooked?.as_str()?;
            Some(Json::String(cooked.to_owned()))
        }
        Expression::UnaryExpression(u) => match u.operator {
            UnaryOperator::UnaryNegation => {
                let n = eval_expr(&u.argument, env)?.as_f64()?;
                let v = -n;
                if !v.is_finite() {
                    return None;
                }
                let v = if v == 0.0 { 0.0 } else { v };
                Some(Json::Number(Number::from_f64(v)?))
            }
            UnaryOperator::UnaryPlus => {
                let n = eval_expr(&u.argument, env)?.as_f64()?;
                if !n.is_finite() {
                    return None;
                }
                let v = if n == 0.0 { 0.0 } else { n };
                Some(Json::Number(Number::from_f64(v)?))
            }
            UnaryOperator::LogicalNot => Some(Json::Bool(!eval_expr(&u.argument, env)?.as_bool()?)),
            _ => None,
        },
        Expression::Identifier(id) => env.consts.get(id.name.as_str()).cloned(),
        Expression::ArrayExpression(arr) => {
            let mut items = Vec::with_capacity(arr.elements.len());
            for el in &arr.elements {
                match el {
                    ArrayExpressionElement::SpreadElement(_)
                    | ArrayExpressionElement::Elision(_) => {
                        return None;
                    }
                    other => items.push(eval_expr(other.as_expression()?, env)?),
                }
            }
            Some(Json::Array(items))
        }
        Expression::ObjectExpression(obj) => {
            let mut map = Map::new();
            for prop in &obj.properties {
                let ObjectPropertyKind::ObjectProperty(p) = prop else {
                    return None;
                };
                if p.computed || p.method || p.kind != oxc_ast::ast::PropertyKind::Init {
                    return None;
                }
                let key = match &p.key {
                    PropertyKey::StaticIdentifier(id) => id.name.as_str().to_owned(),
                    PropertyKey::StringLiteral(s) => s.value.as_str()?.to_owned(),
                    PropertyKey::NumericLiteral(n) => {
                        if !n.value.is_finite() {
                            return None;
                        }
                        if n.value.fract() == 0.0 && n.value.abs() < 9_007_199_254_740_992.0 {
                            format!("{}", n.value as i64)
                        } else {
                            return None;
                        }
                    }
                    _ => return None,
                };
                // Undefined properties fail in generator_value.js, so let QuickJS report the exact error.
                let val = eval_expr(&p.value, env)?;
                map.insert(key, val);
            }
            Some(Json::Object(map))
        }
        Expression::CallExpression(call) if !call.optional => {
            if call.arguments.len() != 1 {
                return None;
            }
            let arg = match &call.arguments[0] {
                Argument::SpreadElement(_) => return None,
                other => other.as_expression()?,
            };
            match call.callee.get_inner_expression() {
                Expression::Identifier(id) => {
                    let name = id.name.as_str();
                    if env.identity_bindings.contains(name) {
                        eval_expr(arg, env)
                    } else if env.ref_bindings.contains(name) {
                        let s = eval_expr(arg, env)?;
                        let id_str = s.as_str()?;
                        if id_str.is_empty() {
                            return None;
                        }
                        Some(json!({ "$ogRef": id_str }))
                    } else {
                        None
                    }
                }
                Expression::StaticMemberExpression(m) if !m.optional => {
                    let prop = m.property.name.as_str();
                    match m.object.get_inner_expression() {
                        Expression::Identifier(obj_id) => {
                            let obj_name = obj_id.name.as_str();
                            if env.file_bindings.contains(obj_name) {
                                if !env.valid_kinds.contains(&prop) {
                                    return None;
                                }
                                let val = eval_expr(arg, env)?;
                                Some(json!({ "$ogFile": prop, "value": val }))
                            } else if env.namespace_bindings.contains(obj_name) {
                                if matches!(prop, "defineProject" | "defineModule") {
                                    eval_expr(arg, env)
                                } else if prop == "ref" {
                                    let s = eval_expr(arg, env)?;
                                    let id_str = s.as_str()?;
                                    if id_str.is_empty() {
                                        return None;
                                    }
                                    Some(json!({ "$ogRef": id_str }))
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        }
                        Expression::StaticMemberExpression(inner)
                            if !inner.optional && inner.property.name.as_str() == "file" =>
                        {
                            let Expression::Identifier(ns) = inner.object.get_inner_expression()
                            else {
                                return None;
                            };
                            if !env.namespace_bindings.contains(ns.name.as_str())
                                || !env.valid_kinds.contains(&prop)
                            {
                                return None;
                            }
                            let val = eval_expr(arg, env)?;
                            Some(json!({ "$ogFile": prop, "value": val }))
                        }
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::{Program, value::Data};

    #[test]
    fn static_eval_matches_quickjs_bytes_identically() {
        let cases = [
            "import { file } from '@origingame/engine/author';\nexport default file.import({ kind: 'texture', source: 'assets/hero.png', linear: true, scale: -0.5, tags: ['a', 'b'], meta: { z: 1, a: null } });\n",
            "import { defineProject, ref } from '@origingame/engine/author';\nexport default defineProject({ name: 'demo', id: 'demo', entry: 'src/main.ts', roots: [ref('base/hero')] });\n",
        ];
        let kinds = crate::generator::author::kinds();
        for (i, src) in cases.iter().enumerate() {
            let path = format!("case_{i}.ts");
            let json = try_eval(src, &path, &kinds).expect("static eval should succeed");
            let fast_data = Data::from_json(&json).expect("encode OGAV");
            let files = BTreeMap::from([(path.clone(), (*src).to_owned())]);
            let program = Program::prepare_embedded(&files, &path).expect("prepare");
            let qjs_data = program.run_ir_quickjs().expect("quickjs eval");
            assert_eq!(
                fast_data.as_bytes(),
                qjs_data.as_bytes(),
                "OGAV byte parity failed for {path}"
            );
        }
    }
}
