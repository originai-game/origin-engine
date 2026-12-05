import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "Ink on rice paper: a faint wash, a brushed edge, Song type, calm motion, cinnabar accents (wuxia and xianxia games).",
  "color": { "source": "#b8322a", "accent": "#b8322a", "neutral": "#5a5248", "variant": "muted", "tone": "light", "neutralChroma": 0.045 },
  "shape": "brush",
  "type": "song",
  "motion": "calm",
  "effects": "ink-splash",
  "sound": "soft",
  "icons": "ink",
  "density": "comfortable",
  "pack": {
    "variants": {
      "Surface.window": "rounded-panel bg-layer-1 surface-grain text-fg shadow-panel",
      "Surface.band": "border-b border-border-strong",
      "Surface.strip": "border-b border-border",
      "Surface.plate": "rounded-card bg-layer-2 surface-grain text-fg shadow-plate",
      "Surface.face": "rounded-button bg-layer-3 text-fg shadow-raise hover:bg-layer-4",
      "Surface.face.accent": "bg-accent text-accent-fill-fg hover:bg-accent-hover",
      "Surface.face.danger": "bg-danger text-danger-fill-fg",
      "Surface.key": "rounded-control bg-layer-4 text-fg shadow-key font-display font-bold",
      "Surface.mark": "rounded-full bg-accent",
      "Surface.rule": "h-px bg-border-strong",
      "Type.title": "font-display text-title font-bold tracking-wide leading-none text-fg",
      "Type.label": "font-display font-bold tracking-xs leading-none",
      "Type.kicker": "font-display text-xs font-bold tracking-wide leading-none text-accent-ink",
      "Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"
    },
    "theme": {
      "shadow": {
        "panel": "0 0 0 1px #2b2622, 0 20px 44px -18px rgb(0 0 0 / 0.45)",
        "plate": "0 0 0 1px #2b262255",
        "raise": "0 0 0 1px #2b262299",
        "raise-hover": "0 0 0 1px #b8322a",
        "held": "inset 0 0 0 1px #b8322a",
        "key": "0 0 0 1px #2b262299",
        "sunk": "inset 0 0 0 1px #2b262255"
      },
      "size": {"ability":{"compact":44,"comfortable":64,"touch":64,"pad":64},"ultimate":{"compact":56,"comfortable":96,"touch":96,"pad":96}},
      "duration": {"ready-pulse": 2000, "flash": 280, "damage": 1050, "damage-stagger": 65, "trail-hold": 360, "trail": 640, "hit": 520, "arc": 800},
      "scale": {"ready-pulse": 1.03, "damage-pop": 1.35, "combo-pop": 1.18, "press": 0.97},
      "opacity": {"sweep": 0.55, "flash": 0.65},
      "stroke": {"arc": 9}
    }
  }
});
