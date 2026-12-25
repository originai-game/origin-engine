//! Stage every change against the live rig before publishing the manifest.
//! A running player, transition or graph refers to a clip handle, never an
//! array index. Keep those handles and the simulation's playback clocks.
use super::*;
use og_anim::cooked::CookedAnimation;
use std::collections::BTreeSet;

pub(crate) struct Revision {
    id: String,
    owner: usize,
    // The old order and handles also keep code that stored a clip index safe.
    edits: Vec<(u64, ClipAsset)>,
    deformation: Option<Deformation>,
}

fn restart(id: &str, why: &str) -> String {
    format!(
        "{id}: {why}; the running animation was kept. Restart to use an incompatible rig or clip set"
    )
}

fn replacements(
    id: &str,
    old: &[ClipInfo],
    clips: Vec<ClipAsset>,
) -> Result<Vec<(u64, ClipAsset)>, String> {
    if old.len() != clips.len() {
        return Err(restart(id, "the clip count changed"));
    }
    // Some tools export more than one unnamed take. Identical order is
    // unambiguous by slot. Reordering needs a unique name for every take.
    if old.iter().zip(&clips).all(|(a, b)| a.name == b.name) {
        return Ok(old.iter().zip(clips).map(|(o, c)| (o.clip, c)).collect());
    }
    let mut by_name = BTreeMap::new();
    for clip in clips {
        if by_name.insert(clip.name.clone(), clip).is_some() {
            return Err(restart(id, "duplicate clip names in a reordered clip set"));
        }
    }
    old.iter()
        .map(|o| {
            by_name
                .remove(&o.name)
                .map(|c| (o.clip, c))
                .ok_or_else(|| restart(id, &format!("missing clip '{}'", o.name)))
        })
        .collect()
}

impl AnimAssets {
    pub(crate) fn live(&self, id: &str) -> bool {
        self.loaded.contains_key(id)
    }

    pub(crate) fn prepare_revision(
        &self,
        id: &str,
        owner: usize,
        data: CookedAnimation,
    ) -> Result<Revision, String> {
        let loaded = &self.loaded[id];
        let model = id.trim_end_matches("#anim");
        let saved = &self.deformation[model];
        if self.skeletons.get(&loaded.skeleton) != Some(&data.skeleton)
            || self
                .skeleton_rigs
                .get(&loaded.skeleton)
                .map_or("", String::as_str)
                != data.rig
            || *saved.node_skins != data.node_skins[..]
        {
            return Err(restart(
                id,
                "changed skeleton, bind pose or skin assignment",
            ));
        }
        let deformation = if *saved.streams == data.skin_streams[..]
            && *saved.morphs == data.morphs[..]
        {
            None
        } else {
            if saved.streams.len() != data.skin_streams.len()
                || saved.morphs.len() != data.morphs.len()
                || saved.streams.iter().zip(&data.skin_streams).any(|(a, b)| {
                    (a.mesh, a.primitive, a.joints.len()) != (b.mesh, b.primitive, b.joints.len())
                })
                || saved.morphs.iter().zip(&data.morphs).any(|(a, b)| {
                    a.mesh != b.mesh
                        || a.primitive != b.primitive
                        || a.names != b.names
                        || a.positions
                            .iter()
                            .map(Vec::len)
                            .ne(b.positions.iter().map(Vec::len))
                })
            {
                return Err(restart(id, "changed skin or morph topology"));
            }
            Some(Deformation {
                node_skins: data.node_skins.into(),
                streams: data.skin_streams.into(),
                morphs: data.morphs.into(),
            })
        };
        let mut edits = replacements(id, &loaded.clips, data.clips)?;
        edits.retain(|(h, c)| self.clips.get(h) != Some(c));
        let changed: BTreeSet<_> = edits.iter().map(|x| x.0).collect();
        // A derived clip may itself feed a mirror or a retarget. Don't
        // silently let an old derivative play alongside new source data.
        if self.mirrored.keys().any(|(c, _)| changed.contains(c))
            || self.retargeted.keys().any(|(c, ..)| changed.contains(c))
        {
            return Err(restart(
                id,
                "an edited clip has live retargeted or mirrored derivatives",
            ));
        }
        for (h, c) in &edits {
            if *h == 0 {
                return Err(restart(id, "invalid clip handle"));
            }
            c.validate().map_err(|e| format!("{id}: {}", e.reason()))?;
        }
        Ok(Revision {
            id: id.to_owned(),
            owner,
            edits,
            deformation,
        })
    }
}

impl Revision {
    pub(crate) fn apply(self, eng: &Engine) -> Result<String, String> {
        let Self {
            id,
            owner,
            edits,
            deformation,
        } = self;
        let sys = system(eng)?;
        let mut state = eng.state.borrow_mut();
        let assets = &mut state.anim_assets;
        if !edits.is_empty() {
            let mut updated = (*assets.loaded[&id]).clone();
            for (h, c) in edits {
                // add_clip also invalidates bindings and graphs. Its two
                // fallible checks were completed during staging.
                sys.add_clip(h, c.clone())
                    .map_err(|e| format!("{id}: {}", e.reason()))?;
                let info = updated
                    .clips
                    .iter_mut()
                    .find(|x| x.clip == h)
                    .expect("staged clip");
                *info = clip_info(h, &c);
                assets.clips.insert(h, c);
            }
            assets.loaded.insert(id.clone(), Arc::new(updated));
        }
        let model = id.trim_end_matches("#anim");
        let mut rs = eng.render.borrow_mut();
        if let Some(d) = deformation {
            let rs = &mut *rs;
            crate::present::fx::forget_skinned(&mut rs.scene, &mut rs.fx, model);
            if let Some(skin) = rs.fx.skins.get_mut(model) {
                skin.deformation = d.clone();
            }
            assets.deformation.insert(model.to_owned(), d);
        }
        rs.fx.skin_bundles.insert(model.to_owned(), owner);
        assets.anim_bundles.insert(id.clone(), owner);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(name: &str) -> ClipAsset {
        ClipAsset {
            name: name.into(),
            duration: 1.,
            rate: 30.,
            source_rate: 30.,
            frames: 31,
            channels: Vec::new(),
            events: Vec::new(),
        }
    }

    #[test]
    fn re_export_preserves_handles_and_declaration_order() {
        let old = [clip_info(91, &clip("start")), clip_info(47, &clip("stop"))];
        let mut start = clip("start");
        start.duration = 2.;
        start.frames = 61;
        let edits = replacements("actor", &old, vec![clip("stop"), start.clone()]).unwrap();
        assert_eq!(edits, vec![(91, start), (47, clip("stop"))]);
    }

    #[test]
    fn dropping_or_renaming_a_live_take_requires_a_restart() {
        let old = [clip_info(91, &clip("start")), clip_info(47, &clip("stop"))];
        for incoming in [
            vec![clip("start")],
            vec![clip("start"), clip("halt")],
            vec![clip("stop"), clip("stop")],
        ] {
            assert!(replacements("actor", &old, incoming).is_err());
        }
    }
}
