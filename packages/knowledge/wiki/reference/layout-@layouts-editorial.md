<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="layout-@layouts-editorial"></a>
### `@layouts/editorial`

Built-in declarative spatial layout (file.layout): responsive HUD slots and screen topology, not a typed TSX composition. Select the built-in directly with project.ts ui.layout, or copy its editable source and wire a project-owned reference with og add layout. --into is only for TSX compositions.

```json
{
  "builtin": {
    "ui": {
      "layout": "@layouts/editorial"
    }
  },
  "destination": "content/layouts/editorial.ts",
  "kind": "spatial",
  "source": "templates/layouts/editorial.layout.ts",
  "usage": "og add layout @layouts/editorial",
  "wired": "project.ts ui.layout = ref('base/layouts/editorial')"
}
```

```ts
import { file } from '@origingame/engine/author';

// Wide-margin editorial topology: generous outer padding, visible aside rails
// on desktop/tablet, comfortable density, and quiet HUD corners.
export default file.layout({
  about: 'Generous editorial margins with visible aside rails and comfortable density.',
  density: 'comfortable',
  hud: {
    maxAspect: 16 / 9,
    margin: 24,
    gap: 16,
    touchClearance: 'stack',
    slots: {
      objectives: { zone: 'top-start', order: 0, align: 'start', direction: 'column' },
      banner: { zone: 'top-center', order: 0, align: 'center', direction: 'column' },
      minimap: { zone: 'top-end', order: 0, align: 'end', direction: 'column' },
      vitals: { zone: 'bottom-start', order: 0, align: 'start', direction: 'column' },
      abilities: { zone: 'bottom-center', order: 0, align: 'center', direction: 'row' },
      ammo: { zone: 'bottom-end', order: 0, align: 'end', direction: 'column' },
      prompt: { zone: 'center', order: 0, align: 'center', direction: 'column' },
      touch: { zone: 'bottom-center', order: 100, align: 'stretch', direction: 'row' },
    },
  },
  screens: {
    'main-menu': {
      arrangement: 'rail-start',
      measure: 'md',
      padding: 40,
      gap: 20,
      showAside: true,
      showFooter: true,
      overrides: {
        tablet: { padding: 28, showAside: true },
        phonePortrait: { arrangement: 'bottom-stack', measure: 'full', padding: 20, showAside: false },
        phoneLandscape: { arrangement: 'rail-start', measure: 'sm', padding: 16, showAside: false },
      },
    },
    pause: {
      arrangement: 'rail-start',
      measure: 'md',
      padding: 40,
      gap: 20,
      showAside: true,
      showFooter: true,
      overrides: {
        phonePortrait: { arrangement: 'bottom-stack', measure: 'full', padding: 20, showAside: false },
      },
    },
    results: {
      arrangement: 'split',
      measure: 'xl',
      padding: 40,
      gap: 24,
      showAside: true,
      showFooter: true,
      overrides: {
        phonePortrait: { arrangement: 'bottom-stack', measure: 'full', padding: 20, showAside: false },
      },
    },
  },
});
```
