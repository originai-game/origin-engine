# og-ai

Checked behavior trees, tick state machines, perception, per-agent blackboards,
[navigation](src/nav/README.md) and steering over `og-core`/`og-ecs`.
The host supplies hearing and occlusion queries; this crate links no audio.

- `decide/`: native definitions, validation and tree/machine execution.
- `sense.rs`: sight and hearing.
- `system/`: `og.ai`, blackboards, game actions and command delivery.
- `nav/`, `steer/`: pathfinding and agent movement.

Games author `file.behaviour` declarations with canonical subtree references.
Cook compiles checked data and inlines subtrees; runtime needs no author source.
Agents think in query order. Blackboard, timers, perception memory, machine
state and pending noises snapshot with the world. Exact author/runtime members
belong to the generated API, queried with `og api show`.
