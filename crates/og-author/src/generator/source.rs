//! Source-bound edits to default data exports. This is a text patch primitive,
//! not a file writer: its caller must check types, evaluate and validate the
//! patched module before committing it under the project's edit lock.
//!
//! Never follow identifiers or evaluate expressions to find a writable value.
//! A source snapshot and JSON Pointer identify a direct literal, not a runtime
//! entity or a shared definition. Kind-specific provenance supplies that identity.

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Comment, Expression, ImportDeclarationSpecifier, ImportOrExportKind, ObjectExpression,
    ObjectProperty, ObjectPropertyKind, Statement,
};
use oxc_parser::Parser;
use oxc_semantic::{Scoping, SemanticBuilder, SymbolId};
use oxc_span::{GetSpan, SourceType, Span};
use serde_json::Value;
use std::collections::BTreeMap;

/// Original bytes, before TS transformation. Keep this snapshot with the
/// provenance of an evaluated entry, never reconstruct it from current text.
#[derive(Clone, Debug)]
pub struct Source {
    file: String,
    text: String,
}

impl Source {
    pub(super) fn text(&self) -> &str {
        &self.text
    }
}

/// An expected source value (None means absent), and its proposed replacement.
/// Paths are RFC 6901 JSON Pointers; the empty path names the default export.
#[derive(Clone, Debug)]
pub struct Edit {
    pub path: String,
    pub expected: Option<Value>,
    pub value: Value,
}

/// UTF-8 byte offsets and one-based Unicode scalar line/column in original TS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub start: u32,
    pub end: u32,
    pub line: usize,
    pub column: usize,
}

/// Missing properties point to their containing object. Computed or ambiguous
/// values return a diagnostic instead of pretending to have a literal value.
#[derive(Clone, Debug)]
pub struct Field {
    pub location: Location,
    pub value: Option<Value>,
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub code: &'static str,
    pub file: String,
    pub path: String,
    pub location: Location,
    pub message: String,
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}:{}: {} ({}): {}",
            self.file, self.location.line, self.location.column, self.code, self.path, self.message
        )
    }
}

impl std::error::Error for Diagnostic {}

struct Failure {
    code: &'static str,
    span: Span,
    message: String,
    path: Option<String>,
}

fn fail(code: &'static str, span: Span, message: impl Into<String>) -> Failure {
    Failure {
        code,
        span,
        message: message.into(),
        path: None,
    }
}

fn computed(span: Span) -> Failure {
    fail(
        "computed-source",
        span,
        "edit the source expression; only unique direct literals are writable",
    )
}

impl Source {
    pub fn new(file: &str, text: &str) -> Self {
        Self {
            file: file.into(),
            text: text.into(),
        }
    }

    /// Byte identity for a source-bound edit intent. Paths do not enter it.
    pub fn digest(&self) -> String {
        blake3::hash(self.text.as_bytes()).to_hex().to_string()
    }

    fn location(&self, span: Span) -> Location {
        let before = &self.text[..span.start as usize];
        Location {
            start: span.start,
            end: span.end,
            line: before.bytes().filter(|&b| b == b'\n').count() + 1,
            column: before.rsplit('\n').next().unwrap_or("").chars().count() + 1,
        }
    }

    fn diagnostic(&self, path: &str, failure: Failure) -> Diagnostic {
        Diagnostic {
            code: failure.code,
            file: self.file.clone(),
            path: failure.path.unwrap_or_else(|| path.into()),
            location: self.location(failure.span),
            message: failure.message,
        }
    }

    fn with_root<T>(
        &self,
        path: &str,
        f: impl FnOnce(&Expression<'_>, &[Comment], Option<&str>, &References<'_>) -> Result<T, Failure>,
    ) -> Result<T, Diagnostic> {
        let allocator = Allocator::default();
        let source_type = SourceType::from_path(&self.file).map_err(|e| {
            self.diagnostic(path, fail("invalid-source", Span::default(), e.to_string()))
        })?;
        let parsed = Parser::new(&allocator, &self.text, source_type).parse();
        if !parsed.diagnostics.is_empty() {
            return Err(self.diagnostic(
                path,
                fail(
                    "invalid-source",
                    parsed.diagnostics[0]
                        .labels
                        .first()
                        .map_or(Span::default(), |l| {
                            Span::new(l.offset(), l.offset() + l.len())
                        }),
                    format!("{:?}", parsed.diagnostics),
                ),
            ));
        }
        let semantics = SemanticBuilder::new()
            .with_check_syntax_error(true)
            .build(&parsed.program);
        if !semantics.diagnostics.is_empty() {
            return Err(self.diagnostic(
                path,
                fail(
                    "invalid-source",
                    semantics.diagnostics[0]
                        .labels
                        .first()
                        .map_or(Span::default(), |l| {
                            Span::new(l.offset(), l.offset() + l.len())
                        }),
                    format!("{:?}", semantics.diagnostics),
                ),
            ));
        }
        let defaults: Vec<_> = parsed
            .program
            .body
            .iter()
            .filter_map(|s| {
                if let Statement::ExportDefaultDeclaration(d) = s {
                    Some(d)
                } else {
                    None
                }
            })
            .collect();
        let result = match defaults.as_slice() {
            [d] => d
                .declaration
                .as_expression()
                .ok_or_else(|| computed(d.span))
                .and_then(|root| {
                    let content = factory(root, &parsed.program, semantics.semantic.scoping());
                    let (kind, value) = content.unwrap_or((None, root));
                    let references = References::new(&parsed.program, semantics.semantic.scoping());
                    f(value, &parsed.program.comments, kind, &references)
                }),
            _ => Err(fail(
                "invalid-source",
                Span::default(),
                "expected one default data export",
            )),
        };
        result.map_err(|e| self.diagnostic(path, e))
    }

    /// Discover an entry without executing it. Only a direct imported
    /// author.file.<kind>(value) call identifies content, never an alias,
    /// lookalike local object, helper result or re-exported factory.
    pub fn content_kind(&self) -> Result<String, Diagnostic> {
        self.with_root("", |root, _, kind, _| {
            kind.map(str::to_string).ok_or_else(|| fail(
                "missing-factory", root.span(),
                "default-export a direct file.<kind>(value) call imported from @origingame/engine/author",
            ))
        })
    }

    pub fn field(&self, path: &str) -> Result<Field, Diagnostic> {
        self.with_root(path, |root, _, _, references| {
            let target = locate(root, &segments(path)?)?;
            Ok(Field {
                location: self.location(target.span()),
                value: match target {
                    Target::Value(e) => Some(literal(e, references)?),
                    Target::Missing(_, _) | Target::Append(_) => None,
                },
            })
        })
    }

    /// Resolve a `file.table` row's field by literal row `id` into an RFC 6901
    /// JSON Pointer (`/rows/<index>/values/<field>`). Refuses computed `rows`
    /// arrays, non-literal row objects/IDs, duplicate IDs, or missing rows with
    /// exact source locations.
    pub fn table_row_field_pointer(&self, row_id: &str, field: &str) -> Result<String, Diagnostic> {
        let escaped_field = field.replace('~', "~0").replace('/', "~1");
        self.with_root("/rows", |root, _, kind, references| {
            if kind != Some("table") {
                return Err(fail(
                    "invalid-source",
                    root.span(),
                    "expected a `file.table(...)` declaration",
                ));
            }
            let Expression::ObjectExpression(obj) = root.get_inner_expression() else {
                return Err(computed(root.span()));
            };
            let props = properties(obj)?;
            let Some(rows_prop) = props.get("rows") else {
                return Err(fail("missing-row", obj.span, "table has no `rows` array"));
            };
            let Expression::ArrayExpression(array) = rows_prop.value.get_inner_expression() else {
                return Err(computed(rows_prop.value.span()));
            };
            let mut matched: Option<(usize, Span)> = None;
            for (index, element) in array.elements.iter().enumerate() {
                let Some(expr) = element.as_expression() else {
                    return Err(computed(element.span()));
                };
                let Expression::ObjectExpression(row_obj) = expr.get_inner_expression() else {
                    return Err(computed(expr.span()));
                };
                let row_props = properties(row_obj)?;
                let Some(id_prop) = row_props.get("id") else {
                    return Err(computed(row_obj.span));
                };
                let id_val = literal(&id_prop.value, references)?;
                let Some(id_str) = id_val.as_str() else {
                    return Err(computed(id_prop.value.span()));
                };
                if id_str == row_id {
                    if matched.is_some() {
                        return Err(fail(
                            "duplicate-row",
                            row_obj.span,
                            format!("table has more than one row with id '{row_id}'"),
                        ));
                    }
                    matched = Some((index, row_obj.span));
                }
            }
            let Some((index, _)) = matched else {
                return Err(fail(
                    "missing-row",
                    array.span,
                    format!("table has no literal row with id '{row_id}'"),
                ));
            };
            Ok(format!("/rows/{index}/values/{escaped_field}"))
        })
    }

    /// Map many evaluated paths in one parse/tree walk. A computed/ambiguous
    /// ancestor supplies its expression span, never a claim of writability or
    /// an invented location in an imported helper. Does not decode literals.
    pub fn locations(&self, paths: &[&str]) -> Result<Vec<Location>, Diagnostic> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        self.with_root("", |root, _, _, _| {
            let mut wanted = Positions::default();
            for (i, path) in paths.iter().enumerate() {
                let mut node = &mut wanted;
                for segment in segments(path)? {
                    node = node.children.entry(segment).or_default();
                }
                node.indices.push(i);
            }
            let lines: Vec<_> = std::iter::once(0)
                .chain(self.text.match_indices('\n').map(|(i, _)| i + 1))
                .collect();
            // Prefix counts avoid rescanning a long, single-line generated
            // declaration for every reference. Columns still count scalars.
            let mut extra = 0;
            let wide: Vec<_> = self
                .text
                .char_indices()
                .filter(|(_, c)| !c.is_ascii())
                .map(|(i, c)| {
                    extra += c.len_utf8() - 1;
                    (i, extra)
                })
                .collect();
            let extra_before = |at| {
                let i = wide.partition_point(|&(start, _)| start < at);
                if i == 0 { 0 } else { wide[i - 1].1 }
            };
            let location = |span: Span| {
                let start = span.start as usize;
                let line = lines.partition_point(|&i| i <= start) - 1;
                Location {
                    start: span.start,
                    end: span.end,
                    line: line + 1,
                    column: start - lines[line] - (extra_before(start) - extra_before(lines[line]))
                        + 1,
                }
            };
            let mut out = vec![location(root.span()); paths.len()];
            wanted.capture(root, &location, &mut out);
            Ok(out)
        })
    }

    /// Remove an authored object property or array element, never a computed
    /// value. Commas are selected from AST sibling boundaries; comments inside
    /// the removal span are rejected rather than silently discarded.
    pub fn unset(&self, current: &str, path: &str) -> Result<String, Diagnostic> {
        if current != self.text {
            return Err(self.diagnostic(
                path,
                fail(
                    "source-conflict",
                    Span::default(),
                    "source changed; re-read before saving",
                ),
            ));
        }
        let text = self.with_root(path, |root, comments, _, references| {
            let mut parts = segments(path)?;
            let key = parts.pop().ok_or_else(|| {
                fail(
                    "invalid-pointer",
                    root.span(),
                    "cannot unset the default export",
                )
            })?;
            let Target::Value(parent) = locate(root, &parts)? else {
                return Err(fail("missing-source", root.span(), "parent does not exist"));
            };
            let (span, siblings, end) = match parent.get_inner_expression() {
                Expression::ObjectExpression(object) => {
                    let props = properties(object)?;
                    let prop = props.get(&key).ok_or_else(|| {
                        fail("missing-source", object.span, "property does not exist")
                    })?;
                    literal(&prop.value, references)?;
                    (
                        prop.span,
                        object
                            .properties
                            .iter()
                            .map(GetSpan::span)
                            .collect::<Vec<_>>(),
                        object.span.end - 1,
                    )
                }
                Expression::ArrayExpression(array) => {
                    let index = key
                        .parse::<usize>()
                        .ok()
                        .filter(|i| i.to_string() == key)
                        .ok_or_else(|| computed(array.span))?;
                    if array.elements.iter().any(|e| e.as_expression().is_none()) {
                        return Err(computed(array.span));
                    }
                    let element = array.elements.get(index).ok_or_else(|| {
                        fail("missing-source", array.span, "element does not exist")
                    })?;
                    literal(element.as_expression().expect("checked above"), references)?;
                    (
                        element.span(),
                        array.elements.iter().map(GetSpan::span).collect::<Vec<_>>(),
                        array.span.end - 1,
                    )
                }
                _ => return Err(computed(parent.span())),
            };
            let index = siblings
                .iter()
                .position(|s| *s == span)
                .expect("AST sibling");
            let next = siblings.get(index + 1).map_or(end, |s| s.start);
            let tail = &self.text[span.end as usize..next as usize];
            let (start, end) = if let Some(comma) = tail.find(',') {
                (span.start, span.end + comma as u32 + 1)
            } else if index > 0 {
                let previous = siblings[index - 1].end;
                let comma = self.text[previous as usize..span.start as usize]
                    .rfind(',')
                    .ok_or_else(|| computed(span))?;
                (previous + comma as u32, span.end)
            } else {
                (span.start, span.end)
            };
            if comments
                .iter()
                .any(|c| c.span.start < end && c.span.end > start)
            {
                return Err(fail(
                    "commented-source",
                    span,
                    "move the property's comments before unsetting it",
                ));
            }
            let mut text = self.text.clone();
            text.replace_range(start as usize..end as usize, "");
            Ok(text)
        })?;
        Self::new(&self.file, &text).with_root(path, |_, _, _, _| Ok(()))?;
        Ok(text)
    }

    /// All edits refer to this snapshot, not to each other's intermediate
    /// results. Any conflict rejects the entire batch. No bytes are written.
    /// Text outside replaced value spans/insertion points is unchanged.
    pub fn patch(&self, current: &str, edits: &[Edit]) -> Result<String, Diagnostic> {
        if current != self.text {
            return Err(self.diagnostic(
                "",
                fail(
                    "source-conflict",
                    Span::default(),
                    "source changed; recook before saving",
                ),
            ));
        }
        self.with_root("", |root, comments, _, references| {
            let mut paths: Vec<Vec<String>> = Vec::new();
            let mut replacements = Vec::new();
            let mut insertions: BTreeMap<u32, (Option<u32>, Vec<String>)> = BTreeMap::new();
            let mut uses_ref = false;
            for edit in edits {
                let result = (|| {
                    let path = segments(&edit.path)?;
                    if paths
                        .iter()
                        .any(|p| p.starts_with(&path) || path.starts_with(p))
                    {
                        return Err(fail(
                            "overlapping-edits",
                            root.span(),
                            "duplicate or ancestor/descendant edit paths",
                        ));
                    }
                    paths.push(path.clone());
                    let target = locate(root, &path)?;
                    let span = target.span();
                    let before = match &target {
                        Target::Value(e) => Some(literal(e, references)?),
                        Target::Missing(_, _) | Target::Append(_) => None,
                    };
                    if !same_optional(before.as_ref(), edit.expected.as_ref()) {
                        return Err(fail(
                            "value-conflict",
                            span,
                            "expected value does not match the source literal",
                        ));
                    }
                    representable(&edit.value, span)?;
                    if let Some(expected) = &edit.expected {
                        representable(expected, span)?;
                    }
                    let json = print_literal(&edit.value, &references.name, &mut uses_ref);
                    match target {
                        Target::Value(_) => {
                            if comments.iter().any(|c| c.span.start >= span.start && c.span.end <= span.end) {
                                return Err(fail("commented-source", span, "edit individual literal fields instead of replacing a value containing comments"));
                            }
                            let original = &self.text[span.start as usize..span.end as usize];
                            let text = if original.starts_with('\'') && edit.value.is_string() {
                                single_quoted(&json)
                            } else {
                                json
                            };
                            replacements.push((span.start, span.end, text));
                        }
                        Target::Missing(..) | Target::Append(_) => {
                            let (at, last, item) = match target {
                                Target::Missing(object, key) => {
                                    if key == "__proto__" {
                                        return Err(computed(span));
                                    }
                                    (
                                        object.span.end - 1,
                                        object.properties.last().map(|p| p.span().end),
                                        format!("{}: {json}", serde_json::to_string(&key).unwrap()),
                                    )
                                }
                                Target::Append(array) => (
                                    array.span.end - 1,
                                    array.elements.last().map(|e| e.span().end),
                                    json,
                                ),
                                Target::Value(_) => unreachable!("matched above"),
                            };
                            let comma = last.and_then(|end| {
                                let mut from = end;
                                let mut comma = false;
                                for comment in comments
                                    .iter()
                                    .filter(|c| c.span.start >= end && c.span.end <= at)
                                {
                                    comma |= self.text[from as usize..comment.span.start as usize]
                                        .contains(',');
                                    from = comment.span.end;
                                }
                                comma |= self.text[from as usize..at as usize].contains(',');
                                (!comma).then_some(end)
                            });
                            insertions
                                .entry(at)
                                .or_insert_with(|| (comma, Vec::new()))
                                .1
                                .push(item);
                        }
                    }
                    Ok(())
                })();
                if let Err(mut error) = result {
                    // Keep the requested field in the outer diagnostic.
                    error.path = Some(edit.path.clone());
                    return Err(error);
                }
            }
            for (at, (comma, fields)) in insertions {
                if let Some(comma) = comma {
                    replacements.push((comma, comma, ",".into()));
                }
                let indent = self.text[..at as usize].rsplit('\n').next().unwrap_or("");
                let text = if indent.chars().all(|c| c == ' ' || c == '\t') {
                    let newline = if self.text.contains("\r\n") {
                        "\r\n"
                    } else {
                        "\n"
                    };
                    format!(
                        "  {}{newline}{indent}",
                        fields.join(&format!(",{newline}{indent}  "))
                    )
                } else {
                    format!(" {}", fields.join(", "))
                };
                replacements.push((at, at, text));
            }
            if uses_ref && references.needs_import {
                let binding = if references.name == "ref" {
                    "ref".to_owned()
                } else {
                    format!("ref as {}", references.name)
                };
                let newline = if self.text.contains("\r\n") { "\r\n" } else { "\n" };
                replacements.push((references.import_at, references.import_at, format!(
                    "import {{ {binding} }} from '{}';{newline}", super::author::MODULE
                )));
            }
            replacements.sort_by_key(|&(start, end, _)| (start, end));
            let mut text = self.text.clone();
            for (start, end, replacement) in replacements.into_iter().rev() {
                text.replace_range(start as usize..end as usize, &replacement);
            }
            Ok(text)
        })
        .and_then(|text| {
            // Literals are valid JS data, but an object replacing a scalar default
            // export, for example, still needs the surrounding TS grammar.
            Self::new(&self.file, &text).with_root("", |_, _, _, _| Ok(()))?;
            Ok(text)
        })
    }
}

#[derive(Default)]
struct Positions {
    indices: Vec<usize>,
    children: BTreeMap<String, Positions>,
}

impl Positions {
    fn fill(&self, location: &Location, out: &mut [Location]) {
        for &i in &self.indices {
            out[i] = location.clone();
        }
        for child in self.children.values() {
            child.fill(location, out);
        }
    }

    fn capture(
        &self,
        expr: &Expression<'_>,
        location: &impl Fn(Span) -> Location,
        out: &mut [Location],
    ) {
        let expr = expr.get_inner_expression();
        let at = location(expr.span());
        for &i in &self.indices {
            out[i] = at.clone();
        }
        if self.children.is_empty() {
            return;
        }
        match expr {
            Expression::ObjectExpression(object) => match properties(object) {
                Ok(properties) => {
                    for (key, child) in &self.children {
                        match properties.get(key) {
                            Some(p) => child.capture(&p.value, location, out),
                            None => child.fill(&at, out),
                        }
                    }
                }
                Err(e) => self.fill(&location(e.span), out),
            },
            Expression::ArrayExpression(array)
                if array.elements.iter().all(|e| e.as_expression().is_some()) =>
            {
                for (key, child) in &self.children {
                    let value = key
                        .parse::<usize>()
                        .ok()
                        .filter(|i| i.to_string() == *key)
                        .and_then(|i| array.elements.get(i))
                        .and_then(|e| e.as_expression());
                    match value {
                        Some(value) => child.capture(value, location, out),
                        None => child.fill(&at, out),
                    }
                }
            }
            _ => self.fill(&at, out),
        }
    }
}

fn factory<'a, 's>(
    root: &'s Expression<'a>,
    program: &oxc_ast::ast::Program<'a>,
    scoping: &Scoping,
) -> Option<(Option<&'s str>, &'s Expression<'a>)> {
    fn member<'a, 's>(expression: &'s Expression<'a>) -> Option<(&'s Expression<'a>, &'s str)> {
        match expression.get_inner_expression() {
            Expression::StaticMemberExpression(m) if !m.optional => {
                Some((&m.object, m.property.name.as_str()))
            }
            Expression::ComputedMemberExpression(m) if !m.optional => {
                let Expression::StringLiteral(key) = m.expression.get_inner_expression() else {
                    return None;
                };
                Some((&m.object, key.value.as_str()?))
            }
            _ => None,
        }
    }
    let Expression::CallExpression(call) = root.get_inner_expression() else {
        return None;
    };
    if call.optional || call.arguments.len() != 1 {
        return None;
    }
    let argument = call.arguments[0].as_expression()?;
    let binding = |expression: &Expression<'_>, symbol: SymbolId| {
        matches!(expression.get_inner_expression(), Expression::Identifier(id)
            if id.reference_id.get().and_then(|r| scoping.get_reference(r).symbol_id()) == Some(symbol))
    };
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.source.value != super::author::MODULE
            || import.import_kind != ImportOrExportKind::Value
        {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(s)
                    if s.import_kind == ImportOrExportKind::Value =>
                {
                    // These helpers wrap manifest data, not content entries.
                    if matches!(s.imported.name().as_str(), "defineProject" | "defineModule")
                        && binding(&call.callee, s.local.symbol_id())
                    {
                        return Some((None, argument));
                    }
                    if s.imported.name() == "file"
                        && let Some((object, kind)) = member(&call.callee)
                        && binding(object, s.local.symbol_id())
                    {
                        return Some((Some(kind), argument));
                    }
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                    let Some((object, kind)) = member(&call.callee) else {
                        continue;
                    };
                    if matches!(kind, "defineProject" | "defineModule")
                        && binding(object, s.local.symbol_id())
                    {
                        return Some((None, argument));
                    }
                    if let Some((namespace, "file")) = member(object)
                        && binding(namespace, s.local.symbol_id())
                    {
                        return Some((Some(kind), argument));
                    }
                }
                _ => {}
            }
        }
    }
    None
}

enum Target<'a, 's> {
    Value(&'s Expression<'a>),
    Missing(&'s ObjectExpression<'a>, String),
    /// One past an array's last element: an edit there appends.
    Append(&'s oxc_ast::ast::ArrayExpression<'a>),
}

impl Target<'_, '_> {
    fn span(&self) -> Span {
        match self {
            Self::Value(e) => e.get_inner_expression().span(),
            Self::Missing(o, _) => o.span,
            Self::Append(a) => a.span,
        }
    }
}

fn segments(path: &str) -> Result<Vec<String>, Failure> {
    if path.is_empty() {
        return Ok(Vec::new());
    }
    let Some(path) = path.strip_prefix('/') else {
        return Err(fail(
            "invalid-pointer",
            Span::default(),
            "expected an RFC 6901 JSON Pointer",
        ));
    };
    path.split('/')
        .map(|s| {
            let mut chars = s.chars();
            let mut out = String::new();
            while let Some(c) = chars.next() {
                out.push(if c == '~' {
                    match chars.next() {
                        Some('0') => '~',
                        Some('1') => '/',
                        _ => {
                            return Err(fail(
                                "invalid-pointer",
                                Span::default(),
                                "invalid JSON Pointer escape",
                            ));
                        }
                    }
                } else {
                    c
                });
            }
            Ok(out)
        })
        .collect()
}

fn properties<'a, 's>(
    object: &'s ObjectExpression<'a>,
) -> Result<BTreeMap<String, &'s ObjectProperty<'a>>, Failure> {
    let mut properties = BTreeMap::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(p) = property else {
            return Err(computed(property.span()));
        };
        // Numeric and other JS coercible keys are not source field identities.
        if p.computed || p.method || p.kind != oxc_ast::ast::PropertyKind::Init {
            return Err(computed(p.span));
        }
        let key = match &p.key {
            oxc_ast::ast::PropertyKey::StaticIdentifier(i) => i.name.to_string(),
            oxc_ast::ast::PropertyKey::StringLiteral(s) => {
                s.value.as_str().ok_or_else(|| computed(s.span))?.to_owned()
            }
            _ => return Err(computed(p.key.span())),
        };
        if key == "__proto__" || properties.insert(key, p.as_ref()).is_some() {
            return Err(computed(p.span));
        }
    }
    Ok(properties)
}

fn locate<'a, 's>(expr: &'s Expression<'a>, path: &[String]) -> Result<Target<'a, 's>, Failure> {
    let expr = expr.get_inner_expression();
    let Some((key, rest)) = path.split_first() else {
        return Ok(Target::Value(expr));
    };
    match expr {
        Expression::ObjectExpression(o) => {
            let properties = properties(o)?;
            match properties.get(key) {
                Some(p) => locate(&p.value, rest),
                None if rest.is_empty() => Ok(Target::Missing(o, key.clone())),
                None => Err(fail(
                    "missing-source",
                    o.span,
                    "parent object does not exist",
                )),
            }
        }
        Expression::ArrayExpression(a) => {
            if a.elements.iter().any(|e| e.as_expression().is_none()) {
                return Err(computed(a.span));
            }
            let index = key.parse::<usize>().ok().filter(|i| i.to_string() == *key);
            match index
                .and_then(|i| a.elements.get(i))
                .and_then(|e| e.as_expression())
            {
                Some(e) => locate(e, rest),
                None if rest.is_empty() && index == Some(a.elements.len()) => Ok(Target::Append(a)),
                None => Err(fail(
                    "missing-source",
                    a.span,
                    "expected an existing canonical array index",
                )),
            }
        }
        _ => Err(computed(expr.span())),
    }
}

/// Reference calls are literals only when the callee resolves to the author
/// import's symbol. Names alone (including aliases of the imported function)
/// are never authority. Keep the semantic result from the same AST parse.
struct References<'s> {
    scoping: &'s Scoping,
    named: Vec<SymbolId>,
    namespaces: Vec<SymbolId>,
    name: String,
    needs_import: bool,
    import_at: u32,
}

impl<'s> References<'s> {
    fn new(program: &oxc_ast::ast::Program<'_>, scoping: &'s Scoping) -> Self {
        let mut named = Vec::new();
        let mut namespaces = Vec::new();
        for statement in &program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            if import.source.value != super::author::MODULE
                || import.import_kind != ImportOrExportKind::Value
            {
                continue;
            }
            for specifier in import.specifiers.iter().flatten() {
                match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(s)
                        if s.import_kind == ImportOrExportKind::Value
                            && s.imported.name() == "ref" =>
                    {
                        named.push(s.local.symbol_id());
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                        namespaces.push(s.local.symbol_id());
                    }
                    _ => {}
                }
            }
        }
        let needs_import = named.is_empty();
        let name = if let Some(&symbol) = named.first() {
            scoping.symbol_name(symbol).to_owned()
        } else {
            // Avoid both declared names and capturing any currently unresolved
            // use elsewhere in the module, including nested scopes and types.
            let mut name = "ref".to_owned();
            let mut suffix = 0;
            while scoping.symbol_names().any(|n| n == name)
                || scoping
                    .root_unresolved_references()
                    .contains_key(name.as_str())
            {
                suffix += 1;
                name = format!("ref{suffix}");
            }
            name
        };
        Self {
            scoping,
            named,
            namespaces,
            name,
            needs_import,
            // The first statement follows any hashbang and directive prologue.
            // A separate import leaves existing import comments/format intact.
            import_at: program
                .body
                .first()
                .map_or(program.span.end, |s| s.span().start),
        }
    }

    fn binding(&self, expression: &Expression<'_>, symbols: &[SymbolId]) -> bool {
        matches!(expression.get_inner_expression(), Expression::Identifier(id)
            if id.reference_id.get()
                .and_then(|r| self.scoping.get_reference(r).symbol_id())
                .is_some_and(|symbol| symbols.contains(&symbol)))
    }

    fn callee(&self, expression: &Expression<'_>) -> bool {
        if self.binding(expression, &self.named) {
            return true;
        }
        match expression.get_inner_expression() {
            Expression::StaticMemberExpression(member) if !member.optional => {
                member.property.name == "ref" && self.binding(&member.object, &self.namespaces)
            }
            Expression::ComputedMemberExpression(member) if !member.optional => {
                matches!(member.expression.get_inner_expression(), Expression::StringLiteral(key)
                    if key.value == "ref")
                    && self.binding(&member.object, &self.namespaces)
            }
            _ => false,
        }
    }
}

/// Only the exact internal reference shape becomes an author call. Objects
/// with extra properties or non-string $ogRef values remain ordinary objects.
/// The caller supplies a known imported author `ref` identifier (or alias),
/// installs that import, and validates the data against its author schema.
pub fn author_literal(value: &Value, binding: &str) -> String {
    print_literal(value, binding, &mut false)
}

fn print_literal(value: &Value, binding: &str, uses_ref: &mut bool) -> String {
    match value {
        Value::Object(object) => {
            if object.len() == 1
                && let Some(Value::String(id)) = object.get("$ogRef")
            {
                *uses_ref = true;
                return format!(
                    "{binding}({})",
                    single_quoted(&serde_json::to_string(id).unwrap())
                );
            }
            format!(
                "{{{}}}",
                object
                    .iter()
                    .map(|(key, value)| format!(
                        "{}:{}",
                        serde_json::to_string(key).unwrap(),
                        print_literal(value, binding, uses_ref)
                    ))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
        Value::Array(array) => format!(
            "[{}]",
            array
                .iter()
                .map(|value| print_literal(value, binding, uses_ref))
                .collect::<Vec<_>>()
                .join(",")
        ),
        _ => serde_json::to_string(value).expect("JSON value serializes"),
    }
}

fn literal(expr: &Expression<'_>, references: &References<'_>) -> Result<Value, Failure> {
    let expr = expr.get_inner_expression();
    Ok(match expr {
        Expression::NullLiteral(_) => Value::Null,
        Expression::BooleanLiteral(b) => Value::Bool(b.value),
        Expression::StringLiteral(s) => {
            Value::String(s.value.as_str().ok_or_else(|| computed(s.span))?.into())
        }
        Expression::NumericLiteral(n) => serde_json::Number::from_f64(n.value)
            .map(Value::Number)
            .ok_or_else(|| computed(n.span))?,
        Expression::UnaryExpression(u)
            if u.operator == oxc_ast::ast::UnaryOperator::UnaryNegation =>
        {
            let Expression::NumericLiteral(n) = u.argument.get_inner_expression() else {
                return Err(computed(u.span));
            };
            serde_json::Number::from_f64(-n.value)
                .map(Value::Number)
                .ok_or_else(|| computed(u.span))?
        }
        Expression::ArrayExpression(a) => Value::Array(
            a.elements
                .iter()
                .map(|e| {
                    literal(
                        e.as_expression().ok_or_else(|| computed(e.span()))?,
                        references,
                    )
                })
                .collect::<Result<_, _>>()?,
        ),
        Expression::ObjectExpression(o) => Value::Object(
            properties(o)?
                .into_iter()
                .map(|(k, p)| Ok((k, literal(&p.value, references)?)))
                .collect::<Result<_, _>>()?,
        ),
        Expression::CallExpression(call)
            if !call.optional && call.arguments.len() == 1 && references.callee(&call.callee) =>
        {
            let Some(Expression::StringLiteral(id)) = call.arguments[0]
                .as_expression()
                .map(Expression::get_inner_expression)
            else {
                return Err(computed(call.span));
            };
            serde_json::json!({"$ogRef": id.value.as_str().ok_or_else(|| computed(id.span))?})
        }
        _ => return Err(computed(expr.span())),
    })
}

fn same_optional(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(Value::Number(a)), Some(Value::Number(b))) => a.as_f64() == b.as_f64(),
        (Some(Value::Array(a)), Some(Value::Array(b))) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(a, b)| same_optional(Some(a), Some(b)))
        }
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            a.len() == b.len() && a.iter().all(|(k, a)| same_optional(Some(a), b.get(k)))
        }
        (a, b) => a == b,
    }
}

fn representable(value: &Value, span: Span) -> Result<(), Failure> {
    match value {
        Value::Number(n) => {
            let f = n.as_f64().expect("JSON numbers are finite");
            if n.as_u64().is_some_and(|u| f as u128 != u as u128)
                || n.as_i64().is_some_and(|i| f as i128 != i as i128)
            {
                return Err(fail(
                    "invalid-value",
                    span,
                    "integer cannot be represented exactly by a TS number",
                ));
            }
        }
        Value::Array(a) => {
            for v in a {
                representable(v, span)?;
            }
        }
        Value::Object(o) => {
            if o.contains_key("__proto__") {
                return Err(fail(
                    "invalid-value",
                    span,
                    "__proto__ is not a data property in a TS object literal",
                ));
            }
            for v in o.values() {
                representable(v, span)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn single_quoted(json: &str) -> String {
    let mut out = "'".to_owned();
    let mut chars = json[1..json.len() - 1].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let next = chars.next().expect("JSON escape has a character");
                if next != '"' {
                    out.push('\\');
                }
                out.push(next);
            }
            '\'' => out.push_str("\\'"),
            _ => out.push(c),
        }
    }
    out.push('\'');
    out
}

#[cfg(test)]
mod table_row_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn table_row_field_pointer_locates_and_patches_literal_row() {
        let src = r#"import { file } from "@origingame/engine/author";
export default file.table({
  record: "Enemy",
  rows: [
    { id: "slime", values: { hp: 30, damage: 5 } },
    { id: "goblin", values: { hp: 60, damage: 12 } },
  ],
});
"#;
        let source = Source::new("content/enemies.ts", src);
        let ptr = source
            .table_row_field_pointer("goblin", "hp")
            .expect("pointer");
        assert_eq!(ptr, "/rows/1/values/hp");
        let old = source.field(&ptr).expect("field");
        assert_eq!(old.value, Some(json!(60.0)));
        let patched = source
            .patch(
                src,
                &[Edit {
                    path: ptr,
                    expected: old.value,
                    value: json!(75),
                }],
            )
            .expect("patch");
        assert!(patched.contains("hp: 75"));
        assert!(patched.contains("hp: 30"));
    }

    #[test]
    fn table_row_field_pointer_reports_missing_and_computed_rows() {
        let missing = Source::new(
            "content/enemies.ts",
            r#"import { file } from "@origingame/engine/author";
export default file.table({ record: "Enemy", rows: [{ id: "slime", values: { hp: 30 } }] });"#,
        );
        let err = missing
            .table_row_field_pointer("boss", "hp")
            .expect_err("missing row");
        assert_eq!(err.code, "missing-row");

        let computed = Source::new(
            "content/enemies.ts",
            r#"import { file } from "@origingame/engine/author";
const rows = [{ id: "slime", values: { hp: 30 } }];
export default file.table({ record: "Enemy", rows });"#,
        );
        let err = computed
            .table_row_field_pointer("slime", "hp")
            .expect_err("computed rows");
        assert_eq!(err.code, "computed-source");
    }
}
