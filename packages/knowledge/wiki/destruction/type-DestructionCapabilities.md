<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="type-DestructionCapabilities"></a>

### `DestructionCapabilities` (struct)

What destruction does on this device.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `visualDebris` | `boolean` | `false` | — | — | — | Whether og.Destructible.debris pieces and bursts are simulated and drawn on the GPU here (a renderer with compute passes: og.render.capabilities' compute); false draws none. Pieces given to `debris` are never bodies, on any device, so a game never depends on it. |
| `maxVisualDebris` | `number` | `0` | — | — | — | The most fine pieces the GPU layer holds at once: past it the oldest go first (og.Destruction.debrisLifetime takes them sooner). |
| `visualDebrisContacts` | `string` | `""` | — | — | — | What the GPU pieces collide with: `world` (the colliders that are boxes, spheres and terrains); they pass through each other and through the chunks that are bodies. |

```rust
/// What destruction does on this device.
pub struct DestructionCapabilities {
    /// Whether og.Destructible.debris pieces and bursts are simulated and drawn on the GPU here (a renderer with compute passes: og.render.capabilities' compute); false draws none. Pieces given to `debris` are never bodies, on any device, so a game never depends on it.
    pub visualDebris: bool,
    /// The most fine pieces the GPU layer holds at once: past it the oldest go first (og.Destruction.debrisLifetime takes them sooner).
    pub maxVisualDebris: u32,
    /// What the GPU pieces collide with: `world` (the colliders that are boxes, spheres and terrains); they pass through each other and through the chunks that are bodies.
    pub visualDebrisContacts: String,
}
```

<sub>Module `destruction` line 326</sub>
