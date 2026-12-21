//! The last frame's vertices of a mesh that a compute pass writes: a
//! simulation surface's, a coat's strands.

use std::cell::Cell;

/// The vertices a mesh written in compute had the frame before, for its
/// motion vectors.
pub(crate) struct History {
    pub(crate) previous: wgpu::Buffer,
    initialized: Cell<bool>,
    /// The mesh's source changed since its vertices were last written.
    changed: Cell<bool>,
    /// `previous` holds what the vertices hold: the mesh is still.
    still: Cell<bool>,
    /// A change was left unwritten while nothing drew the mesh:
    /// `previous` is not last frame's.
    missed: Cell<bool>,
}

impl History {
    /// For vertices of `size` bytes, not written yet.
    pub(crate) fn new(device: &wgpu::Device, size: u64) -> Self {
        History {
            previous: crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("previous surface"),
                    size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ),
            initialized: Cell::new(false),
            changed: Cell::new(true),
            still: Cell::new(false),
            missed: Cell::new(false),
        }
    }

    pub(crate) fn change(&self) {
        self.changed.set(true);
    }

    /// Has `write` fill `output` when the source changed and the frame
    /// draws it (`drawn`). An unchanged mesh is left as it is, its previous
    /// vertices made its current ones once (no motion); a change while
    /// nothing draws it waits for a frame that does, which starts its
    /// motion afresh.
    pub(crate) fn encode(
        &self,
        encoder: &mut crate::Encoder,
        output: &wgpu::Buffer,
        reset: bool,
        drawn: bool,
        write: impl FnOnce(&mut crate::Encoder),
    ) {
        let changed = !self.initialized.get() || self.changed.get();
        if !drawn {
            self.missed.set(self.missed.get() || changed);
            return;
        }
        if !changed {
            if !self.still.get() {
                encoder.copy_buffer_to_buffer(output, 0, &self.previous, 0, output.size());
                self.still.set(true);
            }
            return;
        }
        let history = self.initialized.get() && !reset && !self.missed.get();
        if history {
            encoder.copy_buffer_to_buffer(output, 0, &self.previous, 0, output.size());
        }
        write(encoder);
        if !history {
            encoder.copy_buffer_to_buffer(output, 0, &self.previous, 0, output.size());
        }
        self.initialized.set(true);
        self.changed.set(false);
        self.still.set(!history);
        self.missed.set(false);
    }
}
