//! OGWire metadata around shared native memory. Column and record bytes remain
//! memory views; their headers and update ranges use these generated records.
#![og::module(memoryview, visibility = internal)]

/// Time-scale facts delivered to a system callback.
pub struct SystemTimeScale {
    /// Authored simulation time multiplier, read as the game's number.
    pub scale: f64,
    /// Remaining hit-stop ticks.
    pub hitStopTicks: f64,
    /// This tick's scaled seconds.
    pub scaledDt: f64,
    /// Accumulated scaled seconds.
    pub scaledElapsed: f64,
}

/// One archetype's shared-memory views.
pub struct MemoryArchetype {
    /// The engine's view handle.
    pub view: u32,
    /// Live rows.
    pub count: u32,
    /// Registered component ids in this archetype.
    pub types: List<u32>,
}

/// A page of query metadata written to the shared buffer as OGWire.
pub struct MemoryQueryPage {
    /// Total archetypes; request another page when more remain.
    pub total: u32,
    /// Simulation tick these views belong to.
    pub tick: u32,
    /// Live layout mutation counter.
    pub epoch: u32,
    /// Views fitting in this page.
    pub archetypes: List<MemoryArchetype>,
}

/// A named component field's native byte range in a partial write.
pub struct MemoryRange {
    /// Byte offset within the packed component.
    pub offset: u32,
    /// Bytes to copy from shared memory.
    pub size: u32,
}

/// One zero-copy column's metadata; the column bytes are not serialized.
pub struct MemoryColumn {
    /// Native pointer or wasm byte offset, an integer at most 2^53 - 1.
    pub address: f64,
    /// Column size in bytes.
    pub length: u32,
    /// Whether the runtime borrowed this column for writing.
    pub writable: bool,
}
