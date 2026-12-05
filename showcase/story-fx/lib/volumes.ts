// The Archive's volumes: every VFX pack the engine offers, bundled with the
// engine or downloadable with `og add vfx`, and the effects each volume shows
// on the gallery's dais. tools/packs.ts installs exactly these effects (and
// what they reference) under content/vfx/<pack>/.

/** One effect on the dais: its id under content/vfx/<pack>/ and how it is staged. */
export interface Exhibit {
  /** The effect's path in its pack, `base/vfx/<pack>/<id>`. */
  readonly id: string;
  /** og.Vfx.scale on the dais. */
  readonly scale: number;
  /** Height of the effect's origin above the dais, in metres. */
  readonly lift: number;
  /** How far the camera stands back, in metres (frames the effect's size). */
  readonly frame: number;
}

export interface Volume {
  /** The pack's name, as `og add vfx` takes it. */
  readonly pack: string;
  /** Shipped inside the engine package, rather than fetched by `og add vfx`. */
  readonly bundled: boolean;
  /** Draw as a 2D vfx2d recipe, layered in the sprite order (pixel-art packs). */
  readonly layered?: boolean;
  /** Its author or source, as its extension.json and assets.json credit it. */
  readonly credit: string;
  readonly exhibits: readonly Exhibit[];
}

const e = (id: string, scale = 1, lift = 0, frame = 4.8): Exhibit => ({ id, scale, lift, frame });

export const VOLUMES: readonly Volume[] = [
  // Each volume opens on its strongest piece (the page the screens shoot),
  // and each exhibit is sized to the dais.
  { pack: "realistic-starter", bundled: true, credit: "Kenney Particle Pack (CC0)", exhibits: [e("explosion", 1.2), e("torch-fire", 3, 0.2, 3.6), e("water-splash", 3, 0, 3.6)] },
  { pack: "pixel-scenario", bundled: true, layered: true, credit: "Pixel VFX Forge", exhibits: [e("fire-tornado", 0.72), e("lightning-strike-from-the-sky"), e("dimensional-portal"), e("frost-nova")] },
  { pack: "cinematic-realism", bundled: false, credit: "Origin Engine (MIT)", exhibits: [e("portal"), e("fire-large"), e("magic-circle"), e("explosion-energy")] },
  { pack: "cartoon", bundled: false, layered: true, credit: "Origin Engine (MIT)", exhibits: [e("magic-circle"), e("fireworks"), e("portal"), e("explosion")] },
  { pack: "low-poly", bundled: false, credit: "Origin Engine (MIT)", exhibits: [e("magic-circle"), e("portal"), e("level-up"), e("fireworks", 1, 0, 6)] },
];

/** Effects the story plays (the rites, Orin, the Codex), installed beside the volumes'. */
export const STORY_EFFECTS: readonly string[] = [
  "cinematic-realism/embers",
  "cinematic-realism/magic",
  "cinematic-realism/campfire",
  "cinematic-realism/charge",
  "cinematic-realism/ground-fog",
  "cinematic-realism/frozen",
  "cinematic-realism/shocked",
  "cinematic-realism/electric-sparks",
];
