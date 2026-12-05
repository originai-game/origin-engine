import { file, ref } from '@origingame/engine/author';

// The sixteen drawn frames of `explosion`, a 4 by 4 sheet.
export default file.flipbook({
  "texture": ref("@styles/shared/fx/explosion-sheet.png"),
  "grid": { "size": [256, 256], "columns": 4, "rows": 4 },
  "filter": "linear",
  "clips": [
    { "name": "play", "frames": ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15"], "fps": 22.857, "mode": "once" }
  ]
});
