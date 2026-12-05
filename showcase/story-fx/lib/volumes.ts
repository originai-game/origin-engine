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
  // and each exhibit is sized to the dais: the Effekseer samples were
  // authored at their own scales.
  { pack: "effekseer-starter", bundled: true, credit: "Effekseer samples (MIT)", exhibits: [e("Icicle2"), e("magic_circle"), e("Fire7"), e("Thunder1")] },
  { pack: "realistic-starter", bundled: true, credit: "Kenney Particle Pack (CC0)", exhibits: [e("explosion", 1.2), e("torch-fire", 3, 0.2, 3.6), e("water-splash", 3, 0, 3.6)] },
  { pack: "pixel-scenario", bundled: true, layered: true, credit: "Pixel VFX Forge", exhibits: [e("fire-tornado", 0.72), e("lightning-strike-from-the-sky"), e("dimensional-portal"), e("frost-nova")] },
  { pack: "cinematic-realism", bundled: false, credit: "Origin Engine (MIT)", exhibits: [e("portal"), e("fire-large"), e("magic-circle"), e("explosion-energy")] },
  { pack: "cartoon", bundled: false, layered: true, credit: "Origin Engine (MIT)", exhibits: [e("magic-circle"), e("fireworks"), e("portal"), e("explosion")] },
  { pack: "low-poly", bundled: false, credit: "Origin Engine (MIT)", exhibits: [e("magic-circle"), e("portal"), e("level-up"), e("fireworks", 1, 0, 6)] },
  { pack: "effekseer-andrewfm01", bundled: false, credit: "AndrewFM01 · Effekseer samples", exhibits: [e("blue_laser", 0.45), e("magic_circle"), e("fire", 1.5), e("boss_death")] },
  { pack: "effekseer-effekseer01", bundled: false, credit: "Effekseer project · samples", exhibits: [e("Laser01", 0.7), e("Simple_Ring_Shape2", 0.6), e("Homing_Laser01")] },
  { pack: "effekseer-hato01", bundled: false, credit: "HATO01 · Effekseer samples", exhibits: [e("kiroi-chou", 0.35), e("aoi-chou", 0.35), e("sakura1")] },
  { pack: "effekseer-magicalxspiral", bundled: false, credit: "MAGICAL X SPIRAL · Effekseer samples", exhibits: [e("MagicArea", 1.3), e("Holy2", 1.5), e("IcicleBroken", 2), e("Magic2_fire", 2)] },
  { pack: "effekseer-nextsoft01", bundled: false, credit: "NextSoft01 · Effekseer samples", exhibits: [e("MagicThunder", 1.4), e("MagicMeteo"), e("MagicShield"), e("MagicTornade")] },
  { pack: "effekseer-pierre01", bundled: false, credit: "Pierre vol.1 · Effekseer samples", exhibits: [e("PhantasmMeteor", 1.4), e("LightningStrike"), e("Herald"), e("Flame")] },
  { pack: "effekseer-pierre02", bundled: false, credit: "Pierre vol.2 · Effekseer samples", exhibits: [e("FireBall", 0.25, 0, 5.4), e("GateOfCalve"), e("Sword_Moonlight"), e("Benediction")] },
  { pack: "effekseer-suzuki01", bundled: false, credit: "Suzuki01 · Effekseer samples", exhibits: [e("aura", 0.7), e("sword", 0.5), e("snowstorm11")] },
  { pack: "effekseer-tktk01", bundled: false, credit: "tktk vol.1 · Effekseer samples", exhibits: [e("Fire8", 0.4), e("Wind2"), e("Cure7", 0.6), e("Magic2", 0.8)] },
  { pack: "effekseer-tktk02", bundled: false, credit: "tktk vol.2 · Effekseer samples", exhibits: [e("Fire6"), e("Light4"), e("Gun5"), e("Dark2", 0.5)] },
];

/** Effects the story plays (the rites, Orin, the Codex), installed beside the volumes'. */
export const STORY_EFFECTS: readonly string[] = [
  "effekseer-starter/electric_dust",
  "effekseer-starter/MagicCold",
  "cinematic-realism/embers",
  "cinematic-realism/magic",
  "cinematic-realism/campfire",
  "effekseer-nextsoft01/MagicCold",
];
