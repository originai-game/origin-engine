//! The frame's bind groups (the bind phase): the environment's frame and
//! sky groups, the probes' groups (per active probe, per due face, and with
//! OIT's arena), the effect groups, the physical pipelines' group, and the
//! particles' and metaballs' groups. Built from the renderer's state after
//! every upload; nothing here writes the queue. The planar reflections',
//! the views' and the due probe faces' own groups are their passes' bind
//! steps.

use super::*;

pub(super) struct BindFrameInputs<'a> {
    pub batches: &'a [Batch],
    pub oit_mode: Option<oit::Oit>,
    pub probe_frame: &'a probes::ProbeFrame,
    pub skinned_visible: &'a [Batch],
    pub ao_target: bool,
    pub contact: bool,
    pub transmission_view: Option<(&'a wgpu::TextureView, &'a mips::MipChain)>,
    pub particle_frame: &'a particles_gpu::ParticleFrame,
}

pub(super) struct BindFrameOutputs<'a> {
    pub frame_bind_group: &'a wgpu::BindGroup,
    pub sky_group: &'a wgpu::BindGroup,
    pub probe_groups: Vec<wgpu::BindGroup>,
    pub oit_probe_groups: Vec<wgpu::BindGroup>,
    pub face_groups: Vec<wgpu::BindGroup>,
    pub oit_frame_group: Option<wgpu::BindGroup>,
    pub fx_group: &'a wgpu::BindGroup,
    pub prepass_fx_group: &'a wgpu::BindGroup,
    pub sprite_fx_group: &'a wgpu::BindGroup,
    pub glow_fx_group: &'a wgpu::BindGroup,
    pub physical_fx_group: Option<wgpu::BindGroup>,
    pub backface_fx_group: Option<wgpu::BindGroup>,
    pub scene_depth: &'a wgpu::TextureView,
    pub particle_group: Option<wgpu::BindGroup>,
    pub half_particle_group: Option<wgpu::BindGroup>,
    pub metaball_groups: Vec<wgpu::BindGroup>,
    pub fx_lean: Option<&'a wgpu::BindGroup>,
}

impl Renderer {
    /// Builds the frame's bind groups.
    #[allow(clippy::too_many_lines)]
    pub(super) fn bind_frame<'a>(
        &'a self,
        BindFrameInputs {
            batches,
            oit_mode,
            probe_frame,
            skinned_visible,
            ao_target,
            contact,
            transmission_view,
            particle_frame,
        }: BindFrameInputs<'a>,
    ) -> BindFrameOutputs<'a> {
        let (_, frame_bind_group, sky_group, _) = self
            .lights
            .environment
            .as_ref()
            .expect("environment generated above");
        // The probes' frame groups (`probes.rs`): per active probe, the
        // environment's prefiltered cube and the probe's in place of the
        // irradiance and prefiltered cubes; per due capture face, the
        // frame's own cubes under the face camera's uniform.
        // With the linked lists (oit.rs) the OIT pass binds the frame's and
        // its probes' groups again with the arena at binding 13. Each is
        // made once and kept while what it binds is the same
        // (`Lights::frame_groups`).
        let oit_arena = self
            .oit
            .frame_list_layout
            .as_ref()
            .zip(self.oit.arena.as_ref())
            .filter(|_| oit_mode.is_some_and(oit::Oit::arena));
        let (probe_groups, face_groups, oit_frame_group, oit_probe_groups) = {
            let ibl = self.lights.ibl.views();
            // The reflections' read (frame.wgsl ssr_tex), whose rows the
            // uniforms switch: on in the main camera's and its probes'.
            let ssr_view = self.ssr.frame_view();
            let lights = &self.lights.light_tables;
            let group_in = |layout: &wgpu::BindGroupLayout,
                            arena: Option<&wgpu::Buffer>,
                            label: &str,
                            uniform: wgpu::BindingResource,
                            a: &wgpu::TextureView,
                            b: &wgpu::TextureView| {
                let wgpu::BindingResource::Buffer(at) = &uniform else {
                    unreachable!("a frame uniform is a buffer binding")
                };
                let key = (
                    frame_bind_group.clone(),
                    layout.clone(),
                    (at.buffer.clone(), at.offset),
                    [
                        a,
                        b,
                        ssr_view,
                        &self.sky.cloud_shadow.view,
                        &self.shadows.cascade_map.array_view,
                        &self.shadows.local_map.array_view,
                    ]
                    .map(Clone::clone),
                    [
                        lights,
                        &self.lights.lightmaps.probe_buffer,
                        &self.lights.caustic_grid,
                    ]
                    .map(Clone::clone),
                    arena.cloned(),
                );
                let mut groups = self.lights.frame_groups.borrow_mut();
                let group = groups.get_or_insert_with(key, || {
                    let mut entries = self.frame_entries(FrameGroupParts {
                        uniform,
                        lights,
                        cubes: [a, b],
                        ssr: ssr_view,
                    });
                    entries.extend(arena.map(|a| a.as_entire_binding()));
                    bind_group(&self.device, label, layout, &entries)
                });
                group.clone()
            };
            let oit_frame_group = oit_arena.map(|(layout, arena)| {
                group_in(
                    layout,
                    Some(&arena.buffer),
                    "frame (oit lists)",
                    self.lights.frame_buffer.as_entire_binding(),
                    &ibl.irradiance,
                    &ibl.prefiltered,
                )
            });
            let mut oit_probe_groups: Vec<wgpu::BindGroup> = Vec::new();
            let group = |k: usize, a: &wgpu::TextureView, b: &wgpu::TextureView| {
                group_in(
                    &self.frame_layout,
                    None,
                    "frame (reflection probe)",
                    self.probes.binding(k),
                    a,
                    b,
                )
            };
            let probe_groups: Vec<wgpu::BindGroup> = probe_frame.active[..probe_frame.sampled]
                .iter()
                .enumerate()
                .map(|(k, (p, slot))| {
                    let view = match (slot, p.baked) {
                        (Some(s), _) => &self.probes.slots[*s].view,
                        (None, Some(h)) => {
                            &self.cache.environment_maps[h.index()]
                                .as_ref()
                                .expect("a loaded map (Probes::prepare)")
                                .view
                        }
                        (None, None) => unreachable!("a probe without a slot is baked"),
                    };
                    if let Some((layout, arena)) = oit_arena {
                        oit_probe_groups.push(group_in(
                            layout,
                            Some(&arena.buffer),
                            "frame (reflection probe, oit lists)",
                            self.probes.binding(k),
                            &ibl.prefiltered,
                            view,
                        ));
                    }
                    group(k, &ibl.prefiltered, view)
                })
                .collect();
            let first = probe_frame.active.len();
            let face_groups: Vec<wgpu::BindGroup> = (0..6 * probe_frame.due.len())
                .map(|j| group(first + j, &ibl.irradiance, &ibl.prefiltered))
                .collect();
            (probe_groups, face_groups, oit_frame_group, oit_probe_groups)
        };
        let groups = self.lights.fx_groups.as_ref().expect("made above");
        let (fx_group, prepass_fx_group, sprite_fx_group, glow_fx_group) =
            (&groups.fx, &groups.prepass_fx, &groups.sprite, &groups.glow);
        // The physical pipelines' effect group: the same plus the scene copy
        // (a placeholder in a frame without transmission).
        let physical_group = |exits: Option<&wgpu::TextureView>| {
            self.lit.physical.as_ref().and_then(|p| {
                batches
                    .iter()
                    .chain(skinned_visible)
                    .any(|b| b.physical)
                    .then(|| {
                        let atlas_view = self.decal_atlas_view();
                        let ao_view = if ao_target || contact {
                            self.graph.view("ao")
                        } else {
                            &self.post.white_ao
                        };
                        let copy = transmission_view.map_or(&self.post.white, |(v, _)| v);
                        let exits = exits.unwrap_or(&p.empty_exits);
                        let key = (
                            [ao_view, atlas_view, copy, exits].map(Clone::clone),
                            self.lights.fx_buffer.clone(),
                            self.lights.decal_buffers.generation,
                        );
                        let mut made = p.fx_groups.lock().expect("physical fx groups");
                        if let Some((_, g)) = made.iter().find(|(k, _)| *k == key) {
                            return g.clone();
                        }
                        let resources = [
                            self.lights.fx_buffer.as_entire_binding(),
                            wgpu::BindingResource::TextureView(ao_view),
                            wgpu::BindingResource::TextureView(atlas_view),
                            wgpu::BindingResource::Sampler(&self.trilinear_sampler),
                            wgpu::BindingResource::TextureView(copy),
                        ];
                        let mut entries: Vec<_> = resources
                            .iter()
                            .enumerate()
                            .map(|(i, resource)| wgpu::BindGroupEntry {
                                binding: i as u32,
                                resource: resource.clone(),
                            })
                            .collect();
                        entries.extend(self.lights.decal_buffers.entries());
                        entries.push(wgpu::BindGroupEntry {
                            binding: 7,
                            resource: wgpu::BindingResource::TextureView(exits),
                        });
                        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("physical fx"),
                            layout: &p.fx_layout,
                            entries: &entries,
                        });
                        // The frame's group and the backfaces' (`exits`
                        // none) are the two a frame uses.
                        if made.len() == 2 {
                            made.remove(0);
                        }
                        made.push((key, group.clone()));
                        group
                    })
            })
        };
        let exits = transmission_view
            .and(self.transmission_volume.as_ref())
            .map(|v| &v.exits);
        let physical_fx_group = physical_group(exits);
        let backface_fx_group = exits.and_then(|_| physical_group(None));
        let scene_depth = self
            .graph
            .try_view("lindepth")
            .unwrap_or(&self.post.far_depth);
        let particle_group = particle_frame.has_draws().then(|| {
            let copy = self
                .graph
                .try_view("scene-copy")
                .unwrap_or(&self.post.white);
            self.particles
                .gpu
                .draw_group(&self.device, scene_depth, copy)
        });
        let half_particle_group = self.graph.try_view("fx.half_depth").map(|half_depth| {
            self.particles
                .gpu
                .draw_group(&self.device, half_depth, &self.post.white)
        });
        let metaball_groups: Vec<wgpu::BindGroup> = post::FIELD_NAMES
            .iter()
            .map_while(|name| self.graph.try_view(name))
            .map(|v| self.world.metaballs.group(&self.device, v))
            .collect();
        let fx_lean = groups.fx_lean.as_ref();
        BindFrameOutputs {
            frame_bind_group,
            sky_group,
            probe_groups,
            oit_probe_groups,
            face_groups,
            oit_frame_group,
            fx_group,
            prepass_fx_group,
            sprite_fx_group,
            glow_fx_group,
            physical_fx_group,
            backface_fx_group,
            scene_depth,
            particle_group,
            half_particle_group,
            metaball_groups,
            fx_lean,
        }
    }
}
