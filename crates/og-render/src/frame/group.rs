//! The frame group's entries: the one list every frame group is made from
//! (frame.wgsl, `Renderer::frame_layout`).

/// What a frame group binds of its own, beside what every frame group
/// shares ([`Renderer::frame_entries`]).
pub(crate) struct FrameGroupParts<'a> {
    /// Its camera's frame uniform.
    pub uniform: wgpu::BindingResource<'a>,
    /// Its camera's light tables: the records and its clusters
    /// (clusters.rs `LIGHT_TABLES_AT`).
    pub lights: &'a wgpu::Buffer,
    /// The screen-space reflections it reads (ssr.rs: the frame's or none).
    pub ssr: &'a wgpu::TextureView,
}

impl crate::Renderer {
    /// A frame group's entries by binding (frame.wgsl, `frame_layout`):
    /// the one list every frame group is made from.
    pub(crate) fn frame_entries<'a>(
        &'a self,
        parts: FrameGroupParts<'a>,
    ) -> Vec<(u32, wgpu::BindingResource<'a>)> {
        let ibl = self.lights.ibl.views();
        vec![
            (0, parts.uniform),
            (
                1,
                wgpu::BindingResource::TextureView(&self.shadows.atlas.array_view),
            ),
            (2, wgpu::BindingResource::Sampler(&self.shadows.compare)),
            (
                3,
                wgpu::BindingResource::TextureView(&self.lights.reflections.view),
            ),
            (
                4,
                wgpu::BindingResource::TextureView(&self.lights.field.moments.view),
            ),
            (
                5,
                wgpu::BindingResource::TextureView(&self.lights.worn.view),
            ),
            (6, wgpu::BindingResource::Sampler(&ibl.sampler)),
            (7, parts.lights.as_entire_binding()),
            (8, self.lights.field.buffer.as_entire_binding()),
            (9, self.lights.ltc.as_entire_binding()),
            (10, self.lights.caustic_grid.as_entire_binding()),
            (11, wgpu::BindingResource::TextureView(parts.ssr)),
            (
                12,
                wgpu::BindingResource::TextureView(&self.sky.cloud_shadow.view),
            ),
            (
                13,
                wgpu::BindingResource::TextureView(&self.shadows.cookies.view),
            ),
            (
                15,
                wgpu::BindingResource::TextureView(&self.shadows.atlas.pages.table),
            ),
        ]
    }

    /// A frame group of `layout` over `parts` (frame_entries).
    pub(crate) fn frame_group(
        &self,
        label: &str,
        layout: &wgpu::BindGroupLayout,
        parts: FrameGroupParts<'_>,
    ) -> wgpu::BindGroup {
        crate::volumetric::bind_at(&self.device, label, layout, &self.frame_entries(parts))
    }

    /// Cached variant of [`Self::frame_group`] backed by `self.lights.frame_groups`,
    /// avoiding per-frame `BindGroup` churn for views and live-sky cubemap faces.
    pub(crate) fn cached_frame_group(
        &self,
        label: &str,
        layout: &wgpu::BindGroupLayout,
        parts: FrameGroupParts<'_>,
    ) -> wgpu::BindGroup {
        let Some((_, frame_bind_group, _, _)) = self.lights.environment.as_ref() else {
            return self.frame_group(label, layout, parts);
        };
        let wgpu::BindingResource::Buffer(at) = &parts.uniform else {
            return self.frame_group(label, layout, parts);
        };
        let key = (
            frame_bind_group.clone(),
            layout.clone(),
            (at.buffer.clone(), at.offset),
            [
                &self.lights.reflections.view,
                &self.lights.field.moments.view,
                parts.ssr,
                &self.sky.cloud_shadow.view,
                &self.shadows.atlas.array_view,
                &self.shadows.cookies.view,
            ]
            .map(Clone::clone),
            [
                parts.lights,
                &self.lights.field.buffer,
                &self.lights.caustic_grid,
            ]
            .map(Clone::clone),
            None,
        );
        self.lights
            .frame_groups
            .borrow_mut()
            .get_or_insert_with(key, || self.frame_group(label, layout, parts))
            .clone()
    }
}
