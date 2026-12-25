//! Build-time checks of Tailwind classes: the static parts of `class` and
//! `classList` attributes, and of the `class` and `pieces` of a module's
//! skin parts, are parsed with the core's own parser and theme, and unknown
//! classes are reported with their source position.

use std::collections::{HashMap, HashSet};

use oxc::{
    allocator::Allocator,
    ast::ast::{
        BindingPattern, Expression, ImportDeclarationSpecifier, JSXAttribute, JSXAttributeName,
        JSXAttributeValue, ObjectProperty, ObjectPropertyKind, Program, PropertyKey, Statement,
    },
    ast_visit::{Visit, walk},
    parser::Parser,
    span::SourceType,
};

/// One unknown class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnknownClass {
    /// 1-based line and column.
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) class: String,
}

/// The unknown classes in `source`'s JSX.
pub(crate) fn check(
    source: &str,
    source_type: SourceType,
    unknown: &mut dyn FnMut(&str) -> Vec<String>,
) -> Vec<UnknownClass> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    let mut v = Checker {
        source,
        unknown,
        found: Vec::new(),
        named: strings(&parsed.program),
        read: HashSet::new(),
        skin: writes_skin(&parsed.program),
    };
    v.visit_program(&parsed.program);
    v.found
}

/// Whether the module at a path writes a skin or parts of one.
pub(crate) fn is_skin(source: &str, source_type: SourceType) -> bool {
    writes_skin(
        &Parser::new(&Allocator::default(), source, source_type)
            .parse()
            .program,
    )
}

/// The module's own constants that hold a string, by name: the classes it
/// gives a name to.
fn strings<'p, 'a>(program: &'p Program<'a>) -> HashMap<&'p str, &'p Expression<'a>> {
    let mut out = HashMap::new();
    for statement in &program.body {
        let Statement::VariableDeclaration(v) = statement else {
            continue;
        };
        for d in &v.declarations {
            if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&d.id, &d.init)
                && matches!(
                    init,
                    Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
                )
            {
                out.insert(id.name.as_str(), init);
            }
        }
    }
    out
}

/// Whether the module writes a skin or parts of one: it names their types.
fn writes_skin(program: &Program<'_>) -> bool {
    program.body.iter().any(|statement| {
        let Statement::ImportDeclaration(import) = statement else {
            return false;
        };
        import.specifiers.iter().flatten().any(|s| {
            matches!(s, ImportDeclarationSpecifier::ImportSpecifier(s)
                if matches!(s.imported.name().as_str(), "Skin" | "SkinPart" | "SkinPiece"))
        })
    })
}

struct Checker<'s, 'p, 'a> {
    source: &'s str,
    unknown: &'s mut dyn FnMut(&str) -> Vec<String>,
    found: Vec<UnknownClass>,
    named: HashMap<&'p str, &'p Expression<'a>>,
    /// The constants already checked: each is reported once, where it is written.
    read: HashSet<&'p str>,
    skin: bool,
}

impl Checker<'_, '_, '_> {
    /// Checks the classes of the string at byte `offset` of the source.
    fn classes(&mut self, classes: &str, offset: u32) {
        for unknown in (self.unknown)(classes) {
            // The class's own position within the string, if found.
            let at = classes.find(&unknown).unwrap_or(0) as u32;
            let (line, column) = crate::compile::position(self.source, offset + at);
            self.found.push(UnknownClass {
                line,
                column,
                class: unknown.to_string(),
            });
        }
    }

    /// Strings an expression can evaluate to statically: literals, both
    /// sides of conditionals and `&&` / `||`, the parts of templates.
    fn expression(&mut self, e: &Expression<'_>) {
        match e {
            Expression::StringLiteral(s) => {
                self.classes(&s.value.display().to_string(), s.span.start + 1)
            }
            Expression::TemplateLiteral(t) => {
                let last = t.quasis.len().saturating_sub(1);
                for (i, q) in t.quasis.iter().enumerate() {
                    // A class touching an interpolation is only part of a
                    // name (`bg-${color}-500`): skip it.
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
            Expression::ConditionalExpression(c) => {
                self.expression(&c.consequent);
                self.expression(&c.alternate);
            }
            Expression::LogicalExpression(l) => self.expression(&l.right),
            Expression::ParenthesizedExpression(p) => self.expression(&p.expression),
            Expression::Identifier(id) => {
                if let Some((&name, &value)) = self.named.get_key_value(id.name.as_str())
                    && self.read.insert(name)
                {
                    self.expression(value);
                }
            }
            _ => {}
        }
    }
}

impl<'a> Visit<'a> for Checker<'_, '_, '_> {
    fn visit_object_property(&mut self, p: &ObjectProperty<'a>) {
        let key = p.key.static_name();
        match (key.as_ref().and_then(|k| k.as_str()), &p.value) {
            (Some("class"), value) if self.skin => self.expression(value),
            // A piece is its classes, or an object whose `class` is visited below.
            (Some("pieces"), Expression::ObjectExpression(pieces)) if self.skin => {
                for piece in &pieces.properties {
                    if let ObjectPropertyKind::ObjectProperty(piece) = piece {
                        self.expression(&piece.value);
                    }
                }
            }
            _ => {}
        }
        walk::walk_object_property(self, p);
    }

    fn visit_jsx_attribute(&mut self, attr: &JSXAttribute<'a>) {
        let JSXAttributeName::Identifier(name) = &attr.name else {
            return walk::walk_jsx_attribute(self, attr);
        };
        let attr_name = name.name.as_str();
        let is_class_prop = attr_name == "class" || attr_name.ends_with("Class");
        match (attr_name, &attr.value) {
            (_, Some(JSXAttributeValue::StringLiteral(s))) if is_class_prop => {
                self.classes(&s.value.display().to_string(), s.span.start + 1);
            }
            (_, Some(JSXAttributeValue::ExpressionContainer(c))) if is_class_prop => {
                if let Some(e) = c.expression.as_expression() {
                    self.expression(e);
                }
            }
            ("classList", Some(JSXAttributeValue::ExpressionContainer(c))) => {
                if let Some(Expression::ObjectExpression(o)) = c.expression.as_expression() {
                    for p in &o.properties {
                        if let ObjectPropertyKind::ObjectProperty(p) = p {
                            match &p.key {
                                PropertyKey::StringLiteral(s) => {
                                    self.classes(&s.value.display().to_string(), s.span.start + 1)
                                }
                                PropertyKey::StaticIdentifier(i) => {
                                    self.classes(&i.name, i.span.start)
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        walk::walk_jsx_attribute(self, attr);
    }
}

#[cfg(test)]
mod tests {
    use crate::{Theme, unknown_classes};

    #[test]
    fn reports_unknown_static_classes() {
        let source = r#"
import { Text, View } from "nsh";
export function A(p: { on: boolean }) {
  return (
    <View class="p-4 bg-blu-500">
      <Text class={p.on ? "text-white" : "txt-black"} classList={{ "opacity-50": p.on, nope: p.on }} />
      <View class={`flex ${p.on ? "gap-2" : ""} wat bg-${p.on}-500 x${p.on}`} labelClass="p-2 bogus-tw" />
    </View>
  );
}
"#;
        let found = unknown_classes("a.tsx", source, &Theme::default());
        let names: Vec<&str> = found.iter().map(|u| u.class.as_str()).collect();
        assert_eq!(
            names,
            ["bg-blu-500", "txt-black", "nope", "wat", "bogus-tw"]
        );
        assert_eq!((found[0].line, found[0].column), (5, 22));
    }

    #[test]
    fn reports_unknown_classes_of_a_skin() {
        let source = r#"
import type { Skin, SkinPart } from "@origingame/engine/ui";
const INK = "text-white bogus-ink";
const part = (fill: string): SkinPart => ({ class: `p-4 ${INK} bogus-part`, pieces: { fill, label: INK } });
export const SKIN: Skin = {
  parts: {
    order: { class: "flex", pieces: { label: "gap-2 bogus-piece", mark: { class: "bogus-mark", image: "ui/not-a-class" } } },
  },
};
"#;
        let names = |source: &str| -> Vec<String> {
            unknown_classes("skin.ts", source, &Theme::default())
                .into_iter()
                .map(|u| u.class)
                .collect()
        };
        assert_eq!(
            names(source),
            ["bogus-part", "bogus-ink", "bogus-piece", "bogus-mark"]
        );
        // A table with a `class` of its own is no skin.
        assert!(
            names(r#"export const hero = { class: "warrior", pieces: { a: "b" } };"#).is_empty()
        );
    }

    #[test]
    fn theme_keys_are_classes() {
        let source = r#"<View class="bg-surface rounded-card text-fg-muted" />"#;
        let found = unknown_classes("a.tsx", source, &Theme::default());
        let names: Vec<&str> = found.iter().map(|u| u.class.as_str()).collect();
        assert_eq!(names, ["bg-surface", "rounded-card", "text-fg-muted"]);
        // A pack's theme adds its keys.
        let theme = Theme::from_json(
            r##"{ "colors": { "surface": "#1b1d24", "fg-muted": "#888" }, "radius": { "card": 10 } }"##,
        )
        .unwrap();
        assert!(unknown_classes("a.tsx", source, &theme).is_empty());
    }

    #[test]
    fn reports_unknown_classes_in_content_class() {
        let source = r#"
import { Scroll } from "nsh";
export function List(p: { dense: boolean }) {
  return (
    <Scroll contentClass="p-4 not-a-real-class">
      <Scroll contentClass={p.dense ? "gap-1" : "bogus-expr-class"} />
    </Scroll>
  );
}
"#;
        let found = unknown_classes("list.tsx", source, &Theme::default());
        let names: Vec<&str> = found.iter().map(|u| u.class.as_str()).collect();
        assert_eq!(names, ["not-a-real-class", "bogus-expr-class"]);
    }
}
