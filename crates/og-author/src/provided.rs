//! project.ts's `cook.uses`: other cooked bundles whose
//! assets this project's assets may name by asset id, where a kind allows it
//! (a terrain's layer textures). The cook reads each
//! bundle's manifest, checks a name against its outputs and their types, and
//! packs nothing of them: the game opens that bundle (as its boot bundle, or
//! a ready pack or bundle) before it loads what names them.

use og_bundle::runtime::{MANIFEST, Manifest};
use std::collections::BTreeMap;
use std::path::Path;

/// The assets the bundles of `cook { uses }` provide, by asset id.
#[derive(Default)]
pub struct Provided {
    /// Each output's blob type and the bundle (as `uses` names it) it is in.
    by_id: BTreeMap<String, (String, String)>,
}

impl Provided {
    /// Actual material outputs may be addressed by typed content refs. These
    /// are already cooked assets, not source declarations or local producers.
    pub fn material_outputs(&self) -> impl Iterator<Item = (&str, &str)> {
        use og_bundle::format::BlobKind;
        self.by_id.iter().filter_map(|(id, (ty, _))| {
            let kind = match ty.as_str() {
                og_bundle::format::Texture::NAME => "texture",
                og_bundle::format::TextureArray::NAME => "texture-array",
                _ => return None,
            };
            Some((id.as_str(), kind))
        })
    }

    /// The bundles `cook.uses` names, read
    /// relative to the project `root`: each a cooked directory (one with
    /// `bundle.ogb`) or a project whose `cooked/` has one. The first bundle
    /// naming an id provides it.
    pub fn read(root: &Path, uses: &[String]) -> Result<Provided, String> {
        let mut by_id = BTreeMap::new();
        for name in uses {
            let dir = root.join(name);
            let manifest = [dir.join(MANIFEST), dir.join("cooked").join(MANIFEST)]
                .into_iter()
                .find(|p| p.is_file())
                .ok_or_else(|| {
                    format!(
                        "project.ts: cook.uses \"{name}\" has no {MANIFEST} (name a cooked directory, or a project cooked first)"
                    )
                })?;
            let bytes =
                std::fs::read(&manifest).map_err(|err| format!("{}: {err}", manifest.display()))?;
            let parsed = Manifest::from_bytes(&bytes)
                .map_err(|err| format!("{}: {err}", manifest.display()))?;
            for o in parsed.outputs() {
                by_id
                    .entry(o.id.clone())
                    .or_insert_with(|| (o.ty.clone(), name.to_string()));
            }
        }
        Ok(Provided { by_id })
    }

    /// The blob type of `id` when a used bundle provides it.
    pub fn ty(&self, id: &str) -> Option<&str> {
        self.by_id
            .get(og_bundle::runtime::asset_id(id))
            .map(|(ty, _)| ty.as_str())
    }

    /// Why `id` cannot be named as a `want` from a used bundle: None when one
    /// provides it with that type, or when none provides it (the caller's
    /// own check reports a missing asset).
    pub fn wrong_type(&self, id: &str, want: &str) -> Option<String> {
        let (ty, from) = self.by_id.get(og_bundle::runtime::asset_id(id))?;
        (ty != want).then(|| format!("{id} in \"{from}\" is {ty}, not {want}"))
    }
}
