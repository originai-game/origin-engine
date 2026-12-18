import { file } from "@origingame/engine/author";

// Frostline 07 command station in its own metres: the origin is the main hull's centre on the
// ground, the gate faces +Z, the fan house is at -X and the coolant tanks at +X. Its glass is
// the material `window-glow` (each pane its own 0..1 UV) and its fittings `lamp-glow`.
// Both were made for daylight; the station stands in a moonlit night, so each takes a night's
// magnitude at import.
export default file.import({
  kind: "model",
  source: "assets/models/bunker.glb",
  emissiveScale: { "window-glow": 0.0000104, "lamp-glow": 0.000083 },
});
