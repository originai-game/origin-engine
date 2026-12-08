//! Structured WGSL shader composer and token-aware lexical rewriter.
//!
//! Replaces all ad-hoc string `.replace()` surgery across `og-gpu` and
//! `og-render` with two disciplined primitives:
//!
//! 1. **Directive composition** ([`compose`]): processes `//#` preprocessor
//!    directives (`//#if`, `//#elif`, `//#else`, `//#endif`, `//#include`,
//!    `//#const`, `//#hook`) with nested-block validation and cycle detection.
//!    Because every directive begins with `//`, uncomposed WGSL sources remain
//!    valid WGSL line comments for tools (like `og-cook`) that parse raw
//!    sources directly with Naga.
//! 2. **Token-aware WGSL rewriting** ([`lexer`]): scans WGSL lexical tokens
//!    while accurately skipping `//` line comments and nested `/* ... */`
//!    block comments, ensuring compatibility lowering ([`lower_compat`]),
//!    identifier remapping, and `override` folding never corrupt comments or
//!    substrings.

pub mod compose;
pub mod lexer;

pub use compose::{ComposeError, compose};
pub use lexer::{
    has_override, lower_compat, rewrite_bool_overrides, rewrite_idents, scan_bool_overrides,
};

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not};

/// Compile-time feature flags evaluated by `//#if` / `//#elif` directives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ShaderDefines(u32);

impl ShaderDefines {
    pub const NONE: Self = Self(0);
    pub const BINDLESS: Self = Self(1 << 0);
    pub const MESHLET: Self = Self(1 << 1);
    pub const SUBGROUPS: Self = Self(1 << 2);
    pub const COMPAT_MODE: Self = Self(1 << 3);
    pub const WEATHER_EXCLUDED: Self = Self(1 << 4);
    pub const OIT_LINKED_LIST: Self = Self(1 << 5);
    pub const REACTIVE_TARGET: Self = Self(1 << 6);
    pub const OBJECT_SPACE: Self = Self(1 << 7);
    pub const SKINNED: Self = Self(1 << 8);
    pub const ARRAY_MAPS: Self = Self(1 << 9);
    pub const WASM_TARGET: Self = Self(1 << 10);
    pub const VERTEX_STORAGE: Self = Self(1 << 11);
    pub const SHADOW_PCSS: Self = Self(1 << 12);

    #[inline]
    pub const fn bits(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn with(self, flag: Self, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | flag.0)
        } else {
            Self(self.0 & !flag.0)
        }
    }

    /// Resolves a directive identifier in `//#if <NAME>`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "BINDLESS" => Some(Self::BINDLESS),
            "MESHLET" => Some(Self::MESHLET),
            "SUBGROUPS" => Some(Self::SUBGROUPS),
            "COMPAT_MODE" => Some(Self::COMPAT_MODE),
            "WEATHER_EXCLUDED" => Some(Self::WEATHER_EXCLUDED),
            "OIT_LINKED_LIST" => Some(Self::OIT_LINKED_LIST),
            "REACTIVE_TARGET" => Some(Self::REACTIVE_TARGET),
            "OBJECT_SPACE" => Some(Self::OBJECT_SPACE),
            "SKINNED" => Some(Self::SKINNED),
            "ARRAY_MAPS" => Some(Self::ARRAY_MAPS),
            "WASM_TARGET" => Some(Self::WASM_TARGET),
            "VERTEX_STORAGE" => Some(Self::VERTEX_STORAGE),
            "SHADOW_PCSS" => Some(Self::SHADOW_PCSS),
            _ => None,
        }
    }
}

impl BitOr for ShaderDefines {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for ShaderDefines {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for ShaderDefines {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for ShaderDefines {
    #[inline]
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl Not for ShaderDefines {
    type Output = Self;
    #[inline]
    fn not(self) -> Self {
        Self(!self.0)
    }
}

/// Typed scalar value injected at `//#const <NAME>` anchors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ConstValue {
    U32(u32),
    I32(i32),
    F32(f32),
    Bool(bool),
}

impl ConstValue {
    pub(crate) fn emit_wgsl(self, name: &str, out: &mut String) {
        use std::fmt::Write as _;
        match self {
            Self::U32(v) => {
                let _ = writeln!(out, "const {name}: u32 = {v}u;");
            }
            Self::I32(v) => {
                let _ = writeln!(out, "const {name}: i32 = {v}i;");
            }
            Self::F32(v) => {
                let _ = writeln!(out, "const {name}: f32 = {v:?};");
            }
            Self::Bool(v) => {
                let _ = writeln!(out, "const {name}: bool = {v};");
            }
        }
    }
}

/// Complete, self-describing input to [`compose`].
#[derive(Clone, Copy, Debug, Default)]
pub struct ShaderComposeRequest<'a> {
    pub source: &'a str,
    pub defines: ShaderDefines,
    /// Named constants expanded at `//#const <NAME>` directives.
    pub consts: &'a [(&'static str, ConstValue)],
    /// Boolean `override <NAME>: bool = true;` declarations folded to `false`.
    pub disabled_overrides: &'a [&'static str],
    /// Named hook bodies expanded at `//#hook <SLOT>` directives.
    pub hooks: &'a [(&'static str, &'a str)],
    /// Named modules expanded at `//#include "<NAME>"` directives.
    pub includes: &'a [(&'static str, &'a str)],
    /// Token-boundary-safe identifier rewrites applied after directive expansion.
    pub ident_rewrites: &'a [(&'static str, &'static str)],
}

impl<'a> ShaderComposeRequest<'a> {
    pub const fn new(source: &'a str) -> Self {
        Self {
            source,
            defines: ShaderDefines::NONE,
            consts: &[],
            disabled_overrides: &[],
            hooks: &[],
            includes: &[],
            ident_rewrites: &[],
        }
    }
}
