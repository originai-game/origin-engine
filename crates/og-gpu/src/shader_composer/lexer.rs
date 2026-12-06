//! Token-aware WGSL lexical scanner and safe rewriters.
//!
//! Accurately skips `//` line comments and nested `/* ... */` block comments
//! (WGSL spec §3.3) so identifier replacement and `override` folding never
//! mutate comments or partial identifier substrings.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Ident,
    Punct,
    Other,
    Comment,
    Whitespace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
}

impl Token {
    #[inline]
    pub fn span(self) -> Range<usize> {
        self.start..self.end
    }

    #[inline]
    pub fn text<'a>(self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }
}

/// Zero-allocation WGSL lexer skipping line comments and nested block comments.
pub struct WgslLexer<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> WgslLexer<'a> {
    #[inline]
    pub const fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    #[inline]
    fn is_ident_start(b: u8) -> bool {
        b.is_ascii_alphabetic() || b == b'_'
    }

    #[inline]
    fn is_ident_continue(b: u8) -> bool {
        b.is_ascii_alphanumeric() || b == b'_'
    }
}

impl Iterator for WgslLexer<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        let len = self.bytes.len();
        if self.pos >= len {
            return None;
        }
        let start = self.pos;
        let b = self.bytes[start];

        // Whitespace
        if b.is_ascii_whitespace() {
            self.pos += 1;
            while self.pos < len && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
            return Some(Token {
                kind: TokenKind::Whitespace,
                start,
                end: self.pos,
            });
        }

        // Line comment: //...\n
        if b == b'/' && start + 1 < len && self.bytes[start + 1] == b'/' {
            self.pos += 2;
            while self.pos < len && self.bytes[self.pos] != b'\n' {
                self.pos += 1;
            }
            return Some(Token {
                kind: TokenKind::Comment,
                start,
                end: self.pos,
            });
        }

        // Nested block comment: /* ... */
        if b == b'/' && start + 1 < len && self.bytes[start + 1] == b'*' {
            self.pos += 2;
            let mut depth = 1u32;
            while self.pos < len && depth > 0 {
                if self.bytes[self.pos] == b'/'
                    && self.pos + 1 < len
                    && self.bytes[self.pos + 1] == b'*'
                {
                    depth += 1;
                    self.pos += 2;
                } else if self.bytes[self.pos] == b'*'
                    && self.pos + 1 < len
                    && self.bytes[self.pos + 1] == b'/'
                {
                    depth -= 1;
                    self.pos += 2;
                } else {
                    self.pos += 1;
                }
            }
            return Some(Token {
                kind: TokenKind::Comment,
                start,
                end: self.pos,
            });
        }

        // Identifier
        if Self::is_ident_start(b) {
            self.pos += 1;
            while self.pos < len && Self::is_ident_continue(self.bytes[self.pos]) {
                self.pos += 1;
            }
            return Some(Token {
                kind: TokenKind::Ident,
                start,
                end: self.pos,
            });
        }

        // Single-byte punctuation relevant to declaration scanning
        if matches!(b, b':' | b'=' | b';' | b',' | b'(' | b')' | b'{' | b'}') {
            self.pos += 1;
            return Some(Token {
                kind: TokenKind::Punct,
                start,
                end: self.pos,
            });
        }

        // Numbers / other UTF-8 characters / operators
        self.pos += 1;
        while self.pos < len && (self.bytes[self.pos] & 0xC0) == 0x80 {
            self.pos += 1;
        }
        Some(Token {
            kind: TokenKind::Other,
            start,
            end: self.pos,
        })
    }
}

/// Rewrites exact WGSL identifier tokens while leaving comments and partial
/// substrings untouched.
pub fn rewrite_idents(wgsl: &str, rewrites: &[(&str, &str)]) -> String {
    if rewrites.is_empty() {
        return wgsl.to_string();
    }
    let mut out = String::with_capacity(wgsl.len());
    for tok in WgslLexer::new(wgsl) {
        if tok.kind == TokenKind::Ident {
            let text = tok.text(wgsl);
            if let Some(&(_, replacement)) = rewrites.iter().find(|&&(from, _)| from == text) {
                out.push_str(replacement);
                continue;
            }
        }
        out.push_str(tok.text(wgsl));
    }
    out
}

/// WebGPU compatibility-mode derivative lowering: rewrites exact identifier
/// tokens `dpdxFine` -> `dpdx`, `dpdyFine` -> `dpdy`, `fwidthFine` -> `fwidth`.
pub fn lower_compat(wgsl: &str) -> String {
    const COMPAT_DERIVATIVES: [(&str, &str); 3] = [
        ("dpdxFine", "dpdx"),
        ("dpdyFine", "dpdy"),
        ("fwidthFine", "fwidth"),
    ];
    rewrite_idents(wgsl, &COMPAT_DERIVATIVES)
}

/// Returns a bitmask of `names` (up to 32) declared as
/// `override <NAME>: bool = true;` in `wgsl` (insensitive to whitespace or
/// comments between tokens).
pub fn scan_bool_overrides(wgsl: &str, names: &[&str]) -> u32 {
    debug_assert!(names.len() <= 32);
    let mut mask = 0u32;
    let code: Vec<Token> = WgslLexer::new(wgsl)
        .filter(|t| !matches!(t.kind, TokenKind::Whitespace | TokenKind::Comment))
        .collect();
    let mut i = 0;
    while i + 5 < code.len() {
        if code[i].kind == TokenKind::Ident
            && code[i].text(wgsl) == "override"
            && code[i + 1].kind == TokenKind::Ident
            && code[i + 2].text(wgsl) == ":"
            && code[i + 3].kind == TokenKind::Ident
            && code[i + 3].text(wgsl) == "bool"
            && code[i + 4].text(wgsl) == "="
            && code[i + 5].kind == TokenKind::Ident
            && code[i + 5].text(wgsl) == "true"
        {
            let name = code[i + 1].text(wgsl);
            if let Some(bit) = names.iter().position(|&n| n == name) {
                mask |= 1u32 << bit;
            }
            i += 6;
            continue;
        }
        i += 1;
    }
    mask
}

/// Returns `true` if `wgsl` declares `override <name>: ...`.
pub fn has_override(wgsl: &str, name: &str) -> bool {
    let code: Vec<Token> = WgslLexer::new(wgsl)
        .filter(|t| !matches!(t.kind, TokenKind::Whitespace | TokenKind::Comment))
        .collect();
    code.windows(3).any(|w| {
        w[0].kind == TokenKind::Ident
            && w[0].text(wgsl) == "override"
            && w[1].kind == TokenKind::Ident
            && w[1].text(wgsl) == name
            && w[2].text(wgsl) == ":"
    })
}

/// Rewrites `override <NAME>: bool = true;` declarations whose `<NAME>` is in
/// `disabled` to `false`, preserving all surrounding whitespace and comments.
pub fn rewrite_bool_overrides(wgsl: &str, disabled: &[&str]) -> String {
    if disabled.is_empty() {
        return wgsl.to_string();
    }
    let code: Vec<Token> = WgslLexer::new(wgsl)
        .filter(|t| !matches!(t.kind, TokenKind::Whitespace | TokenKind::Comment))
        .collect();
    let mut edits: Vec<Range<usize>> = Vec::new();
    let mut i = 0;
    while i + 5 < code.len() {
        if code[i].kind == TokenKind::Ident
            && code[i].text(wgsl) == "override"
            && code[i + 1].kind == TokenKind::Ident
            && code[i + 2].text(wgsl) == ":"
            && code[i + 3].kind == TokenKind::Ident
            && code[i + 3].text(wgsl) == "bool"
            && code[i + 4].text(wgsl) == "="
            && code[i + 5].kind == TokenKind::Ident
            && code[i + 5].text(wgsl) == "true"
        {
            let name = code[i + 1].text(wgsl);
            if disabled.contains(&name) {
                edits.push(code[i + 5].span());
            }
            i += 6;
            continue;
        }
        i += 1;
    }
    if edits.is_empty() {
        return wgsl.to_string();
    }
    let mut out = String::with_capacity(wgsl.len() + edits.len());
    let mut cursor = 0;
    for span in edits {
        out.push_str(&wgsl[cursor..span.start]);
        out.push_str("false");
        cursor = span.end;
    }
    out.push_str(&wgsl[cursor..]);
    out
}
