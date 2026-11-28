<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="fn-poses"></a>

### `og.motion.poses`

The model's pose library, by name: idle, walk, run, jump, crouch, wave, cheer. Fixed by the engine's version, known before the weights are resident, so a goal's pose is checked the same everywhere.

```ts
og.motion.poses(): readonly string[]
```

**Returns** `readonly string[]`: The names.

Binding symbol `og_motion_poses` · publish builds: kept

```rust
/// The model's pose library, by name: idle, walk, run, jump, crouch, wave, cheer. Fixed by the engine's version, known before the weights are resident, so a goal's pose is checked the same everywhere.
#[og::returns("The names.")]
pub fn poses() -> List<String> {}
```

<sub>Module `motion` line 436</sub>
