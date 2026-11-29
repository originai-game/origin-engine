<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`time`](../time.md) · [index](../index.md)

<a id="record-TimeGroup"></a>

### `og.TimeGroup` (component)

Which time group the entity is in (0 to 15): its animation (og.anim, flipbooks, 2D skeletons), its scaled tweens and its og.nav agent advance by scaledDt times og.time.setGroupScale's scale for the group, and its og.ParticleSystem's particles and og.Vfx effects spawn, age and advance at the group's scale alone (they follow neither the global scale nor hit stop). Physics stays on the global scale: a body in a slowed group falls at the world's pace. An entity without one is at the global pace.

Token `og.TimeGroup`, registered under the schema name `og.TimeGroup`; its value type is `TimeGroup`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `group` | `number` | `0` | ≤ 15 | — | — | The group, 0 to 15. |

```rust
/// Which time group the entity is in (0 to 15): its animation (og.anim, flipbooks, 2D skeletons), its scaled tweens and its og.nav agent advance by scaledDt times og.time.setGroupScale's scale for the group, and its og.ParticleSystem's particles and og.Vfx effects spawn, age and advance at the group's scale alone (they follow neither the global scale nor hit stop). Physics stays on the global scale: a body in a slowed group falls at the world's pace. An entity without one is at the global pace.
#[og::component]
pub struct TimeGroup {
    /// The group, 0 to 15.
    #[og::max(15)]
    pub group: u32,
}
```

<sub>Module `time` line 45</sub>
