//! Per-frame GPU upload budget and lazy batched command submission.

/// Soft per-frame CPU-to-GPU upload limiter (`0` = unlimited, e.g. captures
/// and scripted frames). Guarantees forward progress of at least one mesh
/// (when meshes are pending) and at least one texture (when textures are
/// pending) per frame without decimating geometry or downscaling textures.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UploadBudget {
    limit: u64,
    used: u64,
    did_mesh: bool,
    did_texture: bool,
}

impl UploadBudget {
    pub(crate) fn new(limit: u64) -> Self {
        Self {
            limit,
            used: 0,
            did_mesh: false,
            did_texture: false,
        }
    }

    #[inline]
    pub(crate) fn is_limited(&self) -> bool {
        self.limit > 0
    }

    #[inline]
    pub(crate) fn overflows(&self, bytes: u64) -> bool {
        self.limit > 0 && self.used.saturating_add(bytes) > self.limit
    }

    #[inline]
    pub(crate) fn record(&mut self, bytes: u64) {
        self.used = self.used.saturating_add(bytes);
    }

    #[inline]
    pub(crate) fn allow_mesh(&self, bytes: u64) -> bool {
        self.limit == 0
            || bytes == 0
            || !self.did_mesh
            || self.used.saturating_add(bytes) <= self.limit
    }

    #[inline]
    pub(crate) fn take_mesh(&mut self, bytes: u64) {
        if bytes > 0 {
            self.record(bytes);
            self.did_mesh = true;
        }
    }

    #[inline]
    pub(crate) fn allow_texture(&self, bytes: u64) -> bool {
        self.limit == 0
            || bytes == 0
            || !self.did_texture
            || self.used.saturating_add(bytes) <= self.limit
    }

    #[inline]
    pub(crate) fn take_texture(&mut self, bytes: u64) {
        if bytes > 0 {
            self.record(bytes);
            self.did_texture = true;
        }
    }
}

/// Lazily created `CommandEncoder` that batches upload-time copies and render
/// passes (mip generation, delta-mip splices, material packs), flushing before
/// exceeding `max_passes` (well under Metal's `MAX_COMMAND_BUFFERS`) and never
/// submitting an empty encoder.
pub(crate) struct UploadBatch {
    label: &'static str,
    encoder: Option<crate::Encoder>,
    passes: u32,
    max_passes: u32,
}

impl UploadBatch {
    pub(crate) fn new(label: &'static str, max_passes: u32) -> Self {
        Self {
            label,
            encoder: None,
            passes: 0,
            max_passes: max_passes.max(1),
        }
    }

    /// Returns the active encoder (creating it lazily) for copy commands that
    /// do not open render passes.
    pub(crate) fn encoder(&mut self, device: &wgpu::Device) -> &mut crate::Encoder {
        self.encoder.get_or_insert_with(|| {
            crate::Encoder::untimed(device.create_command_encoder(
                &wgpu::CommandEncoderDescriptor {
                    label: Some(self.label),
                },
            ))
        })
    }

    /// Reserves `count` render passes inside this batch, flushing first when
    /// adding them would exceed `max_passes`.
    pub(crate) fn reserve_passes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        count: u32,
    ) -> &mut crate::Encoder {
        if self.passes > 0 && self.passes.saturating_add(count) > self.max_passes {
            self.flush(queue);
        }
        self.passes = self.passes.saturating_add(count);
        self.encoder(device)
    }

    /// Submits the recorded work if any encoder was opened.
    pub(crate) fn flush(&mut self, queue: &wgpu::Queue) {
        if let Some(encoder) = self.encoder.take() {
            queue.submit(Some(encoder.finish()));
            self.passes = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlimited_budget_allows_everything() {
        let mut b = UploadBudget::new(0);
        assert!(!b.is_limited());
        assert!(!b.overflows(100_000_000));
        for _ in 0..10 {
            assert!(b.allow_mesh(100_000_000));
            b.take_mesh(100_000_000);
            assert!(b.allow_texture(100_000_000));
            b.take_texture(100_000_000);
        }
    }

    #[test]
    fn soft_limit_guarantees_one_mesh_and_one_texture_and_allows_zero_bytes() {
        let mut b = UploadBudget::new(1024);
        assert!(b.is_limited());
        assert!(b.overflows(4096));
        assert!(b.allow_texture(4096));
        // Oversized single mesh is allowed as first mesh (soft limit, no decimation).
        assert!(b.allow_mesh(4096));
        b.take_mesh(4096);
        // Second nonzero mesh is deferred, but 0-byte removal is always allowed.
        assert!(!b.allow_mesh(1));
        assert!(b.allow_mesh(0));
        // Even though meshes blew the budget, the first texture still makes progress.
        assert!(b.allow_texture(2048));
        b.take_texture(2048);
        assert!(!b.allow_texture(1));
        assert!(b.allow_texture(0));
    }

    #[test]
    fn shared_byte_accounting_across_meshes_assets_and_textures() {
        let mut b = UploadBudget::new(1000);
        assert!(b.allow_mesh(400));
        b.take_mesh(400);
        assert!(b.allow_mesh(300));
        b.take_mesh(300);
        assert!(!b.allow_mesh(301));
        b.record(200); // e.g. LUT / env map
        // 900 used: first texture (64 B) fits; second (64 B) would reach 1028 > 1000.
        assert!(b.allow_texture(64));
        b.take_texture(64);
        assert!(!b.allow_texture(64));
    }
}
