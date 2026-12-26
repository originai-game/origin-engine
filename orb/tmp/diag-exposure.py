# temporary: Renderer::diag_exposure reads the adapted exposure texel
import sys
p=sys.argv[1]+'/crates/og-render/src/renderer/readback.rs'
s=open(p).read()
s=s.replace("    /// A copy of a particle system's slots after","""    pub fn diag_exposure(&self) -> [f32; 4] {
        let Some(slot) = self.post.exposure.diag_slot() else { return [f32::NAN; 4] };
        let read = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 256, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(self.post.exposure.diag_texture(slot).as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &read, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: None } }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
        self.queue.submit([enc.finish()]);
        let slice = read.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.wait_idle().unwrap();
        let v = slice.get_mapped_range().unwrap();
        bytemuck::pod_read_unaligned(&v[..16])
    }

    /// A copy of a particle system's slots after""",1)
open(p,'w').write(s)
p=sys.argv[1]+'/crates/og-render/src/post/mod.rs'
s=open(p).read()
s=s.replace("/// `struct FxPost` in fxpost.wgsl.","""impl ExposureState {
    pub fn diag_slot(&self) -> Option<usize> { self.drawn.map(|d| d.0) }
    pub fn diag_texture(&self, i: usize) -> &wgpu::Texture { &self.textures[i] }
}

/// `struct FxPost` in fxpost.wgsl.""",1)
open(p,'w').write(s)
p=sys.argv[1]+'/crates/og-render/src/renderer/render/draw_frame.rs'
s=open(p).read()
s=s.replace("        if scene.frame.display && crate::deferred::skipped_now() == 0 {\n            self.awaiting","""        if std::env::var_os("OG_DIAG_EV").is_some() && scene.frame.tick.is_multiple_of(6) {
            eprintln!("EV tick {} {:?} pre/adapted {:?}", scene.frame.tick, scene.frame.camera.exposure, self.diag_exposure());
        }
        if scene.frame.display && crate::deferred::skipped_now() == 0 {
            self.awaiting""",1)
open(p,'w').write(s)
