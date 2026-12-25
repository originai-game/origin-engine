//! Index changed outputs once per incoming manifest set. A model, terrain
//! or scene owns its auxiliary '#...' files. A clip-only edit does not
//! rebuild the model's geometry or upload its textures again.
use super::*;
use crate::bind::anim::{AnimAssets, Revision};
use og_anim::cooked::BundleAnim;

#[derive(Default)]
pub(super) struct Changes {
    pub ids: BTreeSet<String>,
    pub animations: BTreeMap<String, Revision>,
    // A verified model is consumed directly when reloading, never read
    // again from a path the author may already be editing.
    pub verified: BTreeMap<String, og_bundle::runtime::CookedModel>,
}

impl Changes {
    fn mark(&mut self, id: &str) {
        self.ids.insert(id.to_owned());
        if !id.ends_with("#anim") {
            for (i, _) in id.match_indices('#') {
                self.ids.insert(id[..i].to_owned());
            }
        }
    }

    pub fn between(
        assets: &Assets,
        fresh: &[(usize, Bundle, String)],
        live: &AnimAssets,
    ) -> Result<Option<Self>, String> {
        let mut change = Self::default();
        // Identities are global across open packs. Include the owner so
        // moving outputs between packs updates ownership, too.
        let mut previous = BTreeMap::new();
        for (i, entry) in assets.entries.iter().enumerate() {
            if let Payload::Bundle { bundle, .. } = &entry.payload {
                for output in bundle.manifest().outputs() {
                    previous.insert(output.id.as_str(), (i, output.hash));
                }
            }
        }
        let mut models = Vec::new();
        for (owner, bundle, dir) in fresh {
            for output in bundle.manifest().outputs() {
                let id = output.id.as_str();
                let old = previous.remove(id);
                if old == Some((*owner, output.hash)) {
                    continue;
                }
                change.mark(id);
                if let Some(d) = live.deformation.get(id)
                    && (!d.streams.is_empty() || !d.morphs.is_empty())
                {
                    if old.is_none_or(|(i, _)| i != *owner) || output.group.is_some() {
                        return Err(format!(
                            "{id}: reopen the pack before moving or streaming a live skinned model"
                        ));
                    }
                    models.push((id, d, bundle, dir, &output.file));
                }
                let Some(model) = id.strip_suffix("#anim").filter(|_| live.live(id)) else {
                    continue;
                };
                if live.anim_bundles.get(id) != Some(owner) {
                    return Err(format!(
                        "{id}: reopen the pack before moving a live animation"
                    ));
                }
                if output.group.is_some() {
                    return Err(format!(
                        "{id}: animation in a resident streaming pack changed; reload the pack before replacing it"
                    ));
                }
                let path = format!("{dir}/{}", output.file);
                let bytes = match read(&path) {
                    Fetch::Ready(bytes) => og_blob_bytes::Aligned::new(&bytes),
                    Fetch::Pending => return Ok(None),
                    Fetch::Failed(e) => return Err(format!("{path}: {e}")),
                };
                let animation = bundle
                    .animation(id, bytes.bytes())
                    .map_err(|e| e.to_string())?;
                change.animations.insert(
                    model.to_owned(),
                    live.prepare_revision(id, *owner, animation)?,
                );
            }
        }
        // Manifest order is arbitrary. Check both halves together, before
        // publishing any manifest, including geometry-only edits to a rig.
        for (id, saved, bundle, dir, file) in models {
            let path = format!("{dir}/{file}");
            let bytes = match read(&path) {
                Fetch::Ready(bytes) => og_blob_bytes::Aligned::new(&bytes),
                Fetch::Pending => return Ok(None),
                Fetch::Failed(e) => return Err(format!("{path}: {e}")),
            };
            let model = bundle.model(id, bytes.bytes()).map_err(|e| e.to_string())?;
            let deformation = change
                .animations
                .get(id)
                .and_then(|a| a.deformation.as_ref())
                .unwrap_or(saved);
            deformation.check_model(&model)?;
            change.verified.insert(id.to_owned(), model);
        }
        for (id, revision) in &change.animations {
            if revision.needs_mesh && !change.verified.contains_key(id) {
                return Err(format!(
                    "{id}: changed vertex count without a matching model; publish both files together"
                ));
            }
        }
        for id in previous.into_keys() {
            if live.live(id) || live.deformation.contains_key(id) {
                return Err(format!(
                    "{id}: removing an animated model or its running animation requires a restart"
                ));
            }
            change.mark(id);
        }
        Ok(Some(change))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_owner_of_an_auxiliary_output_is_dirty() {
        let mut changes = Changes::default();
        changes.mark("world/tree#mesh#lod1");
        assert!(changes.ids.contains("world/tree#mesh#lod1"));
        assert!(changes.ids.contains("world/tree#mesh"));
        assert!(changes.ids.contains("world/tree"));
        assert!(!changes.ids.contains("world/trees"));
        assert!(!changes.ids.contains("world"));
    }

    #[test]
    fn changing_only_a_clip_does_not_reupload_the_model() {
        let mut changes = Changes::default();
        changes.mark("actor#anim");
        assert!(changes.ids.contains("actor#anim"));
        assert!(!changes.ids.contains("actor"));
        changes.mark("actor");
        assert!(changes.ids.contains("actor"));
    }
}
