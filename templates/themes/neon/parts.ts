// Written by templates/tools/ui-parts.ts: the pack's drawn parts as nine-slice images. Each is a
// named image of a size and an artBrief kind: a generated image of the same name and size put in
// its file keeps the slice.
import { ref } from '@origingame/engine/author';

export const images = {
  "bar": { "src": ref("@styles/shared/ui/neon/bar.png"), "size": [128, 72], "brief": "styleFrame", "slice": 28, "width": 7 },
  "button": { "src": ref("@styles/shared/ui/neon/button.png"), "size": [192, 104], "brief": "styleButton", "slice": 44, "width": 11 },
  "button-danger": { "src": ref("@styles/shared/ui/neon/button-danger.png"), "size": [192, 104], "brief": "styleButton", "slice": 44, "width": 11 },
  "button-danger-down": { "src": ref("@styles/shared/ui/neon/button-danger-down.png"), "size": [192, 104], "brief": "styleButton", "slice": 44, "width": 11 },
  "button-down": { "src": ref("@styles/shared/ui/neon/button-down.png"), "size": [192, 104], "brief": "styleButton", "slice": 44, "width": 11 },
  "button-primary": { "src": ref("@styles/shared/ui/neon/button-primary.png"), "size": [192, 104], "brief": "styleButton", "slice": 44, "width": 11 },
  "button-primary-down": { "src": ref("@styles/shared/ui/neon/button-primary-down.png"), "size": [192, 104], "brief": "styleButton", "slice": 44, "width": 11 },
  "button-warning": { "src": ref("@styles/shared/ui/neon/button-warning.png"), "size": [192, 104], "brief": "styleButton", "slice": 44, "width": 11 },
  "button-warning-down": { "src": ref("@styles/shared/ui/neon/button-warning-down.png"), "size": [192, 104], "brief": "styleButton", "slice": 44, "width": 11 },
  "check": { "src": ref("@styles/shared/ui/neon/check.png"), "size": [96, 96], "brief": "styleFrame", "slice": 0, "width": 0 },
  "check-on": { "src": ref("@styles/shared/ui/neon/check-on.png"), "size": [96, 96], "brief": "styleFrame", "slice": 0, "width": 0 },
  "cursor": { "src": ref("@styles/shared/ui/neon/cursor.png"), "size": [64, 80], "brief": "ornament", "slice": 0, "width": 0 },
  "entry-on": { "src": ref("@styles/shared/ui/neon/entry-on.png"), "size": [256, 96], "brief": "styleFrame", "slice": [0, 64, 28, 64], "width": [0, 16, 7, 16] },
  "panel": { "src": ref("@styles/shared/ui/neon/panel.png"), "size": [192, 192], "brief": "styleFrame", "slice": 72, "width": 18 },
  "plate": { "src": ref("@styles/shared/ui/neon/plate.png"), "size": [128, 128], "brief": "styleFrame", "slice": 48, "width": 12 },
  "range": { "src": ref("@styles/shared/ui/neon/range.png"), "size": [96, 64], "brief": "styleFrame", "slice": [0, 16, 0, 16], "width": [0, 4, 0, 4] },
  "row-on": { "src": ref("@styles/shared/ui/neon/row-on.png"), "size": [256, 96], "brief": "styleFrame", "slice": [0, 64, 28, 64], "width": [0, 16, 7, 16] },
  "slot": { "src": ref("@styles/shared/ui/neon/slot.png"), "size": [128, 128], "brief": "styleFrame", "slice": 48, "width": 12 },
  "tab-on": { "src": ref("@styles/shared/ui/neon/tab-on.png"), "size": [96, 96], "brief": "styleFrame", "slice": [0, 16, 24, 16], "width": [0, 4, 6, 4] },
  "thumb": { "src": ref("@styles/shared/ui/neon/thumb.png"), "size": [96, 96], "brief": "ornament", "slice": 0, "width": 0 },
  "track": { "src": ref("@styles/shared/ui/neon/track.png"), "size": [96, 64], "brief": "styleFrame", "slice": [0, 16, 0, 16], "width": [0, 4, 0, 4] },
};
