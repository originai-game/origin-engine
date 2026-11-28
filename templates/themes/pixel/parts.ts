// Written by templates/tools/ui-parts.ts: the pack's drawn parts as nine-slice images. Each is a
// named image of a size and an artBrief kind: a generated image of the same name and size put in
// its file keeps the slice.
import { ref } from '@origingame/engine/author';

export const images = {
  "bar": { "src": ref("@styles/shared/ui/pixel/bar.png"), "size": [80, 64], "brief": "styleFrame", "slice": 24, "width": 6 },
  "button": { "src": ref("@styles/shared/ui/pixel/button.png"), "size": [128, 128], "brief": "styleButton", "slice": 40, "width": 10 },
  "button-danger": { "src": ref("@styles/shared/ui/pixel/button-danger.png"), "size": [128, 128], "brief": "styleButton", "slice": 40, "width": 10 },
  "button-danger-down": { "src": ref("@styles/shared/ui/pixel/button-danger-down.png"), "size": [128, 128], "brief": "styleButton", "slice": 40, "width": 10 },
  "button-down": { "src": ref("@styles/shared/ui/pixel/button-down.png"), "size": [128, 128], "brief": "styleButton", "slice": 40, "width": 10 },
  "button-primary": { "src": ref("@styles/shared/ui/pixel/button-primary.png"), "size": [128, 128], "brief": "styleButton", "slice": 40, "width": 10 },
  "button-primary-down": { "src": ref("@styles/shared/ui/pixel/button-primary-down.png"), "size": [128, 128], "brief": "styleButton", "slice": 40, "width": 10 },
  "button-warning": { "src": ref("@styles/shared/ui/pixel/button-warning.png"), "size": [128, 128], "brief": "styleButton", "slice": 40, "width": 10 },
  "button-warning-down": { "src": ref("@styles/shared/ui/pixel/button-warning-down.png"), "size": [128, 128], "brief": "styleButton", "slice": 40, "width": 10 },
  "check": { "src": ref("@styles/shared/ui/pixel/check.png"), "size": [80, 80], "brief": "styleFrame", "slice": 0, "width": 0 },
  "check-on": { "src": ref("@styles/shared/ui/pixel/check-on.png"), "size": [80, 80], "brief": "styleFrame", "slice": 0, "width": 0 },
  "cursor": { "src": ref("@styles/shared/ui/pixel/cursor.png"), "size": [96, 72], "brief": "ornament", "slice": 0, "width": 0 },
  "entry-on": { "src": ref("@styles/shared/ui/pixel/entry-on.png"), "size": [96, 96], "brief": "styleFrame", "slice": 24, "width": 6 },
  "header": { "src": ref("@styles/shared/ui/pixel/header.png"), "size": [160, 96], "brief": "styleFrame", "slice": [40, 32, 32, 40], "width": [10, 8, 8, 10] },
  "panel": { "src": ref("@styles/shared/ui/pixel/panel.png"), "size": [256, 256], "brief": "styleFrame", "slice": [64, 56, 56, 64], "width": [16, 14, 14, 16] },
  "plate": { "src": ref("@styles/shared/ui/pixel/plate.png"), "size": [128, 128], "brief": "styleFrame", "slice": [40, 32, 32, 40], "width": [10, 8, 8, 10] },
  "range": { "src": ref("@styles/shared/ui/pixel/range.png"), "size": [48, 48], "brief": "styleFrame", "slice": 16, "width": 4 },
  "slot": { "src": ref("@styles/shared/ui/pixel/slot.png"), "size": [96, 96], "brief": "styleFrame", "slice": 24, "width": 6 },
  "tab": { "src": ref("@styles/shared/ui/pixel/tab.png"), "size": [112, 96], "brief": "styleFrame", "slice": [32, 32, 16, 32], "width": [8, 8, 4, 8] },
  "tab-on": { "src": ref("@styles/shared/ui/pixel/tab-on.png"), "size": [112, 96], "brief": "styleFrame", "slice": [32, 32, 16, 32], "width": [8, 8, 4, 8] },
  "thumb": { "src": ref("@styles/shared/ui/pixel/thumb.png"), "size": [80, 96], "brief": "ornament", "slice": 0, "width": 0 },
  "track": { "src": ref("@styles/shared/ui/pixel/track.png"), "size": [64, 64], "brief": "styleFrame", "slice": 24, "width": 6 },
};
