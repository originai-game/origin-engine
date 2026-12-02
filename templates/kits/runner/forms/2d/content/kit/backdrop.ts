import { file } from "@origingame/engine/author";

function hillTileChildren() {
  return [
    // Distant rolling ridge blocks & clouds spanning 40m period (-20..+20).
    { name: "ridge-base", components: { "og.Transform": { position: [0, -3.2, 0] }, "og.Sprite": { width: 40.4, height: 4.8, color: [0.46, 0.58, 0.74] } } },
    { name: "hill-0", components: { "og.Transform": { position: [-14, -0.2, 0.05] }, "og.Sprite": { width: 13.0, height: 3.4, color: [0.42, 0.54, 0.70] } } },
    { name: "hill-1", components: { "og.Transform": { position: [-5, 0.5, 0.08] }, "og.Sprite": { width: 10.5, height: 4.6, color: [0.39, 0.51, 0.68] } } },
    { name: "hill-2", components: { "og.Transform": { position: [6, 0.0, 0.05] }, "og.Sprite": { width: 14.0, height: 3.8, color: [0.43, 0.55, 0.71] } } },
    { name: "hill-3", components: { "og.Transform": { position: [15.5, 0.7, 0.08] }, "og.Sprite": { width: 9.5, height: 4.9, color: [0.38, 0.50, 0.67] } } },
    { name: "cloud-0", components: { "og.Transform": { position: [-12, 5.2, 0.1] }, "og.Sprite": { width: 5.4, height: 0.75, color: [0.92, 0.95, 0.99] } } },
    { name: "cloud-1", components: { "og.Transform": { position: [4, 6.0, 0.1] }, "og.Sprite": { width: 6.8, height: 0.85, color: [0.90, 0.94, 0.99] } } },
    { name: "cloud-2", components: { "og.Transform": { position: [16, 4.7, 0.1] }, "og.Sprite": { width: 4.4, height: 0.65, color: [0.93, 0.96, 1.0] } } },
  ] as const;
}

function skylineTileChildren() {
  return [
    // Midground silhouettes: towers, transit deck, and glowing windows spanning 40m (-20..+20).
    { name: "deck-band", components: { "og.Transform": { position: [0, -3.4, 0] }, "og.Sprite": { width: 40.4, height: 4.0, color: [0.28, 0.38, 0.54] } } },
    { name: "tower-0", components: { "og.Transform": { position: [-16, 0.6, 0.05] }, "og.Sprite": { width: 3.6, height: 5.6, color: [0.27, 0.36, 0.52] } } },
    { name: "tower-1", components: { "og.Transform": { position: [-10, -0.3, 0.05] }, "og.Sprite": { width: 4.8, height: 3.8, color: [0.30, 0.40, 0.56] } } },
    { name: "tower-2", components: { "og.Transform": { position: [-2.5, 1.1, 0.08] }, "og.Sprite": { width: 3.2, height: 6.6, color: [0.24, 0.33, 0.49] } } },
    { name: "tower-3", components: { "og.Transform": { position: [4.5, 0.1, 0.05] }, "og.Sprite": { width: 5.2, height: 4.6, color: [0.28, 0.38, 0.54] } } },
    { name: "tower-4", components: { "og.Transform": { position: [12.5, 0.8, 0.08] }, "og.Sprite": { width: 3.8, height: 6.0, color: [0.25, 0.34, 0.50] } } },
    { name: "tower-5", components: { "og.Transform": { position: [18.0, -0.5, 0.05] }, "og.Sprite": { width: 3.6, height: 3.4, color: [0.31, 0.41, 0.57] } } },
    { name: "win-0", components: { "og.Transform": { position: [-16, 2.1, 0.12] }, "og.Sprite": { width: 2.2, height: 0.24, color: [0.85, 0.93, 1.0] } } },
    { name: "win-1", components: { "og.Transform": { position: [-2.5, 2.9, 0.12] }, "og.Sprite": { width: 1.9, height: 0.26, color: [0.98, 0.88, 0.54] } } },
    { name: "win-2", components: { "og.Transform": { position: [12.5, 2.3, 0.12] }, "og.Sprite": { width: 2.3, height: 0.24, color: [0.68, 0.92, 0.99] } } },
  ] as const;
}

function nearPillarTileChildren() {
  return [
    // Near trackside speed pylons & rail spanning 40m (-20..+20) every 8m.
    { name: "rail-bg", components: { "og.Transform": { position: [0, -0.78, 0] }, "og.Sprite": { width: 40.4, height: 0.22, color: [0.20, 0.27, 0.39] } } },
    { name: "post-0", components: { "og.Transform": { position: [-16, 0.9, 0.04] }, "og.Sprite": { width: 0.36, height: 3.8, color: [0.20, 0.27, 0.39] } } },
    { name: "lamp-0", components: { "og.Transform": { position: [-16, 2.85, 0.08] }, "og.Sprite": { width: 0.64, height: 0.22, color: [0.24, 0.86, 0.98] } } },
    { name: "post-1", components: { "og.Transform": { position: [-8, 0.9, 0.04] }, "og.Sprite": { width: 0.36, height: 3.8, color: [0.20, 0.27, 0.39] } } },
    { name: "lamp-1", components: { "og.Transform": { position: [-8, 2.85, 0.08] }, "og.Sprite": { width: 0.64, height: 0.22, color: [0.24, 0.86, 0.98] } } },
    { name: "post-2", components: { "og.Transform": { position: [0, 0.9, 0.04] }, "og.Sprite": { width: 0.36, height: 3.8, color: [0.20, 0.27, 0.39] } } },
    { name: "lamp-2", components: { "og.Transform": { position: [0, 2.85, 0.08] }, "og.Sprite": { width: 0.64, height: 0.22, color: [0.98, 0.82, 0.28] } } },
    { name: "post-3", components: { "og.Transform": { position: [8, 0.9, 0.04] }, "og.Sprite": { width: 0.36, height: 3.8, color: [0.20, 0.27, 0.39] } } },
    { name: "lamp-3", components: { "og.Transform": { position: [8, 2.85, 0.08] }, "og.Sprite": { width: 0.64, height: 0.22, color: [0.24, 0.86, 0.98] } } },
    { name: "post-4", components: { "og.Transform": { position: [16, 0.9, 0.04] }, "og.Sprite": { width: 0.36, height: 3.8, color: [0.20, 0.27, 0.39] } } },
    { name: "lamp-4", components: { "og.Transform": { position: [16, 2.85, 0.08] }, "og.Sprite": { width: 0.64, height: 0.22, color: [0.24, 0.86, 0.98] } } },
  ] as const;
}

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, 0] },
    },
    children: [
      {
        name: "sky-layer",
        components: { "og.Transform": { position: [0, 1.5, -9] } },
        children: [
          { name: "sky-upper", components: { "og.Transform": { position: [0, 5.2, 0] }, "og.Sprite": { width: 64, height: 11, color: [0.24, 0.42, 0.68] } } },
          { name: "sky-mid", components: { "og.Transform": { position: [0, 0.2, 0.02] }, "og.Sprite": { width: 64, height: 8, color: [0.50, 0.68, 0.86] } } },
          { name: "sky-horizon", components: { "og.Transform": { position: [0, -4.4, 0.04] }, "og.Sprite": { width: 64, height: 9, color: [0.82, 0.88, 0.94] } } },
          { name: "sun-halo", components: { "og.Transform": { position: [7.5, 4.1, 0.08] }, "og.Sprite": { width: 3.8, height: 3.8, color: [0.99, 0.94, 0.78] } } },
          { name: "sun-core", components: { "og.Transform": { position: [7.5, 4.1, 0.12] }, "og.Sprite": { width: 2.1, height: 2.1, color: [1.0, 0.98, 0.90] } } },
        ],
      },
      {
        name: "far-hills-0",
        components: { "og.Transform": { position: [0, 0, -7] } },
        children: hillTileChildren(),
      },
      {
        name: "far-hills-1",
        components: { "og.Transform": { position: [40, 0, -7] } },
        children: hillTileChildren(),
      },
      {
        name: "mid-skyline-0",
        components: { "og.Transform": { position: [0, 0, -5] } },
        children: skylineTileChildren(),
      },
      {
        name: "mid-skyline-1",
        components: { "og.Transform": { position: [40, 0, -5] } },
        children: skylineTileChildren(),
      },
      {
        name: "near-pillars-0",
        components: { "og.Transform": { position: [0, 0, -2.5] } },
        children: nearPillarTileChildren(),
      },
      {
        name: "near-pillars-1",
        components: { "og.Transform": { position: [40, 0, -2.5] } },
        children: nearPillarTileChildren(),
      },
    ],
  },
});
