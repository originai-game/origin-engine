//! Crowd cards' inputs and atlases (crowd.rs **Impostors**,
//! `crowd_impostor.rs`).

use super::*;
use crate::crowd_impostor::{AtlasKey, BakeGpu, BakePart, CrowdImpostors, PartKey};

impl Renderer {
    /// The frame's crowds' cards as the scatter renderer draws them: each
    /// card's sphere, atlas shape and draw, and its CPU records among
    /// `cpu_runs` (`(card, first, count)`).
    pub(super) fn crowd_card_inputs(
        frame: &crate::crowd::CrowdFrame,
        cpu_runs: &[(u32, u32, u32)],
    ) -> Vec<crowd_card::CardInput> {
        frame
            .cards
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let (views, frames, _, elevation) = c.impostor.resolved();
                crowd_card::CardInput {
                    center: c.center,
                    radius: c.radius,
                    views,
                    frames,
                    elevation: elevation.to_radians(),
                    draw: frame.card_draw(k),
                    cpu: cpu_runs
                        .iter()
                        .find(|r| r.0 == k as u32)
                        .map(|r| (r.1, r.2)),
                    cast_shadows: c.cast_shadows,
                    worn: c.worn,
                }
            })
            .collect()
    }

    /// Bakes each card's atlas the first frame it is needed (into its own
    /// submission, before the frame's) and gives each card its material
    /// group: the atlas and its parts' colours and roughness. Needs the
    /// palette's group (the baked clips).
    pub(super) fn prepare_crowd_cards(
        &mut self,
        scene: &RenderScene,
        frame: &crate::crowd::CrowdFrame,
        cards: &mut [crowd_card::CardBatch],
    ) {
        if let Some(imp) = &mut self.world.crowd_impostors {
            imp.begin_frame();
            if cards.is_empty() && imp.atlases.is_empty() {
                self.world.crowd_impostors = None;
            }
        }
        if cards.is_empty() {
            return;
        }
        let Some(palette) = self.rw.instances.palette.bind_group.clone() else {
            return;
        };
        let imp = self.world.crowd_impostors.get_or_insert_with(|| {
            CrowdImpostors::new(
                &self.device,
                &self.shared.material_layout,
                &self.shared.palette_layout,
            )
        });
        let mut encoder: Option<Encoder> = None;
        for (card, batch) in frame.cards.iter().zip(cards.iter_mut()) {
            let clip = &scene.objects.baked_clips[card.impostor.clip as usize];
            let (views, frames, size, elevation) = card.impostor.resolved();
            let crowd = &scene.objects.crowds[card.crowd as usize];
            let clip_hash = self.rw.instances.palette.baked_hash(card.impostor.clip);
            let key = AtlasKey {
                scene: scene.id(),
                parts: card
                    .parts
                    .iter()
                    .zip(&crowd.parts)
                    .map(|(&(mesh, _), p)| {
                        let m = scene
                            .standard_material(p.material)
                            .expect("validated crowd part");
                        let [uv, mr, ..] = m.uv_transforms();
                        // A stand-in and the final upload share the scene revision,
                        // but produce different atlases.
                        let [color, metal, rough, ..] = m.textures();
                        PartKey {
                            mesh: (mesh, self.rw.cache.meshes[mesh].revision),
                            maps: [color, metal, rough].map(|map| {
                                map.map(|h| (h.index(), self.rw.cache.texture_revisions[h.index()]))
                            }),
                            uv_and_cut: [
                                uv.offset.x,
                                uv.offset.y,
                                uv.scale.x,
                                uv.scale.y,
                                uv.rotation,
                                mr.offset.x,
                                mr.offset.y,
                                mr.scale.x,
                                mr.scale.y,
                                mr.rotation,
                                m.opacity,
                                m.alphaTest,
                            ]
                            .map(f32::to_bits),
                        }
                    })
                    .collect(),
                clip: card.impostor.clip,
                generation: clip_hash,
                tiles: [views, frames, size, elevation.to_bits()],
                sphere: [
                    card.center.x.to_bits(),
                    card.center.y.to_bits(),
                    card.center.z.to_bits(),
                    card.radius.to_bits(),
                ],
            };
            let bake = BakeGpu {
                clip: [
                    self.rw.instances.palette.baked_offset(card.impostor.clip) as u32,
                    clip.joints,
                    clip.frame_count() as u32,
                    0,
                ],
                tiles: [views, frames, size, 0],
                sphere: card.center.extend(card.radius).to_array(),
                view: [
                    elevation.to_radians().sin(),
                    elevation.to_radians().cos(),
                    0.0,
                    0.0,
                ],
            };
            let meshes = &self.rw.cache.meshes;
            let skins = &self.rw.cache.skins;
            let materials = &self.rw.cache.materials;
            let parts: Vec<BakePart> = card
                .parts
                .iter()
                .filter_map(|&(mesh, material)| {
                    let m = &meshes[mesh];
                    if !m.full || m.index_count == 0 {
                        return None;
                    }
                    Some(BakePart {
                        vertices: m.vertex_slice(false),
                        indices: m.index_slice(),
                        skin: skins[mesh].as_ref()?,
                        index_count: m.index_count,
                        material: &materials[material].bind_group,
                    })
                })
                .collect();
            let atlas = imp.atlas(
                &self.device,
                &self.queue,
                &mut encoder,
                &mut self.mips,
                &key,
                bake,
                &parts,
                &palette,
            );
            // Each part's colour (linear) and roughness (up to MAX_SHADER_PARAMS parts);
            // the parts' count goes in `material.flags.w` so slot 4 is never clobbered.
            let mut custom = [[0.0f32; 4]; crate::MAX_SHADER_PARAMS];
            let mut metal = [0.0f32; crate::MAX_SHADER_PARAMS];
            for ((slot, factor), p) in custom.iter_mut().zip(&mut metal).zip(&crowd.parts) {
                if let Some(m) = scene.standard_material(p.material) {
                    *slot = [m.color.x, m.color.y, m.color.z, m.roughness];
                    *factor = m.metalness;
                }
            }
            let part_count = crowd.parts.len().min(crate::MAX_SHADER_PARAMS) as f32;
            let mut bits: Vec<u32> = custom.iter().flatten().map(|f| f.to_bits()).collect();
            bits.extend(metal.map(f32::to_bits));
            bits.push(part_count.to_bits());
            let (group, used) = atlas.groups.entry(bits).or_insert_with(|| {
                let mut uniform =
                    material::uniform(&StandardMaterial::default(), material::NormalEncoding::Xyz);
                uniform.custom = custom;
                // Cards have no animated material hooks; use the spare bank for metalness.
                uniform.previous_custom = metal.map(|m| [m, 0.0, 0.0, 0.0]);
                uniform.flags[3] = part_count;
                let factors = crate::buffer_init(
                    &self.device,
                    &self.queue,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("crowd card"),
                        contents: bytemuck::bytes_of(&uniform),
                        usage: wgpu::BufferUsages::UNIFORM,
                    },
                );
                let white = wgpu::BindingResource::TextureView(&self.shared.default_white);
                let stochastic = self
                    .rw
                    .cache
                    .stochastic
                    .get_or_init(|| crate::shading::stochastic::Prepare::new(&self.device))
                    .lookup(&self.device, &self.queue, None);
                let group = bind_group(
                    &self.device,
                    "crowd card",
                    &self.shared.material_layout,
                    &[
                        factors.as_entire_binding(),
                        wgpu::BindingResource::TextureView(&atlas.albedo),
                        wgpu::BindingResource::TextureView(&atlas.data),
                        white.clone(),
                        wgpu::BindingResource::TextureView(&atlas.surface),
                        white.clone(),
                        white.clone(),
                        wgpu::BindingResource::Sampler(&self.shared.material_sampler),
                        white.clone(),
                        white,
                        stochastic.as_entire_binding(),
                    ],
                );
                (group, true)
            });
            *used = true;
            batch.group = Some(group.clone());
        }
        if let Some(encoder) = encoder {
            self.queue.submit(Some(encoder.finish()));
        }
    }
}
