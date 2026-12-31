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
    pub(crate) deformation: Option<Deformation>,
    pub(crate) needs_mesh: bool,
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

impl Deformation {
    // Compare primitive indices in the cooked model's global order. A
    // per-mesh primitive index can accidentally validate a different mesh.
    pub(crate) fn check_model(
        &self,
        model: &og_bundle::runtime::CookedModel,
    ) -> Result<(), String> {
        self.check_streams(&model.id, |mesh, primitive| {
            if !model.meshes.get(mesh)?.primitives.contains(&primitive) {
                return None;
            }
            Some(model.primitives.get(primitive)?.vertices.len())
        })
    }

    fn check_streams(
        &self,
        id: &str,
        count: impl Fn(usize, usize) -> Option<usize>,
    ) -> Result<(), String> {
        let mismatch = |mesh, p| {
            format!(
                "{id}: deformation does not fit mesh {mesh}, primitive {p}; publish the model and its animation together"
            )
        };
        for s in &*self.streams {
            if count(s.mesh, s.primitive) != Some(s.joints.len())
                || s.joints.len() != s.weights.len()
            {
                return Err(mismatch(s.mesh, s.primitive));
            }
        }
        for m in &*self.morphs {
            let n = count(m.mesh, m.primitive).ok_or_else(|| mismatch(m.mesh, m.primitive))?;
            if m.positions.len() != m.names.len()
                || m.positions.iter().any(|v| v.len() != n)
                || m.normals
                    .as_ref()
                    .is_some_and(|a| a.len() != m.names.len() || a.iter().any(|v| v.len() != n))
            {
                return Err(mismatch(m.mesh, m.primitive));
            }
        }
        Ok(())
    }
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
        let deformation =
            if *saved.streams == data.skin_streams[..] && *saved.morphs == data.morphs[..] {
                None
            } else {
                if saved.streams.len() != data.skin_streams.len()
                    || saved.morphs.len() != data.morphs.len()
                    || saved
                        .streams
                        .iter()
                        .zip(&data.skin_streams)
                        .any(|(a, b)| (a.mesh, a.primitive) != (b.mesh, b.primitive))
                    || saved.morphs.iter().zip(&data.morphs).any(|(a, b)| {
                        a.mesh != b.mesh
                            || a.primitive != b.primitive
                            || a.names != b.names
                            || a.positions.len() != b.positions.len()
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
        // A new vertex count is safe when the matching geometry is staged.
        // Renaming a take or changing the joint/primitive layout is not.
        let needs_mesh =
            deformation.as_ref().is_some_and(|d| {
                saved.streams.iter().zip(d.streams.iter()).any(|(a, b)| {
                    a.joints.len() != b.joints.len() || b.joints.len() != b.weights.len()
                }) || saved.morphs.iter().zip(d.morphs.iter()).any(|(a, b)| {
                    a.positions
                        .iter()
                        .map(Vec::len)
                        .ne(b.positions.iter().map(Vec::len))
                        || b.normals.as_ref().is_some_and(|n| {
                            n.iter().map(Vec::len).ne(b.positions.iter().map(Vec::len))
                        })
                })
            });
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
            needs_mesh,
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
            ..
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

    #[test]
    fn skin_replacement_checks_mesh_primitive_and_both_streams() {
        let mut stream = og_anim::cooked::SkinStream {
            mesh: 1,
            primitive: 3,
            wear: og_anim::cooked::Wear::Painted,
            joints: vec![[0; 4]; 5],
            weights: vec![[1., 0., 0., 0.]; 5],
        };
        let mut d = Deformation {
            streams: vec![stream.clone()].into(),
            ..Default::default()
        };
        let matching = |mesh, primitive| ((mesh, primitive) == (1, 3)).then_some(5);
        assert!(d.check_streams("pilot", matching).is_ok());
        assert!(d.check_streams("pilot", |_, _| Some(4)).is_err());
        assert!(d.check_streams("pilot", |_, _| None).is_err());
        stream.weights.pop();
        d.streams = vec![stream].into();
        assert!(d.check_streams("pilot", matching).is_err());
    }

    #[test]
    fn check_every_morph_position_and_normal_before_swapping_the_mesh() {
        let mut morph = og_anim::cooked::MorphTargets {
            mesh: 0,
            primitive: 1,
            names: vec!["open".into()],
            default_weights: vec![0.],
            positions: vec![vec![glam::Vec3::ZERO; 5]],
            normals: Some(vec![vec![glam::Vec3::ZERO; 4]]),
        };
        let mut d = Deformation {
            morphs: vec![morph.clone()].into(),
            ..Default::default()
        };
        assert!(d.check_streams("gate", |_, _| Some(5)).is_err());
        morph.normals = None;
        d.morphs = vec![morph].into();
        assert!(d.check_streams("gate", |_, _| Some(5)).is_ok());
        assert!(d.check_streams("gate", |_, _| Some(6)).is_err());
    }

    fn clip(name: &str) -> ClipAsset {
        ClipAsset {
            name: name.into(),
            duration: 1.,
            rate: 30.,
            source_rate: 30.,
            placement: Default::default(),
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
