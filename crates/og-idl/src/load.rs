//! Reads Rust-as-IDL files (`crates/og-api/api/mod.rs` and `<part>.rs`) via
//! `syn` into the IDL model.
//!
//! Shape errors (an unknown attribute, a missing name, a malformed type) are
//! reported here; meaning errors (an unknown type, a duplicate, a missing doc)
//! are the validator's.

use crate::Diagnostic;
use crate::model::*;
use proc_macro2::Span;
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{
    Attribute, Expr, Field as SynField, Fields as SynFields, FnArg, GenericArgument, GenericParam,
    Ident, Item as SynItem, Lit, Meta, Pat, PathArguments, ReturnType, Token, TraitItem, Type,
    TypeParamBound, UnOp, Variant as SynVariant,
};

#[derive(Default)]
pub(crate) struct Loader {
    pub diags: Vec<Diagnostic>,
}

/// Reads `pub const PARTS: &[&str] = &[ ... ];` from `crates/og-api/api/mod.rs`.
pub(crate) fn read_parts_manifest(src: &str) -> Result<Vec<String>, Vec<Diagnostic>> {
    let file = syn::parse_file(src).map_err(|e| {
        vec![Diagnostic {
            line: e.span().start().line,
            message: e.to_string(),
        }]
    })?;
    for item in file.items {
        if let SynItem::Const(c) = item
            && c.ident == "PARTS"
        {
            let arr = match c.expr.as_ref() {
                Expr::Reference(r) => match r.expr.as_ref() {
                    Expr::Array(a) => a,
                    other => {
                        return Err(vec![Diagnostic {
                            line: other.span().start().line,
                            message: "PARTS must be `&[\"prelude.rs\", ...]`".into(),
                        }]);
                    }
                },
                Expr::Array(a) => a,
                other => {
                    return Err(vec![Diagnostic {
                        line: other.span().start().line,
                        message: "PARTS must be `&[\"prelude.rs\", ...]`".into(),
                    }]);
                }
            };
            let mut names = Vec::with_capacity(arr.elems.len());
            for elem in &arr.elems {
                match elem {
                    Expr::Lit(l) => match &l.lit {
                        Lit::Str(s) => names.push(s.value()),
                        _ => {
                            return Err(vec![Diagnostic {
                                line: l.span().start().line,
                                message: "PARTS entries must be string literals".into(),
                            }]);
                        }
                    },
                    other => {
                        return Err(vec![Diagnostic {
                            line: other.span().start().line,
                            message: "PARTS entries must be string literals".into(),
                        }]);
                    }
                }
            }
            return Ok(names);
        }
    }
    Err(vec![Diagnostic {
        line: 1,
        message: "api/mod.rs must declare `pub const PARTS: &[&str] = &[...];`".into(),
    }])
}

fn unraw(ident: &Ident) -> String {
    ident.unraw().to_string()
}

fn line_of(span: Span, offset: usize) -> usize {
    span.start().line + offset
}

fn attrs_line(attrs: &[Attribute], fallback: Span, offset: usize) -> usize {
    let span = attrs.first().map_or(fallback, |a| a.span());
    line_of(span, offset)
}

fn og_attr_name(attr: &Attribute) -> Option<String> {
    let segs: Vec<String> = attr
        .path()
        .segments
        .iter()
        .map(|s| unraw(&s.ident))
        .collect();
    if segs.len() == 2 && segs[0] == "og" {
        Some(segs[1].clone())
    } else {
        None
    }
}

fn doc_attr(attr: &Attribute) -> Option<String> {
    if !attr.path().is_ident("doc") {
        return None;
    }
    let Meta::NameValue(nv) = &attr.meta else {
        return None;
    };
    let Expr::Lit(l) = &nv.value else {
        return None;
    };
    let Lit::Str(s) = &l.lit else {
        return None;
    };
    let val = s.value();
    Some(val.strip_prefix(' ').unwrap_or(&val).to_string())
}

// ── Custom syn parsers for #[og::...] attribute arguments ───────────────────

struct SingleLitStr(String);
impl Parse for SingleLitStr {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let s: syn::LitStr = input.parse()?;
        if !input.is_empty() {
            return Err(input.error("unexpected extra tokens"));
        }
        Ok(Self(s.value()))
    }
}

struct SingleBool(bool);
impl Parse for SingleBool {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let b: syn::LitBool = input.parse()?;
        if !input.is_empty() {
            return Err(input.error("unexpected extra tokens"));
        }
        Ok(Self(b.value))
    }
}

struct SingleNumber(f64);
impl Parse for SingleNumber {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let lit = parse_literal(input)?;
        if !input.is_empty() {
            return Err(input.error("unexpected extra tokens"));
        }
        lit.as_f64()
            .map(Self)
            .ok_or_else(|| input.error("expected a number"))
    }
}

struct IdentList(Vec<String>);
impl Parse for IdentList {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut out = Vec::new();
        while !input.is_empty() {
            let id = Ident::parse_any(input)?;
            out.push(unraw(&id));
            if input.peek(Token![,]) {
                let _: Token![,] = input.parse()?;
            } else if !input.is_empty() {
                return Err(input.error("expected `,`"));
            }
        }
        Ok(Self(out))
    }
}

struct StrList(Vec<String>);
impl Parse for StrList {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut out = Vec::new();
        while !input.is_empty() {
            let s: syn::LitStr = input.parse()?;
            out.push(s.value());
            if input.peek(Token![,]) {
                let _: Token![,] = input.parse()?;
            } else if !input.is_empty() {
                return Err(input.error("expected `,`"));
            }
        }
        Ok(Self(out))
    }
}

fn parse_literal(input: ParseStream<'_>) -> syn::Result<Literal> {
    if input.peek(syn::LitStr) {
        let s: syn::LitStr = input.parse()?;
        return Ok(Literal::String(s.value()));
    }
    let neg = if input.peek(Token![-]) {
        let _: Token![-] = input.parse()?;
        true
    } else {
        false
    };
    if input.peek(syn::LitInt) {
        let i: syn::LitInt = input.parse()?;
        let text = if neg {
            format!("-{}", i.base10_digits())
        } else {
            i.base10_digits().to_string()
        };
        let value = text
            .parse::<f64>()
            .map_err(|_| syn::Error::new(i.span(), "invalid number"))?;
        return Ok(Literal::Number { text, value });
    }
    if input.peek(syn::LitFloat) {
        let f: syn::LitFloat = input.parse()?;
        let text = if neg {
            format!("-{}", f.base10_digits())
        } else {
            f.base10_digits().to_string()
        };
        let value = text
            .parse::<f64>()
            .map_err(|_| syn::Error::new(f.span(), "invalid number"))?;
        return Ok(Literal::Number { text, value });
    }
    if neg {
        return Err(input.error("expected a number after `-`"));
    }
    if input.peek(syn::LitBool) {
        let b: syn::LitBool = input.parse()?;
        return Ok(Literal::Word(if b.value { "true" } else { "false" }.into()));
    }
    let head = Ident::parse_any(input)?;
    let mut word = unraw(&head);
    while input.peek(Token![.]) || input.peek(Token![-]) {
        if input.peek(Token![.]) {
            let _: Token![.] = input.parse()?;
            word.push('.');
        } else {
            let _: Token![-] = input.parse()?;
            word.push('-');
        }
        let part = Ident::parse_any(input)?;
        word.push_str(&unraw(&part));
    }
    Ok(Literal::Word(word))
}

struct LiteralList(Vec<Literal>);
impl Parse for LiteralList {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut out = Vec::new();
        while !input.is_empty() {
            if input.peek(Ident::peek_any) && input.peek2(Token![=]) {
                let name = unraw(&Ident::parse_any(input)?);
                let _: Token![=] = input.parse()?;
                let value = Box::new(parse_literal(input)?);
                out.push(Literal::Field { name, value });
            } else {
                out.push(parse_literal(input)?);
            }
            if input.peek(Token![,]) {
                let _: Token![,] = input.parse()?;
            } else if !input.is_empty() {
                return Err(input.error("expected `,`"));
            }
        }
        Ok(Self(out))
    }
}

struct ModuleAttr {
    name: Option<String>,
    place: Place,
    visibility: Visibility,
    publish: bool,
    split: Vec<String>,
    core: Vec<String>,
}

impl Parse for ModuleAttr {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut out = ModuleAttr {
            name: None,
            place: Place::Namespace,
            visibility: Visibility::Public,
            publish: true,
            split: Vec::new(),
            core: Vec::new(),
        };
        while !input.is_empty() {
            let key = Ident::parse_any(input)?;
            let k = unraw(&key);
            if k == "place" && input.peek(Token![=]) {
                let _: Token![=] = input.parse()?;
                let v = unraw(&Ident::parse_any(input)?);
                out.place = match v.as_str() {
                    "namespace" => Place::Namespace,
                    "root" => Place::Root,
                    "top" => Place::Top,
                    _ => {
                        return Err(syn::Error::new(
                            key.span(),
                            "`place` is one of namespace, root, top",
                        ));
                    }
                };
            } else if k == "visibility" && input.peek(Token![=]) {
                let _: Token![=] = input.parse()?;
                let v = unraw(&Ident::parse_any(input)?);
                out.visibility = match v.as_str() {
                    "public" => Visibility::Public,
                    "internal" => Visibility::Internal,
                    _ => {
                        return Err(syn::Error::new(
                            key.span(),
                            "`visibility` is one of public, internal",
                        ));
                    }
                };
            } else if k == "publish" && input.peek(Token![=]) {
                let _: Token![=] = input.parse()?;
                let b: syn::LitBool = input.parse()?;
                out.publish = b.value;
            } else if k == "split" && input.peek(syn::token::Paren) {
                let content;
                syn::parenthesized!(content in input);
                let words = content.parse::<IdentList>()?.0;
                if words == ["none"] {
                    out.split.clear();
                } else if !words.is_empty() && !words.iter().any(|w| w == "none") {
                    out.split.extend(words);
                } else {
                    return Err(syn::Error::new(
                        key.span(),
                        "`split` names engine wasm modules or `none`",
                    ));
                }
            } else if k == "core" && input.peek(syn::token::Paren) {
                let content;
                syn::parenthesized!(content in input);
                let words = content.parse::<IdentList>()?.0;
                if words.is_empty() {
                    return Err(syn::Error::new(key.span(), "`core(...)` cannot be empty"));
                }
                out.core.extend(words);
            } else if out.name.is_none() && !input.peek(Token![=]) && !input.peek(syn::token::Paren)
            {
                out.name = Some(k);
            } else {
                return Err(syn::Error::new(
                    key.span(),
                    format!("unknown option `{k}` in `og::module`"),
                ));
            }
            if input.peek(Token![,]) {
                let _: Token![,] = input.parse()?;
            } else if !input.is_empty() {
                return Err(input.error("expected `,`"));
            }
        }
        Ok(out)
    }
}

struct ColumnAttr {
    array: String,
    stride: u32,
    capacity: bool,
    list: bool,
    value: TypeRef,
}

impl Parse for ColumnAttr {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut out = ColumnAttr {
            array: String::new(),
            stride: 0,
            capacity: false,
            list: false,
            value: TypeRef::named(""),
        };
        while !input.is_empty() {
            let key = Ident::parse_any(input)?;
            let k = unraw(&key);
            match k.as_str() {
                "array" => {
                    let _: Token![=] = input.parse()?;
                    out.array = unraw(&Ident::parse_any(input)?);
                }
                "stride" => {
                    let _: Token![=] = input.parse()?;
                    let n: syn::LitInt = input.parse()?;
                    out.stride = n.base10_parse()?;
                }
                "capacity" => {
                    if input.peek(Token![=]) {
                        let _: Token![=] = input.parse()?;
                        let b: syn::LitBool = input.parse()?;
                        out.capacity = b.value;
                    } else {
                        out.capacity = true;
                    }
                }
                "list" => {
                    if input.peek(Token![=]) {
                        let _: Token![=] = input.parse()?;
                        let b: syn::LitBool = input.parse()?;
                        out.list = b.value;
                    } else {
                        out.list = true;
                    }
                }
                "value" => {
                    let _: Token![=] = input.parse()?;
                    let ty: Type = input.parse()?;
                    out.value = parse_type_ref(&ty)
                        .ok_or_else(|| syn::Error::new(ty.span(), "invalid column value type"))?;
                }
                _ => {
                    return Err(syn::Error::new(
                        key.span(),
                        format!("unknown option `{k}` in `og::column`"),
                    ));
                }
            }
            if input.peek(Token![,]) {
                let _: Token![,] = input.parse()?;
            } else if !input.is_empty() {
                return Err(input.error("expected `,`"));
            }
        }
        Ok(out)
    }
}

struct UnionAttr {
    repr: UnionRepr,
}

impl Parse for UnionAttr {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let key = Ident::parse_any(input)?;
        if unraw(&key) == "primitive" && input.is_empty() {
            return Ok(Self {
                repr: UnionRepr::Primitive,
            });
        }
        if unraw(&key) != "tag" {
            return Err(syn::Error::new(
                key.span(),
                "expected `primitive` or `tag = \"...\"`",
            ));
        }
        let _: Token![=] = input.parse()?;
        let s: syn::LitStr = input.parse()?;
        if !input.is_empty() {
            return Err(input.error("unexpected extra tokens"));
        }
        Ok(Self {
            repr: UnionRepr::Tagged(s.value()),
        })
    }
}

fn parse_type_ref(ty: &Type) -> Option<TypeRef> {
    let Type::Path(tp) = ty else {
        return None;
    };
    if tp.qself.is_some() || tp.path.segments.len() != 1 {
        return None;
    }
    let seg = tp.path.segments.first()?;
    let name = unraw(&seg.ident);
    let args = match &seg.arguments {
        PathArguments::None => Vec::new(),
        PathArguments::AngleBracketed(ab) => {
            let mut out = Vec::with_capacity(ab.args.len());
            for arg in &ab.args {
                match arg {
                    GenericArgument::Type(t) => out.push(parse_type_ref(t)?),
                    GenericArgument::Const(Expr::Lit(l)) => {
                        let Lit::Int(i) = &l.lit else {
                            return None;
                        };
                        out.push(TypeRef::Int(i.base10_parse().ok()?));
                    }
                    _ => return None,
                }
            }
            out
        }
        PathArguments::Parenthesized(_) => return None,
    };
    Some(TypeRef::Named { name, args })
}

fn parse_expr_literal(expr: &Expr) -> Option<Literal> {
    match expr {
        Expr::Lit(l) => match &l.lit {
            Lit::Str(s) => Some(Literal::String(s.value())),
            Lit::Bool(b) => Some(Literal::Word(if b.value { "true" } else { "false" }.into())),
            Lit::Int(i) => {
                let text = i.base10_digits().to_string();
                let value = text.parse::<f64>().ok()?;
                Some(Literal::Number { text, value })
            }
            Lit::Float(f) => {
                let text = f.base10_digits().to_string();
                let value = text.parse::<f64>().ok()?;
                Some(Literal::Number { text, value })
            }
            _ => None,
        },
        Expr::Unary(u) if matches!(u.op, UnOp::Neg(_)) => match parse_expr_literal(&u.expr)? {
            Literal::Number { text, value } => Some(Literal::Number {
                text: format!("-{text}"),
                value: -value,
            }),
            _ => None,
        },
        Expr::Path(p) if p.qself.is_none() && p.path.segments.len() == 1 => {
            Some(Literal::Word(unraw(&p.path.segments[0].ident)))
        }
        _ => None,
    }
}

// ── Loader implementation ───────────────────────────────────────────────────

impl Loader {
    fn error(&mut self, line: usize, message: impl Into<String>) {
        self.diags.push(Diagnostic {
            line,
            message: message.into(),
        });
    }

    pub fn load_file(&mut self, src: &str, offset: usize, api: &mut Api) {
        let file = match syn::parse_file(src) {
            Ok(f) => f,
            Err(e) => {
                self.error(line_of(e.span(), offset), e.to_string());
                return;
            }
        };

        let mut inner_docs = Vec::new();
        let mut is_package = false;
        let mut file_module: Option<(ModuleAttr, usize)> = None;
        let mut file_part: Option<(String, usize)> = None;

        for attr in &file.attrs {
            if let Some(d) = doc_attr(attr) {
                inner_docs.push(d);
                continue;
            }
            let Some(name) = og_attr_name(attr) else {
                self.error(
                    line_of(attr.span(), offset),
                    "unknown inner attribute; expected `#[og::package]`, `#[og::module]` or `#[og::part]`",
                );
                continue;
            };
            match name.as_str() {
                "package" => match attr.parse_args::<SingleLitStr>() {
                    Ok(SingleLitStr(pkg)) => {
                        api.package = pkg;
                        is_package = true;
                    }
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "module" => match attr.parse_args::<ModuleAttr>() {
                    Ok(ma) => {
                        let line = attrs_line(&file.attrs, attr.span(), offset);
                        file_module = Some((ma, line));
                    }
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "part" => match attr.parse_args::<IdentList>() {
                    Ok(IdentList(names)) if names.len() == 1 => {
                        file_part = Some((names[0].clone(), line_of(attr.span(), offset)));
                    }
                    Ok(_) => self.error(
                        line_of(attr.span(), offset),
                        "`#![og::part(<module>)]` names one module",
                    ),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                other => self.error(
                    line_of(attr.span(), offset),
                    format!("unknown inner attribute `og::{other}`"),
                ),
            }
        }

        if let Some((ma, line)) = file_module {
            let Some(name) = ma.name else {
                self.error(line, "`#![og::module(<name>, ...)]` requires a module name");
                return;
            };
            let mut module = Module {
                name,
                doc: inner_docs,
                place: ma.place,
                visibility: ma.visibility,
                publish: ma.publish,
                core: ma.core,
                split: ma.split,
                items: Vec::new(),
                line,
            };
            self.load_module_items(&file.items, offset, &mut module);
            api.modules.push(module);
            return;
        }

        if let Some((target, line)) = file_part {
            let Some(module) = api.modules.iter_mut().find(|m| m.name == target) else {
                self.error(
                    line,
                    format!("`#![og::part({target})]` refers to undeclared module `{target}`"),
                );
                return;
            };
            self.load_module_items(&file.items, offset, module);
            return;
        }

        if is_package || !inner_docs.is_empty() {
            api.doc.extend(inner_docs);
        }

        // Top-level file (prelude.rs or single-file IDL): units and inline `pub mod`.
        for item in &file.items {
            match item {
                SynItem::Struct(s) => {
                    let line = attrs_line(&s.attrs, s.span(), offset);
                    let mut doc = Vec::new();
                    let mut is_unit = false;
                    for attr in &s.attrs {
                        if let Some(d) = doc_attr(attr) {
                            doc.push(d);
                        } else if og_attr_name(attr).as_deref() == Some("unit") {
                            is_unit = true;
                        } else {
                            self.error(
                                line_of(attr.span(), offset),
                                "unknown attribute on top-level struct; expected `#[og::unit]`",
                            );
                        }
                    }
                    if is_unit {
                        api.units.push(Unit {
                            name: unraw(&s.ident),
                            doc,
                            line,
                        });
                    } else {
                        self.error(
                            line,
                            "top-level struct must be marked `#[og::unit]` (types live inside a module)",
                        );
                    }
                }
                SynItem::Mod(m) => {
                    let line = attrs_line(&m.attrs, m.span(), offset);
                    let mut doc = Vec::new();
                    let mut ma = ModuleAttr {
                        name: None,
                        place: Place::Namespace,
                        visibility: Visibility::Public,
                        publish: true,
                        split: Vec::new(),
                        core: Vec::new(),
                    };
                    for attr in &m.attrs {
                        if let Some(d) = doc_attr(attr) {
                            doc.push(d);
                        } else if og_attr_name(attr).as_deref() == Some("module") {
                            match attr.parse_args::<ModuleAttr>() {
                                Ok(parsed) => ma = parsed,
                                Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                            }
                        } else {
                            self.error(
                                line_of(attr.span(), offset),
                                "unknown attribute on module; expected `#[og::module(...)]`",
                            );
                        }
                    }
                    let mut module = Module {
                        name: ma.name.unwrap_or_else(|| unraw(&m.ident)),
                        doc,
                        place: ma.place,
                        visibility: ma.visibility,
                        publish: ma.publish,
                        core: ma.core,
                        split: ma.split,
                        items: Vec::new(),
                        line,
                    };
                    if let Some((_, items)) = &m.content {
                        self.load_module_items(items, offset, &mut module);
                    }
                    api.modules.push(module);
                }
                other => {
                    self.error(
                        line_of(other.span(), offset),
                        "unexpected top-level item; expected `#[og::unit] pub struct` or `pub mod`",
                    );
                }
            }
        }
    }

    fn load_module_items(&mut self, items: &[SynItem], offset: usize, module: &mut Module) {
        for item in items {
            match item {
                SynItem::Fn(f) => {
                    if let Some(it) = self.load_fn_item(f, offset) {
                        module.items.push(it);
                    }
                }
                SynItem::Const(c) => {
                    if let Some(it) = self.load_const_item(c, offset) {
                        module.items.push(it);
                    }
                }
                SynItem::Struct(s) => {
                    if let Some(it) = self.load_struct_item(s, offset) {
                        module.items.push(it);
                    }
                }
                SynItem::Enum(e) => {
                    if let Some(it) = self.load_enum_item(e, offset) {
                        module.items.push(it);
                    }
                }
                SynItem::Trait(t) => {
                    if let Some(it) = self.load_trait_item(t, offset) {
                        module.items.push(it);
                    }
                }
                SynItem::Impl(imp) => {
                    self.load_resource_methods(imp, offset, module);
                }
                other => self.error(
                    line_of(other.span(), offset),
                    "unexpected item in IDL module; expected fn, const, struct, enum, trait or impl",
                ),
            }
        }
    }

    fn load_fn_item(&mut self, f: &syn::ItemFn, offset: usize) -> Option<Item> {
        let line = attrs_line(&f.attrs, f.span(), offset);
        let mut is_callback = false;
        for attr in &f.attrs {
            if og_attr_name(attr).as_deref() == Some("callback") {
                is_callback = true;
            }
        }
        let parsed = self.load_sig(&f.attrs, &f.sig, line, offset, is_callback)?;
        if is_callback {
            Some(Item::Callback(Callback {
                name: parsed.name,
                doc: parsed.doc,
                params: parsed.params,
                returns: parsed.returns,
                line: parsed.line,
            }))
        } else {
            Some(Item::Fn(parsed))
        }
    }

    fn load_sig(
        &mut self,
        attrs: &[Attribute],
        sig: &syn::Signature,
        line: usize,
        offset: usize,
        is_callback: bool,
    ) -> Option<Function> {
        let name = unraw(&sig.ident);
        let mut func = Function {
            name,
            doc: Vec::new(),
            aliases: Vec::new(),
            generics: Vec::new(),
            params: Vec::new(),
            returns: TypeRef::named("Void"),
            returns_doc: Vec::new(),
            publish: None,
            host: true,
            custom: false,
            reads: Vec::new(),
            writes: Vec::new(),
            line,
        };
        for attr in attrs {
            if let Some(d) = doc_attr(attr) {
                func.doc.push(d);
                continue;
            }
            let Some(aname) = og_attr_name(attr) else {
                self.error(line_of(attr.span(), offset), "unknown attribute on fn");
                continue;
            };
            match aname.as_str() {
                "callback" if is_callback => {}
                "aliases" => match attr.parse_args::<SingleLitStr>() {
                    Ok(SingleLitStr(s)) => func.aliases.push(s),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "returns" => match attr.parse_args::<SingleLitStr>() {
                    Ok(SingleLitStr(s)) => func.returns_doc.push(s),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "publish" => match attr.parse_args::<SingleBool>() {
                    Ok(SingleBool(b)) => func.publish = Some(b),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "host" => match attr.parse_args::<SingleBool>() {
                    Ok(SingleBool(b)) => func.host = b,
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "reads" if !is_callback => match attr.parse_args::<IdentList>() {
                    Ok(IdentList(names)) => func.reads.extend(names),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "writes" if !is_callback => match attr.parse_args::<IdentList>() {
                    Ok(IdentList(names)) => func.writes.extend(names),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "custom" => {
                    if matches!(attr.meta, Meta::Path(_)) {
                        func.custom = true;
                    } else {
                        match attr.parse_args::<SingleBool>() {
                            Ok(SingleBool(b)) => func.custom = b,
                            Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                        }
                    }
                }
                other => self.error(
                    line_of(attr.span(), offset),
                    format!("unknown attribute `og::{other}` on fn `{}`", func.name),
                ),
            }
        }
        for gp in &sig.generics.params {
            let GenericParam::Type(tp) = gp else {
                self.error(
                    line_of(gp.span(), offset),
                    "only type generics `<Name: Bound>` are supported",
                );
                continue;
            };
            let bound = tp.bounds.first().and_then(|b| match b {
                TypeParamBound::Trait(tb) => {
                    let ty = Type::Path(syn::TypePath {
                        qself: None,
                        path: tb.path.clone(),
                    });
                    parse_type_ref(&ty)
                }
                _ => None,
            });
            match bound {
                Some(bound) => func.generics.push(Generic {
                    name: unraw(&tp.ident),
                    bound,
                    line: line_of(tp.span(), offset),
                }),
                None => self.error(
                    line_of(tp.span(), offset),
                    "a generic requires a bound `<Name: Bound>`",
                ),
            }
        }
        for arg in &sig.inputs {
            let FnArg::Typed(pt) = arg else {
                self.error(line_of(arg.span(), offset), "unexpected receiver parameter");
                continue;
            };
            let Pat::Ident(pi) = pt.pat.as_ref() else {
                self.error(
                    line_of(pt.pat.span(), offset),
                    "parameter needs a plain name",
                );
                continue;
            };
            let Some(ty) = parse_type_ref(&pt.ty) else {
                self.error(line_of(pt.ty.span(), offset), "malformed parameter type");
                continue;
            };
            let mut param = Param {
                name: unraw(&pi.ident),
                ty,
                doc: Vec::new(),
                default: None,
                optional: false,
                flatten: false,
                line: attrs_line(&pt.attrs, pt.span(), offset),
            };
            for attr in &pt.attrs {
                if let Some(d) = doc_attr(attr) {
                    param.doc.push(d);
                    continue;
                }
                let Some(aname) = og_attr_name(attr) else {
                    self.error(line_of(attr.span(), offset), "unknown attribute on param");
                    continue;
                };
                match aname.as_str() {
                    "default" => match attr.parse_args::<LiteralList>() {
                        Ok(LiteralList(vals)) => param.default = Some(vals),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "optional" => {
                        if matches!(attr.meta, Meta::Path(_)) {
                            param.optional = true;
                        } else {
                            match attr.parse_args::<SingleBool>() {
                                Ok(SingleBool(b)) => param.optional = b,
                                Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                            }
                        }
                    }
                    "flatten" => {
                        if matches!(attr.meta, Meta::Path(_)) {
                            param.flatten = true;
                        } else {
                            match attr.parse_args::<SingleBool>() {
                                Ok(SingleBool(b)) => param.flatten = b,
                                Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                            }
                        }
                    }
                    other => self.error(
                        line_of(attr.span(), offset),
                        format!("unknown attribute `og::{other}` on param `{}`", param.name),
                    ),
                }
            }
            func.params.push(param);
        }
        if let ReturnType::Type(_, ty) = &sig.output {
            match parse_type_ref(ty) {
                Some(t) => func.returns = t,
                None => self.error(line_of(ty.span(), offset), "malformed return type"),
            }
        }
        Some(func)
    }

    fn load_const_item(&mut self, c: &syn::ItemConst, offset: usize) -> Option<Item> {
        let line = attrs_line(&c.attrs, c.span(), offset);
        let name = unraw(&c.ident);
        let Some(ty) = parse_type_ref(&c.ty) else {
            self.error(line_of(c.ty.span(), offset), "malformed const type");
            return None;
        };
        let mut doc = Vec::new();
        let mut is_value = false;
        for attr in &c.attrs {
            if let Some(d) = doc_attr(attr) {
                doc.push(d);
            } else if og_attr_name(attr).as_deref() == Some("value") {
                is_value = true;
            } else {
                self.error(line_of(attr.span(), offset), "unknown attribute on const");
            }
        }
        if is_value {
            return Some(Item::Value(ValueDecl {
                name,
                ty,
                doc,
                line,
            }));
        }
        let Some(value) = parse_expr_literal(&c.expr) else {
            self.error(
                line_of(c.expr.span(), offset),
                "const requires a literal value",
            );
            return None;
        };
        Some(Item::Const(Const {
            name,
            ty,
            value,
            doc,
            line,
        }))
    }

    fn load_struct_item(&mut self, s: &syn::ItemStruct, offset: usize) -> Option<Item> {
        let line = attrs_line(&s.attrs, s.span(), offset);
        let name = unraw(&s.ident);
        let mut doc = Vec::new();
        let mut aliases = Vec::new();
        let mut is_handle = false;
        let mut column: Option<ColumnAttr> = None;
        let mut desc = false;
        let mut strict = false;
        let mut record_kind: Option<RecordKind> = None;
        let mut split: Option<Vec<String>> = None;

        for attr in &s.attrs {
            if let Some(d) = doc_attr(attr) {
                doc.push(d);
                continue;
            }
            let Some(aname) = og_attr_name(attr) else {
                self.error(line_of(attr.span(), offset), "unknown attribute on struct");
                continue;
            };
            match aname.as_str() {
                "handle" => is_handle = true,
                "strict" if matches!(attr.meta, Meta::Path(_)) => strict = true,
                "column" => match attr.parse_args::<ColumnAttr>() {
                    Ok(c) => column = Some(c),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "desc" => {
                    if matches!(attr.meta, Meta::Path(_)) {
                        desc = true;
                    } else {
                        match attr.parse_args::<SingleBool>() {
                            Ok(SingleBool(b)) => desc = b,
                            Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                        }
                    }
                }
                "component" => record_kind = Some(RecordKind::Component),
                "resource" => record_kind = Some(RecordKind::Resource),
                "event" => record_kind = Some(RecordKind::Event),
                "aliases" => match attr.parse_args::<SingleLitStr>() {
                    Ok(SingleLitStr(a)) => aliases.push(a),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "split" => match attr.parse_args::<IdentList>() {
                    Ok(IdentList(words)) if words == ["none"] => split = Some(Vec::new()),
                    Ok(IdentList(words))
                        if !words.is_empty() && !words.iter().any(|w| w == "none") =>
                    {
                        split = Some(words);
                    }
                    Ok(_) => self.error(
                        line_of(attr.span(), offset),
                        "`#[og::split(...)]` names engine wasm modules or `none`",
                    ),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                other => self.error(
                    line_of(attr.span(), offset),
                    format!("unknown attribute `og::{other}` on struct `{name}`"),
                ),
            }
        }

        if is_handle {
            return Some(Item::Handle(Handle { name, doc, line }));
        }
        if let Some(c) = column {
            return Some(Item::Column(Column {
                name,
                doc,
                array: c.array,
                stride: c.stride,
                capacity: c.capacity,
                list: c.list,
                value: c.value,
                line,
            }));
        }

        let (fields, groups) = self.load_fields(&s.fields, offset);
        if let Some(kind) = record_kind {
            Some(Item::Record(Record {
                kind,
                name,
                doc,
                aliases,
                fields,
                groups,
                methods: Vec::new(),
                split,
                line,
            }))
        } else {
            Some(Item::Struct(Struct {
                name,
                doc,
                aliases,
                desc,
                strict,
                fields,
                groups,
                line,
            }))
        }
    }

    fn load_fields(&mut self, fields: &SynFields, offset: usize) -> (Vec<Field>, Vec<FieldGroup>) {
        let mut out = Vec::new();
        let mut groups: Vec<FieldGroup> = Vec::new();
        let named: &Punctuated<SynField, Token![,]> = match fields {
            SynFields::Named(n) => &n.named,
            SynFields::Unit => return (out, groups),
            SynFields::Unnamed(u) => {
                self.error(
                    line_of(u.span(), offset),
                    "tuple structs are not supported in the IDL",
                );
                return (out, groups);
            }
        };
        for f in named {
            let Some(ident) = &f.ident else {
                continue;
            };
            let Some(ty) = parse_type_ref(&f.ty) else {
                self.error(line_of(f.ty.span(), offset), "malformed field type");
                continue;
            };
            let mut field = Field {
                name: unraw(ident),
                ty,
                doc: Vec::new(),
                default: None,
                min: None,
                max: None,
                step: None,
                unit: None,
                worldspace: None,
                label: None,
                tunable: false,
                readonly: false,
                weak: false,
                optional: false,
                group: None,
                line: attrs_line(&f.attrs, f.span(), offset),
            };
            for attr in &f.attrs {
                if let Some(d) = doc_attr(attr) {
                    field.doc.push(d);
                    continue;
                }
                let Some(aname) = og_attr_name(attr) else {
                    self.error(line_of(attr.span(), offset), "unknown attribute on field");
                    continue;
                };
                match aname.as_str() {
                    "group" => match attr.parse_args::<StrList>() {
                        Ok(StrList(mut strs)) if !strs.is_empty() => {
                            let name = strs.remove(0);
                            groups.push(FieldGroup {
                                name,
                                doc: strs,
                                line: line_of(attr.span(), offset),
                            });
                        }
                        Ok(_) => self.error(
                            line_of(attr.span(), offset),
                            "`#[og::group(\"Heading\")]` needs a heading string",
                        ),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "default" => match attr.parse_args::<LiteralList>() {
                        Ok(LiteralList(vals)) => field.default = Some(vals),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "min" => match attr.parse_args::<SingleNumber>() {
                        Ok(SingleNumber(n)) => field.min = Some(n),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "max" => match attr.parse_args::<SingleNumber>() {
                        Ok(SingleNumber(n)) => field.max = Some(n),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "step" => match attr.parse_args::<SingleNumber>() {
                        Ok(SingleNumber(n)) => field.step = Some(n),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "unit" => match attr.parse_args::<IdentList>() {
                        Ok(IdentList(mut w)) if w.len() == 1 => field.unit = Some(w.remove(0)),
                        Ok(_) => self.error(
                            line_of(attr.span(), offset),
                            "`#[og::unit(<name>)]` names one unit",
                        ),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "worldspace" => match attr.parse_args::<IdentList>() {
                        Ok(IdentList(w)) if !w.is_empty() => field.worldspace = Some(w.join(" ")),
                        Ok(_) => self.error(
                            line_of(attr.span(), offset),
                            "`#[og::worldspace(...)]` requires a frame",
                        ),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "label" => match attr.parse_args::<SingleLitStr>() {
                        Ok(SingleLitStr(s)) => field.label = Some(s),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "tunable" => {
                        field.tunable = self.flag_or_bool(attr, offset);
                    }
                    "readonly" => {
                        field.readonly = self.flag_or_bool(attr, offset);
                    }
                    "weak" => {
                        field.weak = self.flag_or_bool(attr, offset);
                    }
                    "optional" => {
                        field.optional = self.flag_or_bool(attr, offset);
                    }
                    other => self.error(
                        line_of(attr.span(), offset),
                        format!("unknown attribute `og::{other}` on field `{}`", field.name),
                    ),
                }
            }
            field.group = groups.last().map(|g| g.name.clone());
            out.push(field);
        }
        (out, groups)
    }

    fn flag_or_bool(&mut self, attr: &Attribute, offset: usize) -> bool {
        if matches!(attr.meta, Meta::Path(_)) {
            true
        } else {
            match attr.parse_args::<SingleBool>() {
                Ok(SingleBool(b)) => b,
                Err(e) => {
                    self.error(line_of(attr.span(), offset), e.to_string());
                    false
                }
            }
        }
    }

    fn load_enum_item(&mut self, e: &syn::ItemEnum, offset: usize) -> Option<Item> {
        let line = attrs_line(&e.attrs, e.span(), offset);
        let name = unraw(&e.ident);
        let mut doc = Vec::new();
        let mut aliases = Vec::new();
        let mut union_repr: Option<UnionRepr> = None;

        for attr in &e.attrs {
            if let Some(d) = doc_attr(attr) {
                doc.push(d);
                continue;
            }
            let Some(aname) = og_attr_name(attr) else {
                self.error(line_of(attr.span(), offset), "unknown attribute on enum");
                continue;
            };
            match aname.as_str() {
                "aliases" => match attr.parse_args::<SingleLitStr>() {
                    Ok(SingleLitStr(a)) => aliases.push(a),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "union" => match attr.parse_args::<UnionAttr>() {
                    Ok(UnionAttr { repr }) => union_repr = Some(repr),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                other => self.error(
                    line_of(attr.span(), offset),
                    format!("unknown attribute `og::{other}` on enum `{name}`"),
                ),
            }
        }

        if let Some(repr) = union_repr {
            let mut cases = Vec::new();
            for v in &e.variants {
                cases.push(self.load_union_case(v, offset));
            }
            return Some(Item::Union(Union {
                name,
                doc,
                aliases,
                repr,
                cases,
                line,
            }));
        }

        let mut variants = Vec::new();
        let mut patterns = Vec::new();
        for v in &e.variants {
            let vline = attrs_line(&v.attrs, v.span(), offset);
            let mut vdoc = Vec::new();
            let mut explicit_name: Option<String> = None;
            let mut pattern: Option<String> = None;
            for attr in &v.attrs {
                if let Some(d) = doc_attr(attr) {
                    vdoc.push(d);
                    continue;
                }
                let Some(aname) = og_attr_name(attr) else {
                    self.error(line_of(attr.span(), offset), "unknown attribute on variant");
                    continue;
                };
                match aname.as_str() {
                    "name" => match attr.parse_args::<SingleLitStr>() {
                        Ok(SingleLitStr(s)) => explicit_name = Some(s),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    "pattern" => match attr.parse_args::<SingleLitStr>() {
                        Ok(SingleLitStr(s)) => pattern = Some(s),
                        Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                    },
                    other => self.error(
                        line_of(attr.span(), offset),
                        format!("unknown attribute `og::{other}` on variant"),
                    ),
                }
            }
            if !matches!(v.fields, SynFields::Unit) {
                self.error(vline, "enum variants carry no payload (use `#[og::union(tag = \"...\")]` for tagged unions)");
            }
            if let Some(pat) = pattern {
                patterns.push(Variant {
                    name: pat,
                    doc: vdoc,
                    line: vline,
                });
            } else {
                variants.push(Variant {
                    name: explicit_name.unwrap_or_else(|| unraw(&v.ident)),
                    doc: vdoc,
                    line: vline,
                });
            }
        }
        Some(Item::Enum(Enum {
            name,
            doc,
            aliases,
            variants,
            patterns,
            line,
        }))
    }

    fn load_union_case(&mut self, v: &SynVariant, offset: usize) -> Case {
        let vline = attrs_line(&v.attrs, v.span(), offset);
        let mut vdoc = Vec::new();
        let mut explicit_name: Option<String> = None;
        for attr in &v.attrs {
            if let Some(d) = doc_attr(attr) {
                vdoc.push(d);
            } else if og_attr_name(attr).as_deref() == Some("name") {
                match attr.parse_args::<SingleLitStr>() {
                    Ok(SingleLitStr(s)) => explicit_name = Some(s),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                }
            } else {
                self.error(
                    line_of(attr.span(), offset),
                    "unknown attribute on union case",
                );
            }
        }
        let payload = match &v.fields {
            SynFields::Unit => None,
            SynFields::Unnamed(u) if u.unnamed.len() == 1 => {
                let ty = parse_type_ref(&u.unnamed[0].ty);
                if ty.is_none() {
                    self.error(vline, "union payload must be a type reference");
                }
                ty
            }
            _ => {
                self.error(
                    vline,
                    "union case payload must be a single type `case(Payload)`",
                );
                None
            }
        };
        Case {
            name: explicit_name.unwrap_or_else(|| unraw(&v.ident)),
            payload,
            doc: vdoc,
            line: vline,
        }
    }

    fn load_trait_item(&mut self, t: &syn::ItemTrait, offset: usize) -> Option<Item> {
        let line = attrs_line(&t.attrs, t.span(), offset);
        let name = unraw(&t.ident);
        let mut iface = Interface {
            name,
            doc: Vec::new(),
            aliases: Vec::new(),
            extends: None,
            publish: None,
            custom: false,
            members: Vec::new(),
            line,
        };
        for attr in &t.attrs {
            if let Some(d) = doc_attr(attr) {
                iface.doc.push(d);
                continue;
            }
            let Some(aname) = og_attr_name(attr) else {
                self.error(line_of(attr.span(), offset), "unknown attribute on trait");
                continue;
            };
            match aname.as_str() {
                "aliases" => match attr.parse_args::<SingleLitStr>() {
                    Ok(SingleLitStr(a)) => iface.aliases.push(a),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "publish" => match attr.parse_args::<SingleBool>() {
                    Ok(SingleBool(b)) => iface.publish = Some(b),
                    Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                },
                "custom" => iface.custom = self.flag_or_bool(attr, offset),
                other => self.error(
                    line_of(attr.span(), offset),
                    format!(
                        "unknown attribute `og::{other}` on interface `{}`",
                        iface.name
                    ),
                ),
            }
        }
        if let Some(TypeParamBound::Trait(tb)) = t.supertraits.first()
            && let Some(seg) = tb.path.segments.last()
        {
            iface.extends = Some(unraw(&seg.ident));
        }
        for mem in &t.items {
            match mem {
                TraitItem::Const(c) => {
                    let mline = attrs_line(&c.attrs, c.span(), offset);
                    let Some(ty) = parse_type_ref(&c.ty) else {
                        self.error(line_of(c.ty.span(), offset), "malformed prop type");
                        continue;
                    };
                    let mut prop = Prop {
                        name: unraw(&c.ident),
                        ty,
                        doc: Vec::new(),
                        publish: None,
                        host: true,
                        custom: false,
                        line: mline,
                    };
                    for attr in &c.attrs {
                        if let Some(d) = doc_attr(attr) {
                            prop.doc.push(d);
                            continue;
                        }
                        let Some(aname) = og_attr_name(attr) else {
                            self.error(line_of(attr.span(), offset), "unknown attribute on prop");
                            continue;
                        };
                        match aname.as_str() {
                            "prop" => {}
                            "publish" => match attr.parse_args::<SingleBool>() {
                                Ok(SingleBool(b)) => prop.publish = Some(b),
                                Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                            },
                            "host" => match attr.parse_args::<SingleBool>() {
                                Ok(SingleBool(b)) => prop.host = b,
                                Err(e) => self.error(line_of(attr.span(), offset), e.to_string()),
                            },
                            "custom" => prop.custom = self.flag_or_bool(attr, offset),
                            other => self.error(
                                line_of(attr.span(), offset),
                                format!("unknown attribute `og::{other}` on prop `{}`", prop.name),
                            ),
                        }
                    }
                    iface.members.push(Member::Prop(prop));
                }
                TraitItem::Fn(f) => {
                    let mline = attrs_line(&f.attrs, f.span(), offset);
                    if let Some(func) = self.load_sig(&f.attrs, &f.sig, mline, offset, false) {
                        iface.members.push(Member::Fn(func));
                    }
                }
                other => self.error(
                    line_of(other.span(), offset),
                    "unexpected member in interface trait; expected `#[og::prop] const` or `fn`",
                ),
            }
        }
        Some(Item::Interface(iface))
    }

    fn load_resource_methods(&mut self, imp: &syn::ItemImpl, offset: usize, module: &mut Module) {
        let Some(target) = parse_type_ref(&imp.self_ty).map(|t| t.name().to_string()) else {
            self.error(
                line_of(imp.self_ty.span(), offset),
                "impl target must be a resource name",
            );
            return;
        };
        let mut methods = Vec::new();
        for item in &imp.items {
            match item {
                syn::ImplItem::Fn(f) => {
                    let mline = attrs_line(&f.attrs, f.span(), offset);
                    if let Some(func) = self.load_sig(&f.attrs, &f.sig, mline, offset, false) {
                        methods.push(func);
                    }
                }
                other => self.error(
                    line_of(other.span(), offset),
                    "only `fn` methods are supported inside resource `impl` blocks",
                ),
            }
        }
        if let Some(Item::Record(r)) = module.items.iter_mut().find(
            |i| matches!(i, Item::Record(r) if r.kind == RecordKind::Resource && r.name == target),
        ) {
            r.methods.extend(methods);
        } else {
            self.error(
                line_of(imp.span(), offset),
                format!(
                    "`impl {target}` does not match any resource in module `{}`",
                    module.name
                ),
            );
        }
    }
}
