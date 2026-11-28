<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-ActionInfo"></a>

### `ActionInfo` (struct)

An action as a controls screen lists it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Its name. |
| `kind` | `ActionKind` | `"button"` | — | — | — | Its kind. |
| `actionMap` | `string` | `""` | — | — | — | Its action map. |
| `label` | `string` | `""` | — | — | — | Its label (its name when it has none). |
| `bindings` | `readonly InputBinding[]` | `[]` | — | — | — | Its bindings now: the player's, else the defaults. |
| `defaults` | `readonly InputBinding[]` | `[]` | — | — | — | Its default bindings. |
| `locked` | `boolean` | `false` | — | — | — | The player cannot rebind it. |
| `toggle` | `boolean` | `false` | — | — | — | It toggles (the player's choice, else its desc's). |
| `rebound` | `boolean` | `false` | — | — | — | The player changed its bindings. |

```rust
/// An action as a controls screen lists it.
pub struct ActionInfo {
    /// Its name.
    pub name: String,
    /// Its kind.
    pub kind: ActionKind,
    /// Its action map.
    pub actionMap: String,
    /// Its label (its name when it has none).
    pub label: String,
    /// Its bindings now: the player's, else the defaults.
    pub bindings: List<InputBinding>,
    /// Its default bindings.
    pub defaults: List<InputBinding>,
    /// The player cannot rebind it.
    pub locked: bool,
    /// It toggles (the player's choice, else its desc's).
    pub toggle: bool,
    /// The player changed its bindings.
    pub rebound: bool,
}
```

<sub>Module `input` line 175</sub>
