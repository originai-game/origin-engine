//! Camera stage.

use super::*;

/// A planar reflection: its water's index, the mirrored camera and its
/// frame, its view-projection and its target size.
pub(super) type PlanarReflection = (usize, Camera, frame::CameraFrame, Mat4, (u32, u32));

impl Renderer {
    /// This frame's TAA jitter in scene pixels (x right, y down: the
    /// image moves by it), over more phases under TAAU
    /// ([`frame::jitter_phases`]).
    pub(super) fn taa_jitter(&self) -> Vec2 {
        if self.temporal() == TemporalResolve::SmaaT2x {
            return frame::smaa_sample(self.phase()).0;
        }
        let phases = frame::jitter_phases((self.width, self.height), self.history_size());
        frame::halton_jitter(self.phase(), phases)
    }

    pub(super) fn prepare_frame_camera(
        &self,
        scene: &RenderScene,
    ) -> (f32, bool, Camera, frame::CameraFrame, Frustum) {
        // Camera (with the shake), jitter, culling.
        let aspect = self.width as f32 / self.height as f32;
        let opaque_over = self.has_opaque_plate_over(scene);
        let taa = self.info.antialias.temporal() && !opaque_over;
        let jitter = if taa {
            let px = self.taa_jitter();
            Vec2::new(
                px.x * 2.0 / self.width as f32,
                -px.y * 2.0 / self.height as f32,
            )
        } else {
            Vec2::ZERO
        };
        let camera = shaken_camera(&scene.frame.camera, scene.frame.shake);
        let cam = frame::camera_frame(&camera, aspect, jitter);
        let view_frustum = Frustum::from_view_proj(cam.view_proj);
        (aspect, taa, camera, cam, view_frustum)
    }

    #[allow(clippy::type_complexity)]
    pub(super) fn prepare_frame_reflections(
        &mut self,
        scene: &RenderScene,
        scene_water: &[crate::WaterBody],
        &camera: &Camera,
        cam: &frame::CameraFrame,
        view_frustum: &Frustum,
        &aspect: &f32,
    ) -> (
        Option<crate::volumetric::Medium>,
        Option<water::Underwater>,
        Vec<PlanarReflection>,
    ) {
        // Water: the surface the camera is under (its fog replaces the
        // frame's), and the one drawn with a planar reflection (the camera
        // mirrored in it, clipped at the surface by an oblique near plane).
        // W6: where the near plane crosses a surface the frame is the air's,
        // the waterline pass fogging what lies under it (water.rs).
        // A scene without water asks nothing of the 3D world's engine
        // module.
        let line = (!scene_water.is_empty())
            .then(|| {
                water::waterline(
                    scene_water,
                    &camera,
                    water::seconds(scene),
                    scene.frame.origin,
                )
            })
            .flatten();
        let under = (!scene_water.is_empty())
            .then(|| {
                water::underwater(
                    scene_water,
                    camera.position,
                    water::seconds(scene),
                    scene.frame.origin,
                )
            })
            .flatten()
            .filter(|_| line.is_none());
        // The volume (volumetric.rs), for a perspective camera, where the
        // quality lets it. Above water it draws the scene's fog, in place
        // of its closed form. Under water it is the water's own,
        // over the water's fog: the sun's share of the water's light
        // (water::Underwater), which is the caustics' light, so none in a
        // renderer made without them (RenderDesc::without) or under a
        // surface without them.
        let volume = scene.frame.quality.volumetric_fog && !cam.orthographic;
        let mut underwater = under.map(|i| {
            let (seconds, origin) = (water::seconds(scene), scene.frame.origin);
            water::Underwater::of(&scene_water[i], camera.position, seconds, origin)
        });
        let volumetric_fog = match &mut underwater {
            Some(water) => {
                let shafts = volume
                    && water.shafts > 0.0
                    && !self.info.without.contains(LitFeatures::CAUSTICS);
                // Without the volume the water's fog keeps the sun's share.
                if !shafts {
                    water.shafts = 0.0;
                }
                // The local lights' glow in it is the volume's too, at every
                // quality: the surface and the waterline draw it at each,
                // and it must not go out as the eye sinks past them.
                let lamps = !cam.orthographic
                    && scene
                        .lighting
                        .lights
                        .iter()
                        .any(|l| l.position.y - l.range < water.surface);
                (shafts || lamps).then(|| crate::volumetric::Medium::Water {
                    clearest: water.taken().min_element(),
                })
            }
            // The scene's fog, or with none the medium its fog volumes are
            // drawn in (no density of its own), out to the farthest of them.
            _ => {
                let local = &scene.atmosphere.fog_volumes;
                let volumes = crate::volumetric::volumes_distance(local, camera.position);
                let lit = crate::volumetric::fog_reach(&scene.lighting.light, camera.far);
                let reach = match (&scene.atmosphere.fog, local.is_empty()) {
                    (_, true) => lit,
                    (Some(_), false) => volumes.max(lit),
                    (None, false) => volumes,
                };
                (volume && (scene.atmosphere.fog.is_some() || !local.is_empty()))
                    .then_some(crate::volumetric::Medium::Fog { reach })
            }
        };
        // Up to `planar_reflections` bodies mirror the scene, each in its own pass: those that ask
        // (`WaterReflection::Planar`) and, where the water's quality picks by itself, the largest calm body in view
        // (reflection.rs). Slot 0 a level body first, such as a lake, else the first that asks (with two, the one
        // material shaders read: `planar_reflection`), slot 1 a second body, only while it is in view (only it reads
        // its mirror). With one, a second body that asks reflects as without it (RenderDesc::planar_reflections),
        // never in the first's mirror. With one, only the body reads slot 0 (material shaders read the stub), so it
        // too mirrors only while in view: a lake behind the camera costs no pass, and leaves the slot to a body in
        // view.
        let planar: Vec<usize> = match (under, cam.orthographic) {
            (None, false) => {
                let looks: Vec<(bool, bool)> = scene_water
                    .iter()
                    .map(|w| {
                        let (n, at, _, _) = water::surface(w);
                        let (lo, hi) = water::bounds(w);
                        let seen = view_frustum.intersects_box(lo, hi);
                        (seen, (camera.position - at).dot(n) > 0.0)
                    })
                    .collect();
                let seen: Vec<bool> = looks.iter().map(|l| l.0 && l.1).collect();
                let cap = self.info.planar_reflections as usize;
                let shaders_read_first = cap >= 2;
                let explicit: Vec<(usize, bool, bool)> = scene_water
                    .iter()
                    .enumerate()
                    .filter(|(i, w)| looks[*i].1 && water::asks_planar(w))
                    .map(|(i, w)| (i, !matches!(w.form, crate::WaterForm::River(_)), looks[i].0))
                    .collect();
                let explicit_candidates = explicit
                    .iter()
                    .filter(|a| a.2 || shaders_read_first)
                    .count();
                let picked = (self.info.tier == Tier::Full
                    && water::WaterQuality::preset(scene.frame.quality.water).planar_auto
                    && explicit_candidates < cap)
                    .then(|| water::planar_auto(scene_water, &seen))
                    .flatten();
                let explicit_eligible: Vec<_> = explicit
                    .iter()
                    .filter(|a| a.2 || shaders_read_first)
                    .collect();
                let first = explicit_eligible
                    .iter()
                    .find(|a| a.1)
                    .or(explicit_eligible.first())
                    .map(|a| a.0)
                    .or(picked);
                let second = explicit
                    .iter()
                    .filter(|a| Some(a.0) != first && a.2)
                    .find(|a| a.1)
                    .or_else(|| explicit.iter().find(|a| Some(a.0) != first && a.2))
                    .map(|a| a.0)
                    .or_else(|| picked.filter(|&i| Some(i) != first && looks[i].0));
                if explicit.iter().filter(|a| a.2).count() > 1
                    && cap == 1
                    && !self.reflections.warned_planar
                {
                    self.reflections.warned_planar = true;
                    log::warn!(
                        "og-render: a second water surface in view asks for a planar reflection; the renderer \
                         draws one (RenderOptions.planarReflections 1), so it reflects without one"
                    );
                }
                first.into_iter().chain(second).take(cap).collect()
            }
            _ => Vec::new(),
        };
        let reflections: Vec<_> = planar
            .iter()
            .map(|&i| {
                let (n, at, ..) = water::surface(&scene_water[i]);
                let mirrored = water::mirrored_camera(&camera, n, at);
                let f = frame::camera_frame(&mirrored, aspect, Vec2::ZERO);
                let proj = f.view_proj * f.view.inverse();
                let view_proj = water::oblique(proj, f.view, n, at, 0.02) * f.view;
                let scale = water::WaterQuality::preset(scene.frame.quality.water).planar_scale;
                let size = (
                    ((self.width as f32 * scale) as u32).max(1),
                    ((self.height as f32 * scale) as u32).max(1),
                );
                (i, mirrored, f, view_proj, size)
            })
            .collect();
        (volumetric_fog, underwater, reflections)
    }
}
