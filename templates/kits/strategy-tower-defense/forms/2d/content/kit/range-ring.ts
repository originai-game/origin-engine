import { file } from "@origingame/engine/author";

const SEGMENTS = 32;
const SEG_WIDTH = (Math.PI * 2 / SEGMENTS) * 1.15;

export default file.prefab({
  entity: {
    name: "kit-range-ring",
    children: Array.from({ length: SEGMENTS }, (_, i) => {
      const a = (i / SEGMENTS) * Math.PI * 2;
      const rot = a + Math.PI / 2;
      const half = rot / 2;
      return {
        name: `seg-${i}`,
        components: {
          "og.Transform": {
            position: [Math.cos(a), Math.sin(a), 0.03] as [number, number, number],
            quaternion: [0, 0, Math.sin(half), Math.cos(half)] as [number, number, number, number],
          },
          "og.Sprite": {
            width: SEG_WIDTH,
            height: 0.026,
            color: [0.42, 0.88, 1.0] as [number, number, number],
            opacity: 0.62,
            layer: 5,
          },
        },
      };
    }),
  },
});
