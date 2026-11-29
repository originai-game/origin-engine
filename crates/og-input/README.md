# og-input

Clock-free input resources/events, injected input, action maps, rebinding,
device glyphs and the browser SharedArrayBuffer ring. [`src/lib.rs`](src/lib.rs)
locates each module and exports the Rust API.

Hosts supply keyboard, pointer, text/composition, gamepad and accessibility
input; the engine applies it at tick boundaries. Edges last one tick. Input
resources, event queues and action state participate in snapshots and replay.
Pointer lock separates the game's request from the host's actual lock state.

[`src/actions/`](src/actions/) owns action contexts and saved bindings;
[`src/ring.rs`](src/ring.rs) owns the ring layout. Exact game fields and methods
are in [`api/input.rs`](../og-api/api/input.rs) and `og api show`.
