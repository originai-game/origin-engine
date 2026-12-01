# og-ecs

The reflected archetype ECS ([`src/lib.rs`](src/lib.rs)). Structural commands
apply after each system; iteration follows archetype creation then row order.
Snapshots ([`src/snapshot.rs`](src/snapshot.rs)) hold the whole world and
restore only into the exact engine build.
