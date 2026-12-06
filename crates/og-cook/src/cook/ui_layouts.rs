//! Checked declarative UI layouts (`file.layout`, `@layouts/*`), flattened
//! across `extends` and cooked into native `og.UiLayout` blobs.

use super::{
    BlobKind, CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, format, stamp,
};
use super::{generator, look, source_content, source_index, source_project, source_schemas};
use crate::format::Area;
use og_ui_next::layout::{Layout, LayoutBase};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&LAYOUT];

pub(crate) static LAYOUT: KindDef = KindDef {
    name: "layout",
    extensions: &[],
    by_content: false,
    streams: true,
    plan: plan_layout,
};

const MAX_EXTENDS_DEPTH: usize = 8;

pub fn layouts_dir() -> Option<&'static Path> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        if let Some(d) = std::env::var_os("OG_LAYOUTS_DIR") {
            let d = PathBuf::from(d);
            return d.is_dir().then_some(d);
        }
        look::styles_dir()
            .and_then(Path::parent)
            .map(|p| p.join("layouts"))
            .into_iter()
            .chain([Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/layouts")])
            .find(|d| d.join("standard.layout.ts").is_file())
    })
    .as_deref()
}

fn slug(name: &str) -> bool {
    !name.is_empty()
        && name.split('-').all(|w| {
            !w.is_empty()
                && w.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

pub fn builtin_slugs() -> Vec<String> {
    let Some(dir) = layouts_dir() else {
        return Vec::new();
    };
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let name = e.file_name();
            let s = name.to_string_lossy();
            let stem = s.strip_suffix(".layout.ts")?;
            slug(stem).then(|| stem.to_owned())
        })
        .collect();
    out.sort();
    out
}

pub fn resolve_layout(id: &str) -> Result<String, String> {
    let Some(name) = id.strip_prefix("@layouts/") else {
        return Err(format!("{id}: expected @layouts/<slug>"));
    };
    let slugs = builtin_slugs();
    if slug(name) && slugs.iter().any(|s| s == name) {
        Ok(id.to_owned())
    } else {
        Err(format!(
            "{id}: unknown built-in layout; available: {}",
            slugs
                .iter()
                .map(|s| format!("@layouts/{s}"))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
}

pub struct PreparedLayout {
    pub layout: Layout,
    pub(crate) inputs: Vec<PathBuf>,
}

fn read_builtin_input(
    id: &str,
    inputs: &mut Vec<PathBuf>,
) -> Result<source_schemas::world::layout::LayoutInput, String> {
    let name = id
        .strip_prefix("@layouts/")
        .filter(|n| slug(n))
        .ok_or_else(|| format!("{id}: not an explicit built-in layout ID"))?;
    let dir = layouts_dir().ok_or("engine layouts were not found")?;
    let rel = format!("{name}.layout.ts");
    let program = generator::Program::prepare_value(dir, &rel)?;
    inputs.extend(program.dependencies.iter().map(|p| dir.join(p)));
    let data = program.run_ir().map_err(|e| format!("{rel}: {e}"))?;
    let ir = data.root();
    let (kind, value) = ir.unwrap_file().map_err(|e| format!("{rel}: {e}"))?;
    let schema = source_schemas::schema_for_kind(kind, None).map_err(|e| format!("{rel}: {e}"))?;
    let json = value.to_validation_json(schema.array_summary_threshold());
    schema.check(&json).map_err(|e| format!("{rel}: {e}"))?;
    if kind != "layout" {
        return Err(format!("{rel}: expected file.layout"));
    }
    value.deserialize().map_err(|e| format!("{rel}: {e}"))
}

fn resolve_chain(
    id: &str,
    input: source_schemas::world::layout::LayoutInput,
    prepared: &BTreeMap<String, source_content::Content>,
    inputs: &mut Vec<PathBuf>,
    chain: &mut Vec<String>,
) -> Result<Layout, String> {
    if chain.len() > MAX_EXTENDS_DEPTH {
        return Err(format!(
            "{id}: `extends` chain exceeds {MAX_EXTENDS_DEPTH}: {}",
            chain.join(" → ")
        ));
    }
    let parent_layout = match &input.extends {
        None => None,
        Some(base) => {
            let parent_id = match base {
                LayoutBase::Builtin(b) => {
                    resolve_layout(b)?;
                    b.clone()
                }
                LayoutBase::Asset(r) => r.id.clone(),
            };
            if chain.contains(&parent_id) {
                chain.push(parent_id);
                return Err(format!("{id}: `extends` loops: {}", chain.join(" → ")));
            }
            chain.push(parent_id.clone());
            let parent_input = if parent_id.starts_with("@layouts/") {
                read_builtin_input(&parent_id, inputs)?
            } else {
                let other = prepared
                    .get(&parent_id)
                    .ok_or_else(|| format!("{parent_id}: no checked file.layout declaration"))?;
                let other_root = other.data().root();
                let (other_kind, other_val) = other_root.unwrap_file()?;
                if other_kind != "layout" {
                    return Err(format!("{parent_id}: expected file.layout"));
                }
                other_val.deserialize()?
            };
            let resolved = resolve_chain(&parent_id, parent_input, prepared, inputs, chain)?;
            chain.pop();
            Some(resolved)
        }
    };
    let own = Layout::from_input(input)?;
    Ok(match parent_layout {
        Some(base) => base.overlay(&own),
        None => own,
    })
}

pub fn builtin(id: &str) -> Result<PreparedLayout, String> {
    resolve_layout(id)?;
    let mut inputs = Vec::new();
    let input = read_builtin_input(id, &mut inputs)?;
    let empty = BTreeMap::new();
    let mut chain = vec![id.to_owned()];
    let layout = resolve_chain(id, input, &empty, &mut inputs, &mut chain)?;
    Ok(PreparedLayout { layout, inputs })
}

pub(crate) fn project<'a>(
    root: &Path,
    project: &source_project::Project,
    prepared: &mut BTreeMap<String, source_content::Content>,
    named: impl Iterator<Item = &'a str>,
) -> Result<BTreeMap<String, PreparedLayout>, CookError> {
    let index = source_index::Index::open(root, project).map_err(|e| CookError(e.to_string()))?;
    let mut evaluator = source_content::Evaluator::default();
    let mut ids = Vec::new();
    for entry in index.entries.values().filter(|e| e.factory == "layout") {
        let content = evaluator
            .evaluate(root, project, entry, &BTreeMap::new(), None)
            .map_err(|e| CookError(e.to_string()))?;
        ids.push(entry.id.clone());
        prepared.insert(entry.id.clone(), content);
    }
    let mut layouts = BTreeMap::new();
    for id in &ids {
        let mut inputs = Vec::new();
        let layout = (|| -> Result<Layout, String> {
            let content = &prepared[id];
            let root = content.data().root();
            let (kind, value) = root.unwrap_file()?;
            if kind != "layout" {
                return Err(format!("{id}: expected file.layout"));
            }
            let input: source_schemas::world::layout::LayoutInput = value.deserialize()?;
            let mut chain = vec![id.clone()];
            resolve_chain(id, input, prepared, &mut inputs, &mut chain)
        })()
        .map_err(|e| CookError(format!("{}: {e}", prepared[id].entry().file)))?;
        layouts.insert(id.clone(), PreparedLayout { layout, inputs });
    }
    if let Some(crate::cook::source_schemas::procedural::UiLayout::Builtin(id)) =
        project.input.ui.as_ref().and_then(|ui| ui.layout.as_ref())
    {
        resolve_layout(id).map_err(|e| CookError(format!("project.ts ui.layout: {e}")))?;
        let built =
            builtin(id).map_err(|e| CookError(format!("project.ts ui.layout {id}: {e}")))?;
        layouts.insert(id.clone(), built);
    }
    for id in named.filter(|id| resolve_layout(id).is_ok()) {
        if !layouts.contains_key(id) {
            layouts.insert(id.into(), builtin(id).map_err(CookError)?);
        }
    }
    Ok(layouts)
}

pub(crate) struct Sources {
    pub(crate) sources: Vec<Source>,
    pub(crate) inputs: Vec<PathBuf>,
}

pub(crate) fn sources(
    root: &Path,
    prepared: &BTreeMap<String, source_content::Content>,
    layouts: BTreeMap<String, PreparedLayout>,
) -> Result<Sources, CookError> {
    let mut sources = Vec::new();
    let mut inputs = Vec::new();
    for (id, prepared_layout) in layouts {
        let builtin;
        let entry = match prepared.get(&id) {
            Some(content) => content.entry(),
            None => {
                builtin = source_index::Entry {
                    id: id.clone(),
                    module: "base".into(),
                    file: format!("{id}.layout.ts"),
                    factory: "layout".into(),
                    kind: "layout".into(),
                    digest: String::new(),
                };
                &builtin
            }
        };
        let source = super::pipeline::author::declaration(
            root,
            entry,
            &LAYOUT,
            prepared_layout.layout.to_bytes().map_err(CookError)?,
        );
        sources.push(source);
        inputs.extend(prepared_layout.inputs);
    }
    Ok(Sources { sources, inputs })
}

fn plan_layout<'a>(
    cx: &Cx<'a>,
    _: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let packs: Vec<&Source> = cx
        .sources
        .iter()
        .filter(|s| s.kind == &super::ui_packs::PACK)
        .collect();
    let mut inputs: Vec<&[u8]> = vec![
        b"ui layout",
        &hash,
        og_ui_next::pack::design::DEFAULT_PACK.as_bytes(),
    ];
    inputs.extend(packs.iter().map(|s| s.bytes.as_slice()));
    let st = stamp(&[Area::Ui], &inputs);
    outs.push((
        s.rel.clone(),
        format::UiLayout::NAME,
        st,
        Box::new(LayoutJob { source: s, packs }),
    ));
}

struct LayoutJob<'a> {
    source: &'a Source,
    packs: Vec<&'a Source>,
}

impl Job for LayoutJob<'_> {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let s = self.source;
        let layout =
            Layout::from_bytes(&s.bytes).map_err(|e| CookError(format!("{}: {e}", s.rel)))?;
        let mut layers = vec![og_ui_next::pack::Layer::default_pack()];
        for source in &self.packs {
            layers.push(super::ui_packs::pack_layer(source)?);
        }
        let pack = og_ui_next::pack::Pack::new(&layers);
        let mut errors = Vec::new();
        {
            let (mut classes, _) =
                og_ui_next::classes::Classes::new(Some(&pack.theme_json())).map_err(CookError)?;
            classes.set_variants(pack.variants().clone());
            classes.set_effects(&pack, |_| None, |_| None);
            classes.set_images(
                pack.images()
                    .iter()
                    .map(|(name, image)| (name.clone(), og_ui_next::classes::nine_slice(image, 0)))
                    .collect(),
            );
            for (key, class) in &layout.variants {
                for u in classes.unknown(class) {
                    errors.push(format!("variants.{key}: `{u}` is not a class"));
                }
            }
        }
        errors.dedup();
        if !errors.is_empty() {
            return Err(CookError(format!("{}: {}", s.rel, errors.join("; "))));
        }
        let data = layout.to_bytes().map_err(CookError)?;
        let mut w = og_blob::BlobWriter::new(format::UiLayout::type_hash(), p.stamp);
        w.table(
            "meta",
            &[format::LayoutMeta {
                data_bytes: data.len() as u32,
            }],
            format::row_hash::<format::LayoutMeta>(),
        )
        .raw("data", data, 16);
        Ok((
            w.finish(),
            vec![format!(
                "ui layout: {} screen rule(s), {} HUD slot(s), {} variant(s)",
                layout.screens.len(),
                layout.hud.slots.len(),
                layout.variants.len()
            )],
        ))
    }

    fn action(&self) -> crate::cook::ActionKey {
        let mut entries: Vec<(u64, [u8; 32])> = Vec::with_capacity(1 + self.packs.len());
        let mut h0 = og_core::hash::StableHasher::new();
        h0.write_str("layout");
        entries.push((h0.finish(), *blake3::hash(&self.source.bytes).as_bytes()));
        for pack in &self.packs {
            let mut hp = og_core::hash::StableHasher::new();
            hp.write_str("pack:");
            hp.write_str(&pack.rel);
            entries.push((hp.finish(), *blake3::hash(&pack.bytes).as_bytes()));
        }
        entries.sort_unstable();
        crate::cook::ActionKey::InputSet {
            entries,
            is_texture: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_layouts_compile_and_validate() {
        let slugs = builtin_slugs();
        assert!(
            !slugs.is_empty(),
            "templates/layouts should provide built-in @layouts/* presets"
        );
        let pack = og_ui_next::pack::Pack::new(&[og_ui_next::pack::Layer::default_pack()]);
        let (mut classes, _) = og_ui_next::classes::Classes::new(Some(&pack.theme_json())).unwrap();
        for slug in slugs {
            let id = format!("@layouts/{slug}");
            let prepared = builtin(&id).unwrap_or_else(|e| panic!("{id}: {e}"));
            let bytes = prepared.layout.to_bytes().unwrap();
            assert_eq!(Layout::from_bytes(&bytes).unwrap(), prepared.layout);
            for (k, v) in &prepared.layout.variants {
                let unknown = classes.unknown(v);
                assert!(
                    unknown.is_empty(),
                    "{id}: variants.{k} has unknown classes {unknown:?}"
                );
            }
        }
    }
}
