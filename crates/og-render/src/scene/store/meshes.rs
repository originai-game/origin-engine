use super::*;

impl RenderScene {
    /// Visual surfaces store world-space coarse points, unlike ordinary meshes.
    pub(crate) fn shift_visual_surfaces(&mut self, d: Vec3) {
        for (i, visual) in self.mesh_visual.iter_mut().enumerate() {
            let Some(body) = visual else {
                continue;
            };
            for vertex in &mut self.meshes[i].vertices {
                vertex.position = (Vec3::from(vertex.position) + d).to_array();
            }
            self.mesh_revisions[i] += 1;
            if let Some(z) = &mut std::sync::Arc::make_mut(body).plane {
                *z += d.z;
            }
        }
    }

    /// Adds a mesh with a per-vertex skin (four joints and weights each),
    /// drawn posed by [`RenderScene::skinned_instances`]. The skin must have
    /// one entry per vertex ([`crate::RenderError::InvalidData`] at upload).
    pub fn add_skinned_mesh(&mut self, mesh: MeshData, skin: SkinData) -> MeshHandle {
        let h = self.push_mesh(mesh);
        self.skins[h.index()] = Some(skin);
        h
    }

    /// Gives a mesh blendshape targets (one delta per vertex per target, at
    /// most [`crate::MAX_MORPH_TARGETS`]); draw it with
    /// [`RenderScene::skinned_instances`] (weights per instance; a mesh
    /// without a skin stays in its bind pose). Checked at upload; the
    /// renderer uploads them again before the next frame. `false` for a
    /// handle that is not live.
    pub fn set_morph_targets(&mut self, mesh: MeshHandle, targets: MorphTargets) -> bool {
        let i = mesh.index();
        if !self.mesh_slots.live(i, mesh.generation()) {
            return false;
        }
        self.morphs[i] = Some(targets);
        self.mesh_revisions[i] += 1;
        true
    }

    pub(crate) fn morphs(&self) -> &[Option<MorphTargets>] {
        &self.morphs
    }

    pub fn skin(&self, handle: MeshHandle) -> Option<&SkinData> {
        self.skins.get(handle.index())?.as_ref()
    }

    /// The sphere (centre, radius) that holds skinned `meshes` at every
    /// frame of baked clip `clip` ([`crate::BakedClip`]), in the model's
    /// space; `None` without a skinned mesh or a frame.
    pub fn clip_sphere(
        &self,
        meshes: impl IntoIterator<Item = MeshHandle>,
        clip: u32,
    ) -> Option<(Vec3, f32)> {
        let clip = self.objects.baked_clips.get(clip as usize)?;
        let mut held: Option<(Vec3, Vec3)> = None;
        for handle in meshes {
            let (Some(mesh), Some(skin)) = (self.mesh(handle), self.skin(handle)) else {
                continue;
            };
            let positions: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.position).collect();
            let boxes = crate::skin::joint_boxes(&positions, skin);
            if let Some((lo, hi)) = crate::skin::clip_box(&boxes, clip) {
                held = Some(held.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
            }
        }
        held.map(|(lo, hi)| ((lo + hi) * 0.5, (hi - lo).length() * 0.5))
    }

    pub(crate) fn skins(&self) -> &[Option<SkinData>] {
        &self.skins
    }

    pub fn add_mesh(&mut self, mesh: MeshData) -> MeshHandle {
        self.push_mesh(mesh)
    }

    fn push_mesh(&mut self, mesh: MeshData) -> MeshHandle {
        let (i, generation, reused) = self.mesh_slots.take(self.meshes.len());
        if reused {
            self.meshes[i] = mesh;
            self.mesh_revisions[i] += 1;
            self.mesh_added[i] = self.mesh_revisions[i];
            self.drawable_serial += 1;
            self.mesh_encodings[i] = VertexEncoding::Full;
            self.mesh_clusters[i] = None;
            if self.mesh_foliage[i].take().is_some() {
                self.foliage_serial = self.foliage_serial.wrapping_add(1);
            }
            self.mesh_surfaces[i] = None;
            self.mesh_visual[i] = None;
            self.mesh_strands[i] = None;
            self.mesh_traced[i] = None;
            self.mesh_joins[i] = false;
        } else {
            self.meshes.push(mesh);
            self.skins.push(None);
            self.morphs.push(None);
            self.mesh_revisions.push(0);
            self.mesh_added.push(0);
            self.mesh_encodings.push(VertexEncoding::Full);
            self.mesh_clusters.push(None);
            self.mesh_foliage.push(None);
            self.mesh_surfaces.push(None);
            self.mesh_visual.push(None);
            self.mesh_strands.push(None);
            self.mesh_traced.push(None);
            self.mesh_joins.push(false);
        }
        MeshHandle::from_parts(i, generation)
    }

    /// Removes a mesh: the renderer frees its buffers before the next frame
    /// and a later [`RenderScene::add_mesh`] reuses the slot under a new
    /// generation, so this handle (and every copy of it) is refused from
    /// now on: by `set_mesh` and the other setters, and as an instance's
    /// mesh ([`crate::RenderError::InvalidHandle`]). Its skin and
    /// blendshape targets go with it, and the renderer frees theirs too.
    /// False for a handle that is not live.
    pub fn remove_mesh(&mut self, handle: MeshHandle) -> bool {
        let i = handle.index();
        if !self.mesh_slots.live(i, handle.generation()) {
            return false;
        }
        self.meshes[i] = MeshData::default();
        self.skins[i] = None;
        self.morphs[i] = None;
        self.mesh_revisions[i] += 1;
        self.drawable_serial += 1;
        self.mesh_clusters[i] = None;
        if self.mesh_foliage[i].take().is_some() {
            self.foliage_serial = self.foliage_serial.wrapping_add(1);
        }
        self.mesh_surfaces[i] = None;
        self.mesh_visual[i] = None;
        self.mesh_strands[i] = None;
        self.mesh_traced[i] = None;
        self.mesh_joins[i] = false;
        self.mesh_slots.remove(i);
        true
    }

    /// Says that `levels` are one surface at its levels of detail, finest
    /// first, each with the material it draws with. The light that bounces
    /// round the scene then meets the finest whichever the camera draws
    /// (its tracer simplifies what is too dense for it). A mesh replaced or
    /// removed is a surface of its own again.
    pub fn set_mesh_levels(&mut self, levels: &[(MeshHandle, MaterialHandle)]) {
        let Some(&(mesh, material)) = levels.first() else {
            return;
        };
        for &(level, of) in levels {
            if self.contains_mesh(level) {
                self.mesh_traced[level.index()] = Some(TracedLevel { of, mesh, material });
            }
        }
    }

    /// The mesh and material light meets of `mesh` drawn in `material`
    /// ([`RenderScene::set_mesh_levels`]).
    pub(crate) fn traced(
        &self,
        mesh: MeshHandle,
        material: MaterialHandle,
    ) -> (MeshHandle, MaterialHandle) {
        let level = (self.contains_mesh(mesh))
            .then(|| self.mesh_traced[mesh.index()])
            .flatten()
            .filter(|t| self.contains_mesh(t.mesh));
        match level {
            Some(t) if t.of == material => (t.mesh, t.material),
            Some(t) => (t.mesh, material),
            None => (mesh, material),
        }
    }

    /// Says that copies of `handle` run into each other where they touch, as
    /// a rock's do ([`crate::InstanceFx::join`]): scattered ones that blend
    /// into the ground do so; an instance's producer asks
    /// [`RenderScene::mesh_joins`]. Holds however its vertices change.
    pub fn join_mesh(&mut self, handle: MeshHandle) {
        if self.contains_mesh(handle) {
            self.mesh_joins[handle.index()] = true;
        }
    }

    /// Whether [`RenderScene::join_mesh`] was said of `handle`.
    pub fn mesh_joins(&self, handle: MeshHandle) -> bool {
        self.contains_mesh(handle) && self.mesh_joins[handle.index()]
    }

    /// Whether `handle` names a mesh of this scene that was not removed.
    pub fn contains_mesh(&self, handle: MeshHandle) -> bool {
        self.mesh_slots.live(handle.index(), handle.generation())
    }

    /// Replaces a mesh's vertices and indices (cloth, generated geometry);
    /// the renderer uploads it again before the next frame, in place when
    /// the sizes match. False for a bad handle or a skinned or morphed mesh.
    pub fn set_mesh(&mut self, handle: MeshHandle, mesh: MeshData) -> bool {
        let i = handle.index();
        if !self.mesh_slots.live(i, handle.generation())
            || self.skins[i].is_some()
            || self.morphs[i].is_some()
        {
            return false;
        }
        self.meshes[i] = mesh;
        self.mesh_revisions[i] += 1;
        self.drawable_serial += 1;
        // Its clusters described the old indices, its foliage the old vertices.
        self.mesh_clusters[i] = None;
        if self.mesh_foliage[i].take().is_some() {
            self.foliage_serial = self.foliage_serial.wrapping_add(1);
        }
        self.mesh_surfaces[i] = None;
        self.mesh_visual[i] = None;
        self.mesh_strands[i] = None;
        self.mesh_traced[i] = None;
        true
    }

    /// Replaces a simulation's coarse draw mesh. The renderer computes its
    /// normals and finer surface without changing this geometry or the solve.
    /// Unsupported devices draw these coarse vertices with CPU normals.
    pub fn set_simulation_surface(
        &mut self,
        handle: MeshHandle,
        mesh: MeshData,
        kind: crate::SimulationSurface,
    ) -> bool {
        let i = handle.index();
        if !self.mesh_slots.live(i, handle.generation())
            || self.mesh_clusters[i].is_some()
            || self.mesh_foliage[i].is_some()
            || !mesh.indices.len().is_multiple_of(3)
            || mesh
                .indices
                .iter()
                .any(|&i| i as usize >= mesh.vertices.len())
        {
            return false;
        }
        if let crate::SimulationSurface::Cloth { columns, rows } = kind
            && (columns < 2
                || rows < 2
                || u64::from(columns) * u64::from(rows) != mesh.vertices.len() as u64)
        {
            return false;
        }
        if !self.set_mesh(handle, mesh) {
            return false;
        }
        self.mesh_encodings[handle.index()] = VertexEncoding::Full;
        self.mesh_surfaces[handle.index()] = Some(kind);
        true
    }

    /// Draws `groom`'s strands as this mesh: around its guides and scalp as
    /// they are now, turned towards the eye. The mesh holds those points and
    /// no triangles; [`RenderScene::set_mesh`] makes it an ordinary mesh
    /// again. False for a bad handle or a skinned or morphed mesh.
    pub fn set_strands(&mut self, handle: MeshHandle, groom: &crate::Groom) -> bool {
        self.set_strands_of(handle, groom, groom.coat().clone())
    }

    /// Draws `groom` as [`Self::set_strands`] does, for where `every` of its
    /// strands side by side show as one: one for so many, as wide as
    /// they are together. Gives that width (m).
    pub fn set_thinned_strands(
        &mut self,
        handle: MeshHandle,
        groom: &crate::Groom,
        every: u32,
    ) -> f32 {
        let coat = groom.coat().thinned(every);
        let width = coat.width;
        self.set_strands_of(handle, groom, coat.into());
        width
    }

    fn set_strands_of(
        &mut self,
        handle: MeshHandle,
        groom: &crate::Groom,
        coat: std::sync::Arc<crate::strands::StrandCoat>,
    ) -> bool {
        let points = crate::strands::points(groom);
        if !self.set_mesh(handle, points) {
            return false;
        }
        self.mesh_encodings[handle.index()] = VertexEncoding::Full;
        self.mesh_strands[handle.index()] = Some(crate::strands::StrandDraw {
            coat,
            capsules: groom.capsules().to_vec(),
            water: groom.water().to_vec(),
            rests: groom.rests(),
        });
        true
    }

    /// Whether an [`EffectMesh`](crate::EffectMesh) can lie on what is drawn
    /// with `mesh` and `material`: a coat's strands, and what a texture cuts
    /// out or lets show through (hair cards, leaves, glass), have no surface
    /// of the mesh's shape.
    pub fn dressable(&self, mesh: MeshHandle, material: crate::MaterialHandle) -> bool {
        let strands = self.mesh_strands.get(mesh.index());
        !strands.is_some_and(Option::is_some)
            && (self.standard_material(material))
                .is_none_or(|m| !m.is_transparent() && m.alphaTest <= 0.0)
    }

    /// Whether the renderer writes mesh `i`'s vertices in compute: a
    /// simulation surface or a coat's strands.
    pub(crate) fn mesh_simulated(&self, i: usize) -> bool {
        self.mesh_surfaces.get(i).is_some_and(Option::is_some)
            || self.mesh_strands.get(i).is_some_and(Option::is_some)
    }

    /// Makes a simulation surface a visual body: the renderer simulates it
    /// on the GPU from the coarse mesh last given to
    /// [`RenderScene::set_simulation_surface`], which is then its rest
    /// shape and its pinned points' targets this tick, and draws that
    /// simulation (never read back). `None` draws the mesh as given again.
    /// Cleared with the surface (give it after each
    /// `set_simulation_surface`). False unless `handle` is a live
    /// simulation surface.
    pub fn set_visual_body(
        &mut self,
        handle: MeshHandle,
        body: Option<std::sync::Arc<crate::VisualBody>>,
    ) -> bool {
        let i = handle.index();
        if !self.mesh_slots.live(i, handle.generation()) || self.mesh_surfaces[i].is_none() {
            return false;
        }
        self.mesh_visual[i] = body;
        true
    }

    /// Whether the frame has a visual body ([`RenderScene::set_visual_body`]
    /// or a garment's [`crate::GarmentDeformation::visual`]): the host then
    /// gives [`RenderScene::colliders`].
    pub fn has_visual_bodies(&self) -> bool {
        self.mesh_visual.iter().any(Option::is_some)
            || self
                .objects
                .deformed_vertices
                .iter()
                .any(|d| d.garment.as_ref().is_some_and(|g| g.visual.is_some()))
    }

    /// Gives a mesh its levels cut into clusters (the cook's: og-bundle's
    /// `CookedPrimitive::mesh_clusters`), or takes them away with `None`.
    /// Its instances then draw through the meshlet path (`meshlet.rs`)
    /// where their material allows ([`RenderScene::meshlet_drawable`]),
    /// which picks each instance's level and culls its clusters on the GPU;
    /// the mesh's own indices stay level 0 for every other pass. Refused
    /// (false) for a bad handle, a skinned or morphed mesh, clusters that
    /// do not describe their indices ([`crate::meshlet::MeshClusters::validate`])
    /// or indices past the mesh's vertices, or a mesh of more than
    /// [`crate::meshlet::CLUSTERED_VERTICES`]. [`RenderScene::set_mesh`]
    /// drops them.
    pub fn set_mesh_clusters(
        &mut self,
        handle: MeshHandle,
        clusters: Option<crate::meshlet::MeshClusters>,
    ) -> bool {
        let i = handle.index();
        if !self.mesh_slots.live(i, handle.generation())
            || self.skins[i].is_some()
            || self.morphs[i].is_some()
            || self.mesh_simulated(i)
        {
            return false;
        }
        if let Some(c) = &clusters {
            let vertices = self.meshes[i].vertices.len();
            if vertices > crate::meshlet::CLUSTERED_VERTICES
                || c.validate(c.indices.len() as u32).is_err()
                || (c.indices.iter()).any(|&v| (v & 0xff_ffff) as usize >= vertices)
            {
                return false;
            }
        }
        self.mesh_clusters[i] = clusters.map(std::sync::Arc::new);
        self.drawable_serial += 1;
        true
    }

    /// A mesh's clusters ([`RenderScene::set_mesh_clusters`]).
    pub fn mesh_clusters(&self, handle: MeshHandle) -> Option<&crate::meshlet::MeshClusters> {
        self.contains_mesh(handle)
            .then(|| self.mesh_clusters[handle.index()].as_deref())
            .flatten()
    }

    /// Gives a clustered mesh its foliage deformation
    /// ([`crate::meshlet::MeshFoliage`]: each vertex's branch pivot and leaf
    /// anchor), or takes it away with `None`: on the meshlet path its
    /// vertices then sway in [`RenderScene::wind`]. Refused (false) for a
    /// bad handle, a skinned or morphed mesh, or foliage that does not
    /// describe its vertices ([`crate::meshlet::MeshFoliage::validate`]).
    /// [`RenderScene::set_mesh`] drops it.
    pub fn set_mesh_foliage(
        &mut self,
        handle: MeshHandle,
        foliage: Option<crate::meshlet::MeshFoliage>,
    ) -> bool {
        let i = handle.index();
        if !self.mesh_slots.live(i, handle.generation())
            || self.skins[i].is_some()
            || self.morphs[i].is_some()
            || self.mesh_simulated(i)
        {
            return false;
        }
        if let Some(f) = &foliage
            && f.validate(self.meshes[i].vertices.len()).is_err()
        {
            return false;
        }
        self.mesh_foliage[i] = foliage.map(std::sync::Arc::new);
        self.foliage_serial = self.foliage_serial.wrapping_add(1);
        true
    }

    pub(crate) fn foliage_serial(&self) -> u64 {
        self.foliage_serial
    }

    /// A mesh's foliage ([`RenderScene::set_mesh_foliage`]).
    pub fn mesh_foliage(&self, handle: MeshHandle) -> Option<&crate::meshlet::MeshFoliage> {
        self.contains_mesh(handle)
            .then(|| self.mesh_foliage[handle.index()].as_deref())
            .flatten()
    }

    /// Whether `handle` is leaves or flowers that no tree has on this day.
    pub fn absent(&self, handle: MeshHandle) -> bool {
        let year = self.atmosphere.leaves;
        self.mesh_foliage(handle)
            .is_some_and(|f| f.leaves && f.season.absent(year))
    }

    pub(crate) fn mesh_foliage_all(
        &self,
    ) -> &[Option<std::sync::Arc<crate::meshlet::MeshFoliage>>] {
        &self.mesh_foliage
    }

    pub(crate) fn mesh_clusters_all(
        &self,
    ) -> &[Option<std::sync::Arc<crate::meshlet::MeshClusters>>] {
        &self.mesh_clusters
    }

    /// Whether instances of `mesh` with `material` draw through the meshlet
    /// path: the scene's [`RenderScene::meshlets`] on, the mesh clustered,
    /// and the material one the path draws (opaque, standard: no physical
    /// lobes, material shader, texture array or wireframe; a lightmapped
    /// mesh is decided by the renderer). Instances it refuses draw their
    /// mesh's level 0 as any mesh does, so a caller picking levels on the
    /// CPU (og-runtime's per-entity LOD) keeps doing so for them.
    pub fn meshlet_drawable(&self, mesh: MeshHandle, material: MaterialHandle) -> bool {
        self.objects.meshlets
            && self.mesh_clusters(mesh).is_some()
            && self.contains_material(material)
            && {
                let i = material.index();
                self.materials[i].draws_clusters()
                    && self.material_shaders.get(i).is_none_or(Option::is_none)
            }
    }

    /// Changes whenever an answer of [`RenderScene::meshlet_drawable`]
    /// can: a mesh's slot or clusters, or a material other than its
    /// shader's parameters.
    /// Extraction keeps what it built while this holds.
    pub fn meshlet_serial(&self) -> u64 {
        self.drawable_serial
    }

    pub(crate) fn mesh_revisions(&self) -> &[u64] {
        &self.mesh_revisions
    }

    /// Whether slot `i` held another mesh at `revision`, removed since, and
    /// not an older form of the one it holds.
    pub(crate) fn mesh_held_another(&self, i: usize, revision: u64) -> bool {
        revision < self.mesh_added[i]
    }

    /// Sets how a mesh's vertices are held on the GPU (default
    /// [`VertexEncoding::Full`]); the renderer uploads it again before the
    /// next frame when this changes it. False for a bad handle.
    pub fn set_vertex_encoding(&mut self, handle: MeshHandle, encoding: VertexEncoding) -> bool {
        let i = handle.index();
        if !self.mesh_slots.live(i, handle.generation()) || self.mesh_simulated(i) {
            return false;
        }
        if self.mesh_encodings[i] != encoding {
            self.mesh_encodings[i] = encoding;
            self.mesh_revisions[i] += 1;
        }
        true
    }

    /// A mesh's [`VertexEncoding`] (`None`: a bad handle).
    pub fn vertex_encoding(&self, handle: MeshHandle) -> Option<VertexEncoding> {
        self.contains_mesh(handle)
            .then(|| self.mesh_encodings[handle.index()])
    }

    pub(crate) fn mesh_encodings(&self) -> &[VertexEncoding] {
        &self.mesh_encodings
    }
}
