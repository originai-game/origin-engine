<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createSpatialNav"></a>
### `createSpatialNav`

D-pad, stick and arrow navigation across a free 2D layout: a skill tree, a world map's nodes, a crafting bench, a HUD's radial of panels; not only a list or a grid. og-ui-next picks the nearest control in the pressed direction by its laid-out box (Android's FocusFinder), so any arrangement works with no keys listed: this declares the region, its edge rule and its memory. Regions nest: a move tries the inner region, then the one around it.

`import { createSpatialNav } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/focus.ts`).

```ts
createSpatialNav(options?: SpatialNavOptions)
```

`SpatialNavOptions`:

| Field | Type | What |
|---|---|---|
| `edge?` | `(() => "stop" \| "wrap") \| undefined` | At its edge: `stop` leaves for the control beyond (the default), `wrap` goes round inside it. |
| `remember?` | `boolean \| undefined` | Coming back in lands on the member it last had (true). |
| `oneStop?` | `boolean \| undefined` | It is one Tab stop (a toolbar, a skill tree), not one per member. |
