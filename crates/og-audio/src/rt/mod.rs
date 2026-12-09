//! Real-time audio infrastructure: lock-free SPSC channels (`rtrb`), atomic
//! telemetry, and off-RT background decoding.

pub mod decode_worker;
pub mod ring;

pub use decode_worker::AudioDecodeWorker;
pub use ring::{
    AtomicMixStats, AudioDecodeEndpoints, AudioRtBus, AudioRtEndpoints, AudioRtTelemetry,
    AudioSimTx, BusMeterFact, BusMeterSnapshot, DecodeRequest, DecodeResponse, RT_RING_CAPACITY,
    VISEME_SLOTS, VisemeWeights,
};
