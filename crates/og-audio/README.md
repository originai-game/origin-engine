# og-audio

Tick-side audio systems produce a deterministic command stream; the mixer
renders stereo PCM outside the tick and never writes the world. Snapshots and
hashes include playback state and command history, not PCM or device state.

- [`src/system.rs`](src/system.rs): component changes, playback and stream state.
- [`src/mixer.rs`](src/mixer.rs): voices, buses and mixing.
- [`src/decode.rs`](src/decode.rs): decoding beside the tick.
- [`src/sink.rs`](src/sink.rs): headless null/capture sinks.
- [`src/lib.rs`](src/lib.rs): exports, installation and an executable example.

The native device uses cpal. The web host sends Worker-mixed PCM through a
SharedArrayBuffer ring to an AudioWorklet; the page owns user-gesture unlock.
`playbackRate` changes both frequency and duration, not independent pitch.
Procedural sounds, music, effects and spatial controls are exposed by the
generated audio API. [Design](../../docs/design.md) owns the tick/presentation boundary.
