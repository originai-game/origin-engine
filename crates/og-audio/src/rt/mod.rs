//! Real-time audio infrastructure: lock-free SPSC rings, atomic telemetry,
//! and off-RT background decoding.

pub mod decode_worker;
pub mod ring;

pub use decode_worker::AudioDecodeWorker;
pub use ring::{
    AtomicMixStats, AudioRtBus, BusMeterFact, BusMeterSnapshot, DecodeRequest, DecodeResponse,
    SpscRing,
};
