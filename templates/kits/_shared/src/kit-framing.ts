import { og, math, defineSystem } from "@origingame/engine";
import { clamp, must } from "./kit-support.ts";

// Keep at least a 4:3 horizontal play area on portrait screens for orthographic
// 2D cameras, and gently compensate narrow perspective cameras without ever
// pushing vertical FOV into fisheye distortion.
const MAX_PERSP_VFOV_RAD = (75 * Math.PI) / 360;
const MIN_PERSP_ZOOM = 0.72;

export const KitFraming = defineSystem("KitFraming", {
  writes: [og.Camera],
}, (_q, _time, world) => {
  const viewport = og.ui.viewport(world);
  const aspect = viewport.width / Math.max(1, viewport.height);
  const ratio = aspect / (4 / 3);
  const camera = must(world.resource(og.Camera));
  if (camera.orthographic) {
    camera.zoom = Math.min(1, ratio);
    return;
  }
  if (ratio >= 1) {
    camera.zoom = 1;
    return;
  }
  const halfFov = (clamp(camera.fov, 10, 120) * Math.PI) / 360;
  const fovFloor = math.tan(halfFov) / math.tan(MAX_PERSP_VFOV_RAD);
  const minZoom = Math.min(1, Math.max(MIN_PERSP_ZOOM, fovFloor));
  camera.zoom = clamp(ratio, minZoom, 1);
});
