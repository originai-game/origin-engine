# og-physics

Rapier 2D/3D with enhanced determinism over ECS records, scheduled as
`og.physics`. The same state block saves rigid simulation, contacts, solver
state and the engine's controllers, vehicles, ropes/cloth, soft bodies, fluids,
water and destruction state. Snapshot/restore resumes the simulation.

[`src/lib.rs`](src/lib.rs) maps the public API and mechanism directories.
[`src/tick.rs`](src/tick.rs) owns scheduling, `gather.rs` reads components and
`persist.rs` owns state persistence. Exact components and query parameters are
in [`api/physics.rs`](../og-api/api/physics.rs).

Engine-facing semantics are not Rapier aliases: collider/query box sizes are
full extents; `applyForce` lasts one tick; kinematic bodies integrate `Velocity`
and accept Transform teleports. Multi-hit rays sort by distance then entity.
Queries, contacts and timers follow tick order; render interpolation never
feeds back into physics. Lanes thresholds and their measured reasons live in
source. See [determinism](../../docs/design.md#24-time-and-determinism).
