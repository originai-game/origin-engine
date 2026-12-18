//! Typed reports carried by the web host's OGWire extras, outside the game bindings.
#![og::module(webhost, visibility = internal)]

/// The renderer's WebGPU device, before the browser adds adapter identity.
pub struct WebGpuReport {
    /// Whether the adapter is software.
    pub fallback: bool,
    /// Device limits, keyed by their WebGPU names.
    pub limits: Map<f64>,
    /// Enabled WebGPU feature names.
    pub features: List<String>,
}

/// A live edit's measured work; failures use Result's reason.
pub struct HostDevRefresh {
    /// Total elapsed milliseconds.
    pub ms: f64,
    /// Elapsed milliseconds by named step.
    pub steps: Map<f64>,
    /// Warnings raised by the edit.
    pub warnings: List<String>,
}

/// Pipelines compiled by the web renderer's cache.
pub struct WebPipelineStats {
    /// Requests submitted asynchronously.
    pub requested: u32,
    /// Asynchronous requests completed or refused.
    pub settled: u32,
    /// Queued or in-flight requests needed by the frame, excluding speculative work.
    pub framePending: u32,
    /// Pipelines made synchronously at entry creation.
    pub sync: u32,
    /// Asynchronous requests completed synchronously at a waiting use.
    pub waited: u32,
    /// Cache entries requesting asynchronous compilation.
    pub asks: u32,
}

/// One asynchronous pipeline request and its completion, if settled.
pub struct WebPipelineCompile {
    /// Pipeline label.
    pub label: String,
    /// Request time in milliseconds.
    pub asked: f64,
    /// Time the engine dispatched the job to the browser bridge, or null if never dispatched.
    pub dispatched: Option<f64>,
    /// Completion time in milliseconds, or null while compiling.
    pub made: Option<f64>,
    /// Completion path, or null while compiling.
    pub how: Option<String>,
}

/// Work split over lanes at one named site.
pub struct WebLaneCount {
    /// Calls split over the pool.
    pub calls: f64,
    /// Items processed by those calls.
    pub items: f64,
}

/// The lanes available to this module and the work they have performed.
pub struct WebLanesReport {
    /// Whether parallel work is enabled and available.
    pub on: bool,
    /// Threads available to the pool.
    pub threads: u32,
    /// Pool implementation name.
    pub pool: String,
    /// Why execution is serial, or empty when parallel.
    pub why: String,
    /// Total calls split over the pool.
    pub parallelCalls: f64,
    /// Total items processed by parallel calls.
    pub parallelItems: f64,
    /// Calls and items by site name.
    pub sites: Map<WebLaneCount>,
}

/// The first Rust panic recorded before a wasm trap.
pub struct WebPanicReport {
    /// Always panic.
    pub kind: String,
    /// The panic's message.
    pub message: String,
    /// File, line and column, or empty if unknown.
    pub location: String,
    /// The world's tick when the panic happened.
    pub tick: f64,
    /// Lane site, or null on the engine thread.
    pub lane: Option<String>,
}

/// Counters from a host audio sink and decode bank. Sink-specific fields are absent on other sinks.
pub struct HostAudioStats {
    /// Native sink mode; absent for the web's driven mixer.
    #[og::optional]
    pub mode: String,
    /// Output sample rate, or zero for a null sink.
    pub sampleRate: u32,
    /// Command packets consumed by a headless sink.
    #[og::optional]
    pub packets: f64,
    /// Play commands consumed by a headless sink.
    #[og::optional]
    pub plays: f64,
    /// Stream resynchronizations consumed by a headless sink.
    #[og::optional]
    pub resyncs: f64,
    /// Hash of the headless sink's command stream, in hexadecimal.
    #[og::optional]
    pub receivedHash: String,
    /// Native output device name.
    #[og::optional]
    pub device: String,
    /// Native device clock reanchors.
    #[og::optional]
    pub reanchors: f64,
    /// Stereo frames rendered.
    pub frames: f64,
    /// Commands consumed.
    pub commands: f64,
    /// Active voices.
    pub voices: f64,
    /// Most voices active at once.
    pub voicesPeak: f64,
    /// Commands received after their intended sample.
    pub late: f64,
    /// Samples limited by the output limiter.
    pub limited: f64,
    /// Frames skipped to catch the web mixer up to the world.
    #[og::optional]
    pub skipped: f64,
    /// Commands dropped by the link.
    pub dropped: f64,
    /// Frames the web mixer remains behind the world.
    #[og::optional]
    pub behind: f64,
    /// Frames decoded ahead of playback.
    pub decodedAhead: f64,
    /// Frames decoded at playback because decode-ahead missed them.
    pub decodeMisses: f64,
    /// Decode jobs waiting.
    pub decodeQueued: f64,
    /// Decode jobs dispatched to a web decoder Worker.
    #[og::optional]
    pub decodeInFlight: f64,
}

/// The boot's texture cache fill; ask again while pending is nonzero.
pub struct WebPreparedTextures {
    /// Basis textures in the bundle outside streaming groups.
    pub total: u32,
    /// Textures still being transcoded.
    pub pending: u32,
    /// Chosen format names joined by plus signs, in first-use order.
    pub formats: String,
}
