//! What the frame is presented at, and what survives the device: the
//! render scale (the 3D scene drawn at a fraction of the output and scaled
//! up to it, the UI at the output's own size), the device's loss and the
//! renderer made again on a new one, and the GPU memory the renderer holds.
//!
//! A lost device (`GPUDevice.lost` on the web: iOS Safari after the page
//! was in the background or under memory pressure; a driver reset or out
//! of memory natively) is noticed by the device-lost callback;
//! [`Renderer::render`] refuses every frame after it with
//! [`RenderError::DeviceLost`] instead of drawing on a dead device, and
//! [`Renderer::recreate`] makes a renderer on a new device from the same
//! [`RenderDesc`] at the current size and presentation. Nothing else is
//! needed: the [`RenderScene`] holds every mesh, texture, material and font
//! as the CPU data it was added from, and a new renderer uploads all of it
//! on its first frame, as the first renderer did. What lived only on the
//! GPU starts over: the adapted exposure (metered again), TAA's history,
//! GPU particles, and render targets until their views draw again.
//!
//! A device given up because it refused the engine's own work (a wgpu error)
//! is replaced once: the scene is the same, so a new device that refuses its
//! first frame too would refuse every one, and [`Successor::make`] says so.

use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The render scale's bounds ([`Renderer::set_render_scale`]).
pub const MIN_RENDER_SCALE: f32 = 0.5;
pub const MAX_RENDER_SCALE: f32 = 2.0;

/// Why the device was lost, once it was: set by the device-lost callback
/// (any thread), read by the renderer with a lock-free atomic fast path.
#[derive(Clone, Default)]
pub(crate) struct LostFlag(Arc<(AtomicBool, Mutex<Option<Loss>>)>);

#[derive(Clone)]
struct Loss {
    why: String,
    /// The device refused the engine's work, rather than going away itself.
    refused: bool,
}

impl LostFlag {
    fn set(&self, why: String, refused: bool) {
        if let Ok(mut l) = self.0.1.lock() {
            l.get_or_insert(Loss { why, refused });
        }
        self.0.0.store(true, Ordering::Release);
    }

    fn get(&self) -> Option<Loss> {
        if !self.0.0.load(Ordering::Acquire) {
            return None;
        }
        self.0.1.lock().ok().and_then(|l| l.clone())
    }

    /// Watches `device`: its loss sets the flag. Natively the device's
    /// errors still panic as wgpu's own handler does (init.rs: a broken
    /// frame fails loudly), except once the device is lost, when every
    /// call on it fails and the next frame is refused instead.
    pub(crate) fn watch(device: &wgpu::Device) -> LostFlag {
        let flag = LostFlag::default();
        let lost = flag.clone();
        device.set_device_lost_callback(move |reason, message| {
            let why = match reason {
                wgpu::DeviceLostReason::Destroyed => "destroyed",
                wgpu::DeviceLostReason::Unknown => "lost",
            };
            let why = if message.is_empty() {
                why.to_string()
            } else {
                format!("{why}: {message}")
            };
            lost.set(why, false);
        });
        #[cfg(not(target_arch = "wasm32"))]
        {
            let lost = flag.clone();
            device.on_uncaptured_error(Arc::new(move |e| {
                if lost.get().is_some() {
                    log::warn!("og-render: on a lost device: {e}");
                } else {
                    match &e {
                        wgpu::Error::Validation { .. } if cfg!(debug_assertions) => {
                            panic!("wgpu error: {e}\n");
                        }
                        _ => {
                            log::error!("og-render: uncaptured wgpu error: {e}");
                            lost.set(e.to_string(), true);
                        }
                    }
                }
            }));
        }
        flag
    }
}

/// The GPU memory a renderer holds, in bytes, counted from what it created
/// and still keeps (each entry's size as allocated, without the driver's
/// alignment and padding).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpuMemory {
    /// The scene's textures (every level, as uploaded: RGBA8 with its
    /// generated chain, or the encoded levels), texture arrays,
    /// environment maps, palettes, colour LUTs, the image-based light and
    /// the terrains' resident tiles, grass light grids and data textures.
    pub textures: u64,
    /// Vertex and index buffers of the scene's meshes (both encodings
    /// where a compact mesh keeps its f32 vertices too) and their skins.
    pub meshes: u64,
    /// Textures drawn into: the scene's render targets
    /// (`RenderScene::add_render_target`), the frame graph's targets at
    /// the scene's size (render scale included), the output, TAA's
    /// history, the shadow maps, the transmission copy, the UI's backdrop source,
    /// the reflection probes' faces and the volumetric fog's froxels.
    pub render_targets: u64,
    /// The renderer's own buffers: instances, uniforms, light tables and grass caches.
    pub buffers: u64,
    /// Subset of textures: live crowd atlases, including all mip levels.
    pub crowd_atlases: u64,
    /// Subset of render targets: shared crowd bake attachments.
    pub crowd_workspace: u64,
    /// The same bytes by what they are for, the largest first.
    pub parts: Vec<(&'static str, u64)>,
}

impl GpuMemory {
    /// Every category together.
    pub fn total(&self) -> u64 {
        self.textures + self.meshes + self.render_targets + self.buffers
    }
}

/// What a renderer on a new device is made from ([`Renderer::successor`]).
#[derive(Clone, Copy, Debug)]
pub struct Successor {
    desc: RenderDesc,
    render_scale: f32,
    clock: Option<fn() -> f64>,
    gpu_pass_timing: bool,
    keep_frame: bool,
    texture_slots: usize,
    mesh_slots: usize,
    /// The old device refused the engine's work.
    refused: bool,
    /// It did so in its first frame, as the device before it had.
    hopeless: bool,
}

impl Successor {
    /// The new device's texture encodings chosen with `compression`
    /// instead of the old description's (a test hook: a device that comes
    /// back taking other encodings than the lost one, as a browser may).
    pub fn with_texture_compression(mut self, compression: crate::TextureCompression) -> Successor {
        self.desc.texture_compression = compression;
        self
    }

    /// The new renderer: `surface`, with the instance it was created from,
    /// is the canvas's or window's again (a surface is configured for one
    /// device); `None` makes a headless renderer. Its first frame uploads
    /// the whole scene again. The device may come back with other texture
    /// encodings ([`RenderInfo::texture_formats`]): a host that transcoded
    /// textures for the old one checks.
    pub async fn make(
        self,
        surface: Option<(&wgpu::Instance, wgpu::Surface<'static>)>,
    ) -> Result<Renderer, RenderError> {
        if self.hopeless {
            return Err(RenderError::NoDevice(
                "the last two refused to draw this scene, so a third would too".into(),
            ));
        }
        let mut result = match surface {
            Some((instance, surface)) => {
                Box::pin(Renderer::with_surface(&self.desc, instance, surface)).await
            }
            None => Box::pin(Renderer::new(&self.desc)).await,
        };
        // Keep the large renderer in its result: unwrap/rewrap temporaries
        // otherwise exhaust a default debug thread's stack while polling init.
        if let Ok(renderer) = &mut result {
            renderer.render_scale = self.render_scale;
            renderer.restoring_slots = self.texture_slots;
            renderer.restoring_mesh_slots = self.mesh_slots;
            renderer.after_refusal = self.refused;
            renderer.set_pass_clock(self.clock, self.gpu_pass_timing);
            if self.keep_frame {
                let _ = renderer.set_keep_frame(true);
            }
        }
        result
    }
}

impl Renderer {
    /// Draws the 3D scene at `scale` times the output's size from the next
    /// frame on, scaled to the output by the last post pass (bilinear;
    /// below 1 it is softer and cheaper, above 1 it supersamples), or under
    /// TAA (or SMAA T2x, which resolves as TAA then) below 1 by TAA itself
    /// (temporal upscaling: the jitter walks the scene's samples over every
    /// output pixel, and TAA and every pass after it run at the output's
    /// size); the UI,
    /// the overlay and text over the frame stay at the output's size.
    /// Within [`MIN_RENDER_SCALE`] and [`MAX_RENDER_SCALE`] (not finite:
    /// 1), each side within 1 and the device's largest texture. A
    /// stylisation pixel grid ([`Stylise::pixel`](crate::Stylise::pixel))
    /// sets the scene's size itself and this is not applied under it.
    /// Changing it remakes the frame graph's targets and starts TAA's
    /// history over, as a resize does, except from one scale below 1 to
    /// another under TAA, where the output-sized history is kept (dynamic
    /// resolution without a reset).
    pub fn set_render_scale(&mut self, scale: f32) {
        self.render_scale = if scale.is_finite() {
            scale.clamp(MIN_RENDER_SCALE, MAX_RENDER_SCALE)
        } else {
            1.0
        };
    }

    /// The render scale ([`Renderer::set_render_scale`]).
    pub fn render_scale(&self) -> f32 {
        self.render_scale
    }

    /// The size the scene was drawn at in the last frame (the output's at
    /// render scale 1 without a pixel grid).
    pub fn scene_size_drawn(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Why the device was lost (`destroyed: …` or `lost: …`), once it was;
    /// [`Renderer::render`] refuses every frame from then on
    /// ([`RenderError::DeviceLost`]) and the host makes a new renderer
    /// ([`Renderer::recreate`]).
    pub fn lost(&self) -> Option<String> {
        self.lost.get().map(|l| l.why)
    }

    /// The web's frames the GPU has not finished (none on a lost device,
    /// which finishes nothing). The host's harness frame answers once one
    /// is left, the bound a native offscreen draw keeps by waiting for
    /// frame N-2 (`draw_frame`), and its display frame is put off while
    /// several are.
    #[cfg(target_arch = "wasm32")]
    pub fn frames_in_flight(&mut self) -> usize {
        if self.lost().is_some() {
            self.submitted.clear();
        }
        while self
            .submitted
            .front()
            .is_some_and(|d| d.load(std::sync::atomic::Ordering::Relaxed))
        {
            self.submitted.pop_front();
        }
        self.submitted.len()
    }

    /// A test hook for device loss: destroys the device, as a GPU reset or
    /// the browser losing it would, and (natively) polls it so the
    /// device-lost callback has run when this returns. Mark it immediately:
    /// on the web the browser reports the loss a moment later.
    pub fn lose_device(&self) {
        #[cfg(target_arch = "wasm32")]
        self.lost.set("destroyed".into(), false);
        self.device.destroy();
        #[cfg(not(target_arch = "wasm32"))]
        let _ = crate::traffic::poll(&self.device, wgpu::PollType::Poll);
    }

    /// Compute clients must stop submitting while the host replaces a lost device.
    pub fn compute(&self) -> Option<(wgpu::Device, wgpu::Queue)> {
        self.lost()
            .is_none()
            .then(|| (self.device.clone(), self.queue.clone()))
    }

    /// What a renderer like this one on a new device is made from
    /// ([`Successor::make`]): the same [`RenderDesc`] at the output's
    /// current size, with this one's render scale, clock and frame
    /// keeping. Plain data, so a host can make the new renderer in a task
    /// of its own (the web's device is asked for asynchronously).
    /// On a lost Vulkan device this also releases the window for reuse.
    pub fn successor(&mut self) -> Successor {
        let loss = self.lost.get();
        // A Vulkan swapchain can still own the window after device loss.
        // Drop the reserved image, then the surface, before the host
        // creates a new swapchain for the same window.
        if loss.is_some() && self.info.backend == wgpu::Backend::Vulkan {
            self.pending_surface = None;
            self.surface = None;
        }
        let refused = loss.is_some_and(|l| l.refused);
        Successor {
            desc: RenderDesc {
                width: self.out_width,
                height: self.out_height,
                ..self.desc
            },
            render_scale: self.render_scale,
            clock: self.timing.clock,
            gpu_pass_timing: self.gpu_pass_timing,
            keep_frame: self.keep_frame,
            texture_slots: self.rw.cache.textures.len().max(self.restoring_slots),
            mesh_slots: self.rw.cache.meshes.len().max(self.restoring_mesh_slots),
            refused,
            hopeless: refused && self.after_refusal && self.temporal.frame_index <= 1,
        }
    }

    /// [`Renderer::successor`] made at once: `surface` (with the instance
    /// it came from) for a canvas or window, `None` for a headless one.
    pub async fn recreate(
        &mut self,
        surface: Option<(&wgpu::Instance, wgpu::Surface<'static>)>,
    ) -> Result<Renderer, RenderError> {
        self.successor().make(surface).await
    }

    /// The GPU memory this renderer holds now ([`GpuMemory`]).
    pub fn gpu_memory(&self) -> GpuMemory {
        let (targets, textures): (Vec<&GpuTexture>, Vec<&GpuTexture>) =
            self.rw.cache.textures.iter().partition(|t| t.target);
        let mesh_bytes = |m: &GpuMesh| {
            m.pooled
                .map_or_else(|| if m.full { m.vertices.size() } else { 0 }, |_| 0)
                + m.pooled_positions.map_or_else(
                    || {
                        if m.has_positions {
                            m.positions.size()
                        } else {
                            0
                        }
                    },
                    |_| 0,
                )
                + m.pooled_indices.map_or_else(
                    || {
                        if m.index_count > 0 {
                            m.indices.size()
                        } else {
                            0
                        }
                    },
                    |_| 0,
                )
                + m.compact.as_ref().map_or(0, |(b, _)| b.size())
                + m.scattered.as_ref().map_or(0, crate::Scattered::bytes)
        };
        let cache = &self.rw.cache;
        let visibility = &self.rw.visibility;
        let [vertices, positions, indices] = cache
            .mesh_allocator
            .as_ref()
            .map_or([0; 3], crate::MeshAllocator::bytes);
        let other_meshes = cache.meshes.iter().map(mesh_bytes).sum::<u64>()
            + (cache.surfaces.iter().flatten())
                .map(surface::SurfaceMesh::bytes)
                .sum::<u64>()
            + (cache.strands.iter().flatten())
                .map(strands::StrandMesh::bytes)
                .sum::<u64>()
            + (self.world.strands.as_ref()).map_or(0, strands::StrandPipelines::bytes)
            + (cache.garments.values())
                .map(crate::garment_gpu::Mesh::bytes)
                .sum::<u64>()
            + (self.world.visual_fluids.as_ref())
                .map_or(0, crate::visual_fluid::VisualFluids::bytes)
            + (cache.skins.iter().flatten())
                .map(wgpu::Buffer::size)
                .sum::<u64>();
        let meshlet = visibility.meshlet.as_ref();
        let meshes = [
            ("mesh vertices", vertices),
            ("mesh positions", positions),
            ("mesh indices", indices),
            (
                "mesh clusters",
                meshlet.map_or(0, meshlet_gpu::MeshletGpu::pool_bytes),
            ),
            ("other meshes", other_meshes),
        ];
        let persistent = &self.temporal.persistent;
        let history = (persistent.history.iter())
            .chain(persistent.smaa_history.iter())
            .flatten()
            .map(view_bytes)
            .sum::<u64>()
            + (persistent.taa_depth.as_ref()).map_or(0, |(_, v)| view_bytes(v))
            + self.post.fsr.bytes();
        let grass = (self.world.grass.get())
            .map(|g| g.memory())
            .unwrap_or_default();
        let crowd = (self.world.crowd_impostors.as_ref())
            .map(|c| c.memory())
            .unwrap_or_default();
        let kept_shadows = (self.shadows.shadow_cache_maps.iter().flatten())
            .map(|k| view_bytes(&k.view))
            .sum();
        let render_targets = [
            (
                "scene render targets",
                targets.iter().map(|t| t.bytes).sum::<u64>(),
            ),
            (
                "frame targets",
                texture_bytes(&persistent.offscreen)
                    + self.graph.target_bytes()
                    + (self.transmission.as_ref()).map_or(0, |(t, ..)| texture_bytes(t))
                    + self.glass_targets.as_ref().map_or(0, |g| g.bytes()),
            ),
            ("temporal history", history),
            ("screen reflections", self.ssr.bytes()),
            ("shadow maps", texture_bytes(&self.shadows.atlas.texture)),
            ("kept shadows", kept_shadows),
            (
                "probes",
                self.probes.bytes()
                    + self.sky.sky_capture.as_ref().map_or(0, |c| c.bytes())
                    + self.gi_probes.as_ref().map_or(0, |g| g.bytes())
                    + self.lights.field.bytes(),
            ),
            ("fog and air", self.volumetric.bytes() + self.aerial.bytes()),
            ("crowd bakes", crowd.render_targets),
        ];
        let textures = [
            (
                "scene textures",
                textures.iter().map(|t| t.bytes).sum::<u64>() + self.asset_bytes(),
            ),
            ("material packs", cache.packs.values().map(view_bytes).sum()),
            (
                "light maps",
                self.lights.ibl.bytes()
                    + self.lights.reflections.bytes()
                    + self.lights.decal_atlas.as_ref().map_or(0, |a| a.bytes()),
            ),
            ("terrain", self.world.terrain.get().map_or(0, |t| t.bytes())),
            ("crowd atlases", crowd.textures),
            ("grass textures", grass.textures),
        ];
        let frame_buffers = [
            &self.lights.frame_buffer,
            &self.lights.ltc,
            &self.shadows.shadow_buffer,
            &self.lights.fx_buffer,
            &self.sprite.sprite_fx_buffer,
            &self.rw.instances.skinned_buffer,
            &self.rw.instances.prev_instance_buffer,
            &self.strips.ribbon_buffer,
            &self.rw.instances.instance_buffer,
            &self.sprite.sprite_buffer,
        ]
        .into_iter()
        .chain(std::iter::once(&self.lights.light_tables))
        .chain(&self.reflections.reflection_buffer)
        .chain(&self.reflections.reflection_fx_buffer)
        .chain(&self.reflections.reflection_light_tables)
        .map(wgpu::Buffer::size)
        .sum::<u64>();
        let scatter = self.world.scatter.get();
        let [pool, lists, items, draws] = scatter
            .and_then(|s| s.cull.as_ref())
            .map_or([0; 4], |c| c.memory());
        let buffers = [
            ("scatter chunks", pool),
            ("scatter lists", lists),
            ("scatter items", items),
            ("scatter draws and counts", draws),
            (
                "scatter placement",
                scatter.map_or(0, |s| s.placement_bytes()),
            ),
            ("frame buffers", frame_buffers + crowd.buffers),
            (
                "culling",
                visibility.gpu_cull.as_ref().map_or(0, |c| c.bytes()),
            ),
            (
                "cluster lists",
                meshlet.map_or(0, meshlet_gpu::MeshletGpu::list_bytes),
            ),
            ("transparency", self.oit.bytes()),
            ("grass", grass.buffers),
        ];
        let sum = |parts: &[(&str, u64)]| parts.iter().map(|p| p.1).sum();
        let mut memory = GpuMemory {
            textures: sum(&textures),
            meshes: sum(&meshes),
            render_targets: sum(&render_targets),
            buffers: sum(&buffers),
            crowd_atlases: crowd.crowd_atlases,
            crowd_workspace: crowd.crowd_workspace,
            parts: Vec::new(),
        };
        memory.parts.extend(textures);
        memory.parts.extend(meshes);
        memory.parts.extend(render_targets);
        memory.parts.extend(buffers);
        memory.parts.retain(|p| p.1 > 0);
        memory.parts.sort_by_key(|p| std::cmp::Reverse(p.1));
        memory
    }
}

#[cfg(test)]
mod tests {
    use crate::{RenderDesc, RenderScene, RenderTarget, Renderer};

    #[test]
    #[ignore = "requires GPU"]
    fn a_scene_two_devices_refuse_in_a_row_gets_no_third() {
        let scene = RenderScene::new();
        let refuse = |r: &Renderer| r.lost.set("Validation Error".into(), true);
        let draw = |r: &mut Renderer| r.render(&scene, &RenderTarget::Offscreen).map(|_| ());
        let mut first = Renderer::new_blocking(&RenderDesc::default()).unwrap();
        draw(&mut first).unwrap();
        refuse(&first);

        // One that drew on for a while met something new: replaced again.
        let mut second = first.recreate_blocking().unwrap();
        draw(&mut second).unwrap();
        draw(&mut second).unwrap();
        refuse(&second);
        let mut third = second.recreate_blocking().unwrap();

        // One lost by itself is replaced however soon.
        draw(&mut third).unwrap();
        third.lose_device();
        let mut fourth = third.recreate_blocking().unwrap();
        refuse(&fourth);

        let mut fifth = fourth.recreate_blocking().unwrap();
        draw(&mut fifth).unwrap();
        refuse(&fifth);
        assert!(fifth.recreate_blocking().is_err());
    }
}
