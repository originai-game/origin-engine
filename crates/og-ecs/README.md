# og-ecs

Reflected archetype ECS with per-field columns, fixed ticks, seeded randomness,
events, scheduling, names and whole-world snapshots. [`src/lib.rs`](src/lib.rs)
maps the public Rust API and its storage/access contracts.

Systems declare reads, writes and queries. Structural commands apply in order
after each system; events sent in a tick become readable the next tick.
Iteration is archetype creation order, then row order. Column views expire
when structural changes move storage.

Snapshots include allocator, schemas, components, resources, event queues,
names and module state blocks. Restore validates before changing state and
requires the exact engine build. Schedules remain code and must match.
Hot reload can remap reflected fields inside this build; it is not an old-save
reader. See [`src/snapshot.rs`](src/snapshot.rs) and [design](../../docs/design.md#24-time-and-determinism).
