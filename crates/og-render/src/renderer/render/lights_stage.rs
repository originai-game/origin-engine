//! The local lights' stage: the clusters they reach, their records and
//! shadow views, the contact lights, the cookies, the records' and the
//! views' upload and the planar reflections' clusters, in that order.

use super::*;

pub(super) struct PrepareLightsInputs<'a> {
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub cam: &'a frame::CameraFrame,
    pub view_frustum: &'a Frustum,
    pub contact: bool,
    /// The sun takes the contact pass's sun row (its cascades are drawn).
    pub sun_contact: bool,
    pub reflections: &'a [camera::PlanarReflection],
}

pub(super) struct PrepareLightsOutputs {
    pub lights_gpu: Vec<frame::LightGpu>,
    pub local_shadows: Vec<frame::LocalShadow>,
    pub shadowed_dropped: u32,
    pub contact_rows: [[f32; 4]; 5],
}

impl Renderer {
    /// Prepares and uploads the frame's local lights.
    #[allow(clippy::too_many_lines)]
    pub(super) fn prepare_lights(
        &mut self,
        PrepareLightsInputs {
            scene,
            camera,
            cam,
            view_frustum,
            contact,
            sun_contact,
            reflections,
        }: PrepareLightsInputs<'_>,
    ) -> PrepareLightsOutputs {
        // Local lights: the clusters they reach, their records, their shadow faces.
        let (mut lights_gpu, local_shadows, shadowed_dropped) = self.lights.prepare(
            scene,
            &clusters::ClusterView {
                camera: cam,
                frustum: view_frustum,
                position: camera.position,
                near: camera.near,
                far: camera.far,
                width: self.width,
                height: self.height,
            },
            camera.position,
            frame::LocalShadowBudget {
                max_shadowed: self
                    .info
                    .shadowed_lights
                    .min(scene.frame.quality.shadowed_lights)
                    as usize,
                tile_side: self.shadows.atlas.tile_side(),
                seen: Some(view_frustum),
            },
        );
        // The views' records (clusters.rs `shadow_tile`), each with its
        // tile's square in the atlas (fit_shadow_atlas made room for them).
        let atlas = &self.shadows.atlas;
        self.shadows.tiles.clear();
        for ls in &local_shadows {
            for face in &ls.faces {
                debug_assert!(face.slot.is_none_or(|s| s < atlas.tiles()));
                self.shadows.tiles.push(crate::TileGpu {
                    view_proj: face.view_proj.to_cols_array_2d(),
                    rect: face
                        .slot
                        .filter(|&s| s < atlas.tiles())
                        .map_or([0.0; 4], |s| atlas.tile_rect(s)),
                    lens: [face.lens, face.near, face.far, 0.0],
                });
            }
        }
        // The contact lights (frame.rs `contact_lights`): their view-space
        // positions for the contact pass, and in their records' shadow
        // slots a quarter per mask channel past the layer, which the lit
        // shaders' `contact_shadow` reads.
        let mut contact_rows = [[0.0f32; 4]; 5];
        if contact {
            let mut ranges = [0.0f32; frame::CONTACT_ROWS];
            for (c, ls) in
                frame::contact_lights(&local_shadows, &scene.lighting.lights, camera.position)
                    .into_iter()
                    .enumerate()
            {
                let light = &scene.lighting.lights[ls.light];
                let p = cam.view.transform_point3(light.position);
                contact_rows[c] = p.extend(1.0).to_array();
                ranges[c] = light.range;
                lights_gpu[ls.record].direction_slot[3] += 0.25 * (c + 1) as f32;
            }
            // The sun: a point on the far plane along its direction, the
            // whole screen in its reach (Bend's directional light is the
            // limit of one; over the 60 pixels a pixel walks the lines from
            // a point this far are parallel). Its cascades cannot resolve
            // a caster within their bias of its receiver (a texel, some
            // centimetres to decimetres), so where a ceiling meets a wall
            // or a box sits on a floor the sun leaked through as a lit
            // line; the screen's depths resolve that contact.
            if sun_contact {
                let to_light = scene
                    .lighting
                    .light
                    .direction_to_light
                    .normalize_or(Vec3::Y);
                let dir = cam.view.transform_vector3(to_light).normalize_or(Vec3::Z);
                contact_rows[frame::SUN_CONTACT] = (dir * 0.99 * camera.far).extend(1.0).to_array();
                ranges[frame::SUN_CONTACT] = f32::INFINITY;
            }
            contact_rows[frame::CONTACT_ROWS] = CONTACT_PARAMS;
            self.post.contact.prepare(
                &self.queue,
                cam,
                camera.far,
                &mut contact_rows,
                ranges,
                (self.width, self.height),
            );
        }
        // Cookies in their array (area.rs; fit_shadow_atlas made it).
        let cache = &self.rw.cache;
        self.shadows
            .cookies
            .prepare(&self.device, &self.queue, scene, |h| {
                let revision = *cache.texture_revisions.get(h.index())?;
                Some((&cache.textures.get(h.index())?.view, revision))
            });
        self.shadows
            .cookies
            .patch(scene, &self.lights.clusters.kept, &mut lights_gpu);
        self.lights
            .write(&self.queue, &lights_gpu, &self.shadows.tiles);
        // The planar reflection's clusters: the same light records seen by
        // the mirrored camera (its oblique projection moves only depth).
        for (k, (_, mirrored, f, _, (rw, rh))) in reflections.iter().enumerate() {
            self.reflections.reflection_clusters[k].build_kept(
                &scene.lighting.lights,
                &self.lights.clusters.kept,
                &clusters::ClusterView {
                    camera: f,
                    frustum: &Frustum::from_view_proj(f.view_proj),
                    position: mirrored.position,
                    near: mirrored.near,
                    far: mirrored.far,
                    width: *rw,
                    height: *rh,
                },
            );
            clusters::write_tables(
                &self.queue,
                &self.reflections.reflection_light_tables[k],
                &lights_gpu,
                &self.shadows.tiles,
                &self.reflections.reflection_clusters[k],
            );
        }
        PrepareLightsOutputs {
            lights_gpu,
            local_shadows,
            shadowed_dropped,
            contact_rows,
        }
    }
}
