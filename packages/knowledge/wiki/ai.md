<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `ai` module

Enemy and NPC AI as checked data: file.behaviour TypeScript declarations compile trees and tick state machines to native fields. Perception checks sight cones against physics occlusion and hears spatial sounds and game noises; each agent has a blackboard.

An entity with an og.AiAgent (and an og.Transform) thinks in the og.ai system before the game's systems: perception first, then its tree or machine, whose running action moves it through its og.NavAgent or runs one of the game's commands before the next tick. Deterministic; memories and blackboards are in snapshots.

- **TypeScript**: functions are the namespace `og.ai`; components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! Enemy and NPC AI as checked data: file.behaviour TypeScript declarations compile trees and tick state machines to native fields. Perception checks sight cones against physics occlusion and hears spatial sounds and game noises; each agent has a blackboard.
//! An entity with an og.AiAgent (and an og.Transform) thinks in the og.ai system before the game's systems: perception first, then its tree or machine, whose running action moves it through its og.NavAgent or runs one of the game's commands before the next tick. Deterministic; memories and blackboards are in snapshots.
#![og::module(ai, split(nav))]
  // declarations follow, each on its own page
```

<sub>Module `ai` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`Behaviour`](ai/type-Behaviour.md) | handle |  | A loaded behaviour tree or state machine. |
| [`Behaviour()`](#column-Behaviour) | column kind |  | A Behaviour handle field. |
| [`AI_RUNNING`](#const-AI_RUNNING) | constant |  | AiAgent.status: the tree or state is still running. |
| [`AI_SUCCESS`](#const-AI_SUCCESS) | constant |  | AiAgent.status: the tree succeeded on the last think. |
| [`AI_FAILURE`](#const-AI_FAILURE) | constant |  | AiAgent.status: the tree failed on the last think. |
| [`AI_INTERRUPTED`](#const-AI_INTERRUPTED) | constant |  | AiActionStopped.result: the action stopped before the game finished it (another branch won, the state changed, the agent restarted). |
| [`og.AiAgent`](ai/record-AiAgent.md) | component |  | An entity that thinks with a behaviour. |
| [`og.Perception`](ai/record-Perception.md) | component |  | What an agent sees and hears. |
| [`og.Perceivable`](ai/record-Perceivable.md) | component |  | Something agents of other teams can see. |
| [`og.AiChanged`](ai/record-AiChanged.md) | event |  | An agent's state or running node changed (systems read it the tick after). |
| [`og.AiActionStarted`](ai/record-AiActionStarted.md) | event |  | A game action (kind: 'game' in a behaviour) started: play its animation, open its door or speak its dialogue, then call og.ai.finish when it ends; until then the node runs. |
| [`og.AiActionStopped`](ai/record-AiActionStopped.md) | event |  | A game action stopped: the game finished it (og.ai.finish), or the behaviour moved on first (stop playing it). |
| [`BehaviourInfo`](ai/type-BehaviourInfo.md) | struct |  | A loaded behaviour. |
| [`NoiseDesc`](ai/type-NoiseDesc.md) | desc struct |  | A noise agents may hear next tick. |
| [`AiDescription`](ai/type-AiDescription.md) | struct |  | What an agent is doing. |
| [`og.ai.load`](ai/fn-load.md) | function | `(world: World, path: string): Result<BehaviourInfo>` | Load native behaviour fields compiled from a checked file.behaviour declaration. |
| [`og.ai.create`](ai/fn-create.md) | function | `(world: World, definition: WireValue): Result<BehaviourInfo>` | Compile a structured behaviour now. |
| [`og.ai.get`](ai/fn-get.md) | function | `(world: World, entity: Entity, key: string): WireValue` | A blackboard value of an agent as of its last think. |
| [`og.ai.set`](ai/fn-set.md) | function | `(world: World, entity: Entity, key: string, value: WireValue): Result<void>` | Set a blackboard value of an agent: a number, a boolean, a point `{x, y, z}` or an entity handle `{entity}`. |
| [`og.ai.restart`](ai/fn-restart.md) | function | `(world: World, entity: Entity): Result<void>` | Start an agent's behaviour afresh at its next think, as a new behaviour would: a machine in its initial state (its entry actions run again), a tree at its root, every timer and cooldown reset, the bl… |
| [`og.ai.finish`](ai/fn-finish.md) | function | `(world: World, entity: Entity, success: boolean, action?: string): boolean` | End an agent's running game actions (og.AiActionStarted): each answers success or failure at the agent's next think and sends og.AiActionStopped. |
| [`og.ai.noise`](ai/fn-noise.md) | function | `(world: World, desc?: NoiseDesc): Result<void>` | Make a noise agents may hear next tick (a gunshot, a door, a thrown stone). |
| [`og.ai.describe`](ai/fn-describe.md) | function | `(world: World, entity: Entity): AiDescription \| null` | What an agent is doing: its state, the node it runs and the path to it, its status, its blackboard and its target. |

## Column kinds

Each is a factory, `Behaviour(value?, options?)`, that makes one field of a component or resource layout.

| Column | Value | Typed array | Stride | Doc |
|---|---|---|---|---|
| <a id="column-Behaviour"></a>`Behaviour` | `Behaviour` | `Uint32Array` | 2 | A Behaviour handle field. |

```rust
/// A Behaviour handle field.
#[og::column(array = Uint32Array, stride = 2, value = Behaviour)]
pub struct Behaviour;
```

<sub>Module `ai` line 9</sub>

## Constants

| Constant | Type | Value | Doc |
|---|---|---|---|
| <a id="const-AI_RUNNING"></a>`AI_RUNNING` | `number` | `1` | AiAgent.status: the tree or state is still running. |
| <a id="const-AI_SUCCESS"></a>`AI_SUCCESS` | `number` | `2` | AiAgent.status: the tree succeeded on the last think. |
| <a id="const-AI_FAILURE"></a>`AI_FAILURE` | `number` | `3` | AiAgent.status: the tree failed on the last think. |
| <a id="const-AI_INTERRUPTED"></a>`AI_INTERRUPTED` | `number` | `4` | AiActionStopped.result: the action stopped before the game finished it (another branch won, the state changed, the agent restarted). |

```rust
/// AiAgent.status: the tree or state is still running.
pub const AI_RUNNING: u32 = 1;
```

<sub>Module `ai` line 13</sub>

```rust
/// AiAgent.status: the tree succeeded on the last think.
pub const AI_SUCCESS: u32 = 2;
```

<sub>Module `ai` line 16</sub>

```rust
/// AiAgent.status: the tree failed on the last think.
pub const AI_FAILURE: u32 = 3;
```

<sub>Module `ai` line 19</sub>

```rust
/// AiActionStopped.result: the action stopped before the game finished it (another branch won, the state changed, the agent restarted).
pub const AI_INTERRUPTED: u32 = 4;
```

<sub>Module `ai` line 22</sub>
