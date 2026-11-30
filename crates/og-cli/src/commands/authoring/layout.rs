//! Project-owned typed HUD compositions and declarative spatial layouts.
use super::{
    Options, paths, set,
    transaction::{self, Plan},
};
use og_cook::cook::{generator::source::Source, source_project, ui_layouts};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingIdentifier, ImportDeclarationSpecifier, JSXElement, JSXFragment, ModuleExportName,
    Statement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};
use std::path::Path;

/// The catalogue is source, not a second generator for the same layouts.
pub(super) fn install(
    options: &Options,
    plan: &mut Plan,
    preset: &str,
) -> Result<Vec<String>, String> {
    let name = preset.strip_prefix("@layouts/").unwrap_or(preset);
    let spatial = ui_layouts::builtin_slugs();
    if spatial.iter().any(|slug| slug == name) {
        if options.flag("--into").is_some() {
            return Err("--into is only for typed TSX HUD compositions; spatial layouts wire project.ts ui.layout instead".into());
        }
        let dir = ui_layouts::layouts_dir().ok_or("engine layouts were not found")?;
        let bytes =
            std::fs::read(dir.join(format!("{name}.layout.ts"))).map_err(|e| e.to_string())?;
        let id = format!("base/layouts/{name}");
        let project = source_project::Project::open(&options.root).map_err(|e| e.to_string())?;
        let file = paths::content_file(&project, &id)?;
        transaction::put(plan, &options.root, &file, Some(bytes), options.force)?;

        // Use the same literal AST edits as other authoring operations: create
        // a missing ui parent, retain unrelated settings, and import ref through
        // the source editor rather than emitting an internal reference object.
        let text = transaction::text(plan, &options.root, "project.ts")?;
        let ui = Source::new("project.ts", &text)
            .field("/ui")
            .map_err(|e| e.to_string())?
            .value;
        if ui.is_none() || ui == Some(serde_json::Value::Null) {
            set::patch(
                plan,
                &options.root,
                "project.ts",
                "/ui",
                Some(serde_json::json!({})),
            )?;
        }
        let text = transaction::text(plan, &options.root, "project.ts")?;
        let old = Source::new("project.ts", &text)
            .field("/ui/layout")
            .map_err(|e| e.to_string())?
            .value;
        let value = serde_json::json!({"$ogRef": id});
        // Selecting the exact built-in is equivalent to selecting its new
        // project-owned copy; replacing a different selection requires --force.
        if old.as_ref().is_some_and(|v| {
            !v.is_null() && *v != value && *v != serde_json::json!(format!("@layouts/{name}"))
        }) && !options.force
        {
            return Err("project.ts /ui/layout is already wired; use --force to replace".into());
        }
        set::patch(plan, &options.root, "project.ts", "/ui/layout", Some(value))?;
        return Ok(vec!["project.ts/ui/layout".into()]);
    }
    let export = match name {
        "shooter" => "ShooterLayout",
        "rpg" => "RpgLayout",
        _ => {
            let mut available = spatial;
            available.extend(["shooter".into(), "rpg".into()]);
            available.sort();
            return Err(format!(
                "unknown layout; available presets: {}",
                available
                    .iter()
                    .map(|name| format!("@layouts/{name}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    };
    let package =
        crate::project::engine_package(Some(&options.root)).ok_or(crate::project::NO_ENGINE)?;
    let file = format!("src/ui/layouts/{name}.tsx");
    let bytes = std::fs::read(package.join(format!("src/ui/layouts/{name}.tsx")))
        .map_err(|e| e.to_string())?;
    transaction::put(plan, &options.root, &file, Some(bytes), options.force)?;
    let Some(into) = options.flag("--into") else {
        return Ok(Vec::new());
    };
    if !into.starts_with("src/") || !into.ends_with(".tsx") || into == file {
        return Err("--into must name an existing project-owned src/*.tsx composition, not the layout itself".into());
    }
    let text = transaction::text(plan, &options.root, into)?;
    let import = paths::relative(Path::new(into).parent().unwrap(), Path::new(&file));
    let candidate = mount(into, &text, &import, export)?;
    transaction::put(
        plan,
        &options.root,
        into,
        Some(candidate.into_bytes()),
        true,
    )?;
    Ok(vec![into.into()])
}

struct Scan<'s> {
    source: &'s str,
    alias: &'s str,
    depth: usize,
    roots: Vec<(std::ops::Range<usize>, String)>,
    mounted: bool,
    bindings: usize,
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        if id.name.as_str() == self.alias {
            self.bindings += 1;
        }
    }

    fn visit_jsx_element(&mut self, element: &JSXElement<'a>) {
        let span = element.opening_element.name.span();
        let name = &self.source[span.start as usize..span.end as usize];
        if name == self.alias {
            self.mounted = true;
        }
        if self.depth == 0 {
            if let Some(closing) = &element.closing_element {
                let at = closing.span.start as usize;
                self.roots
                    .push((at..at, format!("\n      <{} />\n    ", self.alias)));
            } else {
                // Replace just the parsed self-closing token, not arbitrary
                // occurrences of '/>' in strings, comments or nested JSX.
                let end = element.opening_element.span.end as usize;
                self.roots.push((
                    end - 2..end,
                    format!(">\n      <{} />\n    </{name}>", self.alias),
                ));
            }
        }
        self.depth += 1;
        walk::walk_jsx_element(self, element);
        self.depth -= 1;
    }

    fn visit_jsx_fragment(&mut self, fragment: &JSXFragment<'a>) {
        if self.depth == 0 {
            let at = fragment.closing_fragment.span.start as usize;
            self.roots
                .push((at..at, format!("\n      <{} />\n    ", self.alias)));
        }
        self.depth += 1;
        walk::walk_jsx_fragment(self, fragment);
        self.depth -= 1;
    }
}

fn mount(file: &str, text: &str, import: &str, export: &str) -> Result<String, String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, SourceType::tsx()).parse();
    if parsed.diagnostics.has_errors() {
        return Err(format!("{file}: invalid TSX; no files written"));
    }
    // Keep generated bindings distinct from a game's component names.
    let alias = format!("Og{export}");
    let mut insertion = parsed
        .program
        .directives
        .last()
        .map_or(0, |d| d.span.end as usize);
    let mut imported = false;
    for statement in &parsed.program.body {
        if let Statement::ImportDeclaration(declaration) = statement {
            insertion = declaration.span.end as usize;
            if declaration.source.value.as_str() == Some(import) {
                imported = declaration.specifiers.as_ref().is_some_and(|specifiers| specifiers.iter().any(|s| {
                    matches!(s, ImportDeclarationSpecifier::ImportSpecifier(s)
                        if s.local.name.as_str() == alias
                        && matches!(&s.imported, ModuleExportName::IdentifierName(n) if n.name.as_str() == export))
                }));
            }
        }
    }
    let mut scan = Scan {
        source: text,
        alias: &alias,
        depth: 0,
        roots: Vec::new(),
        mounted: false,
        bindings: 0,
    };
    scan.visit_program(&parsed.program);
    if scan.bindings > usize::from(imported) {
        return Err(format!(
            "{file}: {alias} is already bound; rename it before installing this layout"
        ));
    }
    if imported && scan.mounted {
        return Ok(text.into());
    }
    let [(range, replacement)] = scan.roots.as_slice() else {
        return Err(format!(
            "{file}: --into needs one unambiguous JSX composition root; split multiple component roots before wiring"
        ));
    };
    let mut edits = vec![(range.clone(), replacement.clone())];
    if !imported {
        edits.push((
            insertion..insertion,
            format!(
                "\nimport {{ {export} as {alias} }} from {};\n",
                serde_json::json!(import)
            ),
        ));
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut candidate = text.to_owned();
    for (range, replacement) in edits.into_iter().rev() {
        candidate.replace_range(range, &replacement);
    }
    if Parser::new(&allocator, &candidate, SourceType::tsx())
        .parse()
        .diagnostics
        .has_errors()
    {
        return Err(format!(
            "{file}: layout composition produced invalid TSX; no files written"
        ));
    }
    Ok(candidate)
}
