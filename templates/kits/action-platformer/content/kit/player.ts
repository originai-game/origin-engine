import { file } from "@origingame/engine/author";
export default file.prefab({ entity: { name: "player", components: {
  "og.Sprite": { width: 0.5, height: 0.8, color: [0.15, 0.8, 0.95] },
  "og.Collider": { shape: "box", size: [0.5, 0.8, 0.5] },
  // All movement forgiveness is project-owned data, executed by the engine.
  "og.CharacterController": { jumpSpeed: 9, gravityScale: 1, coyoteTime: 0.12, jumpBuffer: 0.14, stepHeight: 0, snapDistance: 0.08, pushBodies: false },
} } });
