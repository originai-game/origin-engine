import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "Military instrument: brushed metal, cut corners, stencil display type, snappy motion.",
  "color": { "source": "#d9a531", "accent": "#e8c25a", "neutral": "#4c5643", "variant": "tonal", "tone": "dark", "neutralChroma": 0.045 },
  "shape": "cut",
  "type": "condensed-stencil",
  "motion": "snappy",
  "effects": "spark",
  "sound": "mechanical",
  "icons": "plate",
  "pack": {
    "variants": {
      "Surface.window": "corner-cut rounded-panel bg-linear-to-b from-glass-hi to-glass-lo surface-brushed surface-brackets text-fg shadow-panel border-hairline border-edge",
      "Surface.band": "bg-layer-3 surface-brushed surface-ticks border-b border-outline",
      "Surface.plate": "corner-cut rounded-card bg-layer-2 surface-brushed text-fg shadow-plate",
      "Surface.face": "corner-cut rounded-button bg-linear-to-b from-raised-hi to-raised-lo surface-brushed text-fg shadow-raise",
      "Surface.slot": "corner-cut rounded-card bg-tile text-fg shadow-edge border-regular @Surface.rim",
      "Surface.mark": "bg-accent shadow-edge",
      "Surface.track": "bg-track shadow-sunk",
      "Surface.fill": "bg-linear-to-b from-accent-hi to-accent-lo",
      "Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"
    },
    "theme": {
      "shadow": {
        "panel": "0 0 0 1px #0a0d08, 0 20px 44px -14px rgb(0 0 0 / 0.75)",
        "plate": "0 0 0 1px #0a0d08",
        "raise": "inset 0 1px 0 0 rgb(255 255 255 / 0.14), 0 0 0 1px #0a0d08",
        "raise-hover": "inset 0 1px 0 0 rgb(255 255 255 / 0.24), 0 0 0 1px #0a0d08",
        "held": "inset 0 2px 4px 0 rgb(0 0 0 / 0.6), 0 0 0 1px #0a0d08",
        "key": "0 0 0 1px #0a0d08"
      },
      "size": {"ability":{"compact":40,"comfortable":60,"touch":60,"pad":60},"ultimate":{"compact":52,"comfortable":88,"touch":88,"pad":88}},
      "duration": {"ready-pulse": 1400, "flash": 160, "damage": 700, "damage-stagger": 40, "trail-hold": 200, "trail": 400, "hit": 350, "arc": 600},
      "scale": {"ready-pulse": 1.0, "damage-pop": 1.3, "combo-pop": 1.15, "press": 0.96},
      "opacity": {"sweep": 0.75, "flash": 0.7},
      "stroke": {"arc": 10}
    }
  }
});
