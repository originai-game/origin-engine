import { file, ref } from '@origingame/engine/author';

// Shadow tendrils lashing out and fading.
export default file.vfx({
  "duration": 0.8,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0.8,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "flipbook", "asset": ref("@styles/shared/fx/shadow.flipbook.ts"), "size": 280, "blend": "alpha" }
    }
  ]
});
