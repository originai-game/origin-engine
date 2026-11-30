//! Raw UI lengths. A component's sizes and offsets belong to the theme's
//! named `theme.size` and `theme.space` steps, so packs and densities restyle
//! them. `og check` reports error OG9119 at a class that fixes a numeric
//! dimension or offset (`w-52`, `top-[13px]`, `h-px`) and at a constant
//! px/rem/em or bare-number length in a `style` object.
//!
//! Zero, `full`, fractions, intrinsic constraints and spacing-scale padding,
//! margins and gaps stay valid; data-driven geometry stays in style
//! expressions. It reads class-bearing JSX props (`class`, `classList`,
//! `*Class`), the `const` string literals they name, and `definePrimitive`
//! slot defaults (`crate::ui_slots`).

use crate::commands::check::{Diagnostic, Report};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingPattern, Expression, JSXAttribute, JSXAttributeName, JSXAttributeValue,
    ObjectExpression, ObjectPropertyKind, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};
use std::collections::HashMap;
use std::path::Path;

pub const CODE: u32 = 9119;

/// Utilities whose numeric value is a length the theme owns.
const SIZED: [&str; 21] = [
    "min-h-",
    "max-h-",
    "min-w-",
    "max-w-",
    "size-",
    "h-",
    "w-",
    "basis-",
    "inset-x-",
    "inset-y-",
    "inset-s-",
    "inset-e-",
    "inset-",
    "top-",
    "bottom-",
    "left-",
    "right-",
    "start-",
    "end-",
    "translate-x-",
    "translate-y-",
];

/// Spacing utilities: numeric scale steps are valid, arbitrary brackets are not.
const SPACED: [&str; 21] = [
    "p", "px", "py", "pt", "pr", "pb", "pl", "ps", "pe", "m", "mx", "my", "mt", "mr", "mb", "ml",
    "ms", "me", "gap", "gap-x", "gap-y",
];

/// Whether `class` fixes a length outside the theme.
pub fn raw_length(class: &str) -> bool {
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in class.char_indices() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            ':' if depth == 0 => start = i + 1,
            _ => {}
        }
    }
    let utility = class[start..].trim_start_matches(['!', '-']);
    if let Some((prefix, value)) = utility.split_once("-[")
        && (SPACED.contains(&prefix)
            || value.contains("px")
            || value.contains("rem")
            || value.contains("em"))
    {
        return true;
    }
    let Some(value) = SIZED.iter().find_map(|p| utility.strip_prefix(p)) else {
        return false;
    };
    if value == "px" || value.starts_with('[') {
        return true;
    }
    if let Some((n, d)) = value.split_once('/')
        && n.parse::<u32>().is_ok()
        && d.parse::<u32>().is_ok_and(|d| d > 0)
    {
        return false;
    }
    value.parse::<f32>().is_ok_and(|n| n != 0.0)
}

/// A style property (camelCase or kebab-case) that sets a box length or offset.
fn length_property(key: &str) -> bool {
    let key = key.to_ascii_lowercase().replace('-', "");
    matches!(
        key.as_str(),
        "width"
            | "height"
            | "minwidth"
            | "minheight"
            | "maxwidth"
            | "maxheight"
            | "flexbasis"
            | "inset"
            | "left"
            | "right"
            | "top"
            | "bottom"
            | "insetinlinestart"
            | "insetinlineend"
            | "translate"
            | "gap"
            | "rowgap"
            | "columngap"
    ) || key.starts_with("padding")
        || key.starts_with("margin")
}

/// A constant style length: a non-zero number or a px/rem/em unit.
/// Percentages are geometry relative to the parent.
fn raw_style_length(value: &str) -> bool {
    let value = value.trim();
    if let Ok(n) = value.parse::<f64>() {
        return n != 0.0;
    }
    value
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .any(|t| {
            ["px", "rem", "em"].iter().any(|u| {
                t.strip_suffix(u)
                    .is_some_and(|n| n.parse::<f64>().is_ok_and(|n| n != 0.0))
            })
        })
}

/// One raw length: byte offset and message.
type Found = (u32, String);

fn class_message(class: &str) -> String {
    format!(
        "`{class}` fixes a component length outside the theme: use a named theme.size/theme.space step or an intrinsic layout constraint; only zero, full, fractions and spacing-scale padding, margins and gaps may be numeric"
    )
}

/// `const name = "…"` string literals, for class props that name them.
#[derive(Default)]
struct Consts(HashMap<String, (String, u32)>);

impl<'a> Visit<'a> for Consts {
    fn visit_variable_declarator(&mut self, d: &VariableDeclarator<'a>) {
        if let BindingPattern::BindingIdentifier(id) = &d.id
            && let Some(init) = &d.init
        {
            match init.get_inner_expression() {
                Expression::StringLiteral(s) => {
                    self.0.insert(
                        id.name.to_string(),
                        (s.value.display().to_string(), s.span.start + 1),
                    );
                }
                Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
                    if let Some(q) = t.quasis.first() {
                        self.0
                            .insert(id.name.to_string(), (q.value.raw.to_string(), q.span.start));
                    }
                }
                _ => {}
            }
        }
        walk::walk_variable_declarator(self, d);
    }
}

struct Scan<'c> {
    consts: &'c Consts,
    found: Vec<Found>,
}

impl Scan<'_> {
    fn classes(&mut self, classes: &str, offset: u32) {
        let mut at = 0;
        for token in classes.split_whitespace() {
            let i = at + classes[at..].find(token).unwrap_or(0);
            at = i + token.len();
            if raw_length(token) {
                self.found.push((offset + i as u32, class_message(token)));
            }
        }
    }

    /// Strings a class expression can evaluate to statically.
    fn expression(&mut self, e: &Expression<'_>) {
        match e {
            Expression::StringLiteral(s) => {
                self.classes(&s.value.display().to_string(), s.span.start + 1)
            }
            Expression::TemplateLiteral(t) => {
                let last = t.quasis.len().saturating_sub(1);
                for (i, q) in t.quasis.iter().enumerate() {
                    // A token touching an interpolation is only part of a name.
                    let raw: &str = &q.value.raw;
                    let mut start = 0;
                    let mut end = raw.len();
                    if i > 0 && !raw.starts_with(char::is_whitespace) {
                        start = raw.find(char::is_whitespace).unwrap_or(raw.len());
                    }
                    if i < last && !raw.ends_with(char::is_whitespace) {
                        end = raw.rfind(char::is_whitespace).map_or(0, |e| e + 1);
                    }
                    if start < end {
                        self.classes(&raw[start..end], q.span.start + start as u32);
                    }
                }
                for e in &t.expressions {
                    self.expression(e);
                }
            }
            Expression::Identifier(id) => {
                if let Some((text, at)) = self.consts.0.get(id.name.as_str()) {
                    let (text, at) = (text.clone(), *at);
                    self.classes(&text, at);
                }
            }
            Expression::ConditionalExpression(c) => {
                self.expression(&c.consequent);
                self.expression(&c.alternate);
            }
            Expression::LogicalExpression(l) => self.expression(&l.right),
            Expression::ParenthesizedExpression(p) => self.expression(&p.expression),
            Expression::ArrayExpression(a) => {
                for el in &a.elements {
                    if let Some(e) = el.as_expression() {
                        self.expression(e);
                    }
                }
            }
            _ => {}
        }
    }

    fn class_list(&mut self, o: &ObjectExpression<'_>) {
        for p in &o.properties {
            if let ObjectPropertyKind::ObjectProperty(p) = p
                && let Some(key) = p.key.static_name()
            {
                let start = p.key.span().start;
                let quoted = matches!(p.key, oxc_ast::ast::PropertyKey::StringLiteral(_));
                self.classes(&key.display().to_string(), start + u32::from(quoted));
            }
        }
    }

    fn style(&mut self, o: &ObjectExpression<'_>) {
        for p in &o.properties {
            let ObjectPropertyKind::ObjectProperty(p) = p else {
                continue;
            };
            let Some(key) = p.key.static_name() else {
                continue;
            };
            let key = key.display().to_string();
            if !length_property(&key) {
                continue;
            }
            let value = match p.value.get_inner_expression() {
                Expression::StringLiteral(s) => s.value.display().to_string(),
                Expression::NumericLiteral(n) => n.value.to_string(),
                Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
                    t.quasis.iter().map(|q| q.value.raw.to_string()).collect()
                }
                _ => continue,
            };
            if raw_style_length(&value) {
                self.found.push((
                    p.value.span().start,
                    format!(
                        "style `{key}: {value}` fixes a component length outside the theme: use a named theme.size/theme.space class; style expressions are for data-driven geometry"
                    ),
                ));
            }
        }
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_jsx_attribute(&mut self, attr: &JSXAttribute<'a>) {
        if let JSXAttributeName::Identifier(name) = &attr.name {
            let name = name.name.as_str();
            match &attr.value {
                Some(JSXAttributeValue::StringLiteral(s))
                    if name == "class" || name.ends_with("Class") =>
                {
                    self.classes(&s.value.display().to_string(), s.span.start + 1)
                }
                Some(JSXAttributeValue::ExpressionContainer(c)) => {
                    if let Some(e) = c.expression.as_expression() {
                        match (name, e.get_inner_expression()) {
                            ("style", Expression::ObjectExpression(o)) => self.style(o),
                            ("classList", Expression::ObjectExpression(o)) => self.class_list(o),
                            _ if name == "class" || name.ends_with("Class") => self.expression(e),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        walk::walk_jsx_attribute(self, attr);
    }
}

/// The raw lengths in one source, as (line, col, message), in order.
pub fn scan(path: &Path, text: &str) -> Vec<(u32, u32, String)> {
    let mut found = Vec::new();
    for slot in crate::ui_slots::declared(path, text) {
        let Some((classes, offset)) = slot.class else {
            continue;
        };
        let consts = Consts::default();
        let mut s = Scan {
            consts: &consts,
            found: Vec::new(),
        };
        s.classes(&classes, offset);
        found.extend(s.found);
    }
    if path.extension().is_some_and(|e| e == "tsx" || e == "jsx") {
        let allocator = Allocator::default();
        let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());
        let parsed = Parser::new(&allocator, text, source_type).parse();
        let mut consts = Consts::default();
        consts.visit_program(&parsed.program);
        let mut s = Scan {
            consts: &consts,
            found: Vec::new(),
        };
        s.visit_program(&parsed.program);
        found.extend(s.found);
    }
    found.sort();
    found.dedup();
    found
        .into_iter()
        .map(|(at, message)| {
            let before = &text[..(at as usize).min(text.len())];
            let line = before.matches('\n').count() as u32 + 1;
            let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) as u32 + 1;
            (line, col, message)
        })
        .collect()
}

pub fn check(root: &Path, dirs: &[&Path], report: &mut Report) {
    let mut files = Vec::new();
    for dir in dirs {
        crate::project::sources(dir, &mut files);
    }
    files.retain(|f| {
        f.extension()
            .is_some_and(|e| matches!(e.to_str(), Some("tsx" | "jsx" | "ts")))
    });
    files.sort();
    files.dedup();
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let file = crate::project::typescript_path(path.strip_prefix(root).unwrap_or(path));
        for (line, col, message) in scan(path, &text) {
            report.raw.push_str(&format!(
                "{file}({line},{col}): error OG{CODE}: {message}\n"
            ));
            report.diagnostics.push(Diagnostic {
                file: Some(file.clone()),
                line: Some(line),
                col: Some(col),
                code: CODE,
                message,
            });
        }
    }
}
