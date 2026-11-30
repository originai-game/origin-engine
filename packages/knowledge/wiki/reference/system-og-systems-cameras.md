<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="system-og-systems-cameras"></a>
### `og.systems.cameras`

The camera controllers, in order: og.orbitCamera, og.followCamera, og.follow2D and og.framingCamera, one per component of the name. Each moves og.Camera only while an entity carries its component. List them before the game's systems that read og.Camera: `systems: [...og.systems.cameras, ...yours]`.

```ts
const cameras: readonly System[]
```

```rust
/// The camera controllers, in order: og.orbitCamera, og.followCamera, og.follow2D and og.framingCamera, one per component of the name. Each moves og.Camera only while an entity carries its component. List them before the game's systems that read og.Camera: `systems: [...og.systems.cameras, ...yours]`.
#[og::value]
pub const cameras: List<System> = value;
```

<sub>Module `systems` line 4</sub>
