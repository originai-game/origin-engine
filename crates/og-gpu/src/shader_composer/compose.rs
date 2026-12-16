//! Directive evaluator for [`ShaderComposeRequest`].
//!
//! Recognizes lines whose first non-whitespace characters are `//#`:
//! - `//#if <expr>` / `//#elif <expr>` / `//#else` / `//#endif`
//!   where `<expr>` supports `!`, `&&`, `||`, parentheses, and [`ShaderDefines`]
//!   flag names.
//! - `//#include "<name>"` (resolved via `req.includes`, cycle-checked).
//! - `//#const <NAME>` (emits typed WGSL `const` from `req.consts`).
//! - `//#hook <slot>` (emits body from `req.hooks`, or nothing if unbound).

use super::lexer::{lower_compat, rewrite_bool_overrides, rewrite_idents};
use super::{ShaderComposeRequest, ShaderDefines};
use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;

/// Error returned when a shader source has malformed or unsatisfied directives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposeError {
    pub file: Option<String>,
    pub line: usize,
    pub message: String,
}

impl ComposeError {
    fn new(file: Option<&str>, line: usize, message: impl Into<String>) -> Self {
        Self {
            file: file.map(str::to_owned),
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ComposeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.file {
            Some(file) => write!(f, "shader_composer {file}:{}: {}", self.line, self.message),
            None => write!(f, "shader_composer line {}: {}", self.line, self.message),
        }
    }
}

impl std::error::Error for ComposeError {}

#[derive(Clone, Copy)]
struct BranchFrame {
    parent_active: bool,
    branch_active: bool,
    any_taken: bool,
    seen_else: bool,
    opened_line: usize,
}

/// Composes a WGSL shader source according to `req`.
pub fn compose(req: &ShaderComposeRequest<'_>) -> Result<String, ComposeError> {
    let extra: usize = req.hooks.iter().map(|(_, b)| b.len()).sum();
    let mut out = String::with_capacity(req.source.len() + extra + 256);
    let mut include_stack: Vec<&str> = Vec::new();
    let mut included: HashSet<&str> = HashSet::new();
    expand_source(
        req.source,
        None,
        req,
        &mut include_stack,
        &mut included,
        &mut out,
    )?;

    if !req.disabled_overrides.is_empty()
        && let Cow::Owned(rewritten) = rewrite_bool_overrides(&out, req.disabled_overrides)
    {
        out = rewritten;
    }
    if !req.ident_rewrites.is_empty()
        && let Cow::Owned(rewritten) = rewrite_idents(&out, req.ident_rewrites)
    {
        out = rewritten;
    }
    if req.defines.contains(ShaderDefines::COMPAT_MODE)
        && let Cow::Owned(lowered) = lower_compat(&out)
    {
        out = lowered;
    }
    Ok(out)
}

fn expand_source<'a>(
    src: &str,
    file: Option<&'a str>,
    req: &ShaderComposeRequest<'a>,
    include_stack: &mut Vec<&'a str>,
    included: &mut HashSet<&'a str>,
    out: &mut String,
) -> Result<(), ComposeError> {
    let mut stack: Vec<BranchFrame> = Vec::new();
    for (idx, raw_line) in src.split_inclusive('\n').enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        let active = stack.last().is_none_or(|f| f.branch_active);

        if let Some(rest) = trimmed.strip_prefix("//#") {
            let directive = rest.trim();
            if let Some(expr) = strip_keyword(directive, "if") {
                let cond = if active {
                    eval_expr(expr, req.defines, file, line_no)?
                } else {
                    false
                };
                stack.push(BranchFrame {
                    parent_active: active,
                    branch_active: active && cond,
                    any_taken: cond,
                    seen_else: false,
                    opened_line: line_no,
                });
            } else if let Some(expr) = strip_keyword(directive, "elif") {
                let frame = stack
                    .last_mut()
                    .ok_or_else(|| ComposeError::new(file, line_no, "unexpected `//#elif`"))?;
                if frame.seen_else {
                    return Err(ComposeError::new(
                        file,
                        line_no,
                        "`//#elif` after `//#else`",
                    ));
                }
                if frame.parent_active && !frame.any_taken {
                    let cond = eval_expr(expr, req.defines, file, line_no)?;
                    frame.branch_active = cond;
                    frame.any_taken = cond;
                } else {
                    frame.branch_active = false;
                }
            } else if directive == "else" {
                let frame = stack
                    .last_mut()
                    .ok_or_else(|| ComposeError::new(file, line_no, "unexpected `//#else`"))?;
                if frame.seen_else {
                    return Err(ComposeError::new(file, line_no, "duplicate `//#else`"));
                }
                frame.seen_else = true;
                frame.branch_active = frame.parent_active && !frame.any_taken;
                frame.any_taken = true;
            } else if directive == "endif" {
                stack
                    .pop()
                    .ok_or_else(|| ComposeError::new(file, line_no, "unexpected `//#endif`"))?;
            } else if let Some(arg) = strip_keyword(directive, "include") {
                if active {
                    let name = arg
                        .strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .ok_or_else(|| {
                            ComposeError::new(
                                file,
                                line_no,
                                format!("invalid `//#include` syntax: `{arg}`"),
                            )
                        })?;
                    let &(canonical, body) = req
                        .includes
                        .iter()
                        .find(|&&(k, _)| k == name)
                        .ok_or_else(|| {
                            ComposeError::new(file, line_no, format!("unknown include `{name}`"))
                        })?;
                    if include_stack.contains(&canonical) {
                        return Err(ComposeError::new(
                            file,
                            line_no,
                            format!("cyclic `//#include \"{canonical}\"`"),
                        ));
                    }
                    if included.insert(canonical) {
                        include_stack.push(canonical);
                        expand_source(body, Some(canonical), req, include_stack, included, out)?;
                        if !body.ends_with('\n') {
                            out.push('\n');
                        }
                        include_stack.pop();
                    }
                }
            } else if let Some(name) = strip_keyword(directive, "const") {
                if active {
                    let val = req
                        .consts
                        .iter()
                        .find(|&&(k, _)| k == name)
                        .map(|&(_, v)| v)
                        .ok_or_else(|| {
                            ComposeError::new(file, line_no, format!("missing const `{name}`"))
                        })?;
                    val.emit_wgsl(name, out);
                }
            } else if let Some(slot) = strip_keyword(directive, "hook") {
                if active && let Some(&(_, body)) = req.hooks.iter().find(|&&(k, _)| k == slot) {
                    out.push_str(body);
                    if !body.is_empty() && !body.ends_with('\n') {
                        out.push('\n');
                    }
                }
            } else {
                return Err(ComposeError::new(
                    file,
                    line_no,
                    format!("unknown directive `//# {directive}`"),
                ));
            }
            continue;
        }

        if active {
            out.push_str(raw_line);
        }
    }

    if let Some(unclosed) = stack.last() {
        return Err(ComposeError::new(
            file,
            unclosed.opened_line,
            "unclosed `//#if` directive",
        ));
    }
    Ok(())
}

fn strip_keyword<'a>(directive: &'a str, kw: &str) -> Option<&'a str> {
    let rest = directive.strip_prefix(kw)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest.trim())
    } else {
        None
    }
}

/// Recursive-descent boolean expression evaluator for `//#if` / `//#elif`.
/// Grammar: `or := and ('||' and)*`, `and := unary ('&&' unary)*`,
/// `unary := '!' unary | '(' or ')' | IDENT`.
struct ExprParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    defines: ShaderDefines,
    file: Option<&'a str>,
    line: usize,
}

impl<'a> ExprParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn eat(&mut self, lit: &[u8]) -> bool {
        self.skip_ws();
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            true
        } else {
            false
        }
    }

    fn parse_or(&mut self) -> Result<bool, ComposeError> {
        let mut lhs = self.parse_and()?;
        while self.eat(b"||") {
            let rhs = self.parse_and()?;
            lhs = lhs || rhs;
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<bool, ComposeError> {
        let mut lhs = self.parse_unary()?;
        while self.eat(b"&&") {
            let rhs = self.parse_unary()?;
            lhs = lhs && rhs;
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<bool, ComposeError> {
        if self.eat(b"!") {
            return Ok(!self.parse_unary()?);
        }
        if self.eat(b"(") {
            let v = self.parse_or()?;
            if !self.eat(b")") {
                return Err(ComposeError::new(
                    self.file,
                    self.line,
                    "expected `)` in `//#if`",
                ));
            }
            return Ok(v);
        }
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_')
        {
            self.pos += 1;
        }
        if start == self.pos {
            return Err(ComposeError::new(
                self.file,
                self.line,
                "expected identifier in `//#if`",
            ));
        }
        let ident = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| {
            ComposeError::new(self.file, self.line, "non-UTF-8 identifier in `//#if`")
        })?;
        let flag = ShaderDefines::from_name(ident).ok_or_else(|| {
            ComposeError::new(
                self.file,
                self.line,
                format!("unknown shader define `{ident}`"),
            )
        })?;
        Ok(self.defines.contains(flag))
    }
}

fn eval_expr(
    expr: &str,
    defines: ShaderDefines,
    file: Option<&str>,
    line: usize,
) -> Result<bool, ComposeError> {
    let mut p = ExprParser {
        bytes: expr.as_bytes(),
        pos: 0,
        defines,
        file,
        line,
    };
    let value = p.parse_or()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(ComposeError::new(
            file,
            line,
            format!("trailing tokens in `//#if` expression: `{expr}`"),
        ));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_composer::{ConstValue, ShaderComposeRequest, ShaderDefines};

    #[test]
    fn nested_if_elif_else_and_const_hook() {
        let src = "\
//#if SUBGROUPS && WASM_TARGET
enable subgroups;
//#endif
//#const WG
//#if !BINDLESS
fn mode() -> u32 { return 1u; }
//#else
//#hook bindless_body
//#endif
";
        let req = ShaderComposeRequest {
            source: src,
            defines: ShaderDefines::SUBGROUPS
                | ShaderDefines::WASM_TARGET
                | ShaderDefines::BINDLESS,
            consts: &[("WG", ConstValue::U32(256))],
            hooks: &[("bindless_body", "fn mode() -> u32 { return 2u; }")],
            ..ShaderComposeRequest::new(src)
        };
        let out = compose(&req).unwrap();
        assert!(out.contains("enable subgroups;"));
        assert!(out.contains("const WG: u32 = 256u;"));
        assert!(out.contains("return 2u;"));
        assert!(!out.contains("return 1u;"));
    }

    #[test]
    fn include_cycle_is_rejected() {
        let req = ShaderComposeRequest {
            source: "//#include \"a.wgsl\"\n",
            includes: &[
                ("a.wgsl", "//#include \"b.wgsl\"\n"),
                ("b.wgsl", "//#include \"a.wgsl\"\n"),
            ],
            ..ShaderComposeRequest::new("")
        };
        let err = compose(&req).unwrap_err();
        assert!(err.message.contains("cyclic"));
    }

    #[test]
    fn compat_lexer_skips_comments_and_substrings() {
        let src = "\
// comment mentioning dpdxFine and fwidthFine
/* nested /* dpdxFine */ block comment dy: dpdyFine */
fn my_dpdxFine_helper(v: f32) -> f32 {
  return dpdxFine(v) + dpdyFine(v) + fwidthFine(v);
}
";
        let out = lower_compat(src);
        assert!(out.contains("// comment mentioning dpdxFine and fwidthFine"));
        assert!(out.contains("/* nested /* dpdxFine */ block comment dy: dpdyFine */"));
        assert!(out.contains("fn my_dpdxFine_helper(v: f32) -> f32"));
        assert!(out.contains("return dpdx(v) + dpdy(v) + fwidth(v);"));
    }

    #[test]
    fn override_scanner_and_rewriter_handle_whitespace_and_comments() {
        let src = "\
override /* note */ OG_WEATHER : bool = true;
override OG_GI: bool = true;
override OG_OFF: bool = false;
// override OG_COMMENTED: bool = true;
";
        let names = ["OG_WEATHER", "OG_GI", "OG_OFF", "OG_COMMENTED"];
        let mask = crate::shader_composer::scan_bool_overrides(src, &names);
        assert_eq!(mask, 0b0011);
        let rewritten = crate::shader_composer::rewrite_bool_overrides(src, &["OG_WEATHER"]);
        assert!(rewritten.contains("override /* note */ OG_WEATHER : bool = false;"));
        assert!(rewritten.contains("override OG_GI: bool = true;"));
        assert!(rewritten.contains("// override OG_COMMENTED: bool = true;"));
    }

    #[test]
    fn diamond_include_expands_once_and_errors_carry_file_name() {
        let req = ShaderComposeRequest {
            source: "//#include \"left.wgsl\"\n//#include \"right.wgsl\"\n",
            includes: &[
                ("common.wgsl", "const SHARED: u32 = 1u;\n"),
                ("left.wgsl", "//#include \"common.wgsl\"\nfn left() {}\n"),
                ("right.wgsl", "//#include \"common.wgsl\"\nfn right() {}\n"),
            ],
            ..ShaderComposeRequest::new("")
        };
        let out = compose(&req).unwrap();
        assert_eq!(out.matches("const SHARED: u32 = 1u;").count(), 1);
        assert!(out.contains("fn left() {}"));
        assert!(out.contains("fn right() {}"));

        let bad = ShaderComposeRequest {
            source: "//#include \"bad.wgsl\"\n",
            includes: &[("bad.wgsl", "\n//#if UNKNOWN_FLAG\n//#endif\n")],
            ..ShaderComposeRequest::new("")
        };
        let err = compose(&bad).unwrap_err();
        assert_eq!(err.file.as_deref(), Some("bad.wgsl"));
        assert_eq!(err.line, 2);
        assert!(err.to_string().contains("bad.wgsl:2"));
    }

    #[test]
    fn rewriters_borrow_on_noop() {
        let clean = "// dpdxFine in comment only\noverride OG_ON: bool = true;\nfn f() -> f32 { return 1.0; }\n";
        assert!(matches!(lower_compat(clean), Cow::Borrowed(_)));
        assert!(matches!(
            rewrite_idents(clean, &[("missing", "other")]),
            Cow::Borrowed(_)
        ));
        assert!(matches!(
            rewrite_bool_overrides(clean, &["OG_OTHER"]),
            Cow::Borrowed(_)
        ));
    }
}
