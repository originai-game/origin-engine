//! Zero-copy 256 KiB Data Plane v2 (`og-runtime`).
//!
//! Cohesive submodules (per #48 modularity rule):
//! - [`frame_header`]: 256B `FrameHeader` (`SHARED_BYTES[0x0000..0x0100)`) rev/dirty gates & clock
//! - [`rng_slot`]: 32B local deterministic Mulberry32 `RngSlot` (`0x80..0xA0`)
//! - [`wire_v2`]: `OGW2` schema-hash handshake, structured `Error` scratch codec & binary `MQP2`
//! - [`command_buffer`]: 12-opcode 8B-aligned `TickCommandBuffer` (`0x5100..0x40000`) & `EntityPreAllocPool`
//! - [`views`]: generation-stamped [`views::ActiveViewTable`] (zero `'static` transmute)

pub mod command_buffer;
pub mod frame_header;
pub mod rng_slot;
pub mod views;
pub mod wire_v2;
