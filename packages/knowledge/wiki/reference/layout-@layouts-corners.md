<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="layout-@layouts-corners"></a>
### `@layouts/corners`

Built-in declarative spatial layout (file.layout): responsive HUD slots and screen topology, not a typed TSX composition. Select the built-in directly with project.ts ui.layout, or copy its editable source and wire a project-owned reference with og add layout. --into is only for TSX compositions.

```json
{
  "builtin": {
    "ui": {
      "layout": "@layouts/corners"
    }
  },
  "destination": "content/layouts/corners.ts",
  "kind": "spatial",
  "source": "templates/layouts/corners.layout.ts",
  "usage": "og add layout @layouts/corners",
  "wired": "project.ts ui.layout = ref('base/layouts/corners')"
}
```

```ts
import { file } from '@origingame/engine/author';

// Peripheral four-corner HUD keeping the entire centre corridor clear, paired
// with symmetric centered screens.
export default file.layout({
  about: 'Four-corner peripheral HUD with an open center band and centered screens.',
  density: 'auto',
  hud: {
    maxAspect: 16 / 9,
    margin: 16,
    gap: 10,
    touchClearance: 'stack',
    slots: {
      vitals: { zone: 'top-start', order: 0, align: 'start', direction: 'column' },
      objectives: { zone: 'top-start', order: 1, align: 'start', direction: 'column' },
      minimap: { zone: 'top-end', order: 0, align: 'end', direction: 'column' },
      feed: { zone: 'top-end', order: 1, align: 'end', direction: 'column' },
      status: { zone: 'bottom-start', order: 0, align: 'start', direction: 'column' },
      abilities: { zone: 'bottom-end', order: 0, align: 'end', direction: 'row' },
      ammo: { zone: 'bottom-end', order: 1, align: 'end', direction: 'column' },
      banner: { zone: 'top-center', order: 0, align: 'center', direction: 'column' },
      prompt: { zone: 'center', order: 0, align: 'center', direction: 'column' },
      touch: { zone: 'bottom-center', order: 100, align: 'stretch', direction: 'row' },
    },
  },
  screens: {
    'main-menu': {
      arrangement: 'center',
      measure: 'sm',
      padding: 28,
      gap: 16,
      showAside: false,
      showFooter: true,
      overrides: {
        phonePortrait: { arrangement: 'bottom-stack', measure: 'full', padding: 20 },
      },
    },
    pause: {
      arrangement: 'center',
      measure: 'sm',
      padding: 28,
      gap: 16,
      showAside: false,
      showFooter: true,
    },
  },
});
```
