import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "Scifi: dark glass, four cut corners, a technical condensed face, snappy motion, cyan accent bars (Zenless Zone Zero, Destiny 2).",
  "color": { "source": "#3fd6ff", "accent": "#3fd6ff", "neutral": "#1f3448", "variant": "vibrant", "tone": "dark", "neutralChroma": 0.068 },
  "shape": "cut4",
  "type": "condensed-tech",
  "motion": "snappy",
  "effects": "spark",
  "sound": "arcade",
  "icons": "glow",
  "pack": {
    "variants": {
      "Surface.window": "corner-cut4 rounded-panel bg-glass backdrop-blur-regular surface-scanlines text-fg shadow-panel",
      "Surface.band": "bg-linear-to-r from-accent/25 to-transparent border-b border-accent/40",
      "Surface.strip": "bg-accent/5 border-b border-accent/20",
      "Surface.plate": "corner-cut rounded-card bg-layer-1/85 text-fg shadow-plate",
      "Surface.well": "corner-cut rounded-field bg-accent/10 text-fg shadow-sunk",
      "Surface.rim": "border-gradient-[linear-gradient(180deg,var(--color-accent)/45,var(--color-accent)/15)]",
      "Surface.slot": "corner-cut rounded-card bg-bg text-fg border-regular @Surface.rim",
      "Surface.slot.selected": "border-gradient-[linear-gradient(180deg,var(--color-accent),var(--color-accent))] shadow-glow",
      "Surface.face": "corner-cut rounded-button bg-layer-2/90 text-accent-ink shadow-raise hover:bg-layer-3",
      "Surface.face.accent": "bg-accent text-accent-fill-fg hover:bg-accent-hover",
      "Surface.face.danger": "bg-danger/15 text-danger hover:bg-danger/25",
      "Surface.key": "rounded-control bg-layer-2/90 text-accent-ink shadow-key font-display font-bold",
      "Surface.track": "bg-accent/15",
      "Surface.fill": "bg-accent shadow-glow-sm",
      "Surface.row.selected": "bg-linear-to-r from-accent/25 to-transparent text-fg inset-shadow-bar",
      "Surface.tag": "rounded-control bg-layer-2/90 text-accent-ink inset-ring-hairline inset-ring-accent/45",
      "Surface.rule": "h-px bg-linear-to-r from-accent/60 to-transparent",
      "Surface.mark": "bg-accent shadow-glow-sm",
      "Type.title": "font-display text-title font-bold uppercase tracking-kicker leading-none text-fg text-shadow-glow",
      "Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"
    },
    "theme": {
      "shadow": {
        "panel": "0 0 0 1px #3fd6ff80, 0 0 32px 0 rgb(0 0 0 / 0.6)",
        "plate": "0 0 0 1px #3fd6ff40",
        "raise": "0 0 0 1px #3fd6ff80",
        "raise-hover": "0 0 0 1px #3fd6ff, 0 0 14px 0 #3fd6ff",
        "held": "inset 0 0 0 1px #3fd6ff",
        "key": "0 0 0 1px #3fd6ff80",
        "sunk": "inset 0 0 0 1px #3fd6ff40"
      },
      "size": {"ability":{"compact":44,"comfortable":64,"touch":64,"pad":64},"ultimate":{"compact":56,"comfortable":96,"touch":96,"pad":96}},
      "duration": {"ready-pulse": 1200, "flash": 180, "damage": 800, "damage-stagger": 40, "trail-hold": 200, "trail": 400, "hit": 400, "arc": 600},
      "scale": {"ready-pulse": 1.03, "damage-pop": 1.4, "combo-pop": 1.2, "press": 0.94},
      "opacity": {"sweep": 0.7, "flash": 0.9},
      "stroke": {"arc": 8}
    }
  }
});
