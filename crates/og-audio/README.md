# og-audio

Tick-side audio systems emit a deterministic command stream
([`src/system.rs`](src/system.rs)); the mixer ([`src/mixer.rs`](src/mixer.rs))
renders it to PCM outside the tick and never writes the world. Natively it
plays through cpal (`device` feature); on the web the Worker's PCM crosses a
SharedArrayBuffer ring to an AudioWorklet.
