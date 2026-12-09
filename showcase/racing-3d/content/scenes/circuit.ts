import { file, ref } from "@origingame/engine/author";

// The Ridgeline circuit over the hills, the scene the game boots into: its
// racing line as a plan over the ground (src/course.ts lays the road and the
// gates and the tunnel along it when a race starts), the tunnel's echo, and
// the stream group (manual) that brings the run-off barrier in when a race
// asks for it (src/race.ts).
export default file.scene({
  name: "Ridgeline circuit",
  paths: {
    "racing-line": {
      kind: "catmullRom",
      closed: true,
      points: [[0, 0, -40], [0, 0, -12], [-14, 0, 12], [-44, 0, 24], [-62, 0, 2], [-56, 0, -34], [-32, 0, -58], [-9, 0, -60]],
    },
  },
  streams: {
    race: { priority: 10, assets: [ref("base/props/barrier")] },
  },
  entities: [
    {
      name: "tunnel-echo",
      components: {
        "og.Transform": { position: [-29, 5, 18] },
        "og.Volume": { size: [16, 10, 10], fade: 2 },
        "og.ReverbZone": { send: 0.7, room: 0.9, damping: 0.25 },
      },
    },
  ],
});
