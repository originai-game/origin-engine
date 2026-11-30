<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="system-og-systems-interact"></a>
### `og.systems.interact`

The interaction systems, in order: og.interactors, og.toggles and og.doors (list each kind) and og.interact (each interactor's focus, hold and use, then plates, then doors and their links). Idle without those records. Usage: `systems: [...og.systems.interact, ...yours]`.

```ts
const interact: readonly System[]
```

```rust
/// The interaction systems, in order: og.interactors, og.toggles and og.doors (list each kind) and og.interact (each interactor's focus, hold and use, then plates, then doors and their links). Idle without those records. Usage: `systems: [...og.systems.interact, ...yours]`.
#[og::value]
pub const interact: List<System> = value;
```

<sub>Module `systems` line 12</sub>
