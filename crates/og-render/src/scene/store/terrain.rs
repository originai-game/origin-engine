use super::*;

/// The cover, in copies a square metre, whose reach the finest tiles keep
/// under an instance set's copies: 178 m on the high row.
const SET_GROUND_DENSITY: f32 = 2.0;

impl RenderScene {
    /// Whether something runs into another ([`crate::InstanceFx::join`]).
    pub(crate) fn has_joins(&self) -> bool {
        let scatters = &self.world.scatters;
        self.objects.instances.iter().any(|i| i.fx.join != 0)
            || scatters.iter().enumerate().any(|(i, d)| {
                self.mesh_joins(d.mesh)
                    && scatters[crate::ScatterDraw::placed_by(scatters, i)]
                        .scatter
                        .seam
            })
    }

    /// Whether something dissolves over its own surface
    /// ([`crate::InstanceFx::grain`]).
    pub(crate) fn has_dissolving(&self) -> bool {
        let o = &self.objects;
        o.instances.iter().any(|i| i.fx.dissolving())
            || o.skinned_instances.iter().any(|i| i.fx.dissolving())
            || (o.crowds.iter()).any(|c| c.members.iter().any(|m| m.fx.dissolving()))
    }

    /// Whether something blends into a terrain ([`crate::InstanceFx::seam`]).
    pub(crate) fn has_seams(&self) -> bool {
        let scatters = &self.world.scatters;
        // Cut-out leaves have no seam: a wood of them alone asks for no pass.
        let copies = |i| {
            scatters[crate::ScatterDraw::placed_by(scatters, i)]
                .scatter
                .seam
                && (self.standard_material(scatters[i].material))
                    .is_some_and(|m| m.seam_reach() > 0.0)
        };
        !self.world.terrains.is_empty()
            && (self.objects.instances.iter().any(|i| i.fx.seam != 0)
                || (0..scatters.len()).any(copies))
    }

    /// Adds terrain data (heights and a control map, an asset); draw it
    /// with a [`crate::Terrain`] in [`RenderScene::terrains`]. Checked at
    /// its first frame ([`crate::RenderError::InvalidData`]).
    pub fn add_terrain(&mut self, data: crate::TerrainData) -> TerrainHandle {
        self.terrain_data
            .push(crate::ground::TerrainSource::data(data));
        self.terrain_revisions.push(0);
        self.terrain_edits.push(Vec::new());
        self.terrain_traced.push(None);
        TerrainHandle(self.terrain_data.len() as u32 - 1)
    }

    /// Adds a streamed terrain: its tiles arrive one by one with
    /// [`RenderScene::set_terrain_tile`] (the top level's before it draws),
    /// `range` the lowest and highest height. A tile that has not arrived
    /// shows its parent's.
    pub fn add_terrain_stream(
        &mut self,
        layout: crate::TerrainLayout,
        range: (f32, f32),
    ) -> TerrainHandle {
        self.terrain_data
            .push(crate::ground::TerrainSource::Stream {
                layout,
                range,
                tiles: Default::default(),
            });
        self.terrain_revisions.push(0);
        self.terrain_edits.push(Vec::new());
        self.terrain_traced.push(None);
        TerrainHandle(self.terrain_data.len() as u32 - 1)
    }

    /// Makes a terrain streamed again from the start (no tile resident),
    /// as after [`RenderScene::add_terrain_stream`]. `false` for a handle
    /// of another scene.
    pub fn set_terrain_stream(
        &mut self,
        handle: TerrainHandle,
        layout: crate::TerrainLayout,
        range: (f32, f32),
    ) -> bool {
        match self.terrain_data.get_mut(handle.index()) {
            Some(d) => {
                *d = crate::ground::TerrainSource::Stream {
                    layout,
                    range,
                    tiles: Default::default(),
                };
                self.terrain_revisions[handle.index()] += 1;
                self.terrain_edits[handle.index()].clear();
                self.terrain_traced[handle.index()] = None;
                true
            }
            None => false,
        }
    }

    /// Removes a terrain: its tiles or field and its edits go, a frame
    /// draws nothing for it, and the renderer frees its GPU tiles once no
    /// frame draws it. Its handle is not reused. `false` for a handle of
    /// another scene or data that never was valid.
    pub fn remove_terrain(&mut self, handle: TerrainHandle) -> bool {
        let Some(d) = self.terrain_data.get_mut(handle.index()) else {
            return false;
        };
        let Ok(layout) = d.layout() else {
            return false;
        };
        // Only its layout stays: a few bytes, so a handle drawn by mistake
        // still lays out (and finds no tiles).
        *d = crate::ground::TerrainSource::Stream {
            layout,
            range: (0.0, 0.0),
            tiles: Default::default(),
        };
        self.terrain_revisions[handle.index()] += 1;
        self.terrain_edits[handle.index()] = Vec::new();
        self.terrain_traced[handle.index()] = None;
        true
    }

    /// Hands a terrain one of its tiles (`None`: drops it): a streamed one,
    /// or a field in memory's whose tiles are handed over
    /// ([`RenderScene::hand_terrain_tiles`]). The
    /// renderer draws what it holds of the tiles it wants. `false` for a
    /// handle of another scene, a field whose tiles the renderer makes, a
    /// tile index beyond its layout or a tile whose heights, normals or
    /// control texels are not the lengths its layout uploads (the tile is
    /// not taken).
    pub fn set_terrain_tile(
        &mut self,
        handle: TerrainHandle,
        index: u32,
        tile: Option<std::sync::Arc<crate::TerrainTile>>,
    ) -> bool {
        let (layout, tiles) = match self.terrain_data.get_mut(handle.index()) {
            Some(crate::ground::TerrainSource::Stream { layout, tiles, .. }) => (*layout, tiles),
            Some(crate::ground::TerrainSource::Data(_, _, Ok(field), Some(tiles))) => {
                (*field.layout(), tiles)
            }
            _ => return false,
        };
        if index >= layout.tile_count() || tile.as_ref().is_some_and(|t| !t.fits(&layout)) {
            return false;
        }
        match tile {
            Some(t) => tiles.insert(index, t),
            None => tiles.remove(&index),
        };
        true
    }

    /// From now on a field in memory draws the tiles it is handed, as a
    /// streamed terrain does, and the renderer makes none of them in the
    /// frame. A field set whole after it is drawn by the renderer's own
    /// again.
    pub fn hand_terrain_tiles(&mut self, handle: TerrainHandle) {
        if let Some(crate::ground::TerrainSource::Data(.., handed @ None)) =
            self.terrain_data.get_mut(handle.index())
        {
            *handed = Some(Default::default());
        }
    }

    /// What makes a field in memory's tiles, away from the frame too, and
    /// its height range (`None` for a streamed terrain or a field that
    /// cannot be drawn).
    pub fn terrain_field_tiles(
        &self,
        handle: TerrainHandle,
    ) -> Option<(crate::FieldTiles, (f32, f32))> {
        match self.terrain_data.get(handle.index())? {
            crate::ground::TerrainSource::Data(_, range, Ok(field), _) => {
                Some(((**field).clone(), *range))
            }
            _ => None,
        }
    }

    /// Hands a field in memory what og.GlobalIllumination traces it as, made
    /// from the data it has now ([`crate::TracedGroundBuild`]). It holds until
    /// the data changes: the renderer makes what it traces of a field that
    /// has none in the frame.
    pub fn trace_terrain(&mut self, handle: TerrainHandle, ground: crate::TracedGround) {
        let i = handle.index();
        if let Some(t) = self.terrain_traced.get_mut(i) {
            *t = Some((self.terrain_revisions[i], ground));
        }
    }

    /// Makes what a terrain was handed with [`RenderScene::trace_terrain`]
    /// follow the edits in place made since ([`RenderScene::edit_terrain`]),
    /// in much less time than making it anew.
    pub fn retrace_terrain(&mut self, handle: TerrainHandle) {
        let i = handle.index();
        if let Some(crate::ground::TerrainSource::Data(field, ..)) = self.terrain_data.get(i)
            && let Some((of, ground)) = &mut self.terrain_traced[i]
            && *of != self.terrain_revisions[i]
        {
            ground.follow(field);
            *of = self.terrain_revisions[i];
        }
    }

    /// What a terrain was handed with [`RenderScene::trace_terrain`], where
    /// it is of the data it has now.
    pub fn traced_terrain(&self, handle: TerrainHandle) -> Option<&crate::TracedGround> {
        let i = handle.index();
        let (of, ground) = self.terrain_traced.get(i)?.as_ref()?;
        (*of == self.terrain_revisions[i]).then_some(ground)
    }

    /// The tiles handed to a terrain that it holds now (`None`: the
    /// renderer makes them).
    pub fn terrain_tiles(
        &self,
        handle: TerrainHandle,
    ) -> Option<&og_core::IdMap<u32, std::sync::Arc<crate::TerrainTile>>> {
        self.terrain_data.get(handle.index())?.handed()
    }

    /// The layout a terrain is drawn with (a field in memory's is chosen
    /// by the renderer: tiles of [`crate::TERRAIN_TILE`] quads, or larger).
    pub fn terrain_layout(&self, handle: TerrainHandle) -> Option<crate::TerrainLayout> {
        self.terrain_data.get(handle.index())?.layout().ok()
    }

    /// The clipmap [`RenderScene::terrains`]`[index]` is drawn with from
    /// `view` (its levels' extents and morph bands, placed by its height
    /// errors as seen from there: [`crate::Terrain::clipmap`]). The
    /// renderer, the id pass and diagnostics all lay a terrain out with it.
    pub fn terrain_clipmap(
        &self,
        index: usize,
        view: &crate::TerrainView,
    ) -> Option<crate::TerrainClipmap> {
        let t = self.world.terrains.get(index)?;
        let source = self.terrain_data.get(t.terrain.index())?;
        let layout = source.layout().ok()?;
        let model = t.transform;
        let along = crate::ground::horizontal_scale(model);
        let up = model.transform_vector3(glam::Vec3::Y).length();
        let eye = model.inverse().transform_point3(view.camera);
        let reach = crate::terrain_error::error_reach(
            source.error_blocks(&layout).into_iter(),
            eye,
            source.range(),
            (along, up),
            view.pixel,
            t.lod.error_pixels(),
            view.far / along,
        );
        Some(t.clipmap(layout, view, &reach))
    }

    /// Replaces a terrain's data (a runtime edit of its heights or its
    /// control map); the renderer uploads it again before the next frame
    /// that draws it. `false` for a handle of another scene.
    pub fn set_terrain(&mut self, handle: TerrainHandle, data: crate::TerrainData) -> bool {
        match self.terrain_data.get_mut(handle.index()) {
            Some(d) => {
                *d = crate::ground::TerrainSource::data(data);
                self.terrain_revisions[handle.index()] += 1;
                self.terrain_edits[handle.index()].clear();
                self.terrain_traced[handle.index()] = None;
                true
            }
            None => false,
        }
    }

    /// A terrain's field in memory (`None` for a streamed one).
    pub fn terrain(&self, handle: TerrainHandle) -> Option<&crate::TerrainData> {
        match self.terrain_data.get(handle.index())? {
            crate::ground::TerrainSource::Data(d, ..) => Some(d),
            crate::ground::TerrainSource::Stream { .. } => None,
        }
    }

    /// Replaces a terrain's data after an edit that changed it only inside
    /// `lo`..`hi` (the terrain's space, metres from its centre): the
    /// renderer builds again only the tiles that reach into it, where
    /// [`RenderScene::set_terrain`] builds every one. Data of another
    /// shape (size, samples, holes or none, control map size or pages) is
    /// replaced whole. A decoded stream keeps its cooked tile grid when
    /// the field matches. `false` for a handle of another scene.
    pub fn edit_terrain(
        &mut self,
        handle: TerrainHandle,
        data: crate::TerrainData,
        lo: glam::Vec2,
        hi: glam::Vec2,
    ) -> bool {
        let i = handle.index();
        let shape = |d: &crate::TerrainData| {
            (
                d.size,
                d.columns,
                d.rows,
                d.holes.is_some(),
                (d.control.as_ref()).map(|c| (c.width, c.height, c.stored(), c.tracks)),
            )
        };
        let in_place = match self.terrain_data.get_mut(i) {
            Some(s) => {
                let same = match &*s {
                    crate::ground::TerrainSource::Data(d, ..) => shape(d) == shape(&data),
                    crate::ground::TerrainSource::Stream { layout, .. } => {
                        let (x, z) = layout.tiles(0);
                        data.layout(layout.tile).as_ref() == Ok(layout)
                            && data.control.as_ref().is_none_or(|c| {
                                (c.width, c.height) == (x * layout.control, z * layout.control)
                            })
                    }
                };
                if same {
                    s.edit(data, lo, hi);
                } else {
                    *s = crate::ground::TerrainSource::data(data);
                }
                same
            }
            None => return false,
        };
        self.terrain_revisions[i] += 1;
        let log = &mut self.terrain_edits[i];
        if in_place {
            log.push((self.terrain_revisions[i], lo, hi));
            if log.len() > TERRAIN_EDIT_LOG {
                log.remove(0);
            }
        } else {
            log.clear();
            self.terrain_traced[i] = None;
        }
        true
    }

    pub(crate) fn terrain_sources(&self) -> (&[crate::ground::TerrainSource], &[u64]) {
        (&self.terrain_data, &self.terrain_revisions)
    }

    /// The regions terrain `index` was edited in place
    /// ([`RenderScene::edit_terrain`]) after `revision`, oldest first;
    /// `None` when it was replaced whole since, or the log no longer
    /// reaches back that far.
    pub(crate) fn terrain_edits_since(
        &self,
        index: usize,
        revision: u64,
    ) -> Option<Vec<(glam::Vec2, glam::Vec2)>> {
        let now = *self.terrain_revisions.get(index)?;
        let log = self.terrain_edits.get(index)?;
        let after: Vec<_> = log.iter().filter(|e| e.0 > revision).collect();
        (after.len() as u64 == now.checked_sub(revision)?
            && after.first().is_none_or(|e| e.0 == revision + 1))
        .then(|| after.iter().map(|e| (e.1, e.2)).collect())
    }

    /// How far from the camera terrain `index` (of [`RenderScene::terrains`])
    /// needs its finest tiles for the copies scattered over it: those it
    /// places, and those of an instance set whose extent overlaps its own.
    pub fn scatter_detail(&self, index: usize) -> f32 {
        let Some(t) = self.world.terrains.get(index) else {
            return 0.0;
        };
        let size = self
            .terrain_data
            .get(t.terrain.index())
            .and_then(|s| s.layout().ok())
            .map(|l| l.size);
        let to_terrain = t.transform.inverse();
        let over = |inst: &crate::ScatterInstances| {
            let (Some(size), Some(set)) = (size, self.world.instance_sets.get(&inst.set)) else {
                return false;
            };
            let Some((lo, hi)) = set.extent() else {
                return false;
            };
            let origin = glam::Vec3::from_array(set.origin.map(|o| o as f32));
            let m = to_terrain * inst.transform * glam::Mat4::from_translation(origin);
            let (mut a, mut b) = (glam::Vec2::splat(f32::MAX), glam::Vec2::splat(f32::MIN));
            for k in 0..8 {
                let c = glam::Vec3::select(
                    glam::BVec3::new(k & 1 != 0, k & 2 != 0, k & 4 != 0),
                    hi,
                    lo,
                );
                let p = m.transform_point3(c);
                (a, b) = (
                    a.min(glam::Vec2::new(p.x, p.z)),
                    b.max(glam::Vec2::new(p.x, p.z)),
                );
            }
            let half = size * 0.5;
            a.cmple(half).all() && b.cmpge(-half).all()
        };
        self.world
            .scatters
            .iter()
            .filter(|s| s.terrain == index || s.instances.as_ref().is_some_and(over))
            .map(|s| {
                // The farthest its copies are placed: its reach under the
                // budget's most copies (a copy's size on screen only
                // shortens it, cover/budget.rs).
                // An instance set's are drawn as far as they can be seen;
                // past this its ground's own error on screen, which its tiles
                // are chosen by, is all a copy can stand off it by.
                let b = crate::VegetationBudget::of(self.frame.quality.vegetation);
                let density = match s.instances {
                    Some(_) => SET_GROUND_DENSITY,
                    None => s.scatter.density,
                };
                b.reach(f32::MAX, 1.0, density)
            })
            .fold(0.0, f32::max)
    }
}

/// An instance set's copies are drawn for kilometres; the ground under them
/// asks for its finest tiles near the camera alone.
#[test]
fn a_set_of_trees_does_not_ask_for_fine_ground_to_the_horizon() {
    let mut scene = RenderScene::new();
    let terrain = scene.add_terrain(crate::TerrainData::flat(glam::Vec2::splat(4096.0), 65, 65));
    scene.world.terrains.push(crate::Terrain::new(terrain));
    let tree = og_render_data::instances::Instance::new(
        glam::Vec3::ZERO,
        glam::Quat::IDENTITY,
        glam::Vec3::ONE,
        0,
        0,
    );
    scene.world.instance_sets.insert(
        0,
        std::sync::Arc::new(crate::InstanceSet {
            origin: [0.0; 3],
            instances: vec![tree],
        }),
    );
    let mesh = scene.add_mesh(crate::MeshData::default());
    let material = scene.add_standard_material(Default::default());
    for density in [0.0, 2.0] {
        scene.world.scatters = vec![crate::ScatterDraw {
            id: 1,
            terrain: usize::MAX,
            mesh,
            material,
            scatter: crate::TerrainScatter {
                density,
                ..Default::default()
            },
            impostor: None,
            with: None,
            lods: Default::default(),
            lod_materials: Default::default(),
            instances: Some(crate::ScatterInstances {
                set: 0,
                kind: 0,
                transform: glam::Mat4::IDENTITY,
            }),
        }];
        let detail = scene.scatter_detail(0);
        assert!((50.0..500.0).contains(&detail), "{detail}");
    }
}

#[test]
fn first_and_subsequent_edits_keep_the_stream_grid() {
    use glam::Vec2;
    let mut scene = RenderScene::new();
    let field = crate::TerrainData::flat(Vec2::new(80., 40.), 81, 41);
    let grid = field.layout(40).unwrap();
    let h = scene.add_terrain_stream(grid, (0., 0.));
    let rect = (Vec2::ZERO, Vec2::ONE);
    for _ in 0..2 {
        assert!(scene.edit_terrain(h, field.clone(), rect.0, rect.1));
        assert_eq!(scene.terrain_layout(h), Some(grid));
    }
    assert_eq!(scene.terrain_edits_since(h.index(), 0), Some(vec![rect; 2]));
    let other = scene.add_terrain_stream(grid, (0., 0.));
    let resized = crate::TerrainData::flat(field.size, 81, 42);
    assert!(scene.edit_terrain(other, resized, rect.0, rect.1));
    assert!(scene.terrain_edits_since(other.index(), 0).is_none());
}
