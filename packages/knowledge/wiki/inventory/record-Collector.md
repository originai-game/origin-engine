<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`inventory`](../inventory.md) · [index](../index.md)

<a id="record-Collector"></a>

### `og.Collector` (component)

What takes an og.Pickup whose sensor it is inside (its entity's collider): into `container`.

Also known as: picker, auto loot, magnet, player pickup, vacuum items

Token `og.Collector`, registered under the schema name `og.Collector`; its value type is `Collector`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `container` | `Entity` | `0` | — | — | — | The og.Container what it picks up goes into; 0 uses the collector's own entity if it carries og.Container. |

```rust
/// What takes an og.Pickup whose sensor it is inside (its entity's collider): into `container`.
#[og::aliases("picker, auto loot, magnet, player pickup, vacuum items")]
#[og::component]
pub struct Collector {
    /// The og.Container what it picks up goes into; 0 uses the collector's own entity if it carries og.Container.
    pub container: Entity,
}
```

<sub>Module `inventory` line 43</sub>
