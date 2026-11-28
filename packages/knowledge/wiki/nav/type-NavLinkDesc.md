<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavLinkDesc"></a>

### `NavLinkDesc` (desc struct)

An off-mesh link: a way between two points of a navmesh its surface does not join (a gap to jump, a ladder, a door, a teleporter). Each end snaps to the polygon under it within 1 m.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `start` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where the agent leaves the surface. |
| `end` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it lands. |
| `kind` | `NavLinkKind` | `"jump"` | — | — | — | How it crosses. |
| `bidirectional` | `boolean` | `true` | — | — | — | Crossed both ways; false: from start to end only. |
| `cost` | `number` | `0` | ≥ 0 | `m` | — | What crossing costs a path, in metres of walking; 0 is the link's length. A dear link loses to a shorter walk round. |
| `open` | `boolean` | `true` | — | — | — | A closed link is never planned across (a shut door); agents re-plan when it opens or closes. |
| `duration` | `number` | `0` | ≥ 0 | `s` | — | Seconds a crossing takes; 0 is the kind's own. |
| `game` | `boolean` | `false` | — | — | — | The game moves the agent across (an animation, a cutscene): og.nav holds it at the start until og.nav.finishLink, then lands it at the end. |

```rust
/// An off-mesh link: a way between two points of a navmesh its surface does not join (a gap to jump, a ladder, a door, a teleporter). Each end snaps to the polygon under it within 1 m.
#[og::desc]
pub struct NavLinkDesc {
    /// Where the agent leaves the surface.
    #[og::unit(m)]
    pub start: Vector3,
    /// Where it lands.
    #[og::unit(m)]
    pub end: Vector3,
    /// How it crosses.
    pub kind: NavLinkKind,
    /// Crossed both ways; false: from start to end only.
    #[og::default(true)]
    pub bidirectional: bool,
    /// What crossing costs a path, in metres of walking; 0 is the link's length. A dear link loses to a shorter walk round.
    #[og::min(0)]
    #[og::unit(m)]
    pub cost: f32,
    /// A closed link is never planned across (a shut door); agents re-plan when it opens or closes.
    #[og::default(true)]
    pub open: bool,
    /// Seconds a crossing takes; 0 is the kind's own.
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// The game moves the agent across (an animation, a cutscene): og.nav holds it at the start until og.nav.finishLink, then lands it at the end.
    pub game: bool,
}
```

<sub>Module `nav` line 288</sub>
