//! In-process TypeScript -> JavaScript transpilation for Code Mode (`oxc` 0.157).

use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_codegen::Codegen;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Transpiled {
    pub js: String,
    pub is_module: bool,
    pub has_default_export: bool,
}

/// Transpiles a TypeScript snippet or module into executable JavaScript.
/// Rejects runtime `import` declarations (host bindings live on global `og`).
pub fn ts_to_js(code: &str) -> Result<Transpiled, String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, code, SourceType::ts()).parse();
    if let Some(err) = parsed.diagnostics.first() {
        return Err(format!("TypeScript parse error: {err}"));
    }
    let mut program = parsed.program;

    let semantics = SemanticBuilder::new().build(&program);
    if let Some(err) = semantics.diagnostics.first() {
        return Err(format!("TypeScript semantic error: {err}"));
    }

    let options = TransformOptions::default();
    let transformed = Transformer::new(&allocator, Path::new("codemode.ts"), &options)
        .build_with_scoping(semantics.semantic.into_scoping(), &mut program);
    if let Some(err) = transformed.diagnostics.first() {
        return Err(format!("TypeScript transform error: {err}"));
    }

    let mut is_module = false;
    let mut has_default_export = false;
    for stmt in &program.body {
        match stmt {
            Statement::ImportDeclaration(decl) => {
                return Err(format!(
                    "runtime import `{}` is not supported in Code Mode; use the global `og` host SDK directly",
                    decl.source.value.as_str().unwrap_or("<import>")
                ));
            }
            Statement::ExportDefaultDeclaration(_) => {
                is_module = true;
                has_default_export = true;
            }
            Statement::ExportNamedDeclaration(_) | Statement::ExportAllDeclaration(_) => {
                is_module = true;
            }
            _ => {}
        }
    }

    let js = Codegen::new().build(&program).code;
    Ok(Transpiled {
        js,
        is_module,
        has_default_export,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_ts_types_and_preserves_default_export() {
        let src = r#"
            interface RunCfg { steps: number; }
            const cfg: RunCfg = { steps: 10 } as const;
            export default cfg.steps * 2;
        "#;
        let out = ts_to_js(src).expect("transpile");
        assert!(out.is_module);
        assert!(out.has_default_export);
        assert!(!out.js.contains("interface"));
        assert!(!out.js.contains("as const"));
        assert!(out.js.contains("export default"));
    }

    #[test]
    fn rejects_runtime_import_and_syntax_error() {
        let err = ts_to_js("import { foo } from 'bar'; foo();").unwrap_err();
        assert!(err.contains("global `og`"), "{err}");

        let err = ts_to_js("const x: = 1;").unwrap_err();
        assert!(err.contains("parse error"), "{err}");
    }
}
