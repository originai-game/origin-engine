//! A checked native style layer, cooked into its one blob.

use super::{
    BlobKind, CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, format, stamp,
};
use super::{
    generator, look, source_content, source_index, source_project, source_schemas, ui_themes,
};
use crate::format::Area;
use og_ui::{pack::Layer, theme};
use std::collections::BTreeMap;
use std::path::Path;
use ui_themes::Style;

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&PACK];

pub(crate) static PACK: KindDef = KindDef {
    name: "pack",
    extensions: &[],
    by_content: false,
    streams: true,
    plan: plan_pack,
};

/// Planning, grouping and execution consume the same prepared native fields.
pub(crate) fn pack_layer(s: &Source) -> Result<og_ui::pack::Layer, CookError> {
    og_ui::pack::Layer::from_bytes(&s.bytes).map_err(|e| CookError(format!("{}: {e}", s.rel)))
}

/// Resolve optional font coverage from the project's languages and reached
/// text, not a theme's fallback list. Return the same repertoire for the
/// face jobs and the indexes that decide whether to fetch them.
pub(crate) fn fonts(
    sources: &mut Vec<Source>,
    project: &source_project::Project,
    code: &super::CodeGraph,
) -> Result<String, CookError> {
    use icu_properties::{CodePointMapData, PropertyNamesShort, props::Script};
    use std::collections::BTreeSet;
    let mut languages: Vec<String> = project
        .input
        .create
        .as_ref()
        .and_then(|c| c.lang.clone())
        .unwrap_or_else(|| vec!["en".into()]);
    languages.extend(
        sources
            .iter()
            .filter(|s| !s.rel.starts_with("@ui/") && !s.rel.starts_with("@ui-recipes/"))
            .filter_map(|s| s.strings.as_ref().map(|t| t.locale.clone())),
    );
    let text = super::font::game_text(sources, &languages, code);
    let repertoire = super::font::repertoire(&text);
    let scripts = CodePointMapData::<Script>::new();
    let names = PropertyNamesShort::<Script>::new();
    let mut wanted: BTreeSet<String> = languages
        .iter()
        .filter_map(|l| {
            let mut locale: icu_locale::Locale = l.parse().ok()?;
            icu_locale::LocaleExpander::new_extended().maximize(&mut locale.id);
            locale.id.script.map(|s| s.to_string())
        })
        .collect();
    // Unicode uses Hani for Han; BCP 47 uses Hans/Hant, Jpan and Kore
    // for writing systems containing Han (and kana or Hangul).
    if wanted
        .iter()
        .any(|s| matches!(s.as_str(), "Hans" | "Hant" | "Jpan" | "Kore"))
    {
        wanted.insert("Hani".into());
    }
    if wanted.contains("Jpan") {
        wanted.extend(["Hira".into(), "Kana".into()]);
    }
    if wanted.contains("Kore") {
        wanted.insert("Hang".into());
    }
    let fonts: BTreeMap<_, _> = sources
        .iter()
        .filter(|s| s.kind == &super::font::FONT)
        .map(|s| (s.rel.clone(), s.bytes.clone()))
        .collect();
    for source in sources.iter_mut().filter(|s| s.kind == &PACK) {
        let mut layer = pack_layer(source)?;
        let primary: BTreeSet<String> = layer
            .theme
            .get("fontFamily")
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flat_map(|m| m.values())
            .filter_map(serde_json::Value::as_str)
            .filter_map(|v| v.split(',').next())
            .map(|v| v.trim().trim_matches(['\'', '"']).to_string())
            .collect();
        let primary_faces: Vec<_> = layer
            .fonts
            .iter()
            .filter_map(|id| fonts.get(id))
            .filter_map(|bytes| ttf_parser::Face::parse(bytes, 0).ok())
            .filter(|face| {
                primary.is_empty()
                    || face.names().into_iter().any(|n| {
                        matches!(
                            n.name_id,
                            ttf_parser::name_id::FAMILY | ttf_parser::name_id::TYPOGRAPHIC_FAMILY
                        ) && n.to_string().is_some_and(|n| primary.contains(&n))
                    })
            })
            .collect();
        let mut primary_scripts = BTreeSet::new();
        for face in &primary_faces {
            if let Some(cmap) = face.tables().cmap {
                for sub in cmap.subtables.into_iter().filter(|s| s.is_unicode()) {
                    sub.codepoints(|point| {
                        if let Some(c) = char::from_u32(point)
                            && face.glyph_index(c).is_some()
                            && let Some(name) = names.get(scripts.get(c))
                        {
                            primary_scripts.insert(name);
                        }
                    });
                }
            }
        }
        let mut kept = Vec::new();
        for id in std::mem::take(&mut layer.fonts) {
            let Some(bytes) = fonts.get(&id) else {
                kept.push(id);
                continue;
            };
            let face = ttf_parser::Face::parse(bytes, 0).map_err(|e| CookError(e.to_string()))?;
            let is_primary = primary.is_empty()
                || face.names().into_iter().any(|n| {
                    matches!(
                        n.name_id,
                        ttf_parser::name_id::FAMILY | ttf_parser::name_id::TYPOGRAPHIC_FAMILY
                    ) && n.to_string().is_some_and(|n| primary.contains(&n))
                });
            if is_primary {
                kept.push(id);
                continue;
            }
            let mut points = Vec::new();
            if let Some(cmap) = face.tables().cmap {
                for sub in cmap.subtables.into_iter().filter(|s| s.is_unicode()) {
                    sub.codepoints(|c| {
                        if face
                            .glyph_index(char::from_u32(c).unwrap_or('\0'))
                            .is_some()
                        {
                            points.push(c);
                        }
                    });
                }
            }
            let needed = points.iter().filter_map(|&c| char::from_u32(c)).any(|c| {
                let script = scripts.get(c);
                !primary_faces.iter().any(|f| f.glyph_index(c).is_some())
                    && (text.contains(&c)
                        || script != Script::Common
                            && script != Script::Inherited
                            && names.get(script).is_some_and(|s| {
                                wanted.contains(s) && !primary_scripts.contains(s)
                            }))
            });
            if needed {
                points.retain(|&p| char::from_u32(p).is_some_and(|c| repertoire.contains(&c)));
                layer.fallback_fonts.push(og_ui::pack::FallbackFont {
                    id,
                    coverage: og_i18n::font_pack::ranges(points),
                });
            }
        }
        layer.fonts = kept;
        source.bytes = layer.to_bytes().map_err(CookError)?;
        source.hash = super::pipeline::stage::source_hash(source);
    }
    // The scanner supplies the engine's automatic Han coverage, but a
    // project without that language or text must not ship its dictionary
    // and face. Explicitly installed packs have project identities instead.
    if !wanted.contains("Hani") && !text.iter().any(|&c| scripts.get(c) == Script::Han) {
        sources.retain(|s| !s.rel.starts_with("@fonts/"));
    }
    for pack in sources.iter_mut().filter_map(|s| s.font_pack.as_mut()) {
        pack.restrict_coverage(&repertoire);
    }
    Ok(repertoire.into_iter().collect())
}

/// Resolve an explicit engine identity. This is shared by look composition,
/// author diagnostics and cooking; no project directory wins by basename.
pub fn builtin(id: &str) -> Result<Style, String> {
    let name = id
        .strip_prefix("@styles/")
        .filter(|name| look::style_slugs().contains(name))
        .ok_or_else(|| format!("{id}: not an explicit built-in pack ID"))?;
    let dir = look::styles_dir().ok_or("engine styles were not found")?;
    let program = generator::Program::prepare_value(dir, &format!("{name}/pack.ts"))?;
    let data = program.run_ir()?;
    let ir = data.root();
    let (kind, value) = ir.unwrap_file()?;
    let schema = source_schemas::schema_for_kind(kind, None).map_err(|e| e.to_string())?;
    schema
        .check(&value.to_validation_json(schema.array_summary_threshold()))
        .map_err(|e| e.to_string())?;
    let mut inputs: Vec<std::path::PathBuf> =
        program.dependencies.iter().map(|p| dir.join(p)).collect();
    match kind {
        "pack" => {
            let input: source_schemas::world::pack::PackInput = value.deserialize()?;
            Ok(Style {
                layer: Layer::from_input(input, |r| r.id.clone())?,
                theme: None,
                inputs,
            })
        }
        "theme" => {
            let mut theme_inputs = Vec::new();
            let mut read = |src: &theme::Source| ui_themes::read_engine(src, &mut theme_inputs);
            let t = ui_themes::compile(
                value
                    .to_validation_json(None)
                    .as_object()
                    .expect("checked theme")
                    .clone(),
                id,
                &mut read,
            )?;
            inputs.extend(theme_inputs);
            Ok(Style {
                layer: t.layer()?,
                theme: Some(t),
                inputs,
            })
        }
        _ => Err(format!("{id}: expected file.pack or file.theme")),
    }
}

pub(crate) fn project<'a>(
    root: &Path,
    project: &source_project::Project,
    prepared: &mut BTreeMap<String, source_content::Content>,
    named: impl Iterator<Item = &'a str>,
) -> Result<BTreeMap<String, Style>, CookError> {
    let index = source_index::Index::open(root, project).map_err(|e| CookError(e.to_string()))?;
    let mut evaluator = source_content::Evaluator::default();
    let mut ids = Vec::new();
    for entry in index
        .entries
        .values()
        .filter(|e| matches!(e.factory.as_str(), "pack" | "theme"))
    {
        let content = evaluator
            .evaluate(root, project, entry, &BTreeMap::new(), None)
            .map_err(|e| CookError(e.to_string()))?;
        ids.push(entry.id.clone());
        prepared.insert(entry.id.clone(), content);
    }
    let mut styles = BTreeMap::new();
    for id in &ids {
        let mut inputs = Vec::new();
        let style = (|| -> Result<Style, String> {
            let content = &prepared[id];
            let ir = content.data().root();
            let (kind, value) = ir.unwrap_file()?;
            if kind == "pack" {
                let input: source_schemas::world::pack::PackInput = value.deserialize()?;
                return Ok(Style {
                    layer: Layer::from_input(input, |r| r.id.clone())?,
                    theme: None,
                    inputs: Vec::new(),
                });
            }
            let mut read = |src: &theme::Source| {
                if let theme::Source::Theme(other_id) = src {
                    let other = prepared
                        .get(*other_id)
                        .ok_or_else(|| format!("{other_id}: no checked file.theme declaration"))?;
                    let other_ir = other.data().root();
                    let (other_kind, other_val) = other_ir.unwrap_file()?;
                    if other_kind != "theme" {
                        return Err(format!("{other_id}: no checked file.theme declaration"));
                    }
                    return Ok(other_val
                        .to_validation_json(None)
                        .as_object()
                        .expect("checked theme")
                        .clone());
                }
                ui_themes::read_engine(src, &mut inputs)
            };
            let t = ui_themes::compile(
                value
                    .to_validation_json(None)
                    .as_object()
                    .expect("checked theme")
                    .clone(),
                id,
                &mut read,
            )?;
            Ok(Style {
                layer: t.layer()?,
                theme: Some(t),
                inputs,
            })
        })()
        .map_err(|e| CookError(format!("{}: {e}", prepared[id].entry().file)))?;
        styles.insert(id.clone(), style);
    }
    // An engine pack (`@styles/<slug>`) cooks when project.ts `ui.pack` or code
    // names it; a project pack is a content root.
    if let Some(id) = project
        .input
        .ui
        .as_ref()
        .and_then(|u| u.pack.as_ref())
        .map(|r| r.id.as_str())
        && look::resolve_style(id, &|_| false).is_ok()
        && !styles.contains_key(id)
    {
        styles.insert(id.into(), builtin(id).map_err(CookError)?);
    }
    for id in named.filter(|id| look::resolve_style(id, &|_| false).is_ok()) {
        if !styles.contains_key(id) {
            styles.insert(id.into(), builtin(id).map_err(CookError)?);
        }
    }
    Ok(styles)
}

/// Checked styles for editor/CLI diagnostics. The cook calls `project` with
/// its existing bootstrap and retains each evaluated envelope for the graph.
pub fn project_styles(root: &Path) -> Result<BTreeMap<String, Style>, String> {
    let source = source_project::Project::open(root).map_err(|e| e.to_string())?;
    let look::Prepared { mut content, .. } =
        look::prepare(root, &source).map_err(|e| e.to_string())?;
    project(root, &source, &mut content, std::iter::empty()).map_err(|e| e.to_string())
}

/// `OgUi.PackSlots` for the slot tokens `layers` declare: what `packClass`
/// checks its component, slot and variant against. Each token is one member,
/// so a project's pack adds to the engine's by interface merging.
pub fn slot_declarations<'a>(layers: impl IntoIterator<Item = &'a Layer>) -> String {
    let tokens: std::collections::BTreeSet<&str> = layers
        .into_iter()
        .flat_map(|layer| layer.variants.keys().map(String::as_str))
        .collect();
    let mut out = String::from(
        "// Generated from style pack slots. Do not edit.\ndeclare namespace OgUi {\n  interface PackSlots {\n",
    );
    for token in tokens {
        out.push_str(&format!("    {token:?}: true;\n"));
    }
    out.push_str("  }\n}\n");
    out
}

pub(crate) struct Sources {
    pub(crate) sources: Vec<Source>,
    pub(crate) inputs: Vec<std::path::PathBuf>,
}

pub(crate) fn sources(
    root: &Path,
    prepared: &BTreeMap<String, source_content::Content>,
    styles: BTreeMap<String, Style>,
) -> Result<Sources, CookError> {
    let mut sources = Vec::new();
    let mut inputs = Vec::new();
    for (id, style) in styles {
        let builtin;
        let entry = match prepared.get(&id) {
            Some(content) => content.entry(),
            None => {
                builtin = source_index::Entry {
                    id: id.clone(),
                    module: "base".into(),
                    file: format!("{id}.ts"),
                    factory: "pack".into(),
                    kind: "pack".into(),
                    digest: String::new(),
                };
                &builtin
            }
        };
        let source = super::pipeline::author::declaration(
            root,
            entry,
            &PACK,
            style.layer.to_bytes().map_err(CookError)?,
        );
        sources.push(source);
        inputs.extend(style.inputs);
    }
    Ok(Sources { sources, inputs })
}

fn plan_pack<'a>(
    cx: &Cx<'a>,
    _: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let refs: Vec<String> = pack_layer(s)
        .map(|l| l.assets().into_iter().map(str::to_owned).collect())
        .unwrap_or_default();
    let refs: Vec<String> = refs
        .iter()
        .map(|r| format!("{r}={}", cx.known.contains(crate::runtime::asset_id(r))))
        .collect();
    // The default pack is in the stamp: a token change cooks every pack's
    // class check again.
    let st = stamp(
        &[Area::Ui],
        &[
            b"style pack",
            &hash,
            refs.join("\n").as_bytes(),
            og_ui::pack::design::DEFAULT_PACK.as_bytes(),
        ],
    );
    outs.push((s.rel.clone(), format::Pack::NAME, st, Box::new(PackJob(s))));
}

/// One native pack output: every variant's classes checked against its
/// theme over the default in both schemes, with canonical assets present.
struct PackJob<'a>(&'a Source);

impl Job for PackJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let PackJob(s) = self;
        let layer = pack_layer(s)?;
        let missing: Vec<&str> = layer
            .assets()
            .into_iter()
            .filter(|r| !ex.known.contains(crate::runtime::asset_id(r)))
            .collect();
        if !missing.is_empty() {
            return Err(CookError(format!(
                "{}: assets are missing: {} (references must name canonical content IDs)",
                s.rel,
                missing.join(", ")
            )));
        }
        let pack = og_ui::pack::Pack::new(&[og_ui::pack::Layer::default_pack(), layer.clone()]);
        let mut errors = Vec::new();
        {
            let (mut classes, ignored) =
                og_ui::classes::Classes::new(Some(&pack.theme_json())).map_err(CookError)?;
            for e in ignored {
                errors.push(format!("theme: {e}"));
            }
            classes.set_variants(pack.variants().clone());
            classes.set_effects(&pack, |_| None, |_| None);
            classes.set_images(
                pack.images()
                    .iter()
                    .map(|(name, image)| (name.clone(), og_ui::classes::nine_slice(image, 0)))
                    .collect(),
            );
            for (key, class) in &layer.variants {
                for u in classes.unknown(class) {
                    errors.push(format!("variants.{key}: `{u}` is not a class"));
                }
            }
        }
        errors.dedup();
        if !errors.is_empty() {
            return Err(CookError(format!("{}: {}", s.rel, errors.join("; "))));
        }
        let data = layer.to_bytes().map_err(CookError)?;
        let mut w = og_blob::BlobWriter::new(format::Pack::type_hash(), p.stamp);
        w.table(
            "meta",
            &[format::PackMeta {
                data_bytes: data.len() as u32,
            }],
            format::row_hash::<format::PackMeta>(),
        )
        .raw("data", data, 16);
        Ok((
            w.finish(),
            vec![format!(
                "style pack: {} variant(s), {} image(s), {} face(s), {} asset(s)",
                layer.variants.len(),
                layer.images.len(),
                layer.fonts.len(),
                layer.assets().len()
            )],
        ))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_shipped_style_kits_compile_with_valid_classes_and_art() {
        let expected = [
            "dark-fantasy",
            "scifi-holo",
            "anime-slash",
            "pixel-crisp",
            "wuxia-ink",
            "cozy-wood",
            "arcade-pop",
            "tactical-clean",
        ];
        for slug in expected {
            let id = format!("@styles/{slug}");
            let style = builtin(&id).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(
                style.theme.is_some(),
                "{id}: shipped Style Kit should compile from file.theme"
            );
            for img in [
                "panel-frame",
                "button-frame",
                "bar-frame",
                "slot-frame",
                "ornament-divider",
                "surface-tex",
                "fx-primary",
                "fx-preset-0",
            ] {
                assert!(
                    style.layer.images.contains_key(img),
                    "{id}: missing image `{img}`"
                );
            }
            if matches!(
                slug,
                "dark-fantasy" | "scifi-holo" | "wuxia-ink" | "cozy-wood" | "tactical-clean"
            ) {
                let sheet = style
                    .layer
                    .icon_sheet
                    .as_ref()
                    .unwrap_or_else(|| panic!("{id}: expected raster icon_sheet"));
                assert_eq!((sheet.columns, sheet.rows), (8, 4));
                assert_eq!(sheet.names.len(), 32);
            }
            assert!(
                style
                    .layer
                    .variants
                    .get("Surface.window")
                    .is_some_and(|v| v.contains("bg-tex-surface-tex")),
                "{id}: Surface.window should layer bg-tex-surface-tex"
            );
            let pack =
                og_ui::pack::Pack::new(&[og_ui::pack::Layer::default_pack(), style.layer.clone()]);
            assert!(
                pack.theme()["colors"].get("hud-accent").is_some(),
                "{id}: missing hud-accent palette token"
            );
            let (mut classes, ignored) =
                og_ui::classes::Classes::new(Some(&pack.theme_json())).expect("theme classes");
            assert!(
                ignored.is_empty(),
                "{id}: ignored theme tokens: {ignored:?}"
            );
            classes.set_variants(pack.variants().clone());
            classes.set_effects(&pack, |_| None, |_| None);
            classes.set_images(
                pack.images()
                    .iter()
                    .map(|(name, image)| (name.clone(), og_ui::classes::nine_slice(image, 0)))
                    .collect(),
            );
            for (slot, class) in &style.layer.variants {
                let unknown = classes.unknown(class);
                assert!(
                    unknown.is_empty(),
                    "{id}: variants.{slot} has unknown classes: {unknown:?}"
                );
            }
        }
    }
}
