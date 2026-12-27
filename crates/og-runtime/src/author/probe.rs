//! og-probe mounted on the runtime (`crates/og-probe/src/lib.rs`): the probe
//! is created once per world (after the engine's and the game's types are
//! registered, before the systems), every tick goes through it, its calls
//! arrive between ticks, its outputs and log are handed to the host, and the
//! runtime gives it the hooks it has: `Capture` over og-render, the declared
//! systems, the game's facts, the game's and the modules' commands, the
//! measured timings and every named spawn.
//!
//! The probe is not re-entrant: while it runs (a frame's command steps, a
//! JSON-RPC call), game code it calls (a command, the facts) reaches the
//! world through the runtime as usual, but a second probe call is refused.
//! Names given while the probe runs are queued and reach the probe when it
//! returns, so a scheduled step addresses a name a command gave from the
//! next probe call on.

#[cfg(not(feature = "publish"))]
use crate::engine::{DECL, assemble};
use crate::engine::{Engine, call, engine, extract_layouts, hooks, invalidate};
use crate::present::extract::RenderCell;
use og_api::host::{DISPATCH_COMMAND, DISPATCH_FACTS};
use og_ecs::{Entity, World};
use og_probe::{Capture, Probe, Rgba};
#[cfg(not(feature = "publish"))]
use og_probe::{Rebuilt, Reloader};
use serde_json::{Value, json};
use std::rc::Rc;

#[cfg(not(feature = "publish"))]
struct RuntimeTableProbe {
    engine: u32,
}

#[cfg(not(feature = "publish"))]
impl og_probe::TableProbe for RuntimeTableProbe {
    fn tables(&self, _world: &World) -> Result<og_probe::protocol::TablesResult, String> {
        let eng = engine(self.engine)?;
        Ok(crate::bind::table::probe_tables(&eng))
    }

    fn table_get(
        &self,
        _world: &World,
        params: &og_probe::protocol::TableGetParams,
    ) -> Result<og_probe::protocol::TableGetResult, String> {
        let eng = engine(self.engine)?;
        crate::bind::table::probe_table_get(&eng, params)
    }

    fn table_patch(
        &self,
        _world: &World,
        params: &og_probe::protocol::TablePatchParams,
    ) -> Result<og_probe::protocol::TablePatchResult, String> {
        let eng = engine(self.engine)?;
        crate::bind::table::probe_table_patch(&eng, params)
    }
}

/// The probe's renderer hook: the frame of the world as handed in, drawn
/// offscreen through the host's backend.
pub(crate) struct RuntimeCapture {
    pub render: Rc<RenderCell>,
    pub tier: String,
    /// The engine, for og.motion's step at the captured tick.
    pub engine: u32,
}

impl Capture for RuntimeCapture {
    fn has_renderer(&self) -> bool {
        self.render.borrow().backend.is_some()
    }

    fn tier(&self) -> &str {
        &self.tier
    }

    fn target_size(&self) -> (u32, u32) {
        self.render
            .borrow()
            .backend
            .as_ref()
            .map_or((0, 0), |b| b.size())
    }

    fn shot_camera(&self) -> Option<Value> {
        let c = self.render.try_borrow().ok()?.shot_camera?;
        let projection = match c.projection {
            og_render::Projection::Perspective { fov_y_degrees } => {
                json!({ "kind": "perspective", "fovY": fov_y_degrees })
            }
            og_render::Projection::PerspectiveShifted {
                fov_y_degrees,
                shift,
            } => json!({ "kind": "perspective", "fovY": fov_y_degrees, "shift": shift.to_array() }),
            og_render::Projection::Orthographic { height } => {
                json!({ "kind": "orthographic", "height": height })
            }
        };
        Some(json!({
            "position": c.position.to_array(),
            "target": c.target.to_array(),
            "up": c.up.to_array(),
            "projection": projection,
            "near": c.near,
            "far": c.far,
        }))
    }

    fn deferred(&self) -> bool {
        self.render
            .try_borrow()
            .ok()
            .and_then(|rs| rs.backend.as_ref().map(|b| b.deferred()))
            .unwrap_or(false)
    }

    fn save_state(&mut self, world: &World) -> u64 {
        // og.motion at the saved tick, as a frame there draws it.
        if let Ok(eng) = engine(self.engine) {
            eng.with_world_ref(world, || {
                if crate::present::barrier::motion(&eng) {
                    crate::bind::motion::present::step(&eng);
                }
            });
        }
        let id = self
            .render
            .try_borrow_mut()
            .map_or(0, |mut rs| crate::present::presentation::save(&mut rs));
        #[cfg(not(feature = "publish"))]
        if let Ok(eng) = engine(self.engine) {
            crate::bind::table::checkpoint(&eng, id);
        }
        id
    }

    fn validate_restore(&self, state: u64) -> og_core::Result<()> {
        let rs = self
            .render
            .try_borrow()
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Access, e.to_string()))?;
        crate::present::presentation::validate_restore(&rs, state)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))
    }

    fn restore_state(&mut self, state: u64) {
        if let Some(link) = og_audio::link(self.engine) {
            link.clear_feedback();
        }
        if let Ok(mut rs) = self.render.try_borrow_mut() {
            crate::present::presentation::restore(&mut rs, state);
        }
        #[cfg(not(feature = "publish"))]
        if let Ok(eng) = engine(self.engine) {
            crate::bind::table::restore(&eng, state);
        }
    }

    fn presentation_hash(&self, world: &World) -> Option<u64> {
        // og.motion at this tick with every result due by it: None while
        // one has not come back (the web, which cannot wait): ask again.
        if !engine(self.engine).is_ok_and(|eng| {
            eng.with_world_ref(world, || crate::bind::motion::present::settle(&eng))
        }) {
            return None;
        }
        let rs = self.render.try_borrow().ok()?;
        Some(crate::present::presentation::hash(&rs))
    }

    fn frame(&mut self) -> Option<Rgba> {
        let mut rs = self.render.try_borrow_mut().ok()?;
        let image = rs.backend.as_mut()?.read_frame()?;
        Some(Rgba {
            width: image.width,
            height: image.height,
            pixels: image.pixels,
        })
    }
    fn teleported(&mut self, world: &World, entity: Entity) {
        if let Ok(mut rs) = self.render.try_borrow_mut() {
            rs.interp.snap(entity.to_bits(), world.time().tick);
        }
    }

    fn entity_render(&self, world: &World, entity: Entity) -> Option<Value> {
        let rs = self.render.try_borrow().ok()?;
        let mut out = serde_json::Map::new();
        if let Some(level) = rs.lod_drawn.get(&entity.to_bits()) {
            out.insert("lod".into(), json!(level));
        }
        if rs.hlod.replaced.contains_key(&entity.to_bits()) {
            out.insert("hlod".into(), json!(true));
        }
        if let Some(issue) = rs.fx.pose_issues.get(&entity.to_bits()) {
            out.insert("skinIssue".into(), issue.clone());
        }
        if let Some((source, alpha)) = rs.fx.drawn_poses.get(&entity.to_bits()) {
            out.insert("drawnPose".into(), json!({"tick":rs.fx.pose_tick,"source":source,"alpha":alpha,"simulationTick":world.time().tick}));
        }
        if let Some(baked) = rs.fx.drawn_baked.get(&entity.to_bits()) {
            let settings = baked.atlas.ok().map(|(views, frames, size, elevation)| {
                json!({
                    "views": views, "frames": frames, "size": size, "elevation": elevation
                })
            });
            out.insert(
                "crowdAtlas".into(),
                json!({
                    "tick": rs.fx.pose_tick, "settings": settings, "meshReason": baked.atlas.err()
                }),
            );
        }
        let skeleton = world.get::<og_anim::Skeleton>(entity).ok();
        let controller = world.get::<og_physics::CharacterController>(entity).is_ok();
        if skeleton.is_some() || controller {
            let travel = rs
                .draw
                .physics
                .as_ref()
                .filter(|_| controller)
                .and_then(|p| p.controller_travel(entity));
            out.insert("rootMotion".into(), json!({"tick":world.time().tick, "requested":skeleton.map(|s| s.root_delta.to_array()), "controller":controller.then(|| entity.to_bits()), "physicsTick":travel.map(|t| t.0), "controllerTravel":travel.map(|t| t.1.to_array())}));
        }
        if let Some(foot) = rs.fx.anim.as_ref().and_then(|a| a.foot_contact(entity)) {
            let pair = |[heel, ball]: [glam::Vec3; 2]| json!({"heel":heel.to_array(),"ball":ball.to_array()});
            out.insert("footContact".into(), json!({
                "lock":entity.to_bits(),"skeleton":foot.skeleton,"tick":world.time().tick,"support":foot.body.map(|e| e.to_bits()),
                "space":if foot.body.is_some() {"support"} else {"world"},"preIk":pair(foot.points),
                "anchor":foot.anchor.map(|p| p.to_array()), "pivot":foot.anchor.map(|_| if foot.forefoot {"ball"} else {"heel"}),
                "solvedModel":foot.solved_model.map(pair),
                "drawnWorld":rs.fx.drawn_soles.get(&entity.to_bits()).map(|&p| pair(p)),"drawnTick":rs.fx.pose_tick
            }));
        }
        if let Some(issue) = rs.terrain.scatter_issues.get(&entity.to_bits()) {
            out.insert("scatterIssue".into(), json!(issue));
        }
        if let Some(terrain) = crate::bind::terrain::dump_render(&rs, entity.to_bits()) {
            out.insert("terrain".into(), terrain);
        }
        // An og.Model's shape facts from the cook (og.load.gltfInfo's `shape`).
        if let Some(layout) = rs.draw.model.clone()
            && let Ok(id) = world.id_by_name(&layout.schema)
            && let Ok(bytes) = world.get_bytes(entity, id)
            && let Ok(model) = layout.read::<crate::host::wire::record::Model>(&bytes)
            && let Ok(eng) = crate::engine::engine(self.engine)
            && let Some(index) = crate::world::assets::index_of(model.asset as f64)
            && let Some(crate::world::assets::Payload::Gltf { shape: Some(s), .. }) =
                eng.assets.borrow().entries.get(index).map(|a| &a.payload)
        {
            out.insert(
                "shape".into(),
                json!({
                    "forward": [s.forward_x, s.forward_y, s.forward_z],
                    "up": [s.up_x, s.up_y, s.up_z],
                    "centre": [s.centre_x, s.centre_y, s.centre_z],
                    "length": s.length,
                    "top": s.top(),
                }),
            );
        }
        (!out.is_empty()).then_some(Value::Object(out))
    }

    fn capture_from(
        &mut self,
        world: &World,
        view: &og_probe::Viewpoint,
        width: u32,
        height: u32,
    ) -> Option<Rgba> {
        shoot(self.engine, world, Some(view), width, height)
    }

    fn capture_error(&self) -> Option<String> {
        let rs = self.render.try_borrow().ok()?;
        rs.backend.as_ref()?.capture_error()
    }

    fn capture(&mut self, world: &World, width: u32, height: u32) -> Option<Rgba> {
        shoot(self.engine, world, None, width, height)
    }

    #[cfg(not(feature = "publish"))]
    fn capture_with_debug(
        &mut self,
        world: &World,
        width: u32,
        height: u32,
        debug_view: og_probe::DebugView,
    ) -> Option<Rgba> {
        shoot_debug(self.engine, world, None, width, height, debug_view)
    }
}

/// The probe's capture of the world's tick, from `view` (`None`: og.Camera)
/// at `width`×`height` (0×0: the target's size), drawn as the next frame
/// (`og_render::Renderer::capture_frame`). Every host takes it the same way:
///
/// - a lost device is made again first, as before a frame (natively at
///   once; the web asks for one and answers none until it lands), and what
///   it takes in other encodings is decoded again;
/// - every stage's work due by the tick is settled (the presentation
///   barrier), and no frame while og.motion has not come back (the web,
///   which cannot wait): the probe asks again;
/// - the scene is extracted as a frame extracts it.
///
/// On a host that presents to a display (the web canvas, the desktop
/// window), stepping display frames, it is the frame the player sees next,
/// with its history and the display's render scale (a TAA ghost or an
/// automatic quality blur shows in it). So is a recorded run's
/// (`FrameKind::Recorded`): the next of the frames its video holds. Everywhere
/// else it is a reference, a function of the scene alone, so it reproduces
/// run to run: a host that presents nothing (`og run`, `og test`, the
/// engine's tests), and one stepping frames for a script (`FrameKind::Scripted`,
/// or capture-only).
fn shoot(
    id: u32,
    world: &World,
    view: Option<&og_probe::Viewpoint>,
    width: u32,
    height: u32,
) -> Option<Rgba> {
    let eng = engine(id).ok()?;
    og_lanes::with_context(&eng.lane_ctx, || {
        og_lanes::with_enabled(eng.lanes.get(), || {
            shoot_here(&eng, world, view, width, height, None)
        })
    })
}

#[cfg(not(feature = "publish"))]
fn shoot_debug(
    id: u32,
    world: &World,
    view: Option<&og_probe::Viewpoint>,
    width: u32,
    height: u32,
    debug_view: og_probe::DebugView,
) -> Option<Rgba> {
    let eng = engine(id).ok()?;
    og_lanes::with_context(&eng.lane_ctx, || {
        og_lanes::with_enabled(eng.lanes.get(), || {
            shoot_here(&eng, world, view, width, height, Some(debug_view))
        })
    })
}

fn shoot_here(
    eng: &crate::engine::Engine,
    world: &World,
    view: Option<&og_probe::Viewpoint>,
    width: u32,
    height: u32,
    debug_view_override: Option<og_probe::DebugView>,
) -> Option<Rgba> {
    let lost = eng.render.borrow_mut().backend.as_mut()?.recover();
    if !matches!(lost, Ok(false)) {
        return None;
    }
    crate::world::assets::retranscode(eng);
    // The probe holds the world while it serves the capture: the barrier's
    // stages read the tick from the one it lends.
    if !eng.with_world_ref(world, || crate::present::barrier::settle(eng)) {
        return None;
    }
    // A recorded run's frames are its output: they settle every stage and
    // step by the tick, so they reproduce run to run, and its capture is the
    // next of them (its exposure and history as the video shows them), not a
    // reference that warms its own history for dozens of frames.
    let reference = {
        let rs = eng.render.borrow();
        let presents = rs.backend.as_ref().is_some_and(|b| b.presents());
        rs.display.kind != crate::FrameKind::Recorded
            && (!presents || !rs.display.kind.displayed() || rs.display.capture_only)
    };
    // The drawables' owners are made again, as a frame makes them: the
    // frame drawn last keeps its own for its cull record (describe.rs).
    #[cfg(not(feature = "publish"))]
    crate::author::describe::keep_drawn(&mut eng.render.borrow_mut());
    crate::engine::extract_frame(eng, world, None, !reference).ok()?;
    let mut rs = eng.render.borrow_mut();
    let rs = &mut *rs;
    rs.scene.frame.reference = reference;
    let main = rs.scene.frame.camera;
    let prev_debug = rs.scene.frame.debug;
    if let Some(dv) = debug_view_override
        && dv.is_active()
    {
        rs.scene.frame.debug = dv;
    }
    if let Some(view) = view {
        // The frame is drawn from its render origin: the view moves with it.
        let back = rs.scene.frame.origin - rs.zero;
        let v = |p: [f32; 3]| glam::Vec3::from(p) - back;
        rs.scene.frame.camera = og_render::Camera {
            position: v(view.position),
            target: v(view.target),
            up: glam::Vec3::from(view.up),
            projection: match view.height {
                Some(height) => og_render::Projection::Orthographic { height },
                None => og_render::Projection::Perspective {
                    fov_y_degrees: view.fov,
                },
            },
            near: view.near.unwrap_or(main.near),
            far: view.far.unwrap_or(main.far),
            ..main
        };
    }
    let t0 = now_ms();
    #[cfg(not(feature = "publish"))]
    let before = rs.backend.as_ref()?.frame_stats().frame;
    let backend = rs.backend.as_mut()?;
    let hidden = view.filter(|v| v.hide_ui).map(|_| {
        let ui = &mut rs.scene.ui;
        (ui.overlay.take(), std::mem::take(&mut ui.paint))
    });
    let image = backend.capture(&rs.scene, width, height);
    // The frame is drawn from its render origin: the camera's world place
    // is that much further.
    let drawn = rs.scene.frame.camera;
    let back = rs.scene.frame.origin - rs.zero;
    rs.shot_camera = Some(og_render::Camera {
        position: drawn.position + back,
        target: drawn.target + back,
        ..drawn
    });
    if let Some((overlay, paint)) = hidden {
        rs.scene.ui.overlay = overlay;
        rs.scene.ui.paint = paint;
    }
    // A capture that drew a frame is the frame drawn last: its cull record
    // is of the owners just extracted (dump_drawn at a screenshot's tick).
    #[cfg(not(feature = "publish"))]
    if let Some(b) = rs.backend.as_ref() {
        let drawn = b.frame_stats().frame;
        if drawn != before {
            rs.drawn_frame = Some(drawn);
            if b.cull_asked() == Some(drawn) {
                crate::author::describe::keep_drawn(rs);
            }
        }
    }
    rs.scene.frame.camera = main;
    rs.scene.frame.debug = prev_debug;
    rs.scene.frame.reference = false;
    crate::world::assets::release_uploaded_textures(eng, rs);
    // The probe's work, not the game's: the tick's step time leaves it out.
    rs.capture_ms += now_ms() - t0;
    image.map(|image| Rgba {
        width: image.width,
        height: image.height,
        pixels: image.pixels,
    })
}

/// dump_render's `scatter`: the frame's chunk draws and chunks built, and
/// per og.GroundCover entity (in entity order) what the GPU cull counted
/// for the main camera: its chunks taken, the copies placed in them, the
/// copies drawn at each level and as the impostor's card, and their
/// triangles (every part of a model's copies).
fn scatter_dump(
    world: &World,
    frame: &og_render::FrameStats,
    counts: Option<og_render::ScatterCounts>,
) -> Value {
    let scatters = counts.as_ref().map(|c| {
        let mut rows: Vec<_> = c.scatters.iter().collect();
        rows.sort_by_key(|(id, _)| *id);
        rows.into_iter()
            .map(|(id, s)| {
                // Written here: the renderer carries no serializer on the web.
                let list = |l: &og_render::ScatterList| {
                    json!({
                        "chunks": l.chunks,
                        "copies": l.copies,
                        "kept": l.kept,
                        "levels": l.levels,
                        "cards": l.cards,
                        "indices": l.indices,
                        "cardVertices": l.card_vertices,
                        "triangles": l.triangles,
                    })
                };
                let mut row = list(&s.camera);
                row["offCamera"] = json!(s.off_camera.as_ref().map(list));
                row["cascades"] = s
                    .cascades
                    .iter()
                    .map(|c| json!(c.as_ref().map(list)))
                    .collect();
                row["entity"] = json!(id);
                row["name"] = json!(world.name(Entity::from_bits(*id)));
                row
            })
            .collect::<Vec<_>>()
    });
    json!({
        "chunkDraws": frame.scatter_draws,
        "built": frame.scatter_built,
        "countsLag": counts.as_ref().map(|c| frame.frame.saturating_sub(c.frame)),
        "scatters": scatters,
    })
}

fn quality_dump(rs: &crate::present::extract::RenderState) -> Value {
    use crate::present::extract::graphics_quality_setting;
    use og_render::{QualityPreset, RenderQuality};

    let (Some(backend), Some((recorded, display))) = (rs.backend.as_ref(), rs.quality_sources)
    else {
        return Value::Null;
    };
    let q = &rs.scene.frame.quality;
    let preset = [
        QualityPreset::Low,
        QualityPreset::Medium,
        QualityPreset::High,
    ]
    .into_iter()
    .find(|&p| *q == RenderQuality::preset(p))
    .map(graphics_quality_setting);
    json!({
        "recorded": recorded,
        "preset": preset,
        "matchesRecorded": (recorded != "none").then_some(preset == Some(recorded)),
        "fields": crate::host::api::quality_fields(q),
        "globalIlluminationAllowed": q.global_illumination,
        "displayOverride": display.map(graphics_quality_setting),
        "presetSteps": rs.display.step,
        "renderScale": if backend.presents() { rs.display.scale } else { 1.0 },
        "device": backend.info().map(|i| json!({
            "shadowCascades": i.shadow_cascades,
            "shadowMapSize": i.shadow_map_size,
            "maxShadowedLights": i.shadowed_lights,
            "maxMsaaSamples": i.msaa_samples,
        })),
    })
}

/// Registers `dump_render[:path]`: the last frame's triangles and how many
/// og.Model entities drew each level of detail.
pub(crate) fn register_render_dump(probe: &mut Probe, engine: u32) {
    let _ = probe.register_dump(
        "dump_render",
        og_probe::CommandDesc {
            usage: "dump_render[:path]".into(),
            doc: concat!(
                "quality compares the frame's RenderSettings.quality record with its fields after display overrides and automatic scaling, before device limits (device). preset is null for custom fields; matchesRecorded is null without a preset record. quality is null without a renderer or before extraction. ",
                "the last frame drawn: its main-pass triangles (ProbeTimings.triangles), its draw calls (`draws`, every pass; `mainDraws`: those the main pass's instanced, clustered, skinned, terrain, scatter and grass parts made, the rest being shadows, prepass, sky, water and post), blended instances and draws (`transparent`, `transparentDraws`), sprite draws, particle systems (`particles`: systems; capacity, their slots; cpu, the live particles of those simulated on the CPU; alive, every live particle, null while a compute system's count has not been read back, `aliveLag` frames old; spawned, what their schedules have spawned since each started before the quality's thinning, null where a host simulates one; in development builds `list`, each system's path gpu/cpu/host/off, capacity, spawned, alive, draws, halfRes, spilled to the CPU and thinning), the og.Vfx drawn and left out past RenderSettings.maxVfx or maxVfxParticles (`vfx`: drawn, dropped; in development builds `effects`, each playing og.Vfx's share kept and its layers: enabled by `when` and og.vfx.select, active in its time window, drawn, and an emitter's particle system as in `particles.list`) and trail strips and segments, render time, its order-independent transparency (`transparency`: whether the blended surfaces went through it, the nodes a pixel kept in the linked lists, 0 when weighted, and the pixels that fell back to weighted with how many frames old that count is, both null in the weighted mode or before the first count is read back), how many og.Model entities drew each level of detail, ",
                "its og.GroundCover copies (`scatter`: main-pass chunk draws and chunks built; `scatters` null without GPU culling or before readback, native current frame, web from the frame after first request, `countsLag` frames old. Each entity lists camera candidates shared by prepass and main, `offCamera` for shared secondary views and shadow cards, and `cascades` for dedicated shadow meshes, null where no list was generated. Before pass-specific chunk rejection: first-part chunks, copies placed, kept once per copy, levels and cards overlapping during fades; all-part indices by level, cardVertices and triangles. Indices are not shader invocations), ",
                "its HLOD (`hlod`: the scenes' trees walked, the proxies drawn, those of them for cells not loaded, and the models they drew in place of), and the fraction between the last two ticks it was drawn at (interpolation, null at the tick), the antialiasing resolved, the frames drawn and the frames TAA's history holds (antialias, frameIndex, taaHistoryFrames), and the material shaders whose sprite pipelines the device refused (spriteShaderErrors: shader and message; their sprites draw plain)"
            ).into(),
        },
        0,
        move |world, _args| {
            let eng = crate::engine::engine(engine)?;
            read_counts(&eng);
            let loading = crate::og_loading_status(engine);
            let st = eng.state.borrow();
            let rs = eng.render.borrow();
            let transparency = st.frame.transparency();
            let mut levels = [0u32; og_render::lod::MAX_LOD_LEVELS];
            for &l in rs.lod_drawn.values() {
                levels[(l as usize).min(levels.len() - 1)] += 1;
            }
            let last = levels.iter().rposition(|&n| n > 0).map_or(0, |i| i + 1);
            // The composed effects the frame drew, and those left out
            // past RenderSettings.maxVfx or maxVfxParticles; development
            // builds add the limits that cut them and the live sweeps.
            #[cfg_attr(feature = "publish", allow(unused_mut))]
            let mut vfx = json!({ "drawn": rs.vfx_drawn, "dropped": rs.vfx_dropped, "thinned": rs.vfx_thinned });
            let counts = rs.backend.as_ref().map_or_else(Vec::new, |b| b.particle_counts());
            // A system's count as the dump writes it; unknown is null, never 0.
            let count = |c: &og_render::particles::ParticleCount| json!({
                // A hash: hex, which JSON numbers cannot hold whole.
                "system": format!("{:#018x}", c.id),
                "path": match c.path {
                    og_render::particles::ParticlePath::Gpu => "gpu",
                    og_render::particles::ParticlePath::Cpu => "cpu",
                    og_render::particles::ParticlePath::Host => "host",
                    og_render::particles::ParticlePath::Off => "off",
                },
                "capacity": c.capacity,
                "spawned": c.spawned,
                "alive": c.alive,
                "aliveLag": c.alive.map(|_| c.alive_lag),
                "draws": c.draws,
                "halfRes": c.half_res,
                "spilled": c.spilled,
                "thinning": (f64::from(c.thinning) * 1000.0).round() / 1000.0,
            });
            let sum = |f: fn(&og_render::particles::ParticleCount) -> Option<u64>| {
                // A backend can report frame totals without per-system counts.
                if counts.is_empty() && st.frame.particle_systems != 0 {
                    return None;
                }
                counts.iter().map(f).sum::<Option<u64>>()
            };
            let alive = sum(|c| c.alive.map(u64::from));
            #[cfg_attr(feature = "publish", allow(unused_mut))]
            let mut particles = json!({
                "systems": st.frame.particle_systems,
                "capacity": st.frame.particle_capacity,
                "cpu": st.frame.particles_cpu,
                "alive": alive,
                "aliveLag": alive.and_then(|_| counts.iter().map(|c| c.alive_lag).max()),
                "spawned": sum(|c| c.spawned),
                "gpuSpills": st.frame.particle_gpu_spills,
                "depthCollisionFallbacks": st.frame.particle_depth_collision_fallbacks,
            });
            #[cfg(not(feature = "publish"))]
            {
                vfx["limited"] = json!(rs.vfx_limits);
                vfx["sweeps"] = json!(rs.sweeps.dump(rs.scene.frame.tick_rate));
                particles["list"] = counts.iter().map(count).collect();
                vfx["effects"] = rs.vfx_layers.iter().map(|e| json!({
                    "entity": e.entity,
                    "asset": e.asset,
                    "elapsed": e.elapsed,
                    "share": (f64::from(e.share) * 1000.0).round() / 1000.0,
                    "layers": e.layers.iter().map(|l| json!({
                        "index": l.index,
                        "kind": l.kind,
                        "enabled": l.enabled,
                        "active": l.active,
                        "drawn": l.drawn,
                        "particles": l.system.and_then(|id| counts.iter().find(|c| c.id == id)).map(count),
                    })).collect::<Vec<_>>(),
                })).collect();
            }
            #[cfg(feature = "publish")]
            let _ = count;
            #[cfg_attr(feature = "publish", allow(unused_mut))]
            let mut dump = json!({
                "kind": "render",
                "quality": quality_dump(&rs),
                "triangles": st.frame.triangles,
                // What the frame cost to submit: draw calls across every
                // pass, the blended instances and their draws, the particle
                // systems with their slots (capacity) and the live particles
                // of those simulated on the CPU, and the trail, ribbon and
                // beam strips with their segments.
                "draws": st.frame.draw_calls,
                "mainDraws": {
                    "instances": st.frame.instance_draws,
                    "meshlets": st.frame.meshlet_draws,
                    "skinned": st.frame.skinned_draws,
                    "terrain": st.frame.terrain_draws,
                    "scatter": st.frame.scatter_draws,
                    "grass": st.frame.grass_draws,
                },
                "transparent": st.frame.transparent,
                "transparentDraws": st.frame.transparent_draws,
                "spriteDraws": st.frame.sprite_draws,
                "particles": particles,
                "vfx": vfx,
                "strips": st.frame.strips,
                "stripSegments": st.frame.strip_segments,
                "renderMs": (st.render_ms * 1000.0).round() / 1000.0,
                "debugView": crate::present::geometry::current_view(&rs),
                "debugCoverage": crate::present::geometry::debug_coverage(crate::present::geometry::current_view(&rs)),
                "lodLevels": &levels[..last],
                // og.GroundCover: the main pass's chunk draws and the
                // chunks placed for the frame, and with the GPU cull each
                // scatter's copies as the main camera drew them, counted
                // on the GPU `countsLag` frames before this one.
                "scatter": scatter_dump(world, &st.frame, rs.backend.as_ref().and_then(|b| b.scatter_counts())),
                // HLOD (present/hlod.rs): the trees walked, the proxies
                // drawn (`unloaded`: of cells not loaded; `lit`: with
                // their models' bake) and the models they drew in place of.
                "hlod": {
                    "scenes": rs.hlod.drawn.scenes,
                    "proxies": rs.hlod.drawn.proxies,
                    "lit": rs.hlod.drawn.lit,
                    "unloaded": rs.hlod.drawn.unloaded,
                    "replaced": rs.hlod.drawn.replaced,
                },
                // RenderOptions.transparency's frame: the pixels whose
                // fragments outnumbered their nodes and were resolved
                // weighted, as last read back from the GPU (`fallbackLag`
                // frames old, null before the first).
                "transparency": {
                    "oit": transparency.oit,
                    "layers": transparency.layers,
                    "fallbackPixels": (transparency.layers > 0 && transparency.fallback_lag != u32::MAX)
                        .then_some(transparency.fallback_pixels),
                    "fallbackLag": (transparency.layers > 0 && transparency.fallback_lag != u32::MAX)
                        .then_some(transparency.fallback_lag),
                },
                // The fraction of the way from the tick before the last to
                // the last the frame was drawn at (RenderSettings.interpolate),
                // null when it was drawn at the tick.
                "interpolation": rs.interp.drawn,
                // What the frame's temporal noise was resolved with: the
                // antialiasing resolved (`off`, `msaa4`, `taa`, `fxaa`),
                // the frames drawn so far, and how many TAA's history has
                // accumulated since its last reset (0 without TAA).
                "antialias": rs.backend.as_ref().map(|b| b.antialias()),
                "frameIndex": rs.backend.as_ref().and_then(|b| b.history()).map(|h| h.0),
                "loadingDone": loading.done,
                "roomCaptures": rs.backend.as_ref().and_then(|b| b.room_renderer()).map(|r| r.room_captures()),
                "probesPending": rs.probe_bakes.pending,
                "taaHistoryFrames": rs.backend.as_ref().and_then(|b| b.history()).map(|h| h.1),
                // The frame's reflection probes: baked ones sampling a capture
                // `og bake probes` wrote (`bakedFromCache`) or drawing their own.
                // Material shaders a sprite draws with (og.Sprite.material)
                // that the device refused for sprites: a hooks shader calling
                // a helper only the lit shader has. Their sprites draw plain.
                "spriteShaderErrors": rs.backend.as_ref().map_or_else(Vec::new, |b| b.sprite_shader_errors()).into_iter().map(|(i, e)| json!({
                    "shader": rs.scene.shaders().get(i).map(|s| s.name.clone()),
                    "error": e,
                })).collect::<Vec<_>>(),
                "reflectionProbes": rs.scene.lighting.reflection_probes.iter().map(|p| json!({
                    "entity": p.id,
                    "mode": if p.mode == og_render::ProbeMode::Realtime { "realtime" } else { "baked" },
                    "bakedFromCache": p.baked.is_some(),
                    "roomReady": p.baked.is_some() || rs.backend.as_ref().and_then(|b| b.room_renderer()).is_some_and(|r| r.room_ready(p, &rs.scene)),
                })).collect::<Vec<_>>(),
            });
            // What og.loading.done saw (present/loading.rs): the frame it
            // was called at and the room captures made by then.
            #[cfg(not(feature = "publish"))]
            {
                dump["loadingDoneFrame"] = json!(rs.probe_bakes.at_done.map(|v| v.0));
                dump["roomCapturesAtDone"] = json!(rs.probe_bakes.at_done.map(|v| v.1));
            }
            Ok(dump)
        },
    );
}

/// A name change made outside the probe, replayed into it.
pub(crate) enum NameOp {
    Set(Entity, String),
    /// The name `e` held: cleared only while `e` still holds it, so a name
    /// given again since (a restart's new entity) stays.
    Remove(Entity, String),
}

/// Runs `f` on the engine's probe and world between ticks: queued names go
/// in first, views are retired (`moving`: whether `f` may move column
/// memory), the timings are current; afterwards names given meanwhile go in,
/// and the log joins the engine's.
/// The GPU's counts of the last frame drawn (its triangles, culling and
/// scatter), read for a probe call that reports them: they stay on the GPU
/// otherwise. Natively they are read at once; on the web the call asks for
/// the next frame's, which a later call reports (null before).
pub(crate) fn read_counts(eng: &Engine) {
    let Ok(mut rs) = eng.render.try_borrow_mut() else {
        return;
    };
    if let Some(b) = rs.backend.as_mut() {
        b.read_counts();
        let frame = b.frame_stats();
        drop(rs);
        if let Ok(mut st) = eng.state.try_borrow_mut() {
            st.frame = frame;
        }
    }
}

pub(crate) fn with_probe<T>(
    eng: &Engine,
    moving: bool,
    f: impl FnOnce(&mut Probe, &mut World) -> T,
) -> Result<T, String> {
    if eng.stepping.get() {
        return Err("the probe is not available while a system runs; call it between ticks".into());
    }
    let mut probe = eng.probe.try_borrow_mut().map_err(|_| {
        "the probe is busy (a command step or a probe call is running); call it after that returns"
            .to_string()
    })?;
    flush_names(eng);
    {
        let st = eng.state.borrow();
        probe.set_timings(st.step_ms, st.render_ms);
        probe.set_triangles(st.frame.triangles);
    }
    invalidate(moving);
    crate::engine::clear_world_queries();
    let out = {
        let mut world = eng.world()?;
        // state().timings.systems (the last tick, run order) and .passes.
        {
            // Names and times only: system_info copies every declaration, a
            // tenth of a millisecond of every web frame.
            let mut systems = world.system_ms();
            // og-ui's new core: og.ui.next.build / frame / commit / layout.
            if let Some(next) = &eng.render.borrow_detached().ui {
                systems.extend(next.timings());
            }
            let st = eng.state.borrow();
            let passes = st.pass_ms.iter().map(|p| (p.name.clone(), p.ms)).collect();
            probe.set_timing_detail(systems, passes, st.gpu_ms.clone());
        }
        f(&mut probe, &mut world)
    };
    flush_names(eng);
    let log = probe.take_log();
    let outputs = probe.take_outputs();
    {
        let mut st = eng.state.borrow_mut();
        st.log.extend(
            log.into_iter()
                .map(|l| json!({ "tick": l.tick, "warning": l.warning, "text": l.text })),
        );
        st.outputs.extend(outputs);
    }
    invalidate(moving);
    crate::engine::clear_world_queries();
    Ok(out)
}

pub(crate) fn flush_names(eng: &Engine) {
    let Ok(mut world) = eng.world() else {
        return;
    };
    apply_name_ops(eng, &mut world);
    // The names of entities despawned without world.despawn between ticks
    // (inside a system, by a hook or a cell) leave the runtime's table.
    let mut st = eng.state.borrow_mut();
    st.names
        .retain(|_, b| world.is_alive(Entity::from_bits(*b)));
    st.name_of
        .retain(|b, _| world.is_alive(Entity::from_bits(*b)));
}

pub(crate) fn apply_name_ops(eng: &Engine, world: &mut World) {
    for op in std::mem::take(&mut eng.state.borrow_mut().name_ops) {
        // An entity despawned before its name went in has no name to give.
        match op {
            NameOp::Set(e, name) => {
                let _ = world.set_name(e, &name);
            }
            NameOp::Remove(e, name) => {
                if world.find(&name) == Some(e) {
                    let _ = world.clear_name(e);
                }
            }
        }
    }
}

/// After a call that may have restored a snapshot, the runtime's names are
/// the world's (a restore brings back the names of its world).
pub(crate) fn resync_names(eng: &Engine) {
    let (Ok(probe), Ok(world)) = (eng.probe.try_borrow(), eng.world_ref()) else {
        return;
    };
    let live = probe.names().live(&world);
    let mut st = eng.state.borrow_mut();
    st.names.clear();
    st.name_of.clear();
    for (name, e) in live {
        st.names.insert(name.clone(), e.to_bits());
        st.name_of.insert(e.to_bits(), name);
    }
}

/// The actions the engine's modules register (the registry's COMMANDS):
/// reserved like the core actions, so a game's command of one of these
/// names is refused at registration, before or after the modules register
/// theirs, in every build (a publish build registers fewer of them, never
/// more).
pub(crate) fn module_actions() -> impl Iterator<Item = &'static str> {
    crate::registry::COMMANDS
        .iter()
        .flat_map(|c| c.actions.iter().copied())
}

/// Why a game may not take `name`: a core action's or a module action's name.
pub(crate) fn reserved(name: &str) -> Option<String> {
    if og_probe::command::CORE_ACTIONS
        .iter()
        .any(|(core, _, _)| *core == name)
    {
        return Some(format!(
            "'{name}' is a core action; register under another name"
        ));
    }
    module_actions()
        .any(|a| a == name)
        .then(|| format!("'{name}' is a registered engine action; register under another name"))
}

/// Registers one command into the probe; the handler looks its callback up
/// by name when it runs, so a hot reload's new handler takes over. Refused
/// for a reserved name (see [`reserved`]).
pub(crate) fn register_one(
    probe: &mut Probe,
    id: u32,
    name: &str,
    usage: &str,
    doc: &str,
) -> Result<(), String> {
    if let Some(why) = reserved(name) {
        return Err(format!("command '{name}': {why}"));
    }
    let desc = og_probe::CommandDesc {
        usage: usage.to_string(),
        doc: doc.to_string(),
    };
    let action = name.to_string();
    probe
        .register_command(name, desc, move |world, args| {
            let eng = engine(id)?;
            let handler = eng
                .state
                .borrow()
                .commands
                .get(&action)
                .map(|c| c.handler)
                .ok_or_else(|| format!("'{action}' is no longer registered by the game"))?;
            eng.with_world_mut(world, || {
                call(&eng, DISPATCH_COMMAND, handler, json!(args))
                    .map(|_| ())
                    .map_err(|e| format!("{action}: {e}"))
            })
        })
        .map_err(|e| format!("command '{name}': {}", e.reason()))
}

/// Registers the game's commands, the declared ones and the facts function
/// into a new engine's probe.
pub(crate) fn install(eng: &Rc<Engine>, facts: Option<u32>) -> Result<(), String> {
    let id = eng.id;
    let commands: Vec<(String, String, String)> = eng
        .state
        .borrow()
        .commands
        .iter()
        .map(|(k, v)| (k.clone(), v.usage.clone(), v.doc.clone()))
        .collect();
    let mut probe = eng.probe.borrow_mut();
    probe.set_engine_version(format!("origin-engine {}", env!("CARGO_PKG_VERSION")));
    // UI checkpoints also exist in headless runs, before a renderer attaches.
    probe.set_capture(Box::new(RuntimeCapture {
        render: eng.render.clone(),
        tier: "none".into(),
        engine: eng.id,
    }));
    // A check of timings.triangles reads the last frame's GPU counts.
    probe.set_triangle_reader(move || {
        let eng = crate::engine::engine(id).ok()?;
        read_counts(&eng);
        eng.state.try_borrow().ok().map(|st| st.frame.triangles)
    });
    // The performance record's lines for what a test run alone pays.
    probe.set_timer(Rc::new(move |part, run| {
        use crate::author::perf;
        let line = match part {
            og_probe::Part::Script => perf::SCRIPT,
            og_probe::Part::Invariants => perf::INVARIANTS,
        };
        perf::timed(id, line, run);
    }));
    // A world.restore a system asked for applies as its tick ends.
    probe.set_after_tick(Box::new(move |world| {
        crate::author::trace::after_tick(id, world);
        crate::author::perf::after_tick(id, world);
        if let Ok(eng) = engine(id) {
            crate::world::save::apply_pending(&eng, world);
        }
        // og.net's lockstep: this peer's input and the world's hash.
        crate::bind::net::after_tick(id, world);
        // The default invariants from reflection, last: they read the tick's end.
        #[cfg(not(feature = "publish"))]
        if let Ok(eng) = engine(id) {
            use crate::author::perf;
            perf::timed(id, perf::INVARIANTS, || {
                crate::engine::invariants::after_tick(&eng, world);
            });
        }
        // Seam 5 dev-only diagnostic mirrors (ChangeTick diff + 4096-entry
        // event ring buffer). Strictly outside StateScope::Sim and never
        // included in world_hash.
        #[cfg(not(feature = "publish"))]
        crate::author::seam5::after_tick(id, world);
    }));
    // A tick that would load a cell whose sub-scene's pack has not landed
    // is held; then og.net's lockstep holds it until every player's
    // input for it is in. A rollback's rewind moves the clock back, so the
    // cells the re-simulated tick loads are asked after again. Last,
    // a timeline's scene track holds it while the scene it places has a file
    // on its way (bind/timeline/stage.rs), and og.motion steps with the
    // world the tick before left, and holds the
    // tick while a GPU batch it takes has not landed (the web, which cannot
    // wait for one; a native host waits in place).
    probe.set_gate(Box::new(move |world| {
        if !crate::world::stream::cell_groups::gate(id, world) {
            return false;
        }
        let tick = world.time().tick;
        if !crate::bind::net::gate(id, world) {
            return false;
        }
        if world.time().tick != tick && !crate::world::stream::cell_groups::gate(id, world) {
            return false;
        }
        // A scene a timeline's scene track places as this tick starts,
        // while a file of it is still on its way.
        if engine(id).is_ok_and(|eng| !crate::bind::timeline::gate(&eng)) {
            return false;
        }
        engine(id).map_or(true, |eng| {
            eng.with_world_mut(world, || {
                !crate::present::barrier::motion(&eng) || crate::bind::motion::present::step(&eng)
            })
        })
    }));
    // og.WorldRestored, the tick after a restore.
    probe.set_before_tick(Box::new(move |world| {
        crate::author::trace::before_tick(id);
        crate::author::perf::before_tick(id);
        if let Ok(eng) = engine(id) {
            // A world.restore a command asked for (its step ran before this
            // tick) applies before the tick moves anything.
            crate::world::save::apply_pending(&eng, world);
            // The game's stores take what a restore between ticks left.
            crate::engine::take_restored_ui_stores(&eng, world);
            // The world the last tick left, before this one moves anything.
            crate::present::presentation::before_tick(&eng, world);
            crate::world::save::before_tick(&eng, world);
            // The modules' own, in the registry's order (BEFORE_TICK).
            for before in crate::registry::BEFORE_TICK {
                before(&eng, world);
            }
            crate::present::geometry::before_tick(&eng, world);
            if let Some(mut rs) = crate::present::presentation::tick_state(&eng, world) {
                // The models those cells placed start fading in with this
                // tick, before a system asks whether they have
                // (StreamStatus.ready, og.loading.idle).
                crate::present::presentation::cells_placed(&mut rs, world);
                crate::present::interpolate::before_tick(&mut rs, world);
            }
            // og.motion steps once a tick with the world the tick left,
            // whether or not a frame is drawn.
            eng.with_world_mut(world, || {
                if crate::present::barrier::motion(&eng) {
                    crate::bind::motion::present::step(&eng);
                }
            });
        }
    }));
    probe.set_ui(Box::new(crate::present::ui_draw::MaterialProbe {
        engine: id,
        render: eng.render.clone(),
    }));
    // describe and pick: the id pass over the extracted frame, with or
    // without a renderer.
    probe.set_scene_view(Box::new(crate::author::describe::RuntimeView {
        render: eng.render.clone(),
        engine: id,
        picked: None,
    }));
    // Source/prefab provenance and memory-only reverts; source writes are
    // explicit OXC transactions in og, never runtime filesystem mutations.
    #[cfg(not(feature = "publish"))]
    probe.set_scene_author(Box::new(crate::author::scene_save::RuntimeAuthor {
        engine: id,
    }));
    // Seam 5 read-only diagnostic providers (project/unproject, raycast/overlap/clearance,
    // ecs_diff, trace_events, ui_facts, frame_telemetry, world_semantics).
    #[cfg(not(feature = "publish"))]
    probe.set_seam5_facts(Box::new(crate::author::seam5::RuntimeSeam5Facts {
        engine: id,
    }));
    #[cfg(not(feature = "publish"))]
    probe.set_table_probe(Box::new(RuntimeTableProbe { engine: id }));
    // expect:frame: its reference, a path in the project, read through the
    // host (from disk natively; a web host has only the files it fetched).
    #[cfg(not(feature = "publish"))]
    {
        let root = eng.assets.borrow().root.clone();
        probe.set_reader(move |path| {
            match hooks()?.read_asset(&crate::world::assets::join(&root, path)) {
                crate::world::assets::Fetch::Ready(bytes) => Some(bytes),
                _ => None,
            }
        });
    }
    // The inspector takes the input over its panel (development builds).
    #[cfg(not(feature = "publish"))]
    probe.set_input_filter(Box::new(move |world, event| {
        crate::author::inspector::filter(id, world, event)
    }));
    for (name, usage, doc) in commands {
        register_one(&mut probe, id, &name, &usage, &doc)?;
    }
    // `get` answers what og.DayNight makes of the sun, as drawn (a publish
    // build has no `get`).
    #[cfg(not(feature = "publish"))]
    probe.set_derive(Box::new(move |world, entity, name, fields| {
        if let Ok(eng) = engine(id)
            && let Ok(st) = eng.state.try_borrow()
            && let Ok(rs) = eng.render.try_borrow()
        {
            crate::present::atmosphere::derive(world, &st.layouts, &rs.baked, entity, name, fields);
        }
    }));
    // `set` of a lazy record's field names it (crate::engine::lazy).
    probe.set_register(Box::new(move |world, name| {
        if let Ok(eng) = engine(id)
            && crate::engine::lazy::is_deferred(&eng, name)
        {
            let _ = crate::engine::lazy::ensure(&eng, world, name);
        }
    }));
    if facts.is_some() {
        probe.set_facts(move |world| {
            let Ok(eng) = engine(id) else {
                return Value::Null;
            };
            let Some(facts) = eng.state.borrow().facts else {
                return Value::Null;
            };
            eng.with_world_ref(world, || {
                call(&eng, DISPATCH_FACTS, facts, Value::Null).unwrap_or(Value::Null)
            })
        });
    }
    Ok(())
}

/// The host's half of a hot reload: the latest declared game, assembled into
/// a fresh world. The runtime's view of it waits in `State::reloaded` until
/// the probe has restored the old world into it ([`after_reload`]). A
/// publish build serves no `reload`.
#[cfg(not(feature = "publish"))]
struct RuntimeReloader {
    engine: u32,
}

#[cfg(not(feature = "publish"))]
impl Reloader for RuntimeReloader {
    fn rebuild(&mut self, current: &World) -> Result<Rebuilt, String> {
        let t0 = now_ms();
        let latest = DECL.with(|d| d.borrow().games.len());
        let game = latest
            .checked_sub(1)
            .ok_or("no game was declared; the bundle must export og.game(...)")?;
        let seed = current.resource::<og_core::Rng>().map(|r| r.seed()).ok();
        let eng = engine(self.engine)?;
        let (profile, project) = {
            let st = eng.state.borrow();
            (st.profile, st.project.clone())
        };
        let mut a = assemble(
            game as u32,
            seed,
            crate::engine::Mount {
                id: self.engine,
                modules: &eng.modules,
            },
            profile,
            project.as_ref(),
            Some((&eng, current)),
        )?;
        // State blocks resolve asset handles while decoding the snapshot,
        // before the rebuilt world can be committed.
        {
            let st = eng.state.borrow();
            st.anim_assets.replay(&a.anim);
            st.feel_assets.replay(&a.feel);
            for (&handle, mesh) in &st.physics_meshes {
                a.mounted
                    .physics
                    .set_mesh(handle, mesh.clone())
                    .map_err(|e| e.reason().to_string())?;
            }
            for (&handle, bytes) in &st.physics_baked {
                a.mounted
                    .physics
                    .set_baked_collider(handle, bytes)
                    .map_err(|e| e.reason().to_string())?;
            }
            for (&handle, field) in &st.physics_heightfields {
                a.mounted
                    .physics
                    .set_heightfield(handle, field.clone())
                    .map_err(|e| e.reason().to_string())?;
            }
            for (handle, tags) in crate::bind::terrain::ground::all(&eng)? {
                a.mounted.physics.set_ground(handle, Some(tags));
            }
            for (&handle, placed) in &st.physics_instances {
                a.mounted
                    .physics
                    .set_instances(handle, placed.clone())
                    .map_err(|e| e.reason().to_string())?;
            }
        }
        for (&e, kept) in &eng.render.borrow().atmo.rigs {
            a.mounted
                .physics
                .set_ragdoll_rig(og_ecs::Entity::from_bits(e), kept.physics_rig())
                .map_err(|e| e.reason().to_string())?;
        }
        a.probe = None;
        let world = std::mem::replace(
            &mut a.world,
            World::new(&og_ecs::WorldDesc::default()).map_err(|e| e.reason().to_string())?,
        );
        eng.state.borrow_mut().reloaded = Some(Box::new(a));
        Ok(Rebuilt {
            world,
            ms: now_ms() - t0,
        })
    }
}

#[cfg(not(feature = "publish"))]
pub(crate) fn set_reloader(eng: &Rc<Engine>) {
    eng.probe
        .borrow_mut()
        .set_reloader(Box::new(RuntimeReloader { engine: eng.id }));
}

/// After a reload: the runtime takes the rebuilt bundle's view (layouts,
/// systems, commands, facts) when the probe swapped the world, and drops it
/// when the probe kept the old bundle.
pub(crate) fn after_reload(eng: &Engine, swapped: bool) -> Result<(), String> {
    crate::bind::agents::after_reload(eng.id, swapped);
    if swapped && let Ok(mut rs) = eng.render.try_borrow_mut() {
        rs.interp.forget();
        rs.motion.forget();
    }
    let Some(a) = eng.state.borrow_mut().reloaded.take() else {
        return Ok(());
    };
    if !swapped {
        return Ok(());
    }
    let new_commands: Vec<(String, String, String)> = {
        let st = eng.state.borrow();
        a.commands
            .iter()
            .filter(|(k, _)| !st.commands.contains_key(*k))
            .map(|(k, v)| (k.clone(), v.usage.clone(), v.doc.clone()))
            .collect()
    };
    {
        let mut st = eng.state.borrow_mut();
        crate::engine::bump_layout_epoch();
        st.layouts = a.layouts;
        st.id_by_name = a
            .names_by_id
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), og_ecs::SchemaId::from_index(i as u32)))
            .collect();
        st.names_by_id = a.names_by_id;
        st.deferred = a.deferred;
        st.resources = a.resources;
        st.systems = a.systems;
        st.commands = a.commands;
        st.facts = a.game.facts;
        st.go = a.game.go;
        st.play = a.game.play;
        st.save_version = a.game.save_version;
        st.warnings.extend(a.warnings);
        st.physics = Some(a.mounted.physics.clone());
        st.actions = Some(a.mounted.actions.clone());
        st.input_router = Some(a.mounted.input_router.clone());
        st.anim = Some(a.anim.clone());
        st.feel = Some(a.feel.clone());
    }
    og_audio::publish_link(eng.id, a.mounted.audio.clone());
    if let Ok(mut probe) = eng.probe.try_borrow_mut() {
        for (name, usage, doc) in new_commands {
            let _ = register_one(&mut probe, eng.id, &name, &usage, &doc);
        }
        probe.set_ui(Box::new(crate::present::ui_draw::MaterialProbe {
            engine: eng.id,
            render: eng.render.clone(),
        }));
    }
    let (camera, settings, draw) = extract_layouts(eng);
    let mut rs = eng.render.borrow_mut();
    rs.camera = camera;
    rs.settings = settings;
    rs.draw = draw;
    rs.fx.anim = Some(a.anim.clone());
    rs.camera_presentation = a.feel.camera_presentation.clone();
    rs.feel.feel = Some((a.feel.clone(), a.feel_records.clone()));
    drop(rs);
    refresh_assets(eng, true, &mut Vec::new());
    crate::engine::run_ui_registration(eng, a.game.ui_setup)
}

/// What a re-cook changed, applied in place: `og dev` cooks an asset edit
/// before it rebuilds the bundle. Each bundle's manifest is read again; a
/// model whose cooked output changed loads again under the handle it had;
/// a timeline plays its edit from the time it had; a UI document or style
/// whose cooked output changed applies in place, the UI's state kept.
/// `fresh_ui`: the UI is a hot reload's new one. Each
/// step's time goes to `laps`.
fn refresh_assets(eng: &Engine, fresh_ui: bool, laps: &mut Vec<(&'static str, f64)>) {
    let mut t = now_ms();
    let mut lap = |laps: &mut Vec<(&'static str, f64)>, name| {
        let now = now_ms();
        laps.push((name, now - t));
        t = now;
    };
    let (_, failed) = crate::world::assets::refresh(eng);
    eng.state.borrow_mut().warnings.extend(failed);
    lap(laps, "manifests");
    if let Err(error) = crate::bind::i18n::refresh(eng) {
        eng.state
            .borrow_mut()
            .warnings
            .push(format!("i18n refresh: {error}"));
    }
    let failed = crate::present::ui_draw::refresh(eng);
    eng.state.borrow_mut().warnings.extend(failed);
    let failed = crate::bind::video::refresh(eng);
    eng.state.borrow_mut().warnings.extend(failed);
    let failed = crate::bind::story::refresh(eng);
    eng.state.borrow_mut().warnings.extend(failed);
    let failed = crate::bind::timeline::refresh(eng);
    eng.state.borrow_mut().warnings.extend(failed);
    let failed = crate::bind::flow::refresh(eng);
    eng.state.borrow_mut().warnings.extend(failed);
    lap(laps, "materials");
    let failed = crate::bind::modules::docs::refresh(eng, fresh_ui, laps);
    eng.state.borrow_mut().warnings.extend(failed);
}

/// A development build's asset refresh without a hot reload: when a re-cook
/// changed only assets (a UI document, a style, the default style, a
/// texture), the world, the bundle's code and the UI stay and only what
/// the cooked outputs changed is read again ([`refresh_assets`]). The UI
/// gallery's live edits take this path; a code change still needs the
/// probe's `reload`. Answers `{ ms, steps: { <step>: ms }, warnings }`.
#[cfg(not(feature = "publish"))]
pub fn dev_refresh(engine: u32) -> Result<crate::host::wire::HostDevRefresh, String> {
    let eng = crate::engine::engine(engine)?;
    let t0 = now_ms();
    let before = eng.state.borrow().warnings.len();
    let mut laps = Vec::new();
    refresh_assets(&eng, false, &mut laps);
    let warnings: Vec<String> = eng.state.borrow().warnings[before..].to_vec();
    let steps = laps
        .into_iter()
        .map(|(name, ms)| (name.to_string(), (ms * 10.0).round() / 10.0))
        .collect();
    Ok(crate::host::wire::HostDevRefresh {
        ms: ((now_ms() - t0) * 10.0).round() / 10.0,
        steps,
        warnings,
    })
}

/// Direct in-process probe invocation with the runtime's additions to `hello`
/// (IDL `Hello.modules`) and zero JSON-RPC 2.0 `String` round-tripping.
/// Returns the result value (or RPC error) and whether a reload swapped the world.
pub(crate) fn invoke_value(
    probe: &mut Probe,
    world: &mut World,
    method: &str,
    params: &Value,
) -> (Result<Value, og_probe::rpc::RpcError>, bool) {
    let answered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        probe.invoke(world, method, params)
    }));
    let mut res = match answered {
        Ok(r) => r,
        Err(panic) => {
            let detail = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("unknown fault");
            Err(og_probe::rpc::RpcError {
                code: og_probe::rpc::INTERNAL_ERROR,
                message: format!("{method} failed: {detail}"),
            })
        }
    };
    let swapped = method == "reload" && res.as_ref().is_ok_and(Value::is_object);
    if method == "hello"
        && let Ok(Value::Object(map)) = &mut res
    {
        map.insert("modules".into(), json!(modules()));
    }
    (res, swapped)
}

/// Attaches (or detaches) the backend and the probe's capture hook.
pub(crate) fn attach(eng: &Engine, backend: Option<Box<dyn crate::RenderBackend>>) {
    let tier = backend.as_ref().map(|b| b.tier());
    {
        let mut rs = eng.render.borrow_mut();
        rs.backend = backend;
        let (_, _, layouts) = extract_layouts(eng);
        rs.draw = layouts;
    }
    if let (Some(tier), Ok(mut probe)) = (tier, eng.probe.try_borrow_mut()) {
        probe.set_capture(Box::new(RuntimeCapture {
            render: eng.render.clone(),
            tier,
            engine: eng.id,
        }));
    }
}

/// The canonical optional WASM capability names declared in `manifest.json`.
pub(crate) fn modules() -> Vec<String> {
    ["physics3d", "nav", "procgen", "story", "motion", "av1"]
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// Resolve the function while the host hooks are still on this thread.
/// Only a function pointer crosses into the render worker.
pub(crate) fn render_clock() -> fn() -> f64 {
    hooks().and_then(|h| h.render_clock()).unwrap_or(now_ms)
}

/// The wall clock, for timings only.
pub(crate) fn now_ms() -> f64 {
    hooks().map_or(0.0, |h| h.now_ms())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn render_clock_uses_host_epoch_without_sharing_hooks() {
    use crate::{Dispatch, Fetch, Hooks, set_hooks};
    use std::rc::Rc;

    struct Clock;
    impl Hooks for Clock {
        fn dispatch(&self, _: &Dispatch) -> Result<serde_json::Value, String> {
            unreachable!()
        }
        fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
            Fetch::Failed(path.into())
        }
        fn now_ms(&self) -> f64 {
            123.5
        }
        fn render_clock(&self) -> Option<fn() -> f64> {
            Some(|| 123.5)
        }
    }

    set_hooks(Rc::new(Clock));
    let clock = render_clock();
    let sample = std::thread::spawn(move || {
        assert!(hooks().is_none());
        clock()
    });
    assert_eq!(sample.join().unwrap(), now_ms());
}
