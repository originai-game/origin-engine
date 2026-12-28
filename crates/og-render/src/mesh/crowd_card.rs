//! A crowd's impostor cards as the scatter renderer draws them (crowd.rs
//! **Impostors**, `crowd_card.wgsl`): their inputs, their batches, where a
//! pass's cards come from and a card record's vertex layout.

use glam::Vec3;

/// A crowd card's record (crowd.rs `card_record`, `CardIn`): a skinned
/// record's stride, its transform's columns, then (its place, flash, flash
/// colour, tint), then the previous transform's columns.
pub(crate) const CARD_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: crate::skin::SKINNED_INSTANCE_STRIDE,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![4 => Float32x3, 5 => Float32x3, 6 => Float32x3, 7 => Float32x3, 8 => Uint32x4, 9 => Float32x3, 10 => Float32x3, 11 => Float32x3, 12 => Float32x3],
};

/// A crowd's impostor cards this frame (crowd.rs **Impostors**,
/// `crowd_card.wgsl`): its sphere in the model's space, its atlas's views
/// and frames and the elevation it was baked at (radians), its draw in the
/// crowd cull's table (the GPU path), its records among the frame's CPU
/// card records (the CPU path), whether it casts shadows and whether a
/// member carries its own weather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CardInput {
    pub center: Vec3,
    pub radius: f32,
    pub views: u32,
    pub frames: u32,
    pub elevation: f32,
    pub draw: u32,
    pub cpu: Option<(u32, u32)>,
    pub cast_shadows: bool,
    pub worn: bool,
}

/// A crowd's cards as drawn: its uniform slot, and its material group (the
/// atlas and its parts' colours, `crowd_impostor.rs`) once baked.
pub(crate) struct CardBatch {
    pub input: CardInput,
    pub(crate) offset: u32,
    pub group: Option<wgpu::BindGroup>,
}

/// Where a pass's crowd cards come from: the crowd cull's row (its records
/// and draws), the CPU path's records, or none.
#[derive(Clone, Copy)]
pub(crate) enum CardSource<'a> {
    None,
    Gpu(&'a dyn crate::cull_gpu::CulledRows, u32),
    Cpu,
}
