<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-ActionDesc"></a>

### `ActionDesc` (desc struct)

A gameplay action: a name the game reads instead of keys (`jump`, `move`, `look`), its kind and default bindings over keys, the mouse, pads and touch. Read once per tick, before the game's systems, from og.Input, og.Pointers and og.Gamepad.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Its name. |
| `kind` | `ActionKind` | `"button"` | — | — | — | Button, one axis or two. |
| `actionMap` | `string` | `"gameplay"` | — | — | — | Its action map (og.input.setActionMaps): `gameplay`, `menu`, `vehicle`, or the game's own. |
| `label` | `string` | `""` | — | — | — | What a settings screen and prompts call it (empty: its name). |
| `bindings` | `readonly InputBinding[]` | `[]` | — | — | — | The default bindings, in slot order: the player's rebinding replaces a slot, reset brings these back. |
| `threshold` | `number` | `0.5` | 0.01 … 1 | — | — | Where an analog value presses it (a button; and an axis's down). |
| `deadzone` | `number` | `0` | 0 … 0.95 | — | — | A dead zone on its combined value (radial for two axes), after each binding's own. |
| `holdMs` | `number` | `0` | ≥ 0 | `ms` | — | How long it is down before `held` (0: never), counted in ticks. |
| `bufferTicks` | `number` | `0` | 0 … 600 | — | — | How many ticks after its press og.input.consume still takes it (0: only in the tick it went down): a press made just before the game can act on it is not lost. Each press is taken once. |
| `locked` | `boolean` | `false` | — | — | — | The player cannot rebind it (pause, a debug key). |
| `toggle` | `boolean` | `false` | — | — | — | A button whose press turns it on and the next press off (a hold's alternative, XAG 107); the player may change it (og.input.setToggle). |

```rust
/// A gameplay action: a name the game reads instead of keys (`jump`, `move`, `look`), its kind and default bindings over keys, the mouse, pads and touch. Read once per tick, before the game's systems, from og.Input, og.Pointers and og.Gamepad.
#[og::desc]
pub struct ActionDesc {
    /// Its name.
    pub name: String,
    /// Button, one axis or two.
    pub kind: ActionKind,
    /// Its action map (og.input.setActionMaps): `gameplay`, `menu`, `vehicle`, or the game's own.
    #[og::default("gameplay")]
    pub actionMap: String,
    /// What a settings screen and prompts call it (empty: its name).
    pub label: String,
    /// The default bindings, in slot order: the player's rebinding replaces a slot, reset brings these back.
    pub bindings: List<InputBinding>,
    /// Where an analog value presses it (a button; and an axis's down).
    #[og::default(0.5)]
    #[og::min(0.01)]
    #[og::max(1)]
    pub threshold: f32,
    /// A dead zone on its combined value (radial for two axes), after each binding's own.
    #[og::min(0)]
    #[og::max(0.95)]
    pub deadzone: f32,
    /// How long it is down before `held` (0: never), counted in ticks.
    #[og::min(0)]
    #[og::unit(ms)]
    pub holdMs: f32,
    /// How many ticks after its press og.input.consume still takes it (0: only in the tick it went down): a press made just before the game can act on it is not lost. Each press is taken once.
    #[og::min(0)]
    #[og::max(600)]
    pub bufferTicks: u32,
    /// The player cannot rebind it (pause, a debug key).
    pub locked: bool,
    /// A button whose press turns it on and the next press off (a hold's alternative, XAG 107); the player may change it (og.input.setToggle).
    pub toggle: bool,
}
```

<sub>Module `input` line 115</sub>
