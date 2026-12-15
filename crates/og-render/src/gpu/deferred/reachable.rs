//! Keep the union of every entry point's callees. Splitting a shared module
//! per pipeline would make the driver parse the common code repeatedly.

use og_gpu::shader_composer::lexer::{TokenKind, WgslLexer};
use std::collections::{HashMap, HashSet};

pub(super) fn helpers(source: String) -> String {
    // The lexer recognises ASCII identifiers. Leave user hooks with other
    // identifier characters intact, and let validation diagnose bad input.
    let mut ranges = Vec::new();
    let mut bodies = HashMap::new();
    let mut todo = Vec::new();
    let mut attributed = false;
    let mut tokens = WgslLexer::new(&source)
        .filter(|t| !matches!(t.kind, TokenKind::Whitespace | TokenKind::Comment));
    while let Some(token) = tokens.next() {
        match token.text(&source) {
            "@" => attributed = true,
            ";" | "}" => attributed = false,
            "fn" => {
                let Some(id) = tokens.next() else {
                    return source;
                };
                let name = id.text(&source);
                if id.kind != TokenKind::Ident || bodies.contains_key(name) {
                    return source;
                }
                let mut depth = 0;
                let mut calls = Vec::new();
                let mut prev = "";
                for t in tokens.by_ref() {
                    let text = t.text(&source);
                    match text {
                        "{" => depth += 1,
                        "}" => {
                            depth -= 1;
                            if depth == 0 {
                                if attributed {
                                    todo.push(name);
                                }
                                ranges.push((name, token.start..t.end));
                                bodies.insert(name, calls);
                                break;
                            }
                        }
                        "(" if depth > 0 => calls.push(prev),
                        _ if !text.is_ascii() => return source,
                        _ => {}
                    }
                    prev = text;
                }
                if !bodies.contains_key(name) {
                    return source;
                }
                attributed = false;
            }
            _ => {}
        }
    }
    if todo.is_empty() {
        return source;
    }
    let mut live = HashSet::new();
    while let Some(name) = todo.pop() {
        if let Some(calls) = bodies.get(name)
            && live.insert(name)
        {
            todo.extend(calls);
        }
    }
    let mut out = String::with_capacity(source.len());
    let mut from = 0;
    for (name, span) in ranges {
        if !live.contains(name) {
            out.push_str(&source[from..span.start]);
            from = span.end;
        }
    }
    out.push_str(&source[from..]);
    out
}

#[test]
fn entries_share_forward_and_nested_calls() {
    let src = "@vertex fn v() { a(); } fn dead() { b(); } fn a() { if true { c(); } } fn b() {} fn c() {} @fragment fn f() { /* b() */ c(); d(); } fn d() {}";
    assert_eq!(
        helpers(src.into()),
        "@vertex fn v() { a(); }  fn a() { if true { c(); } }  fn c() {} @fragment fn f() { /* b() */ c(); d(); } fn d() {}"
    );
}
