//! GPU skinning: skinned meshes carry four joints and weights per vertex
//! ([`SkinData`], added with [`crate::RenderScene::add_skinned_mesh`]);
//! [`SkinnedInstance`]s draw them with a [`JointPalette`] of model-space
//! joint matrices the animation system writes every frame. The palette is a
//! storage buffer; the vertex shader blends the four matrices of each
//! vertex.
//!
//! # The palette buffer
//!
//! One `array<mat4x4<f32>>` per frame (skin group, binding 0), read by every
//! skinned vertex stage (`skin_storage.wgsl`). Every other module that reads
//! or extends it follows this layout:
//!
//! 1. **The current section**, `section` slots:
//!    - each [`crate::RenderScene::joint_palettes`] entry's joints, in
//!      palette order (a skinned instance's `palette.x` is its first slot,
//!      `palette.y` its count);
//!    - then the blendshape weights of each skinned instance whose mesh has
//!      morph targets and whose weights are not all zero, in draw order:
//!      [`weight_slots`] of its targets, first a slot naming the targets
//!      whose weight is not zero ([`target_words`], three words a column),
//!      then 16 weights a slot in column-major order (target `t` at slot
//!      `t / 16`, column `(t % 16) / 4`, row `t % 4`); its `morph0.x` is
//!      its first slot plus one (0: none);
//!    - with them, in the same draw order, the vertices of each skinned
//!      instance with [`SkinnedInstance::deformed`] (a simulated garment):
//!      [`deformed_slots`], two vertices a slot (columns 0 and 1 the even
//!      vertex's position and normal in the instance's space, 2 and 3 the
//!      odd one's), which replace the mesh's own and its morphs; its
//!      `morph0.y` is its first slot plus one (0: none).
//! 2. **The previous section** (TAA only, [`append_previous`]): the same
//!    layout again from slot `section`, holding the previous frame's joints
//!    (in the world, [`crate::RenderScene::previous_joint_palettes`]), the
//!    previous frame's weights
//!    ([`crate::RenderScene::previous_morph_weights`]) and the previous
//!    frame's deformed vertices
//!    ([`crate::RenderScene::previous_deformed_vertices`], in this frame's
//!    instance space). The skinned prepass reads `section` at
//!    `Fx::decal_info.w` (0: no previous section) and finds an instance's
//!    previous joints at `palette.x + section`, its previous weights at
//!    `morph0.x - 1 + section` and its previous vertices at
//!    `morph0.y - 1 + section`, so a morphing face and a swinging garment
//!    have motion vectors under TAA.
//!
//! **Baked clips (crowds, [`SkinnedInstance::baked`]).** Each
//! [`crate::RenderScene::baked_clips`] entry a frame's instances use (now
//! or the frame before) lives in the persistent baked buffer (binding 2):
//! its frames one after another,
//! `joints` slots each, shared by every instance that plays it. A baked
//! instance's `palette.x` is the first slot of the frame before its time,
//! `palette.y` the clip's joints, and `palette.w` is `-1 - t` (below
//! -0.5 marks it baked; no blendshapes then): the shader blends joint `j`
//! of that frame with joint `j` of the next, `joints` slots on, at `t`.
//! Under TAA it also has one slot of its own, its previous transform; `morph1` is (that slot plus one, the first slot of its previous frame,
//! that frame's `t`, previous fade weight or negative previous joint count
//! when the clip stride changed), read in the current section, so its motion
//! vectors need no previous baked palette. Only the transform slot is
//! copied into the dynamic previous section, keeping it aligned.
//!
//! 3. **The crowds' previous transforms** (TAA only, crowd.rs): one slot a
//!    crowd member, in member order, after the previous section (after
//!    the current one when there is none, [`previous_section_len`]). Not
//!    copied into the previous section: a member's record names its slot.
//!
//! Every section together holds at most [`MAX_JOINTS`] slots.
//!
//! The morph deltas (binding 1, `array<vec4<f32>>`) are static per mesh:
//! from the mesh's base (`palette.z`), one header per vertex (x: its first
//! entry, an exact f32 index; yzw: the targets that move it, the first three
//! [`target_words`]), two where the mesh has over [`NARROW_TARGETS`] (the
//! second's xyz: the other three), then each vertex's entries, two slots
//! each, only for those targets, in their order: the position delta and the
//! normal delta. A vertex reads the entries of the targets that both move it
//! and have a weight, and no other. `palette.w` is the mesh's target count
//! (0: no morph targets).

use crate::scene::{MaterialHandle, MeshHandle};
use glam::{Mat4, Vec3};
pub use og_render_data::skin::*;
use std::sync::Arc;

/// Per-vertex skin of a mesh: four joint indices into the palette and their
/// weights (normalized by the shader; all-zero weights leave the vertex in
/// its bind pose). One entry per vertex of the mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkinData {
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}

/// The joints of one skeleton this frame: for each joint, the matrix taking
/// the mesh's bind-pose (model) space to the posed model space, i.e. the
/// joint's model-space transform times its inverse bind matrix (glTF's
/// `jointMatrix` without the mesh node's inverse). This is exactly what
/// og-anim's `PaletteSink::joint_palette` hands over (`JointPalette::from(joints)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JointPalette {
    pub matrices: Vec<Mat4>,
}

impl From<&[Mat4]> for JointPalette {
    fn from(joints: &[Mat4]) -> Self {
        JointPalette {
            matrices: joints.to_vec(),
        }
    }
}

impl From<Vec<Mat4>> for JointPalette {
    fn from(matrices: Vec<Mat4>) -> Self {
        JointPalette { matrices }
    }
}

/// The most blendshape (morph) targets a mesh can have (og-anim's
/// `BLENDSHAPES`): a face rig's 52 ARKit shapes and more.
pub const MAX_MORPH_TARGETS: usize = 128;

/// Blendshape targets of a mesh: per target, per vertex, the position (and
/// optionally normal) delta added at the target's weight before skinning
/// (og-cook's `MorphTargets`). At most [`MAX_MORPH_TARGETS`] targets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MorphTargets {
    pub positions: Vec<Vec<Vec3>>,
    pub normals: Option<Vec<Vec<Vec3>>>,
}

/// A skinned (or morphed) mesh to draw: like [`crate::Instance`], plus the
/// palette (an index into [`crate::RenderScene::joint_palettes`]) that poses
/// it and its blendshape weights. Instances sharing a (mesh, material) draw
/// in one instanced call whatever their palettes. Every pass culls each one
/// by its posed box (`skin::skinned_box`: its joints' bind boxes moved by
/// its palette, or a baked clip's over all its frames), widened by what its
/// blendshape weights can add; with deformed vertices, by its mesh's
/// bind-pose bounding sphere scaled by `bounds_scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinnedInstance {
    pub mesh: MeshHandle,
    pub material: MaterialHandle,
    pub transform: Mat4,
    pub palette: u32,
    /// Blendshape weights in target order (og-anim's `morph_weights`).
    pub morph_weights: [f32; MAX_MORPH_TARGETS],
    /// How much larger than the bind pose's bounds the pose may reach,
    /// for an instance culled by its bind pose's sphere (deformed vertices:
    /// [`SkinnedInstance`]).
    pub bounds_scale: f32,
    /// Its own hit flash and tint ([`crate::InstanceFx`]).
    pub fx: crate::InstanceFx,
    /// Its own vertices, an index into
    /// [`crate::RenderScene::deformed_vertices`] (a simulated garment): they
    /// replace the mesh's positions, normals and morphs (`None`: the mesh's).
    /// Give the mesh zero skin weights, so the palette leaves them in place.
    pub deformed: Option<u32>,
    /// Posed by a baked clip on the GPU instead of `palette` (a crowd):
    /// see [`BakedPose`]. No blendshapes or deformed vertices with it.
    pub baked: Option<BakedPose>,
    /// Drawn into the shadow maps, as [`crate::Instance::cast_shadows`]:
    /// a skinned (mesh, material)'s non-casters are a batch of their own.
    pub cast_shadows: bool,
    /// Darkened by the shadow maps, as [`crate::Instance::receive_shadows`].
    pub receive_shadows: bool,
}

impl SkinnedInstance {
    /// An instance posed by palette `palette`, no blendshapes, bounds ×2,
    /// casting and receiving shadows.
    pub fn new(mesh: MeshHandle, material: MaterialHandle, transform: Mat4, palette: u32) -> Self {
        SkinnedInstance {
            mesh,
            material,
            transform,
            palette,
            morph_weights: [0.0; MAX_MORPH_TARGETS],
            bounds_scale: 2.0,
            fx: crate::InstanceFx::NONE,
            deformed: None,
            baked: None,
            cast_shadows: true,
            receive_shadows: true,
        }
    }
}

/// The bind-pose box (min, max) of the vertices one joint moves (any
/// weight above 0), in the mesh's space: a skinned mesh's posed bounds are
/// these boxes through their joints' matrices ([`posed_box`]).
pub(crate) type JointBox = (u16, Vec3, Vec3);

/// Each joint's [`JointBox`] over `positions` and `skin` (vertices with no
/// weight stay in the bind pose: they are joint `u16::MAX`'s, unmoved).
pub(crate) fn joint_boxes(positions: &[[f32; 3]], skin: &SkinData) -> Vec<JointBox> {
    let mut boxes: Vec<JointBox> = Vec::new();
    let mut grow = |j: u16, p: Vec3| match boxes.iter_mut().find(|b| b.0 == j) {
        Some(b) => {
            b.1 = b.1.min(p);
            b.2 = b.2.max(p);
        }
        None => boxes.push((j, p, p)),
    };
    for ((p, joints), weights) in positions.iter().zip(&skin.joints).zip(&skin.weights) {
        let p = Vec3::from_array(*p);
        let mut any = false;
        for k in 0..4 {
            if weights[k] > 0.0 {
                grow(joints[k], p);
                any = true;
            }
        }
        if !any {
            grow(u16::MAX, p);
        }
    }
    boxes
}

/// How far each target moves a vertex at weight 1, at most.
pub(crate) fn morph_reaches(targets: &MorphTargets) -> Vec<f32> {
    let longest = |deltas: &Vec<Vec3>| deltas.iter().map(|d| d.length()).fold(0.0, f32::max);
    targets.positions.iter().map(longest).collect()
}

/// A skinned instance's posed bounds in the world (min, max): the union
/// of its joints' boxes, `reach` wider each way (morphs move a vertex before
/// its joints do), moved by `palette` (a missing joint stays put), through
/// `transform`. Linear blend skinning puts a vertex in the convex
/// hull of its joints' moves of it, each inside its joint's moved box, so
/// the union holds every posed vertex. `None` without boxes.
pub(crate) fn posed_box(
    boxes: &[JointBox],
    reach: f32,
    palette: &[Mat4],
    transform: &Mat4,
) -> Option<(Vec3, Vec3)> {
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for &(j, a, b) in boxes {
        let m = *transform * palette.get(j as usize).copied().unwrap_or(Mat4::IDENTITY);
        let (l, h) = moved_box(&m, a - reach, b + reach);
        lo = lo.min(l);
        hi = hi.max(h);
    }
    (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

/// A baked clip's bounds in its mesh's space (min, max): the union of
/// [`posed_box`] over every frame it holds. A blend between two frames
/// stays inside it (each blended joint matrix moves a vertex to a convex
/// combination of the two frames' posed vertices). `None` without boxes.
pub(crate) fn clip_box(boxes: &[JointBox], clip: &BakedClip) -> Option<(Vec3, Vec3)> {
    let j = clip.joints as usize;
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for k in 0..clip.frame_count() {
        let (l, h) = posed_box(
            boxes,
            0.0,
            &clip.frames[k * j..(k + 1) * j],
            &Mat4::IDENTITY,
        )?;
        lo = lo.min(l);
        hi = hi.max(h);
    }
    (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

/// A skinned instance's world box (min, max), which the CPU and GPU
/// culling test: its pose's ([`posed_box`] through `palette`, its blendshape
/// weights moving no vertex further than `reach`), or a baked instance's
/// clip's (`clip`, [`clip_box`]) through its transform. An instance with
/// deformed vertices or whose mesh has no joint boxes takes its
/// bind pose's bounding sphere (`bind`: centre, half extent) widened by
/// [`SkinnedInstance::bounds_scale`]; with no bounds, its origin.
pub(crate) fn skinned_box(
    s: &SkinnedInstance,
    bind: Option<(Vec3, Vec3)>,
    joints: &[JointBox],
    palette: &[Mat4],
    clip: Option<(Vec3, Vec3)>,
    reach: f32,
) -> (Vec3, Vec3) {
    let posed = match s.baked {
        Some(_) => clip.map(|(lo, hi)| moved_box(&s.transform, lo, hi)),
        None if s.deformed.is_some() => None,
        None => posed_box(joints, reach, palette, &s.transform),
    };
    posed.unwrap_or_else(|| {
        let m = s.transform;
        let scale = m
            .x_axis
            .truncate()
            .length()
            .max(m.y_axis.truncate().length())
            .max(m.z_axis.truncate().length());
        let (c, r) = match bind {
            Some((c, e)) => (
                m.transform_point3(c),
                e.length() * scale * s.bounds_scale.max(1.0),
            ),
            None => (m.w_axis.truncate(), 0.0),
        };
        (c - Vec3::splat(r), c + Vec3::splat(r))
    })
}

/// The box (min, max) holding box `a..b` moved by `m` (Arvo's method:
/// the centre moved, the half extent through the matrix's absolute
/// values).
pub(crate) fn moved_box(m: &Mat4, a: Vec3, b: Vec3) -> (Vec3, Vec3) {
    let c = m.transform_point3((a + b) * 0.5);
    let e = (b - a) * 0.5;
    let r = m.x_axis.truncate().abs() * e.x
        + m.y_axis.truncate().abs() * e.y
        + m.z_axis.truncate().abs() * e.z;
    (c - r, c + r)
}

/// The most slots one frame's palette buffer may hold: joints, blendshape
/// weights, deformed vertices and crowds' previous transforms, every
/// section together (see the module's layout): 64 MiB, under every
/// device's 128 MiB storage binding. The buffer grows to what a frame uses.
pub const MAX_JOINTS: usize = 1 << 20;

/// The most targets one header of the morph deltas names (`skin_storage.wgsl`
/// and `pre_skin.wgsl` hold it too).
pub(crate) const NARROW_TARGETS: usize = 72;

/// A set of blendshape targets as f32s: 24 to a word, which an f32 holds
/// exactly.
pub(crate) fn target_words(targets: impl Iterator<Item = usize>) -> [f32; 6] {
    let mut words = [0u32; 6];
    for t in targets {
        words[t / 24] |= 1 << (t % 24);
    }
    words.map(|w| w as f32)
}

/// The palette slots of `targets` blendshape weights: which are not zero,
/// then the weights, 16 to a slot.
pub(crate) fn weight_slots(weights: &[f32], targets: usize) -> Vec<[[f32; 4]; 4]> {
    let mut slots = vec![[[0.0; 4]; 4]; 1 + targets.div_ceil(16)];
    let weights = &weights[..targets.min(weights.len())];
    let on = target_words((0..weights.len()).filter(|&t| weights[t] != 0.0));
    slots[0][0][..3].copy_from_slice(&on[..3]);
    slots[0][1][..3].copy_from_slice(&on[3..]);
    for (t, &w) in weights.iter().enumerate() {
        slots[1 + t / 16][(t % 16) / 4][t % 4] = w;
    }
    slots
}

/// An animation clip baked into joint palettes for crowds
/// ([`crate::RenderScene::baked_clips`]): `frames` holds its frames one
/// after another, `joints` matrices each (model space, as a
/// [`JointPalette`]), evenly spaced in time; at least two. A clip that
/// loops ends on a copy of its first frame. Kept by the scene and shared
/// by every instance that plays it. It occupies `frames.len()` × 64 bytes
/// in the persistent baked buffer, each uploaded once, when first played,
/// not when their playback advances. TAA takes only a dynamic previous
/// transform per instance, not a second copy of the clip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakedClip {
    pub joints: u32,
    pub frames: Arc<[Mat4]>,
    /// The clip it is another stride of, frame for frame: a crowd's cards
    /// baked from that one stand in for it too. `None`: a clip of its own.
    pub of: Option<u32>,
}

impl BakedClip {
    /// Whether both are one bake: told by the frames' storage, which a copy
    /// shares, not frame by frame.
    pub(crate) fn same(&self, other: &BakedClip) -> bool {
        self.joints == other.joints && Arc::ptr_eq(&self.frames, &other.frames)
    }

    /// How many frames it holds.
    pub fn frame_count(&self) -> usize {
        if self.joints == 0 {
            0
        } else {
            self.frames.len() / self.joints as usize
        }
    }

    /// The frame before `frame` (a fractional frame index, clamped to the
    /// clip) and how far towards the next one it is, 0 to 1.
    pub fn at(&self, frame: f32) -> (usize, f32) {
        let last = self.frame_count().saturating_sub(2);
        let f = if frame.is_finite() {
            frame.max(0.0)
        } else {
            0.0
        };
        let k = (f as usize).min(last);
        (k, (f - k as f32).clamp(0.0, 1.0))
    }

    /// Its palette at `frame`, blended as the shader blends it.
    pub fn palette(&self, frame: f32) -> Vec<Mat4> {
        (0..self.joints).map(|j| self.joint(j, frame)).collect()
    }

    /// Joint `joint`'s matrix of [`Self::palette`].
    pub fn joint(&self, joint: u32, frame: f32) -> Mat4 {
        let (k, t) = self.at(frame);
        let at = |k| k * self.joints as usize + joint as usize;
        let a = self.frames.get(at(k)).copied().unwrap_or(Mat4::IDENTITY);
        let b = self.frames.get(at(k + 1)).copied().unwrap_or(a);
        a * (1.0 - t) + b * t
    }
}

/// Where a baked clip poses a [`SkinnedInstance`] ([`SkinnedInstance::baked`]):
/// `clip` indexes [`crate::RenderScene::baked_clips`] and `frame` is a
/// fractional frame of it (frame 1.5: halfway between its second and third
/// frames). The previous frame's clip, frame and transform give its TAA
/// motion vectors (the same as now: it stood still).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BakedPose {
    pub clip: u32,
    pub frame: f32,
    pub previous_clip: u32,
    pub previous_frame: f32,
    pub previous_transform: Mat4,
}

/// A skinned instance's own vertices ([`SkinnedInstance::deformed`]): one
/// position and normal per vertex of its mesh, in the instance's space
/// (before its transform), in the mesh's vertex order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeformedVertices {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Deferred garment draw work; positions/normals remain empty until the
    /// renderer chooses compute or the coarse CPU fallback.
    pub garment: Option<crate::GarmentDeformation>,
}

impl DeformedVertices {
    pub fn vertex_count(&self) -> usize {
        self.garment
            .as_ref()
            .map_or(self.positions.len(), |g| g.topology.vertices.len())
    }

    pub fn evaluated(&self) -> std::borrow::Cow<'_, Self> {
        self.garment
            .as_ref()
            .map_or(std::borrow::Cow::Borrowed(self), |g| {
                std::borrow::Cow::Owned(g.evaluate())
            })
    }
}

/// The palette slots of a deformed instance's vertices: two to a slot
/// (position, normal; position, normal), the module's layout.
pub(crate) fn deformed_slots(d: &DeformedVertices) -> Vec<[[f32; 4]; 4]> {
    let d = d.evaluated();
    let mut slots = vec![[[0.0; 4]; 4]; d.positions.len().div_ceil(2)];
    for (v, (p, n)) in d.positions.iter().zip(&d.normals).enumerate() {
        let s = &mut slots[v / 2];
        let c = (v % 2) * 2;
        s[c] = [p.x, p.y, p.z, 1.0];
        s[c + 1] = [n.x, n.y, n.z, 0.0];
    }
    slots
}

/// `SkinIn` in pbr.wgsl / shadow.wgsl: joints (Uint16x4) and weights.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct SkinVertex {
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

pub(crate) const SKIN_VERTEX_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<SkinVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![9 => Uint16x4, 10 => Float32x4],
};

/// `SkinnedInstanceIn`: the transform (its columns' xyz, as
/// [`crate::instances::GpuTransform::columns`]), (first joint, joint count,
/// the mesh's first morph header, its morph targets), `morph0.x` its first
/// weight slot plus one (0: no weights; the module's layout), `morph0.y`
/// its first deformed vertex slot plus one (0: none), `morph0.w` the
/// frame's instance slot plus one (preserved by GPU culling for volume exits), `morph1` a baked
/// clip's previous frame (the module's layout; 0 otherwise), and the instance's look ([`crate::instances::layer_bits`] of no layer, then
/// [`crate::instances::fx_bits`]).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct SkinnedInstanceGpu {
    pub transform: [[f32; 3]; 4],
    pub palette: [f32; 4],
    pub morph0: [f32; 4],
    pub morph1: [f32; 4],
    pub look: [u32; 4],
}

pub(crate) const SKINNED_INSTANCE_STRIDE: u64 = std::mem::size_of::<SkinnedInstanceGpu>() as u64;

pub(crate) const SKINNED_INSTANCE_LAYOUT: wgpu::VertexBufferLayout<'static> =
    wgpu::VertexBufferLayout {
        array_stride: SKINNED_INSTANCE_STRIDE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![4 => Float32x3, 5 => Float32x3, 6 => Float32x3, 7 => Float32x3, 8 => Float32x4, 11 => Float32x4, 12 => Float32x4, 13 => Uint32x4],
    };

/// The palette group's layout: the joint palette (binding 0) and the morph
/// deltas (binding 1) and immutable bakes (binding 2), data textures of
/// vec4s (data_texture.rs) read by the vertex shader.
pub(crate) fn palette_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry =
        |binding| crate::gpu::data_texture::data_entry(binding, wgpu::ShaderStages::VERTEX, false);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("joint palette"),
        entries: &[entry(0), entry(1), entry(2)],
    })
}

/// The fewest vec4s a [`Vec4Array`] holds.
const MIN_VEC4S: u32 = 1024;

/// A growable data texture of vec4s the vertex shader reads
/// (data_texture.rs): no storage in the vertex stage under WebGPU's
/// compatibility mode.
struct Vec4Array {
    capacity: u32,
    texture: Option<crate::gpu::data_texture::DataTexture>,
    /// Beside `COPY_DST`: `STORAGE_BINDING` for the joint palette, which
    /// the garments' compute writes their vertices into.
    usage: wgpu::TextureUsages,
}

impl Vec4Array {
    fn new(usage: wgpu::TextureUsages) -> Vec4Array {
        Vec4Array {
            capacity: 0,
            texture: None,
            usage,
        }
    }

    /// Makes room for `count` vec4s; returns whether the buffer was
    /// recreated (its contents are then gone).
    fn reserve(&mut self, device: &wgpu::Device, count: usize) -> bool {
        let count = (count as u32).max(MIN_VEC4S);
        if count <= self.capacity {
            return false;
        }
        let texture = crate::gpu::data_texture::DataTexture::new(
            device,
            "vertex vec4 array",
            wgpu::TextureFormat::Rgba32Float,
            count.next_power_of_two(),
            self.usage | wgpu::TextureUsages::COPY_DST,
        );
        self.capacity = texture.texels;
        self.texture = Some(texture);
        true
    }

    /// [`Self::reserve`], with what it held copied into the new one.
    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, count: usize) -> bool {
        let old = self.texture.take();
        if !self.reserve(device, count) {
            self.texture = old;
            return false;
        }
        if let (Some(old), Some(new)) = (old, &self.texture) {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("vertex vec4 array"),
            });
            encoder.copy_texture_to_texture(
                old.texture.as_image_copy(),
                new.texture.as_image_copy(),
                old.texture.size(),
            );
            queue.submit([encoder.finish()]);
        }
        true
    }

    /// Writes `data` at texel offset `first`.
    fn upload_at(&self, queue: &wgpu::Queue, first: u32, data: &[[f32; 4]]) {
        if !data.is_empty() {
            self.texture
                .as_ref()
                .expect("made")
                .write(queue, first, bytemuck::cast_slice(data));
        }
    }

    /// Writes `data` from the start, then `after` right after it.
    fn upload(&self, queue: &wgpu::Queue, data: &[[f32; 4]], after: &[[f32; 4]]) {
        self.upload_at(queue, 0, data);
        if !after.is_empty() {
            self.upload_at(queue, data.len() as u32, after);
        }
    }

    fn resource(&self) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::TextureView(
            &self.texture.as_ref().expect("written before binding").view,
        )
    }
}

/// A mesh, its revision and the clip whose frames pose its vertices.
type VertexKey = (usize, u64, u32);

/// A bake's first texel in the baked texture, and what lies there.
struct Placed {
    at: usize,
    clip: BakedClip,
    /// A clip's content hash; 0 for a mesh's position frames.
    hash: u64,
    /// The texels it takes: whole slots of three.
    size: usize,
}

/// The most texels the baked texture holds: [`MAX_JOINTS`] joints of three,
/// and as many texels of position frames as [`MAX_JOINTS`].
const MAX_BAKED: usize = 4 * MAX_JOINTS;

/// Where each baked clip, and each mesh's position frames over one, lies in
/// the baked texture. Each is made and written once and stays where it is:
/// who plays what turns from frame to frame in a crowd, and a layout that
/// followed would skin and send all of them again. All are placed anew only
/// when the texture is full and those in use fill at most half of it.
#[derive(Default)]
pub(crate) struct BakeCache {
    scene: u64,
    clips: std::collections::BTreeMap<u32, Placed>,
    vertices: std::collections::BTreeMap<VertexKey, Placed>,
    /// The first texel nothing was placed at.
    end: usize,
    /// Placed and not yet written.
    fresh_clips: Vec<u32>,
    fresh_vertices: Vec<VertexKey>,
    /// The joints of the clips in use.
    drawn: usize,
}

impl BakeCache {
    /// Places the clips in `used` that have no place yet, in a texture of
    /// `capacity` texels, and forgets what `scene` no longer holds.
    pub fn place(
        &mut self,
        scene: &crate::RenderScene,
        used: &std::collections::BTreeSet<u32>,
        capacity: usize,
    ) {
        let clips = &scene.objects.baked_clips;
        if self.scene != scene.id() {
            *self = Self {
                scene: scene.id(),
                ..Self::default()
            };
        }
        let holds = |id: u32, p: &Placed| clips.get(id as usize).is_some_and(|c| c.same(&p.clip));
        self.clips.retain(|&id, p| holds(id, p));
        self.vertices.retain(|&(mesh, revision, id), p| {
            scene.skins().get(mesh).is_some_and(Option::is_some)
                && scene.mesh_revision(mesh) == revision
                && holds(id, p)
        });
        let size = |id: &u32| clips[*id as usize].frames.len() * 3;
        let all: usize = used.iter().map(size).sum();
        let missing = used.iter().filter(|id| !self.clips.contains_key(id));
        let end = self.end + missing.map(size).sum::<usize>();
        let full = end + (MAX_JOINTS - self.posed()) > MAX_BAKED;
        let posed = self.vertices.iter().filter(|(k, _)| used.contains(&k.2));
        let live = all + posed.map(|(_, p)| p.size).sum::<usize>();
        if full || (end > capacity && live * 2 <= capacity) {
            self.clips.clear();
            self.vertices.clear();
            self.end = 0;
        }
        self.drawn = all / 3;
        for &id in used {
            if self.clips.contains_key(&id) {
                continue;
            }
            let clip = clips[id as usize].clone();
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&clip.joints, &mut hasher);
            std::hash::Hash::hash(bytemuck::cast_slice::<_, u8>(&clip.frames), &mut hasher);
            let placed = Placed {
                at: self.end,
                hash: std::hash::Hasher::finish(&hasher),
                size: size(&id),
                clip,
            };
            self.end += placed.size;
            self.clips.insert(id, placed);
            self.fresh_clips.push(id);
        }
    }

    /// The texels its position frames take.
    fn posed(&self) -> usize {
        self.vertices.values().map(|p| p.size).sum()
    }

    /// The first texel of `mesh`'s position frames over `clip`, `count`
    /// texels, placed now where they have no place. `None`: no room.
    pub fn reserve(
        &mut self,
        scene: &crate::RenderScene,
        mesh: usize,
        clip: u32,
        count: usize,
    ) -> Option<usize> {
        let key = (mesh, scene.mesh_revision(mesh), clip);
        if let Some(p) = self.vertices.get(&key) {
            return Some(p.at);
        }
        // At most 16 MiB of optional RGBA32F texels beyond the joint data.
        let size = count.next_multiple_of(3);
        if size > MAX_JOINTS - self.posed() {
            return None;
        }
        let placed = Placed {
            at: self.end,
            clip: scene.objects.baked_clips[clip as usize].clone(),
            hash: 0,
            size,
        };
        self.end += size;
        self.fresh_vertices.push(key);
        Some(self.vertices.entry(key).or_insert(placed).at)
    }

    /// The first texel and the texels of each bake placed and not yet written.
    pub fn take_fresh(&mut self, scene: &crate::RenderScene) -> Vec<(usize, Vec<[f32; 4]>)> {
        let clips = std::mem::take(&mut self.fresh_clips).into_iter();
        let vertices = std::mem::take(&mut self.fresh_vertices).into_iter();
        let clips = clips.filter_map(|id| {
            let p = self.clips.get(&id)?;
            // Pack affine 4x4 joint matrices as 3 transposed rows (48 B vs 64 B),
            // cutting baked clip VRAM and crowd vertex texture loads by 25%.
            let rows = p.clip.frames.iter().flat_map(|m| {
                let c = m.to_cols_array_2d();
                [0, 1, 2].map(|r| [c[0][r], c[1][r], c[2][r], c[3][r]])
            });
            Some((p.at, rows.collect()))
        });
        let vertices = vertices.filter_map(|key| {
            let p = self.vertices.get(&key)?;
            Some((p.at, posed_frames(scene, key.0, &p.clip)))
        });
        clips.chain(vertices).collect()
    }
}

/// `mesh`'s vertices posed by each frame of `clip`, one frame after another.
fn posed_frames(scene: &crate::RenderScene, mesh: usize, clip: &BakedClip) -> Vec<[f32; 4]> {
    let vertices = &scene.meshes()[mesh].vertices;
    let skin = scene.skins()[mesh].as_ref().unwrap();
    let mut data = Vec::with_capacity(clip.frame_count() * vertices.len());
    for palette in clip.frames.chunks_exact(clip.joints as usize) {
        for (i, vertex) in vertices.iter().enumerate() {
            let p = Vec3::from(vertex.position);
            let weights = skin.weights[i];
            let total: f32 = weights.iter().sum();
            let mut posed = Vec3::ZERO;
            if total < 1e-6 {
                posed = p;
            } else {
                for (j, w) in skin.joints[i].into_iter().zip(weights) {
                    if w != 0.0 {
                        posed += palette[(j as usize).min(palette.len() - 1)].transform_point3(p)
                            * (w / total);
                    }
                }
            }
            data.push(posed.extend(1.0).to_array());
        }
    }
    data
}

/// Dynamic joints, morph deltas and persistent baked clips on the GPU.
pub(crate) struct GpuPalette {
    palette: Vec4Array,
    morphs: Vec4Array,
    baked: Vec4Array,
    pub bakes: BakeCache,
    pub bind_group: Option<wgpu::BindGroup>,
}

impl GpuPalette {
    /// The joint palette's texture, which the garments' and pre-skinning compute writes.
    pub(crate) fn view(&self) -> &wgpu::TextureView {
        &self
            .palette
            .texture
            .as_ref()
            .expect("palette uploaded")
            .view
    }

    /// The morph deltas' texture, read by pre-skinning compute.
    pub(crate) fn morphs_view(&self) -> &wgpu::TextureView {
        &self.morphs.texture.as_ref().expect("morphs uploaded").view
    }

    /// Its bindings: the joints, the morph deltas and the baked clips.
    pub(crate) fn resources(&self) -> [wgpu::BindingResource<'_>; 3] {
        [&self.palette, &self.morphs, &self.baked].map(Vec4Array::resource)
    }

    pub fn new() -> GpuPalette {
        GpuPalette {
            palette: Vec4Array::new(wgpu::TextureUsages::STORAGE_BINDING),
            morphs: Vec4Array::new(wgpu::TextureUsages::empty()),
            baked: Vec4Array::new(wgpu::TextureUsages::COPY_SRC),
            bakes: BakeCache::default(),
            bind_group: None,
        }
    }

    /// Places the clips in `used` in the baked texture ([`BakeCache::place`]).
    pub fn place_bakes(
        &mut self,
        scene: &crate::RenderScene,
        used: &std::collections::BTreeSet<u32>,
    ) {
        self.bakes.place(scene, used, self.baked.capacity as usize);
    }

    /// Writes the bakes placed since the last time. Recreated storage
    /// invalidates the group, which `write` binds with the dynamic data.
    pub fn write_bakes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
    ) {
        if self.baked.grow(device, queue, self.bakes.end) {
            self.bind_group = None;
        }
        for (at, texels) in self.bakes.take_fresh(scene) {
            self.baked.upload_at(queue, at as u32, &texels);
        }
    }

    pub fn baked_offset(&self, clip: u32) -> usize {
        self.bakes.clips[&clip].at / 3
    }

    /// Content hash of baked `clip`, computed once as it is placed.
    pub fn baked_hash(&self, clip: u32) -> u64 {
        self.bakes.clips.get(&clip).map_or(0, |p| p.hash)
    }

    pub fn baked_len(&self) -> usize {
        self.bakes.drawn
    }

    /// Uploads only the CPU-populated joint/weight slots (skipping GPU-only
    /// garment and pre-skin output slots, eliminating 128 B/vtx zero uploads),
    /// reserving `total_slots` 4x4 slots in the palette texture, and, when
    /// `morphs_changed` (or their storage was recreated), the scene's morph
    /// deltas; rebinds, and says so, when a resource was recreated.
    #[allow(clippy::too_many_arguments)]
    pub fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        total_slots: usize,
        cur_matrices: &[[[f32; 4]; 4]],
        prev_matrices: Option<(u32, &[[[f32; 4]; 4]])>,
        crowd_previous: Option<(u32, &[[[f32; 4]; 4]])>,
        morphs: &[[f32; 4]],
        morphs_changed: bool,
    ) -> bool {
        let mut rebind = self.palette.reserve(device, total_slots * 4);
        self.palette
            .upload_at(queue, 0, bytemuck::cast_slice(cur_matrices));
        if let Some((slot, prev)) = prev_matrices {
            self.palette
                .upload_at(queue, slot * 4, bytemuck::cast_slice(prev));
        }
        if let Some((slot, crowd)) = crowd_previous {
            self.palette
                .upload_at(queue, slot * 4, bytemuck::cast_slice(crowd));
        }
        if morphs_changed {
            let morphs_grew = self.morphs.reserve(device, morphs.len());
            self.morphs.upload(queue, morphs, &[]);
            rebind |= morphs_grew;
        } else if self.bind_group.is_none() {
            rebind |= self.morphs.reserve(device, 0);
        }
        let rebind = rebind || self.bind_group.is_none();
        if rebind {
            let entries: Vec<_> = (self.resources().into_iter().enumerate())
                .map(|(i, resource)| wgpu::BindGroupEntry {
                    binding: i as u32,
                    resource,
                })
                .collect();
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("joint palette"),
                layout,
                entries: &entries,
            });
            self.bind_group = Some(group);
        }
        rebind
    }
}

/// How many logical slots the previous section occupies after a current
/// section of `total_slots` slots (`cpu_slots` of them CPU-filled,
/// `previous_slots` of those weights/CPU-deformed vertices): `total_slots`, or
/// 0 when no previous palettes exist or there is no room.
pub(crate) fn previous_section_len(
    palettes: &[JointPalette],
    previous: &[JointPalette],
    cpu_slots: usize,
    previous_slots: usize,
    total_slots: usize,
) -> usize {
    let joints: usize = palettes.iter().map(|p| p.matrices.len()).sum();
    let ok = !previous.is_empty()
        && previous.len() == palettes.len()
        && total_slots * 2 <= MAX_JOINTS
        && cpu_slots == joints + previous_slots;
    if ok { total_slots } else { 0 }
}

/// Builds the compact CPU portion of the previous palette section for TAA
/// motion vectors (without zero-padding GPU-written garment or pre-skin output
/// slots). Returns `(prev_cpu_matrices, any_moved)`, or `None` when motion is
/// unavailable.
pub(crate) fn build_previous(
    palettes: &[JointPalette],
    previous: &[JointPalette],
    instances: &[SkinnedInstance],
    cur_cpu: &[[[f32; 4]; 4]],
    previous_slots: &[[[f32; 4]; 4]],
    total_slots: usize,
) -> Option<(Vec<[[f32; 4]; 4]>, bool)> {
    if previous_section_len(
        palettes,
        previous,
        cur_cpu.len(),
        previous_slots.len(),
        total_slots,
    ) == 0
    {
        return None;
    }
    let joints: usize = palettes.iter().map(|p| p.matrices.len()).sum();
    let weights_moved = cur_cpu[joints..] != *previous_slots;
    let mut at = vec![None; palettes.len()];
    for s in instances {
        if let Some(t) = at.get_mut(s.palette as usize) {
            t.get_or_insert(s.transform);
        }
    }
    let mut out = Vec::with_capacity(cur_cpu.len());
    let mut moved = false;
    for ((p, q), t) in palettes.iter().zip(previous).zip(at) {
        let t = t.unwrap_or(Mat4::IDENTITY);
        if q.matrices.len() == p.matrices.len() {
            moved |= p
                .matrices
                .iter()
                .zip(&q.matrices)
                .any(|(m, w)| !(t * *m).abs_diff_eq(*w, 1e-6));
            out.extend(q.matrices.iter().map(Mat4::to_cols_array_2d));
        } else {
            out.extend(p.matrices.iter().map(|m| (t * *m).to_cols_array_2d()));
        }
    }
    out.extend_from_slice(previous_slots);
    Some((out, moved || weights_moved))
}

/// CPU surface position in model space: morph first, then apply joint matrices.
/// Both fixed-tick emitters and drawn surfaces use this order and normalization.
pub fn posed_position(
    mut p: Vec3,
    k: usize,
    morphs: &[Vec<Vec3>],
    morph_weights: &[f32],
    palette: &[Mat4],
    skin: Option<(&[u16; 4], &[f32; 4])>,
) -> Vec3 {
    for (target, &w) in morphs.iter().zip(morph_weights).take(MAX_MORPH_TARGETS) {
        if w != 0.0
            && let Some(delta) = target.get(k)
        {
            p += *delta * w;
        }
    }
    let Some((joints, weights)) = skin else {
        return p;
    };
    let total: f32 = weights.iter().sum();
    if total <= 0.0 {
        return p;
    }
    let mut out = Vec3::ZERO;
    for (j, w) in joints.iter().zip(weights) {
        if let Some(m) = palette.get(*j as usize) {
            out += m.transform_point3(p) * (*w / total);
        }
    }
    out
}

/// CPU mirror of the drawn surface for picking and particle births.
pub(crate) fn world_vertex<'a>(
    scene: &'a crate::RenderScene,
    inst: &'a SkinnedInstance,
    data: &'a crate::MeshData,
) -> impl Fn(usize) -> Vec3 + 'a {
    let baked = inst
        .baked
        .and_then(|b| {
            Some(
                scene
                    .objects
                    .baked_clips
                    .get(b.clip as usize)?
                    .palette(b.frame),
            )
        })
        .map(crate::JointPalette::from);
    let skin = scene.skin(inst.mesh);
    let morphs = scene
        .morphs()
        .get(inst.mesh.index())
        .and_then(Option::as_ref);
    let deformed = inst
        .deformed
        .and_then(|idx| scene.objects.deformed_vertices.get(idx as usize));
    let targets = morphs
        .filter(|_| deformed.is_none() && inst.morph_weights.iter().any(|&w| w != 0.0))
        .map_or(&[][..], |m| m.positions.as_slice());
    move |k: usize| {
        let v = &data.vertices[k];
        let palette = match inst.baked {
            Some(_) => baked.as_ref(),
            None => scene.objects.joint_palettes.get(inst.palette as usize),
        };
        let p = deformed
            .and_then(|d| d.positions.get(k).copied())
            .unwrap_or_else(|| Vec3::from(v.position));
        let posed = posed_position(
            p,
            k,
            targets,
            &inst.morph_weights,
            palette.map_or(&[][..], |p| p.matrices.as_slice()),
            palette
                .and(skin)
                .and_then(|s| s.joints.get(k).zip(s.weights.get(k))),
        );
        inst.transform.transform_point3(posed)
    }
}

#[test]
fn surface_births_follow_each_instances_morph_and_joint_before_world_transform() {
    use crate::particles::{MESH_SAMPLE_POINTS, MeshSamples};
    let mut scene = crate::RenderScene::new();
    let mesh = scene.add_skinned_mesh(
        crate::MeshData {
            vertices: [Vec3::ZERO, Vec3::X, Vec3::Y]
                .map(|p| crate::Vertex {
                    position: p.to_array(),
                    ..Default::default()
                })
                .to_vec(),
            indices: vec![0, 1, 2],
        },
        SkinData {
            joints: vec![[0; 4]; 3],
            weights: vec![[1., 0., 0., 0.]; 3],
        },
    );
    scene.set_morph_targets(
        mesh,
        MorphTargets {
            positions: vec![vec![Vec3::Z; 3]],
            normals: None,
        },
    );
    let material = scene.add_material(crate::Material::default());
    scene.objects.joint_palettes = vec![
        JointPalette::from(vec![Mat4::IDENTITY]),
        JointPalette::from(vec![Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2)]),
    ];
    let data = scene.mesh(mesh).unwrap();
    let samples = MeshSamples::new(data);
    let mut first = vec![[0.; 4]; MESH_SAMPLE_POINTS * 2];
    let a = SkinnedInstance::new(mesh, material, Mat4::IDENTITY, 0);
    samples.write(&mut first, world_vertex(&scene, &a, data));
    assert_eq!(first, crate::mesh_points(data));
    let mut b = SkinnedInstance::new(mesh, material, Mat4::from_translation(Vec3::X * 4.), 1);
    b.morph_weights[0] = 0.5;
    let mut second = first.clone();
    samples.write(&mut second, world_vertex(&scene, &b, data));
    for (p, q) in first
        .as_chunks::<2>()
        .0
        .iter()
        .zip(second.as_chunks::<2>().0)
    {
        assert!(
            Vec3::from_array([q[0][0], q[0][1], q[0][2]])
                .abs_diff_eq(Vec3::new(4.5, p[0][1], -p[0][0]), 1e-5)
        );
        assert!(Vec3::from_array([q[1][0], q[1][1], q[1][2]]).abs_diff_eq(Vec3::X, 1e-5));
    }
}

/// An eye bound at head height, on a head a crouch brings down and forward,
/// with a blink half on: the box culling tests holds it where it is drawn.
#[test]
fn a_morphing_instances_box_follows_its_pose() {
    let mut scene = crate::RenderScene::new();
    let bound = [
        Vec3::new(-0.01, 1.6, 0.1),
        Vec3::new(0.01, 1.6, 0.1),
        Vec3::new(0.0, 1.62, 0.1),
    ];
    let data = crate::MeshData {
        vertices: bound
            .map(|p| crate::Vertex {
                position: p.to_array(),
                ..Default::default()
            })
            .to_vec(),
        indices: vec![0, 1, 2],
    };
    let skin = SkinData {
        joints: vec![[0; 4]; 3],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; 3],
    };
    let boxes = joint_boxes(&bound.map(|p| p.to_array()), &skin);
    let mesh = scene.add_skinned_mesh(data, skin);
    let targets = MorphTargets {
        positions: vec![
            vec![Vec3::ZERO; 3],
            vec![
                Vec3::new(0.0, -0.008, 0.0),
                Vec3::ZERO,
                Vec3::new(0.0, 0.0, 0.03),
            ],
        ],
        normals: None,
    };
    let reaches = morph_reaches(&targets);
    assert_eq!(reaches, [0.0, 0.03]);
    scene.set_morph_targets(mesh, targets);
    let palette = vec![
        Mat4::from_translation(Vec3::new(0.0, -0.4, 0.3))
            * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_6),
    ];
    scene.objects.joint_palettes = vec![JointPalette::from(palette.clone())];
    let material = scene.add_material(crate::Material::default());
    let at = Mat4::from_translation(Vec3::X * 4.0);
    let mut eye = SkinnedInstance::new(mesh, material, at, 0);
    eye.morph_weights[1] = 0.5;
    let centre = Vec3::new(0.0, 1.61, 0.1);
    let half = Vec3::new(0.01, 0.01, 0.0);
    let (lo, hi) = skinned_box(&eye, Some((centre, half)), &boxes, &palette, None, 0.015);
    let data = scene.mesh(mesh).unwrap();
    let drawn = world_vertex(&scene, &eye, data);
    for p in (0..3).map(drawn) {
        assert!(
            p.cmpge(lo).all() && p.cmple(hi).all(),
            "{p} outside {lo}..{hi}"
        );
    }
    // As small as the eye it holds, or it would never be culled.
    assert!((hi - lo).max_element() < 0.08, "{lo}..{hi}");
}

/// Ways this could fail: one man changing clip writes every bake again, a
/// bake moves under those who play it, two in use overlap, a clip changed in
/// place keeps its old frames, or the dead are never cleared away.
#[test]
fn a_bake_is_written_once_and_stays_while_others_come_and_go() {
    use std::collections::BTreeSet;
    let mut scene = crate::RenderScene::new();
    let clip = |frames: usize| BakedClip {
        joints: 2,
        frames: vec![Mat4::from_scale(Vec3::splat(frames as f32)); 2 * frames].into(),
        of: None,
    };
    scene.objects.baked_clips = (2..8).map(clip).collect();
    let vertex = crate::Vertex::default();
    let mesh = scene.add_skinned_mesh(
        crate::MeshData {
            vertices: vec![vertex; 4],
            indices: vec![0, 1, 2],
        },
        SkinData {
            joints: vec![[0; 4]; 4],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; 4],
        },
    );
    let mut bakes = BakeCache::default();
    let mut play = |scene: &crate::RenderScene, used: &[u32], posed: &[u32], capacity| {
        bakes.place(scene, &BTreeSet::from_iter(used.iter().copied()), capacity);
        for &id in posed {
            let count = 4 * scene.objects.baked_clips[id as usize].frame_count();
            bakes.reserve(scene, mesh.index(), id, count).unwrap();
        }
        let mut spans: Vec<_> = (bakes.clips.values().chain(bakes.vertices.values()))
            .map(|p| (p.at, p.at + p.size))
            .collect();
        spans.sort_unstable();
        assert!(spans.windows(2).all(|w| w[0].1 <= w[1].0), "{spans:?}");
        assert!(spans.iter().all(|s| s.0 % 3 == 0));
        let at: Vec<usize> = used.iter().map(|id| bakes.clips[id].at).collect();
        (at, bakes.take_fresh(scene))
    };
    let (first, written) = play(&scene, &[1, 3], &[1], 1000);
    assert_eq!(written.len(), 3);
    assert!(play(&scene, &[1, 3], &[1], 1000).1.is_empty());
    // One comes that sorts before both; then he goes, and comes again.
    let (at, written) = play(&scene, &[0, 1, 3], &[1], 1000);
    assert_eq!((&at[1..], written.len()), (&first[..], 1));
    assert_eq!((written[0].0, written[0].1.len()), (at[0], 2 * 2 * 3));
    assert!(play(&scene, &[3], &[], 1000).1.is_empty());
    assert!(play(&scene, &[0, 1, 3], &[1], 1000).1.is_empty());
    // A clip changed in place is written again, with what it poses.
    scene.objects.baked_clips[1] = clip(9);
    let (_, written) = play(&scene, &[1, 3], &[1], 1000);
    assert_eq!(written.len(), 2);
    assert_eq!(written[0].1[0][0], 9.0);
    // Full of the dead: those in use alone are placed anew.
    let (at, written) = play(&scene, &[3, 5], &[], 180);
    assert_eq!((at, written.len()), (vec![0, 30], 2));
}
