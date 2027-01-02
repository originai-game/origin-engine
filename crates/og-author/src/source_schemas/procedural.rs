//! Structured procedural author inputs.
//! Relationships (sample counts, ordered curves, inheritance and graph cycles)
//! remain domain validation, not independent field constraints.
use super::desc::{Cooked, Desc};
use super::{ContentRef, Kind};
use og_api::wire;
use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

mod fx;
pub use fx::InlineVfxAsset;

macro_rules! input {
    ($(#[$meta:meta])* $name:ident { $($(#[$field:meta])* $key:ident: $ty:ty),* $(,)? }) => {
        #[derive(Debug, Deserialize, JsonSchema)]
        $(#[$meta])*
        #[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-order" = [$(stringify!($key)),*]))]
        #[serde(deny_unknown_fields, rename_all = "camelCase")]
        pub struct $name { $($(#[$field])* pub $key: $ty),* }
        impl $name {
            pub fn schema() -> &'static InputSchema<Self> {
                static SCHEMA: OnceLock<InputSchema<$name>> = OnceLock::new();
                SCHEMA.get_or_init(|| InputSchema::new().expect(stringify!($name)))
            }
        }
    };
}

macro_rules! words {
    ($name:ident { $($variant:ident),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
        #[schemars(crate = "og_core::reflect::source::schemars")]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { $($variant),* }
    };
}

pub mod terrain;
pub use terrain::TerrainInput;
pub mod ui_part;
pub use ui_part::UiPartInput;

/// Smoke and fire the cook simulates into a flipbook (`fluid2d`), or tiling noise.
/// Play a fluid on a particle whose lifetime is frames / directions × steps × dt, its `sheet`
/// in mode life with `blend`. The texture is the smoke, for a `medium` look; its `#emission` is
/// the fire's glow, for an `emissive` one: two emitters with the same `seed` lay one in the other.
#[derive(Clone, Debug, serde::Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-output-kind" = "texture", "x-og-aliases" = "procedural texture, noise texture, baked flipbook, Worley texture, curl noise texture, fluid2d, fire, smoke, explosion, directional flipbook"))]
#[serde(deny_unknown_fields)]
pub struct EffectTextureInput {
    /// fluid2d is what makes smoke and fire: the cook simulates it, and needs no other file.
    /// `inject` 0 is one blast (density and heat are amounts), above 0 a source that
    /// goes on (they are rates). Its work, grid² × (frames / directions) × steps × pressure, is
    /// at most 268435456. noise, worley and curl are the kernels of og.procgen, for erosion and
    /// flow. smoke, fire and explosion only read a finished 3D simulation back from
    /// `assets/effect-textures/<id>.ogfx`, which no command makes: without that file write fluid2d.
    #[schemars(extend("enum" = ["smoke", "fire", "explosion", "noise", "worley", "curl", "fluid2d"]))]
    pub mode: String,
    /// Square frame resolution, 8..1024. Sheet extents <=8192; <=16777216 frame pixels.
    #[schemars(range(min = 8, max = 1024), extend("x-og-unit" = "px"))]
    pub size: u32,
    /// Total frames across all directions in row-major sheet order.
    #[schemars(range(min = 1, max = 256))]
    pub frames: u32,
    /// fluid2d only: equal chronological runs around Y from +Z toward +X.
    /// Match sheet.directions. Each view projects the same field intersected
    /// with its perpendicular profile centred on source Z.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 256))]
    pub directions: Option<u32>,
    /// Cook just the primary sheet, without #emission, arrays or individual
    /// layers. For example, a lit dust billboard only samples this texture.
    #[serde(rename = "sheetOnly", skip_serializing_if = "Option::is_none")]
    pub sheet_only: Option<bool>,
    /// Sheet columns. Domain validation also checks columns <= frames.
    #[schemars(range(min = 1, max = 256))]
    pub columns: u32,
    /// 8..96 volume cells per axis of the unit cube; no per-frame rescaling.
    #[schemars(range(min = 8, max = 96))]
    pub grid: usize,
    /// 1..64 fixed simulation substeps between frames; frame zero follows one interval.
    #[schemars(range(min = 1, max = 64))]
    pub steps: u32,
    /// Seconds per substep, >0..0.1; noise time is (frame+1)*steps*dt.
    #[schemars(range(max = 0.1), extend("exclusiveMinimum" = 0, "x-og-unit" = "s"))]
    pub dt: f32,
    /// 1..128 Jacobi pressure iterations per volume step.
    #[schemars(range(min = 1, max = 128))]
    pub pressure: u32,
    /// Seed for the same fBm/curl/Worley kernels as og.procgen.
    pub seed: u32,
    /// Positive cycles per unit cube; three simplex octaves, lacunarity 2, gain 0.5.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub frequency: f32,
    /// Positive encoding range: signed noise/curl -range..range maps to 0..1;
    /// Worley 0..range maps to 0..1. Values clamp. Unused for volume transport.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub range: f32,
    /// Nonnegative curl acceleration; on noise textures this is Z travel speed.
    #[schemars(range(min = 0), extend("x-og-unit" = "cube widths/s²"))]
    pub turbulence: f32,
    /// Injection centre in the unit cube, Y up.
    #[schemars(extend("items" = {"type": "number", "minimum": 0, "maximum": 1}))]
    pub source: [f32; 3],
    /// Source boundary/density fBm modulation, 0..1; zero is a smooth sphere.
    #[schemars(range(min = 0, max = 1))]
    pub detail: f32,
    /// Nonnegative vorticity confinement in 1/s, scaled by cell width; zero disables it.
    #[schemars(range(min = 0), extend("x-og-unit" = "1/s"))]
    pub vorticity: f32,
    /// Injection radius in cube widths, >0..0.5.
    #[schemars(range(max = 0.5), extend("exclusiveMinimum" = 0, "x-og-unit" = "cube widths"))]
    pub radius: f32,
    /// Nonnegative source duration in seconds; explosion injects only initially.
    #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
    pub inject: f32,
    /// Density/second; explosion uses initial density. Nonnegative.
    #[schemars(range(min = 0))]
    pub density: f32,
    /// Heat/second; explosion uses initial heat. Nonnegative.
    #[schemars(range(min = 0))]
    pub heat: f32,
    /// Signed Y acceleration per unit heat.
    #[schemars(extend("x-og-unit" = "cube widths/s²"))]
    pub buoyancy: f32,
    /// Nonnegative radial source speed in cube widths/s.
    #[schemars(range(min = 0))]
    pub expansion: f32,
    /// fluid2d only: the air a fire that goes on burning draws in and up past itself, 1/s. It
    /// runs in to the source's axis and rises the faster the higher, at `draught` × (0.5 + height)
    /// cube widths/s, and draws the flames out into tongues; left out or 0, the gas rises through
    /// still air and rolls up into a cloud, as a blast's does. 2 to 3 for a camp fire.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0), extend("x-og-unit" = "1/s"))]
    pub draught: Option<f32>,
    /// Nonnegative exponential density loss/second.
    #[schemars(range(min = 0))]
    pub decay: f32,
    /// Nonnegative exponential heat loss/second.
    #[schemars(range(min = 0))]
    pub cooling: f32,
    /// Nonnegative Beer-Lambert extinction/density/cube width.
    #[schemars(range(min = 0))]
    pub absorption: f32,
    /// Linear scattering RGB, each 0..1, illuminated by ambient/direct/light.
    #[schemars(extend("items" = {"type": "number", "minimum": 0, "maximum": 1}))]
    pub color: [f32; 3],
    /// Linear emission RGB/unit heat, each 0..1, written separately to #emission.
    #[schemars(extend("items" = {"type": "number", "minimum": 0, "maximum": 1}))]
    pub emission: [f32; 3],
    /// Nonzero direction toward the light, normalized at cook. View rays travel +Z.
    pub light: [f32; 3],
    /// Nonnegative isotropic scattering light; does not change alpha or emission.
    #[schemars(range(min = 0))]
    pub ambient: f32,
    /// Nonnegative directional light with volume self-shadow; RGB clamps to sRGB8.
    #[schemars(range(min = 0))]
    pub direct: f32,
}

impl EffectTextureInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<EffectTextureInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("effect-texture input schema"))
    }
}

/// A physically based material's textures: the colour, with height in its alpha, and beside it
/// `<id>#normal` and `<id>#orm` (occlusion red, roughness green, metalness blue). Load each with
/// `og.load.texture`, name it in a `file.terrain` layer, or give the whole to a `file.model`
/// material as its `surface`. The cook makes them one of two ways: from image files, with `maps`,
/// or with `og.procgen.surface` from its parameters. Call `og.procgen.surface` in the game only
/// for what is known there.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-output-kind" = "texture", "x-og-aliases" = "procedural material, PBR texture generator, seamless texture, tileable texture, wood texture, brick texture, asphalt, concrete, fabric, normal map, roughness map, bake a surface, Substance, scanned material, photogrammetry material, downloaded material, PBR texture set, albedo roughness metalness maps, displacement map, DirectX normal map"))]
#[serde(untagged)]
pub enum SurfaceInput {
    Images(SurfaceImages),
    Made(Box<Desc<wire::SurfaceDesc>>),
}

/// A scanned, painted or downloaded material, from the image files of its maps.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-order" = ["maps", "normalGreen", "size"]))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SurfaceImages {
    pub maps: SurfaceMapFiles,
    /// Which way a slope that faces up the image is green in `maps.normal`: `up` as OpenGL and
    /// glTF have it, when left out, or `down` as DirectX has it.
    pub normal_green: Option<NormalGreen>,
    /// The metres one repeat covers, across and up. A `file.model` part that wears the surface
    /// needs it; a terrain layer has its own `tile`, their width, and keeps the images' shape.
    pub size: Option<SurfaceSize>,
}

/// Image files under the module's `assets/` or `sources/`, of one shape, square or not; their
/// resolutions may differ. A grey image holds its value in every channel; of a coloured one the
/// channel said is read, so one image with occlusion, roughness and metalness packed into red,
/// green and blue is named for all three. All but `color` may be an `.exr`.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-order" = ["color", "normal", "roughness", "metalness", "occlusion", "height"]))]
#[serde(deny_unknown_fields)]
pub struct SurfaceMapFiles {
    /// Base colour, sRGB. Its alpha is not read.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub color: String,
    /// Tangent-space normals. Left out, flat.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub normal: Option<String>,
    /// Roughness, in green. Left out, 1.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub roughness: Option<String>,
    /// Metalness, in blue. Left out, 0.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub metalness: Option<String>,
    /// Ambient occlusion, in red. Left out, 1: none.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub occlusion: Option<String>,
    /// Height or displacement, in red, white the highest: what a terrain's `heightBlend` reads.
    /// Left out, 1 all over.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub height: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum NormalGreen {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct SurfaceSize {
    #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
    pub x: f32,
    #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
    pub y: f32,
}

impl SurfaceInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<SurfaceInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("surface input schema"))
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(transparent)]
pub struct Pcm(#[schemars(range(min = -1, max = 1))] pub f32);

input! {
    /// Procedural sound: mix one or more oscillator or sample layers.
    #[schemars(extend("x-og-output-kind" = "sound", "x-og-aliases" = "procedural sound effect, sfxr, jsfxr, synthesised sound, coin sound, jump sound, game sfx"))]
    SfxInput {
        seed: Option<u32>,
        pitch: Option<f64>,
        length: Option<f64>,
        #[schemars(range(min = 0))]
        volume: Option<f64>,
        /// Takes to cook, as a recordist strikes the same object several times: the sound itself and `<id>#1` to `<id>#<variants - 1>`, each with its own noise and its own draws. og.load.soundVariants answers them all for og.AudioEvent.sounds.
        #[schemars(range(min = 1, max = 8))]
        variants: Option<u32>,
        /// How far a seeded sound and each take differ from the declared one, as a multiple of the usual amounts (frequency and filter cutoffs 6%, slide 20%, decay 15%, duty 20%, layer gain 10%). 0 leaves only the noise different.
        #[schemars(range(min = 0, max = 4))]
        spread: Option<f64>,
        #[schemars(length(min = 1))]
        layers: Vec<SynthLayer>,
    }
}
words!(Wave {
    Sine,
    Square,
    Saw,
    Triangle,
    Noise
});
input! {
    /// A mono sample replaces the oscillator; sample layers reject FM.
    SynthLayer {
        wave: Option<Wave>,
        sample: Option<SampleInput>,
        /// The oscillator's pitch (440 when omitted). A noise layer's is how often it draws a new level: omitted (or 24000 and over) it is white noise for `lowpass` and `highpass` to shape, and a low rate is a stepped rumble.
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "Hz"))]
        freq: Option<f64>,
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "Hz"))]
        freq_end: Option<f64>,
        #[schemars(extend("x-og-unit" = "octaves/s"))]
        slide: Option<f64>,
        #[schemars(range(min = 0))]
        arp: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        arp_at: Option<f64>,
        #[schemars(range(min = 0))]
        vib_depth: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "Hz"))]
        vib_rate: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        attack: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        sustain: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        decay: Option<f64>,
        #[schemars(range(min = 0, max = 1))]
        sustain_level: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        release: Option<f64>,
        #[schemars(range(min = 0))]
        punch: Option<f64>,
        #[schemars(range(min = 0.01, max = 0.99))]
        duty: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "Hz"))]
        lowpass: Option<f64>,
        #[schemars(extend("x-og-unit" = "octaves/s"))]
        lp_slide: Option<f64>,
        #[schemars(range(min = 0))]
        q: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "Hz"))]
        highpass: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "Hz"))]
        fm_freq: Option<f64>,
        fm_index: Option<f64>,
        #[schemars(range(min = 0))]
        drive: Option<f64>,
        #[schemars(range(min = 0))]
        gain: Option<f64>,
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        delay: Option<f64>,
    }
}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum SampleInput {
    File {
        /// Explicit original audio input, relative to the owning module.
        source: String,
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "Hz"))]
        reference: Option<f64>,
        looping: Option<bool>,
    },
    /// Mono PCM, before pitch and envelope processing.
    Pcm {
        #[schemars(length(min = 1))]
        samples: Vec<Pcm>,
        #[schemars(range(min = 8000, max = 192000), extend("x-og-unit" = "Hz"))]
        rate: u32,
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "Hz"))]
        reference: Option<f64>,
        looping: Option<bool>,
    },
}

input! {
    /// Copies of models and prefabs: at given points and placed by rules
    /// (density from the ground's fields, variable-radius Poisson, species
    /// by priority and footprint, clusters, exclusions, alignment; the
    /// kernel of og.procgen.place) with hand edits over them, optionally
    /// on a terrain. They cook to an
    /// instance set of 32 bytes a copy (`<id>#instances`), drawn, collided
    /// with or spawned per kind. Array counts, field names, terrain
    /// surface and holes are checked when the scatter is expanded.
    /// A wood is one of its `stands`: trees of every age, the young in the
    /// gaps, the dead standing and lying among them, bushes and ferns in
    /// their shade, all grown from each other. Layers know the ground and
    /// not each other, so trees, saplings and logs laid a layer each stand
    /// as strangers.
    #[schemars(extend("x-og-aliases" = "place trees, scatter objects, foliage placement, forest, rocks on terrain, instances on the ground, procedural placement, populate a world, Poisson scatter, rule-based placement, species, density by slope, exclusion zones, Unreal PCG, Houdini scatter, erase trees in an area, pin an instance, hand-placed props"))]
    ScatterInput {
        /// What the copies are, by index (a point's or layer's `kind`).
        #[schemars(length(min = 1, max = 65_536))]
        kinds: Vec<ScatterKind>,
        /// Copies at given places.
        points: Option<Vec<ScatterPoints>>,
        /// Copies placed by rules over the terrain (`project`) or `area`,
        /// each layer by itself: of the others it knows only their
        /// footprints. For what lives by the ground and not by its
        /// neighbours: stones, posts, props. Trees, their young, their dead
        /// and what grows under them are `stands`.
        layers: Option<Vec<Desc<wire::PlaceLayer, ScatterLayer>>>,
        /// Woods grown through the years instead of laid out: young trees
        /// come up in thickets where light falls, crowd and shade each other
        /// out, die, stand dead, fall and leave gaps. The way to a wood that
        /// does not look planted, one stand for all that grows there: a
        /// species' `forms` are its young and its grown plant, `snag`,
        /// `log` and `stump` its dead. Write a young tree's model as tall as
        /// it stands and tell its form that share of full size (`size`: a
        /// 4 m pine of a 13 m one 0.3), or its leaves shrink with it. `years` sets its age, from thicket to
        /// old wood; a disturbance fells or blows down a part and the young
        /// come up in it.
        stands: Option<Vec<ScatterStand>>,
        /// Without `project`, the ground layers place over: x and z from
        /// -area / 2 to area / 2 at y 0.
        #[schemars(extend("x-og-unit" = "m"))]
        area: Option<[f32; 2]>,
        /// Without `project`, metres between the flat ground's samples
        /// (default 1).
        #[schemars(range(min = 0.01), extend("x-og-unit" = "m"))]
        spacing: Option<f32>,
        #[schemars(extend("x-og-ref-kinds" = ["terrain"]))]
        project: Option<ContentRef>,
        /// Rotate points up to the projected normal before their
        /// quaternion.
        align: Option<bool>,
        /// Surfaces swept along the projected terrain's roads and copies
        /// laid along them.
        roads: Option<ScatterRoads>,
        /// Copies laid along the edges of the projected terrain's plots:
        /// yard walls, fences, hedges.
        plots: Option<ScatterPlots>,
        /// Hand edits over the copies the layers placed, in order
        /// (og.procgen.place's PlaceEdit): erase the copies inside
        /// (`exclude`) or outside (`include`) an area, or `pin` copies
        /// placed by hand, clearing placed ones around them. x and z are
        /// metres about the terrain's (or the area's) centre, so the edits
        /// hold when the seed, the layers or the terrain change.
        edits: Option<Vec<super::desc::Desc<og_api::wire::PlaceEdit>>>,
    }
}
input! {
    /// What a scatter lays on the roads its projected terrain's roads
    /// stages laid: each road's section (its roads stage's
    /// og.procgen.CorridorSection) swept along it as one closed solid,
    /// every part at its own top over the ground the section graded under
    /// it, its sides hanging below the ground as skirts and its ends
    /// trimmed where it meets another road (one model, `<id>#roads`, an
    /// entity `roads` places, and the same solid as a trimesh
    /// og.Collider, `<id>#roads-collision`, which bridges' decks share);
    /// and copies along each road (lamps, posts, kerb stones): draw and
    /// collide kinds into the scatter's instances, entity kinds as scene
    /// entities. The scatter gives only the dressing: a material per part.
    ScatterRoads {
        /// The material library (`file.materials`) the parts' materials
        /// come from: a material's `tile` is the metres one texture covers
        /// across and along the road.
        #[schemars(extend("x-og-ref-kinds" = ["materials"]))]
        materials: ContentRef,
        /// A material of the library, by name, for the parts of the roads'
        /// sections it sweeps, by the part's name; a part not named here
        /// is not swept, the graded ground its surface (a path's tread).
        /// A stone bridge's (og.procgen.StoneBridgeDesc) are stone, which
        /// must be named, break and mortar.
        parts: std::collections::BTreeMap<String, String>,
        /// og.procgen.splineAlong's desc for each road: `kind` is the
        /// scatter's kind (a draw or collide kind's copies join the
        /// instances; an entity kind's are scene entities, such as a lamp
        /// prefab carrying its og.PointLight), `seed` forks per road.
        along: Option<Vec<Desc<wire::SplineAlongDesc, ScatterAlong>>>,
        /// Whether the surface casts shadows (default false).
        cast_shadows: Option<bool>,
    }
}
// all: the whole road, a bridge's deck included; ground: off bridges;
// bridge: on bridges only.
words!(ScatterRoadOn {
    All,
    Ground,
    Bridge
});
input! {
    /// Where along each road copies are laid.
    ScatterAlong {
        /// all (the default), ground (off bridges) or bridge (only on
        /// bridges, at the road's height).
        on: Option<ScatterRoadOn>,
        /// Only on the outside of bends that turn tighter than this radius
        /// in metres.
        bend: Option<f32>,
        /// Only where the ground 3 m past the road's edge lies this many
        /// metres or more under the road, on the copy's own side.
        drop: Option<f32>,
    }
}
impl Cooked for ScatterAlong {}
input! {
    /// What a scatter lays round the plots its projected terrain's plots
    /// stages laid, wherever they lie: nothing is written down twice, and it
    /// follows the plots when the terrain changes.
    ScatterPlots {
        /// og.procgen.splineAlong's desc for each side of each plot, as
        /// roads.along's for a road: a side runs with the yard on its left,
        /// so an offset to the right is out of the yard and `facing` outward
        /// faces out of it (`from`, `to` and `skip` are metres along each
        /// side; `from` as far as `to` stands one there). `spacing` is about what it says: each run between a corner
        /// and the next, or the gate, is divided evenly, so panels
        /// (`stretch`) meet at the corners and end at the gate, and posts
        /// stand on both, one where two sides meet.
        along: Vec<Desc<wire::SplineAlongDesc, ScatterPlotAlong>>,
    }
}
// Seen from the plot's road.
words!(ScatterPlotSide {
    Front,
    Right,
    Back,
    Left
});
input! {
    /// Which plots copies are laid round, and where.
    ScatterPlotAlong {
        /// The sides laid, seen from the road: front, right, back and left
        /// (absent: all four).
        sides: Option<Vec<ScatterPlotSide>>,
        /// Metres in from the plot's edges (default 0).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        inset: Option<f32>,
        /// An opening left in the front; absent, none.
        gate: Option<ScatterGate>,
        /// The share of the plots laid round (default 1), drawn by `seed`:
        /// layers of one seed take the same plots, a smaller share some of a
        /// larger's.
        #[schemars(range(min = 0, max = 1), extend("x-og-unit" = "ratio"))]
        share: Option<f32>,
    }
}
impl Cooked for ScatterPlotAlong {}
input! {
    /// An opening in a plot's front.
    ScatterGate {
        /// Metres clear.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        width: f32,
        /// Its middle along the front, 0 at the left end seen from the road
        /// to 1 at the right (default 0.5).
        #[schemars(range(min = 0, max = 1), extend("x-og-unit" = "ratio"))]
        at: Option<f32>,
    }
}
input! {
    /// Buildings on a terrain's plots: each plot its plots stage laid
    /// (`settled.plots` of the cooked terrain, never regenerated) draws a
    /// rule by weight among those whose bounds accept it, and its building
    /// (og.procgen.building's mechanism) is built on the cooked heights;
    /// when it does not fit, the other accepting rules are tried in order,
    /// and a plot none fits stays empty; the cook warns of a rule that fits
    /// no plot, with how much wider or deeper the nearest would have to be.
    /// Every building is its own entity
    /// (`plot-<n>`, at its footprint's middle on its ground floor): a
    /// model per storey (`<id>#building-<n>#storey-<k>`, a primitive per
    /// material, each part's material drawn by label from `materials`,
    /// never reduced by a prop's face budget), a reflection probe per
    /// storey boxed to its rooms, its solid surfaces as one triangle mesh
    /// (`<id>#building-<n>#collision`, floors and treads included, which
    /// its trimesh og.Collider names and a file.navmesh walks) and each
    /// door leaf a child og.Door that stands shut (kinematic box,
    /// og.Interactable, its navmesh link numbered from 1 across the asset,
    /// which a file.navmesh of the scene seals, links and is named by):
    /// og.systems.interact turns it, and whoever has og.NavFilter's
    /// `opensDoors` paths through it. The pieces its openings, corners and
    /// furnishing rules place are one instance set (`<id>#instances`)
    /// drawn and collided per kind, as a scatter's.
    /// Everything is terrain-local: place this scene where the terrain's
    /// entity stands.
    #[schemars(extend("x-og-output-kind" = "scene", "x-og-aliases" = "fill plots with buildings, settlement buildings, village houses, town on terrain, procedural houses, building generator, facades, roofs, interiors"))]
    BuildingsInput {
        /// The terrain whose plots the buildings fill.
        #[schemars(extend("x-og-ref-kinds" = ["terrain"]))]
        terrain: ContentRef,
        /// Seeds the draws (a plot's rule, its building's seed).
        seed: Option<u32>,
        /// The rules, in order.
        #[schemars(length(min = 1, max = 4096))]
        rules: Vec<BuildingsRule>,
        /// Each piece kind (an opening's, corner's or furnishing's
        /// `kind`), by index; null places nothing of that kind; absent, no
        /// pieces are placed.
        #[schemars(length(max = 65_536))]
        pieces: Option<Vec<Option<ScatterKind>>>,
        /// The material library each part's label draws its material from.
        #[schemars(extend("x-og-ref-kinds" = ["materials"]))]
        materials: ContentRef,
    }
}
input! {
    /// A rule: which plots it takes and the building it puts on one.
    BuildingsRule {
        /// Its share among the rules that accept a plot (default 1).
        #[schemars(range(min = 0))]
        weight: Option<f64>,
        /// The plot areas it takes, least and most.
        #[schemars(extend("x-og-unit" = "m²"))]
        area: Option<[f64; 2]>,
        /// The road frontages it takes (the plot's first edge), least and most.
        #[schemars(extend("x-og-unit" = "m"))]
        frontage: Option<[f64; 2]>,
        /// The steepest plot it takes, in degrees.
        #[schemars(range(min = 0, max = 90), extend("x-og-unit" = "deg"))]
        slope: Option<f64>,
        /// Metres the footprint stands in from the plot's front, sides and back.
        #[schemars(extend("x-og-unit" = "m"))]
        setback: Option<[f64; 3]>,
        /// The building: og.procgen.building's BuildingDesc. Its plot and
        /// ground are the plot's (left out here) and its seed is drawn per
        /// plot. Its footprint left out is the plot, less `setback`; one of
        /// its own (a round tower's ring, an L) stands on the plot turned to
        /// face its road, x metres along the frontage from its middle and y
        /// metres in from it, and the rule takes no plot it does not fit in.
        building: Desc<wire::BuildingDesc>,
    }
}
input! {
    /// One kind of copy: what it is and what it is at run time.
    ScatterKind {
        target: ScatterTarget,
        /// draw (the default; a model): drawn only, by og.GroundCover.
        /// collide (a model): drawn, and `collider` stands at each copy.
        /// entity: each copy a scene entity of the target.
        role: Option<ScatterRole>,
        /// The shape a collide kind's copies stand, in the model's space.
        collider: Option<ScatterCollider>,
        /// How much each drawn copy's brightness varies, as
        /// og.GroundCover.colorVariation (default 0; a plant's, its
        /// variation.color).
        #[schemars(range(min = 0, max = 1))]
        color_variation: Option<f32>,
        /// How far each drawn copy's colour turns warmer or cooler, as
        /// og.GroundCover.hueVariation (default 0; a plant's, its
        /// variation.color).
        #[schemars(range(min = 0, max = 1))]
        hue_variation: Option<f32>,
        /// How much og.Wind sways drawn copies, as og.CoverModel.sway:
        /// 0 still, 1 as it blows. Left out: a file.model plant sways as it
        /// blows, a dead one a tenth as far, and anything else stands still.
        /// For a tree of another making, write 1.
        #[schemars(range(min = 0, max = 2))]
        sway: Option<f32>,
    }
}
words!(ScatterRole {
    Draw,
    Collide,
    Entity
});
words!(ScatterShape {
    Box,
    Sphere,
    Capsule,
    Capsules,
    Cylinder,
    Cone
});
input! {
    /// A shape at each copy, scaled with it (og.Collider's fields).
    ScatterCollider {
        /// `capsules` uses the target model's first geometry (3D): put
        /// extras.ogCapsules on that glTF primitive, one local-metre
        /// [ax, ay, az, bx, by, bz, radius] per segment.
        shape: ScatterShape,
        #[schemars(extend("x-og-unit" = "m"))]
        size: Option<[f32; 3]>,
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        radius: Option<f32>,
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        height: Option<f32>,
        #[schemars(extend("x-og-unit" = "m"))]
        offset: Option<[f32; 3]>,
    }
}
input! {
    /// Copies of one kind at given places.
    ScatterPoints {
        kind: u32,
        #[schemars(length(max = 3_000_000), extend("x-og-unit" = "m"))]
        positions: Vec<f32>,
        /// One xyzw quaternion per position; normalized by domain expansion.
        #[schemars(length(max = 4_000_000))]
        quaternions: Option<Vec<f32>>,
        #[schemars(length(max = 3_000_000))]
        scales: Option<Vec<f32>>,
    }
}
words!(ScatterField {
    Height,
    Slope,
    Convexity,
    Water,
    Scree,
    Apron,
    Plots,
    Road,
    Rut,
    Layer0,
    Layer1,
    Layer2,
    Layer3,
    Layer4,
    Layer5,
    Layer6,
    Layer7,
    Layer8,
    Layer9,
    Layer10,
    Layer11,
    Layer12,
    Layer13,
    Layer14,
    Layer15,
});
input! {
    #[derive(Clone)]
    /// og.procgen.place's PlaceBand over a ground field named, not indexed.
    ScatterBand {
        /// What it reads of the ground: height (m), slope (degrees),
        /// convexity (m above the mean of the 3 × 3 samples around), water
        /// (a generated terrain's metres to its nearest river, lake or sea,
        /// 0 in it), scree (m deep, thermal), apron (a cliff's talus, 0 to
        /// 1), road (m past the edge of the nearest road as laid, 0 on it
        /// and 16 at the most: `min: 2` keeps clear of the roads, `max: 3`
        /// grows beside them), rut (m past the edge of the nearest wheel rut
        /// the terrain's `tracks` draw, 0 in it and 16 at the most, so 16
        /// everywhere when its roads have no rut), plots (1 inside a
        /// settlement's, 0 outside) or a terrain layer's control weight (layer0
        /// to layer15, 0 to 1).
        /// Read at the terrain's samples, straight between them: a rut
        /// narrower than they lie apart can fall between, so keep out of
        /// ruts by `exclude`.
        field: ScatterField,
    }
}
impl Cooked for ScatterBand {}
input! {
    #[derive(Clone)]
    /// og.procgen.place's PlaceExclusion, its points about the scatter's
    /// centre (x and z) and a mask kind's field named.
    ScatterExclusion {
        field: Option<ScatterField>,
        /// mask: clear where the field is at most this, in the field's own
        /// unit, in place of `threshold`. `{kind: 'mask', field: 'rut',
        /// within: 0.2}` keeps out of the wheel ruts and 0.2 m round them,
        /// `within: 0` out of the ruts alone, by the ruts' own edges however
        /// far apart the terrain's samples lie; a `gpu` layer, whose map has
        /// a value a sample, and every other field are read at the samples.
        within: Option<f32>,
    }
}
impl Cooked for ScatterExclusion {}
input! {
    /// A wood, a thicket or a meadow as og.procgen.succession grows it, over
    /// the terrain (or the area).
    ScatterStand {
        /// What grows here, each a kind (or a kind by size) of the scatter's.
        /// Its dead stand, lie and leave stumps as the kinds it names.
        #[schemars(length(min = 1, max = 64))]
        species: Vec<Desc<wire::SuccessionSpecies, ScatterSpecies>>,
        /// Fellings, storms and fires; places are metres about the
        /// terrain's centre.
        disturbances: Option<Vec<Desc<wire::SuccessionDisturbance>>>,
        seed: Option<u32>,
        /// How long it has grown since bare soil (default 60).
        #[schemars(range(min = 0, max = 2000))]
        years: Option<f32>,
        /// Years between two looks at who shades whom (default 2).
        #[schemars(range(min = 0.1, max = 50))]
        step: Option<f32>,
        /// Years a full-grown trunk takes to rot away (default 25).
        #[schemars(range(min = 0, max = 1000))]
        decay: Option<f32>,
    }
}
input! {
    /// og.procgen.succession's SuccessionSpecies, its habitat's fields named.
    ScatterSpecies {
        /// How well a place suits it: the product of these bands.
        habitat: Option<Vec<Desc<wire::PlaceBand, ScatterBand>>>,
        /// Where none comes up and no trunk of its lies.
        exclude: Option<Vec<Desc<wire::PlaceExclusion, ScatterExclusion>>>,
    }
}
impl Cooked for ScatterSpecies {}
input! {
    /// One species placed by rules: og.procgen.place's PlaceLayer with its
    /// fields named.
    ScatterLayer {
        /// Kept with the probability of the product of these bands.
        density: Option<Vec<Desc<wire::PlaceBand, ScatterBand>>>,
        /// The field (0 to 1) that moves the least distance from radius to
        /// maxRadius.
        radius_field: Option<ScatterField>,
        /// The field (0 to 1) that grades the instances' sizes from
        /// minScale (0) to maxScale (1).
        scale_field: Option<ScatterField>,
        exclude: Option<Vec<Desc<wire::PlaceExclusion, ScatterExclusion>>>,
        /// Place near the camera on the GPU instead of cooking instances
        /// (grass, flowers, pebbles): a draw kind over `project`. The cook
        /// writes a density map (`<id>#density-<n>`, the layer's n) that
        /// gives this layer's copies per square metre, calibrated to the
        /// CPU placement, clear of the instance layers' copies by the
        /// larger footprint; an instance layer placed after it keeps as
        /// clear of every sample where its map is above 0. The copies
        /// stand on og.GroundCover's jittered grid, so they keep no
        /// radius apart and are not these Poisson points.
        gpu: Option<bool>,
    }
}
impl Cooked for ScatterLayer {}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ScatterTarget {
    Model {
        #[schemars(extend("x-og-ref-kinds" = ["model"]))]
        asset: ContentRef,
    },
    Prefab {
        #[schemars(extend("x-og-ref-kinds" = ["prefab"]))]
        asset: ContentRef,
    },
}

words!(Ease {
    Linear,
    In,
    Out,
    InOut,
    Hold
});

/// A scalar constant, per-instance range or ordered lifetime curve.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum EffectValue {
    Constant(f32),
    Variable(ValueInput),
}
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ValueInput {
    Random {
        min: f32,
        max: f32,
    },
    Curve {
        #[schemars(length(min = 1, max = 8))]
        keys: Vec<[f32; 2]>,
        ease: Option<Ease>,
    },
}
words!(Channel {
    Rgba,
    Red,
    Green,
    Blue,
    Alpha
});
/// How an effect draws (og_render_data::FxLook): what its colour means and
/// how it covers what lies behind it. Every look but multiply and subtract
/// is composited in depth order with the other blended surfaces.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum FxLookInput {
    /// Light it gives off (fire, sparks, magic, lasers): its colour times
    /// its coverage is added; `opacity` (0 to 1, default 0: a pure glow) of
    /// its coverage hides what lies behind (1: a solid flame core, an
    /// opaque stylised shape). `exposureWeight` 0 (default) keeps
    /// it as bright at night as by day: auto exposure does not scale it, Camera.exposure and
    /// RenderSettings.exposure do. 1 makes its colour the scene's own light (1 is a white wall in
    /// the sun), which a night's exposure multiplies by thousands: for a lamp or a window among
    /// others. The tone curve still shapes it: for a drawing's exact colours use a `flipbook`. Auto
    /// exposure still meters it with the rest of the picture, so a bright one that fills much of
    /// the view darkens the scene.
    Emissive {
        #[schemars(range(min = 0, max = 1))]
        opacity: Option<f32>,
        #[serde(rename = "exposureWeight")]
        #[schemars(range(min = 0, max = 1))]
        exposure_weight: Option<f32>,
    },
    /// A medium lit by the scene (smoke, dust, steam, spray): its colour is
    /// the albedo, its coverage hides what lies behind; it scatters the sun
    /// forwards by `phase` (Henyey-Greenstein's g, default 0.55). Without
    /// a texture each camera-facing puff is torn by turbulence that grows
    /// and churns with it, as dense on average as a soft round dot.
    /// `thick` (0 to 1, default 0) is how far each puff is lit as a piece
    /// of one thick cloud, however little it covers alone: 1 for snow, steam
    /// or spray that many thin puffs make white; at 0 they stay dim.
    /// `torn` (0 to 1, default 0) is how finely and how hard the turbulence
    /// tears each puff: 0 a billow of smoke or dust, 1 the shreds of blown
    /// snow, spray or a burst. Above 0 it tears a puff aligned along its
    /// velocity too, into threads the way it flies.
    Medium {
        #[schemars(range(min = -0.99, max = 0.99))]
        phase: Option<f32>,
        #[schemars(range(min = 0, max = 1))]
        thick: Option<f32>,
        #[schemars(range(min = 0, max = 1))]
        torn: Option<f32>,
    },
    /// Solid pieces lit as surfaces (mesh particles): `roughness` (default
    /// 1, matte; below it glinting), `translucency` (default 0: the share
    /// of the light on its far side a thin piece lets through).
    Surface {
        #[schemars(range(min = 0, max = 1))]
        roughness: Option<f32>,
        #[schemars(range(min = 0, max = 1))]
        translucency: Option<f32>,
    },
    /// Bends the image behind by up to `strength` of the screen's height
    /// (heat haze, shock rings; particles draw it as billboards only).
    Distortion {
        #[schemars(range(min = 0, max = 1))]
        strength: f32,
    },
    /// What lies behind multiplied by its colour.
    Multiply,
    /// Its colour taken away from what lies behind.
    Subtract,
}

/// How an effect material, and a visual effect's mesh, trail or beam, draws
/// (og_render_data::FxLook). Pieces lit as surfaces are mesh particles'
/// look `surface`, or a `solid` element.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum EffectLookInput {
    /// Light it gives off: its colour times its coverage is added;
    /// `opacity` (0 to 1, default 0: a pure glow) of its coverage hides
    /// what lies behind. `exposureWeight` 0 (default) keeps
    /// it as bright at night as by day: auto exposure does not scale it, Camera.exposure and
    /// RenderSettings.exposure do. 1 makes its colour the scene's own light (1 is a white wall in
    /// the sun), which a night's exposure multiplies by thousands: for a lamp or a window among
    /// others. The tone curve still shapes it: for a drawing's exact colours use a `flipbook`. Auto
    /// exposure still meters it with the rest of the picture, so a bright one that fills much of
    /// the view darkens the scene.
    Emissive {
        #[schemars(range(min = 0, max = 1))]
        opacity: Option<f32>,
        #[serde(rename = "exposureWeight")]
        #[schemars(range(min = 0, max = 1))]
        exposure_weight: Option<f32>,
    },
    /// A medium lit by the scene: its colour is the albedo, its coverage
    /// hides what lies behind; it scatters the sun forwards by `phase`
    /// (Henyey-Greenstein's g, default 0.55).
    Medium {
        #[schemars(range(min = -0.99, max = 0.99))]
        phase: Option<f32>,
    },
    /// Bends the image behind by up to `strength` of the screen's height,
    /// by its coverage: along its main texture's red and green (a normal
    /// map, 0.5 still), else a mesh outwards from its origin (a ring or a
    /// sphere is a shock front) and a trail or beam outwards from its middle
    /// line (a blade's wake). Its colour does not show; its alpha is how
    /// much it bends, and a ring without `colors` fades to none at its edges. Not drawn in 2D layers, the UI, or at low effects quality.
    Distortion {
        #[schemars(range(min = 0, max = 1))]
        strength: f32,
    },
    /// What lies behind multiplied by its colour.
    Multiply,
    /// Its colour taken away from what lies behind.
    Subtract,
}

impl EffectLookInput {
    pub fn native(&self) -> og_render_data::FxLook {
        match *self {
            EffectLookInput::Emissive {
                opacity,
                exposure_weight,
            } => FxLookInput::Emissive {
                opacity,
                exposure_weight,
            },
            EffectLookInput::Medium { phase } => FxLookInput::Medium {
                phase,
                thick: None,
                torn: None,
            },
            EffectLookInput::Distortion { strength } => FxLookInput::Distortion { strength },
            EffectLookInput::Multiply => FxLookInput::Multiply,
            EffectLookInput::Subtract => FxLookInput::Subtract,
        }
        .native()
    }
}

impl FxLookInput {
    pub fn native(&self) -> og_render_data::FxLook {
        use og_render_data::FxLook;
        match *self {
            FxLookInput::Emissive {
                opacity,
                exposure_weight,
            } => FxLook::Emissive {
                opacity: opacity.unwrap_or(0.0),
                exposure_weight: exposure_weight.unwrap_or(0.0),
            },
            FxLookInput::Medium { phase, thick, torn } => FxLook::Medium {
                phase: phase.unwrap_or(0.55),
                thick: thick.unwrap_or(0.0),
                torn: torn.unwrap_or(0.0),
            },
            FxLookInput::Surface {
                roughness,
                translucency,
            } => FxLook::Surface {
                roughness: roughness.unwrap_or(1.0),
                translucency: translucency.unwrap_or(0.0),
            },
            FxLookInput::Distortion { strength } => FxLook::Distortion { strength },
            FxLookInput::Multiply => FxLook::Multiply,
            FxLookInput::Subtract => FxLook::Subtract,
        }
    }
}
input! {
    /// UV transform evaluated over the surface's life.
    UvInput {
        /// How often it repeats ([1, 1]).
        tile: Option<[f32; 2]>,
        /// [0, 0].
        offset: Option<[f32; 2]>,
        /// What makes flames, energy and water flow ([0, 0]).
        #[schemars(extend("x-og-unit" = "uv/s"))]
        scroll: Option<[f32; 2]>,
        /// About the middle (0).
        #[schemars(extend("x-og-unit" = "degrees/s"))]
        rotate: Option<f32>,
        /// u goes round the middle and v out from it (false): with `scroll` a portal's swirl, a
        /// ring that runs outwards. It joins up all round when `tile`'s first number is whole.
        polar: Option<bool>,
    }
}
input! {
    EffectTextureSlot {
        /// Omit in `noise`: smooth built-in noise, which needs no file.
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        texture: Option<ContentRef>,
        /// The one that is read (rgba; red for noise). red takes a grey picture on black as a mask:
        /// white and solid where it is bright, clear where it is black.
        channel: Option<Channel>,
        /// How it lies on the surface and moves.
        uv: Option<UvInput>,
    }
}
input! {
    /// The burning edge: `width` 0 to 1 past the cut, its colour above 1 glows.
    ErosionEdge { width: f32, color: [f32; 4] }
}
input! {
    /// How far the flow map pushes the texture (`strength`, in uv) and how often it starts over
    /// (`frequency`, a second).
    FlowInput { strength: Option<f32>, frequency: Option<f32> }
}
input! {
    /// Fades by the angle to the eye: shows the rim (a shield, a bubble), or with `invert` the
    /// middle, so a sphere or a column has no hard outline (a glow, a shaft). A higher `power` is
    /// narrower; `strength` how much of it (1).
    FresnelInput { power: f32, strength: Option<f32>, invert: Option<bool> }
}
/// Explicit linear RGBA literal or semantic Look / Mood colour inheritance.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum ColorInput {
    Rgba([f32; 4]),
    Source(ColorSourceInput),
}

/// Explicit linear RGB literal or semantic Look / Mood colour inheritance (for lights).
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum RgbColorInput {
    Rgb([f32; 3]),
    Source(ColorSourceInput),
}

impl RgbColorInput {
    pub fn source(&self) -> Option<og_render_data::ColorSource> {
        match self {
            RgbColorInput::Rgb(_) => None,
            RgbColorInput::Source(src) => {
                ColorInput::Source(ColorSourceInput::from_ref(src)).source()
            }
        }
    }

    pub fn resolve_default(&self) -> Result<[f32; 3], String> {
        match self {
            RgbColorInput::Rgb(rgb) => Ok(*rgb),
            RgbColorInput::Source(_) => {
                let src = self.source().unwrap();
                src.validate()?;
                Ok(src.resolve_rgb(&og_render_data::LookColorContext::default()))
            }
        }
    }
}

/// Semantic VFX colour binding inherited from the active Look / Mood palette.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ColorSourceInput {
    Literal {
        rgba: [f32; 4],
    },
    LookOutline {
        #[schemars(range(min = 0, max = 1))]
        alpha: Option<f32>,
    },
    LookAccent {
        index: Option<u8>,
        #[schemars(range(min = 0, max = 1))]
        alpha: Option<f32>,
    },
    MoodTinted {
        base: [f32; 4],
        #[serde(rename = "moodWeight")]
        #[schemars(range(min = 0, max = 1))]
        mood_weight: f32,
    },
}

impl ColorSourceInput {
    fn from_ref(src: &Self) -> Self {
        *src
    }
}

impl ColorInput {
    /// Converts into an optional semantic [`og_render_data::ColorSource`] (None for plain literals).
    pub fn source(&self) -> Option<og_render_data::ColorSource> {
        match self {
            ColorInput::Rgba(_) => None,
            ColorInput::Source(src) => Some(match *src {
                ColorSourceInput::Literal { rgba } => og_render_data::ColorSource::Literal { rgba },
                ColorSourceInput::LookOutline { alpha } => {
                    og_render_data::ColorSource::LookOutline {
                        alpha: alpha.unwrap_or(1.0),
                    }
                }
                ColorSourceInput::LookAccent { index, alpha } => {
                    og_render_data::ColorSource::LookAccent {
                        index: index.unwrap_or(0),
                        alpha: alpha.unwrap_or(1.0),
                    }
                }
                ColorSourceInput::MoodTinted { base, mood_weight } => {
                    og_render_data::ColorSource::MoodTinted { base, mood_weight }
                }
            }),
        }
    }

    /// Resolves to concrete linear RGBA using the default Look / Mood context.
    pub fn resolve_default(&self) -> Result<[f32; 4], String> {
        match self {
            ColorInput::Rgba(rgba) => Ok(*rgba),
            ColorInput::Source(_) => {
                let src = self.source().unwrap();
                src.validate()?;
                Ok(src.resolve(&og_render_data::LookColorContext::default()))
            }
        }
    }
}

input! {
    /// Raw inputs for shader sample nodes. Each shares the named texture binding
    /// with the corresponding built-in operation, without enabling it.
    ShaderMaps {
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        mask: Option<ContentRef>,
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        noise: Option<ContentRef>,
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        flow: Option<ContentRef>,
    }
}
input! {
    /// Effect material input, not text containing another author language.
    EffectInput {
        /// Its picture, and how that moves. Omit: a plain colour.
        main: Option<EffectTextureSlot>,
        /// Colours by the picture's brightness, [value, rgba] in order: black to red to yellow
        /// makes a grey texture fire.
        #[schemars(length(min = 1, max = 8))]
        ramp: Option<Vec<(f32, [f32; 4])>>,
        /// Times the alpha: hides the ends or sides of a shape.
        mask: Option<EffectTextureSlot>,
        /// What `erosion` eats by. Tile and scroll it by its `uv`.
        noise: Option<EffectTextureSlot>,
        /// How much is eaten away, 0 whole to 1 gone. A curve over the life dissolves it: better
        /// than fading for fire, slashes, energy.
        erosion: Option<EffectValue>,
        /// How soft the holes' edges are (0.05).
        #[schemars(range(min = 0))]
        erosion_softness: Option<f32>,
        /// A bright line along them.
        erosion_edge: Option<ErosionEdge>,
        /// Bends the picture along its red and green.
        flow_map: Option<EffectTextureSlot>,
        /// How far and how fast.
        flow: Option<FlowInput>,
        /// By the angle to the eye.
        fresnel: Option<FresnelInput>,
        /// Fade against opaque geometry over this many metres. Omit for automatic
        /// billboard softness, or set zero for hard edges. A larger particle softDistance wins.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        soft_depth: Option<f32>,
        /// Linear RGBA, times the picture (white). Above 1 it glows with bloom. A hue stays only
        /// while its other channels stay low, as all of them bright are white: lava
        /// [3.6, 0.36, 0.02], fire [2.6, 0.7, 0.12], a blue spell [0.3, 1.2, 4]. White-hot is
        /// for an instant: [9, 2.6, 0.5].
        color: Option<ColorInput>,
        /// Times the colour, over the life (1).
        intensity: Option<EffectValue>,
        /// Times the coverage, over the life (1). End a curve at 0, or it vanishes at once.
        alpha: Option<EffectValue>,
        /// Moves the picture along u over the life, once instead of round and round: -1 to 1 sweeps
        /// a slash. The picture repeats, so it must be empty at both ends of u, or what leaves at
        /// one end comes in at the other.
        offset_u: Option<EffectValue>,
        /// The same along v.
        offset_v: Option<EffectValue>,
        /// Numbers for the shader (effect_custom1(), effect_custom2()).
        #[schemars(length(max = 8))]
        custom: Option<Vec<EffectValue>>,
        /// What its colour means (the element's own).
        look: Option<EffectLookInput>,
        /// Shows both faces (false): rings, slashes, open cylinders, a dome from inside.
        double_sided: Option<bool>,
        /// A `file.shader` hook that has the last word on the colour.
        #[schemars(extend("x-og-ref-kinds" = ["shader"]))]
        shader: Option<ContentRef>,
        /// Textures for that shader.
        shader_maps: Option<ShaderMaps>,
        /// That shader's parameters, by name.
        params: Option<BTreeMap<String, ShaderParam>>,
    }
}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(transparent)]
pub struct ShaderParam(#[schemars(length(min = 1, max = 4))] pub Vec<f32>);

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(transparent)]
pub struct Curve(#[schemars(length(min = 1, max = 8))] pub Vec<[f32; 2]>);

/// Scalar lifetime curve: either plain `[[t, v], ...]` keyframes or `{ keys, ease? }`
/// resampled at cook time into at most 8 piecewise-linear keys.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum CurveInput {
    Keys(Curve),
    Eased(EasedCurve),
}

input! {
    EasedCurve {
        keys: Curve,
        ease: Option<Ease>,
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(transparent)]
pub struct ColorCurve(#[schemars(length(min = 1, max = 8))] pub Vec<(f32, [f32; 4])>);

input! {
    /// Emitter declaration. Rendering-mode relationships, curve ordering and
    /// child-emitter cycles require the existing domain/graph validators.
    ParticlesInput {
        /// The most alive at once (256): about rate times lifetime. Past it the newest replace the
        /// oldest.
        #[schemars(range(min = 1, max = 1_048_576))]
        max_particles: Option<u32>,
        /// Emissive only. Share at most this many particles' worth of RGB
        /// across the estimated population (rate × longest life plus overlapping
        /// bursts, capped by maxParticles). Keeps dense auras readable without
        /// changing alpha or spawn count. Not a pixel cap; use shader
        /// highlightLimit for bright individual fragments. Omit for additive RGB.
        #[schemars(extend("exclusiveMinimum" = 0))]
        emission_budget: Option<f32>,
        /// Where they are born and which way they leave (a cone of 15 degrees, 0.05 m wide, up +Y).
        shape: Option<EmitterShape>,
        /// How far each strays from that way (0); 180 is every way.
        #[schemars(extend("x-og-unit" = "degrees"))]
        spread: Option<f32>,
        /// 40. 0 with `bursts` for a single blow.
        #[schemars(range(min = 0), extend("x-og-unit" = "particles/s"))]
        rate: Option<f32>,
        /// Additional particles per world metre. Each spawns where the moving
        /// emitter crosses the next interval, even across ticks. Use world
        /// space for a wake; add rate for smoke while stationary.
        #[schemars(range(min = 0), extend("x-og-unit" = "particles/m"))]
        rate_over_distance: Option<f32>,
        /// Many at one moment.
        bursts: Option<Vec<Burst>>,
        /// One cycle of emission (1). In an effect the element's own `life` ends it first.
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "s"))]
        duration: Option<f32>,
        /// Cycles again and again (true); false stops after one, which a burst wants.
        looping: Option<bool>,
        /// Starts as if it had run for a while (false): a fire already burning.
        prewarm: Option<bool>,
        /// Where the quad hangs on its place, in its own size ([0, 0], the centre); [0, -0.5]
        /// stands it on its lower edge, as a flame. (A flipbook's `pivot` counts from its lower
        /// left corner instead: [0.5, 0].)
        pivot: Option<[f32; 2]>,
        /// Each one's, drawn from this range ([1, 1.5]).
        #[schemars(extend("x-og-unit" = "s"))]
        lifetime: Option<[f32; 2]>,
        /// Each one's at birth, along the shape's way ([1.5, 2.5]).
        #[schemars(extend("x-og-unit" = "m/s"))]
        speed: Option<[f32; 2]>,
        /// Each one's side at birth ([0.08, 0.12]). None is drawn taller than half the view:
        /// larger things are a `mesh` or a `flipbook`.
        #[schemars(extend("x-og-unit" = "m"))]
        size: Option<[f32; 2]>,
        /// Times the size, by the share of its life gone: `[[0, 0], [0.2, 1], [1, 0]]` pops in and
        /// shrinks away.
        size_over_life: Option<CurveInput>,
        /// Times the colour, by the share of its life gone (white, fading out over the last
        /// quarter). Alpha 0 at both ends hides birth and death.
        color_over_life: Option<ColorCurve>,
        /// A second colour over life: each particle keeps to a mix of the two of its own.
        random_color_over_life: Option<ColorCurve>,
        /// Linear RGBA (white). Above 1 it glows with bloom: [6, 3, 0.9, 1] is a hot spark.
        color: Option<ColorInput>,
        /// Each one's turn at birth, drawn from this range ([0, 0]). [0, 360] hides that smoke
        /// repeats.
        #[schemars(extend("x-og-unit" = "degrees"))]
        rotation: Option<[f32; 2]>,
        /// How fast each turns, drawn from this range ([0, 0]).
        #[schemars(extend("x-og-unit" = "degrees/s"))]
        angular_velocity: Option<[f32; 2]>,
        /// [0, -2, 0]; [0, -9.8, 0] falls as things do, a positive y rises as hot smoke.
        #[schemars(extend("x-og-unit" = "m/s²"))]
        gravity: Option<[f32; 3]>,
        /// How fast it slows, a second (0): 1 drifts to rest, 5 stops short after a burst.
        #[schemars(range(min = 0))]
        drag: Option<f32>,
        /// How far `drag` brings it to the wind's speed instead of to rest (0).
        #[schemars(range(min = 0, max = 1))]
        wind: Option<f32>,
        /// How much of an og.ForceField or a `force` element it feels (0).
        #[schemars(range(min = 0, max = 1))]
        force_fields: Option<f32>,
        /// Turbulence that shakes its path.
        noise: Option<ParticleNoise>,
        /// Omit: a soft round dot, or a torn puff with look `medium`.
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        texture: Option<ContentRef>,
        /// The texture is a grid of frames.
        sheet: Option<Sheet>,
        /// Frames in the layers of a texture array, for `render` sprite.
        array: Option<ParticleArray>,
        /// What its colour means. Quads are smoke or dust lit by the scene (`medium`) unless this
        /// says `emissive`, for fire, sparks and magic; meshes are lit pieces (`surface`).
        look: Option<FxLookInput>,
        /// world (the default) leaves them where they were born; local carries them along with the
        /// emitter.
        space: Option<Space>,
        /// Which way the quads face (camera).
        align: Option<Align>,
        /// Fades where it comes this near to a surface behind it (half its radius).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        soft_distance: Option<f32>,
        /// Bounces off what it meets. Omit: it passes through.
        collision: Option<Collision>,
        /// A quad facing the camera (billboard), a small mesh, or a 2D sprite.
        render: Option<ParticleRender>,
        /// Which moments of a particle send og.ParticleEvent to the game.
        events: Option<Vec<ParticleEvent>>,
        /// Particles that make particles: a splash where a drop lands, a rocket's burst.
        #[schemars(length(max = 4))]
        sub_emitters: Option<Vec<SubEmitter>>,
        /// Sprites only: fades each to a round edge (false).
        round: Option<bool>,
        /// The effect material to draw them with, written here or a `file.effect`: a picture that
        /// burns away (`erosion`), a `ramp`, a shader.
        effect: Option<EffectInputOrRef>,
        /// Times the height alone; the width follows `sizeOverLife`.
        height_over_life: Option<CurveInput>,
        /// Times how fast it moves along its path (1).
        speed_over_life: Option<CurveInput>,
        /// Times `angularVelocity` (1).
        spin_over_life: Option<CurveInput>,
        /// Times `rate`, by the share of `duration` gone (1).
        rate_over_time: Option<CurveInput>,
        /// A ribbon behind each one: streaks, comets.
        trail: Option<ParticleTrail>,
        /// The share of the emitter's own speed they start with (0): exhaust, sparks off a moving
        /// blade.
        inherit_velocity: Option<f32>,
        /// Points that pull them in, push them out or whirl them round.
        #[schemars(length(max = 4))]
        attractors: Option<Vec<Attractor>>,
        /// From this share of its life (0 to 1) each particle turns towards the effect's
        /// target and reaches it as it dies, wherever that has moved to: coins that fly to the
        /// player, life drained to a hand, light gathered before a blow. The target is
        /// og.Vfx.particleTarget, else the emitter's own place. Give `lifetime` a range so they
        /// arrive one after another. 0.3 lets a burst open first.
        #[schemars(range(min = 0, max = 0.99))]
        seek: Option<f32>,
        /// A field of forces that carries them along: curling smoke, a flow.
        field: Option<ParticleField>,
    }
}
words!(Space { World, Local });
words!(ParticleEvent {
    Birth,
    Death,
    Collision
});
words!(Trigger {
    Birth,
    Death,
    Collision,
    Life
});
words!(CollisionTarget { Depth, Colliders });
words!(ParticleMesh {
    Box,
    Sphere,
    Tetrahedron
});
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum MeshInput {
    Builtin(ParticleMesh),
    Model(#[schemars(extend("x-og-ref-kinds" = ["model"]))] ContentRef),
}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum EmitterShape {
    /// One point, leaving along +Y; `spread` 180 for every way.
    Point,
    /// In a ball, leaving outwards; with `surface` from its skin alone. A negative speed gathers
    /// them in.
    Sphere { radius: f32, surface: Option<bool> },
    /// From a disc of `radius` lying flat, within `angleDegrees` of +Y: a fountain, a jet.
    Cone { angle_degrees: f32, radius: f32 },
    /// From the flat ground between `inner` (0) and `radius`, leaving outwards along it: the
    /// dust and smoke a blast or a landing drives away. `spread` lifts some of it off.
    Ring { radius: f32, inner: Option<f32> },
    /// Anywhere in a box, this far from its middle each way, leaving along +Y. Speed [0, 0] for
    /// what floats: dust, fireflies.
    Box { half_extents: [f32; 3] },
    /// Along a smooth curve through these points, leaving along it: a blade's arc, a portal's rim
    /// (`closed`).
    Spline {
        #[schemars(length(min = 2, max = 8), extend("x-og-unit" = "m"))]
        points: Vec<[f32; 3]>,
        closed: Option<bool>,
    },
    /// On a model's surface, leaving along its normals.
    Mesh { mesh: MeshInput },
}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ParticleRender {
    Billboard,
    Sprite { layer: Option<i32> },
    Mesh { mesh: MeshInput },
}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Align {
    /// Facing the camera.
    Camera,
    /// Drawn out along its path: `stretch` is seconds of its motion added to its length (0.05).
    /// Sparks, rain.
    Velocity { stretch: Option<f32> },
    /// Turns about `axis` alone to face the camera: flames, grass.
    Upright { axis: [f32; 3] },
    /// Its face always along `normal`: [0, 1, 0] lies on the ground.
    Facing { normal: [f32; 3] },
}
input! {
    Burst {
        /// Into each cycle.
        #[schemars(extend("x-og-unit" = "s"))]
        time: f32,
        count: u32,
        /// How often it comes in one cycle (1).
        cycles: Option<u32>,
        /// Between those.
        #[schemars(extend("x-og-unit" = "s"))]
        interval: Option<f32>,
    }
}
input! {
    ParticleNoise {
        /// A smooth random force.
        #[schemars(extend("x-og-unit" = "m/s²"))]
        strength: f32,
        /// Swirls a metre (0.5).
        frequency: Option<f32>,
        /// How fast they change (0.3).
        scroll: Option<f32>,
    }
}
input! {
    Sheet {
        #[schemars(range(min = 1))]
        columns: u32,
        #[schemars(range(min = 1))]
        rows: u32,
        /// Total cells used across all views (default columns × rows).
        frames: Option<u32>,
        /// Billboard texture without trails or effect material: split frames into
        /// equal chronological runs. Interpolate by camera azimuth around
        /// emitter Y from local +Z toward +X, wrapping to the first view.
        /// Example: 4 directions × 8 times = 32 frames, life cycles 1.
        #[schemars(range(min = 1))]
        directions: Option<u32>,
        /// Which frame shows: off (the first), random (one each), life (all, `cycles` times over
        /// its life) or fps.
        mode: Option<SheetMode>,
        /// Fades from frame to frame (false).
        blend: Option<bool>,
    }
}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum SheetMode {
    Off,
    Random,
    Life { cycles: Option<f32> },
    Fps { fps: f32 },
}
input! {
    ParticleArray {
        #[schemars(extend("x-og-ref-kinds" = ["texture-array"]))]
        asset: ContentRef,
        #[schemars(range(min = 1))]
        layers: Option<u32>,
        mode: Option<SheetMode>,
    }
}
input! {
    Collision {
        /// The share of its speed into the surface it keeps (0.4): 0 sticks.
        bounce: Option<f32>,
        /// The share of its speed along the surface it loses a hit (0.2).
        friction: Option<f32>,
        /// The physics colliders (colliders), or whatever the camera sees (depth): surfaces without
        /// a collider too, but nothing hidden or off the screen.
        against: Option<CollisionTarget>,
        /// Ends where it first hits (false): rain, a spark that goes out; a death event there.
        die: Option<bool>,
    }
}
input! {
    SubEmitter {
        trigger: Trigger,
        #[schemars(extend("x-og-ref-kinds" = ["particles"]))]
        emitter: ContentRef,
        /// Required for event triggers, omitted for life emission.
        #[schemars(range(min = 1, max = 4096))]
        count: Option<u32>,
        inherit_velocity: Option<f32>,
    }
}
input! {
    ParticleTrail {
        /// How long it stays behind.
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "s"))]
        lifetime: f32,
        /// Its width at the head, as a share of the particle's size (1).
        #[schemars(range(min = 0))]
        width: Option<f32>,
        /// Draws the particle itself too (true).
        head: Option<bool>,
    }
}
input! {
    Attractor {
        /// In the emitter's space.
        #[schemars(extend("x-og-unit" = "m"))]
        position: [f32; 3],
        /// m/s² towards it; below 0 pushes away. Give `drag` some 1 to 3, or they swing past.
        strength: f32,
        /// Full at the point, nothing this far off, and even between. Omit: it weakens with the
        /// square of the distance and never ends, a fifth at 2 m and a sixty-fifth at 8 m, so to
        /// gather from afar write one.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        radius: Option<f32>,
        /// Round the emitter's +Y on top (0): a vortex, a portal.
        #[schemars(extend("x-og-unit" = "m/s²"))]
        swirl: Option<f32>,
    }
}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ParticleField {
    /// Swirls that never bunch up, in m/s²: `frequency` swirls a metre (0.5), `scroll` how fast
    /// they change (0.2). Smoke, wisps, embers.
    Curl {
        strength: f32,
        frequency: Option<f32>,
        scroll: Option<f32>,
    },
    /// A flow painted in a texture or a `file.field`, tiling every `size` metres.
    Asset {
        #[schemars(extend("x-og-ref-kinds" = ["field", "texture"]))]
        asset: ContentRef,
        strength: f32,
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
        size: f32,
    },
    /// `cells`³ vectors, x fastest, tiling every `size` metres.
    Grid {
        #[schemars(range(min = 1, max = 16))]
        cells: u32,
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
        size: f32,
        strength: f32,
        #[schemars(length(max = 4096))]
        vectors: Vec<[f32; 3]>,
    },
}

/// Either a content reference to a `file.particles` emitter or an inline declaration
/// lowered at cook time to `<vfx_id>#emitter-<index>`.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum EmitterInputOrRef {
    Ref(#[schemars(extend("x-og-ref-kinds" = ["particles"]))] ContentRef),
    Inline(Box<ParticlesInput>),
}

/// Either a content reference to a `file.effect` material or an inline declaration
/// lowered at cook time to `<vfx_id>#effect-<index>` (`<particles_id>#effect-0`).
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum EffectInputOrRef {
    Ref(#[schemars(extend("x-og-ref-kinds" = ["effect"]))] ContentRef),
    Inline(Box<EffectInput>),
}

input! {
    /// A composed effect: elements on a timeline of named beats. Each one is made for its game,
    /// from drawings, in this order. An ultimate takes all of it, a small hit 1 and 4 to 6.
    ///
    /// 1. Say what is seen at each beat: as it gathers, at the instant it strikes, as it bursts, in
    ///    what it leaves. Name the main shape, which way it goes and what it is made of, taken from
    ///    who casts it and where. If a line would fit another game's hero, choose again, the
    ///    gathering's too: ribbons winding round the caster, a ring, a column of light and sparks
    ///    fit them all.
    /// 2. Draw each beat before writing the effect's file: `og brief effect "<its line>" --reference
    ///    <picture>` prints the prompt for an image generator. The picture is any that shows the
    ///    place or the caster: key art, a render of the model, a screenshot. It need not wait for
    ///    the game to run; if the game must run first, one `light` stands in for the effect. Give
    ///    the generator the beat before as well, so that all are one effect. Save them in one
    ///    folder, named after `events`: gather.png, strike.png, burst.png, fade.png. With no image
    ///    generator, keep the lines.
    /// 3. List what the pictures show, large to small, and which element makes each. For a flame,
    ///    a slash or a crack no `shape` gives, `og brief effectPart` prints the prompt for its mask.
    /// 4. Build the burst's main shape and nothing else, until its outline is the picture's. Then add
    ///    what it throws off, what it does to the ground, the light and the air, then the other beats.
    /// 5. `og preview vfx <id> --keys <folder>` sets the pictures over the effect's frames
    ///    (`--layered` for a 2D game). Change what differs most, and look again, until each beat
    ///    reads as its picture does.
    /// 6. Play it in the game and look through the game's own camera, frame by frame.
    ///
    /// The examples below each show one mechanism, bare. They are not a look to start from.
    ///
    /// What is wrong, and what to change:
    ///
    /// - It reads as sparks and thin light: it has no main shape. Give the blow one large `mesh`
    ///   or `solid`, as tall as what it hits; particles come second.
    /// - It has no force: nothing was still before it. Hold a moment (`hit-stop` 0.05 for a blow,
    ///   0.2 for an ultimate, the picture dimmed by `screen`), then let the shape's `scale` pass 1
    ///   within a twentieth of a second and settle. Particles outlive their emitter: end those that
    ///   gather one `lifetime` before the hold, or they fly through it.
    /// - It is a white blob: too many bright layers in one place. Lower their look's `opacity`,
    ///   keep one channel of a colour high, shrink the glow.
    /// - Square cards show: give the particles a `rotation` range, a `colorOverLife` whose alpha
    ///   starts and ends at 0, and an `effect` with `erosion` or a picture.
    /// - It looks mechanical: every particle is alike. Give `lifetime`, `size` and `speed` wide
    ///   ranges and more small than large ones.
    /// - It stops dead: end each curve at 0, and let smoke or embers outlast the burst.
    /// - It floats over the place: add a `light`, dust that runs along the ground, a `decal`.
    /// - It is lost in the dark, or glows by day: smoke, dust and rock are lit (`medium`,
    ///   `solid`), fire and magic are `emissive`.
    /// - It should look drawn (cel, pixel): make it of `flipbook` elements, which keep the colours
    ///   of the drawing at any size. One with `fill` is an impact frame over the whole screen, one
    ///   with `along` a jet or a slash laid in a direction.
    /// - A fireball is flat orange: smoke and fire are two things. Give a `medium` emitter of dark
    ///   smoke and an `emissive` one of fire the same `seed` and motion, the fire shorter lived.
    /// - Things thrown round a centre all go one way: `rotate` turns about z, then y, then x, so
    ///   [0, i * 36, -80] fans jets over the ground and [90, 0, i * 30] fans what points up.
    /// - One element cannot be seen: `--layers` with its index shows it alone.
    #[schemars(extend("x-og-aliases" = "visual effect, special effect, hit effect, hit spark, impact, impact frame, speed lines, anime effect, cel effect, cel smoke, ultimate, ultimate skill, ultimate attack, special move, skill effect, spell, spell effect, magic effect, charge up, channelled beam, heal effect, buff effect, level up, level up effect, pickup effect, attack effect, muzzle flash, explosion, explosion effect, portal, screen flash, aura, VFX Graph, Niagara"))]
    VfxInput {
        /// When it ends. What an emitter or a trail left lives out after it.
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "s"))]
        duration: f32,
        /// Plays again and again until og.Vfx.stopTick (false).
        looping: Option<bool>,
        /// A spell held as long as the game likes: `[start, end]`, the part that repeats. What is
        /// before it plays once, what is after it when the game lets go by writing
        /// og.Vfx.stopTick = world.tick. Let go before `start`, it stops there and the end is not
        /// played. An element that starts before the part and ends inside it plays once too; one
        /// that starts inside it plays each time round, and is gone at once when the game lets
        /// go. A curve runs over its whole element, so what must hold steady through the part
        /// that repeats has the same value at both its ends; put the coming in before it, and the
        /// dying away in elements that start at `end`. Not with `looping`.
        #[schemars(extend("x-og-unit" = "s", "items" = {"type": "number", "format": "float", "minimum": 0}))]
        sustain: Option<[f32; 2]>,
        /// The beats, by name: write `at` and `until` against them, and the game gets og.VfxEvent
        /// at each. A beat called `impact` is where the blow lands.
        #[schemars(length(max = 16))]
        events: Option<Vec<VfxEvent>>,
        /// Numbers the game sets for one instance (og.vfx.spawn's `params`), used by `when`,
        /// `amount` and `stretch`.
        #[schemars(length(max = 4))]
        params: Option<Vec<VfxParam>>,
        #[schemars(length(max = 64))]
        elements: Vec<VfxElement>,
    }
}
input! {
    VfxEvent {
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        time: f32,
        /// At most 63 UTF-8 bytes (domain validation, not character count).
        name: String,
    }
}
input! { VfxParam { name: String, default: f32 } }
/// A time in the effect: seconds from its start, the name of one of its
/// `events`, or `[name, seconds]`, that long after the event (before it when
/// negative). An event moved in time moves what is written against it.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum VfxTime {
    Seconds(#[schemars(range(min = 0), extend("x-og-unit" = "s"))] f32),
    Event(String),
    Beside((String, f32)),
}
input! {
    VfxElement {
        /// When it starts (0).
        at: Option<VfxTime>,
        /// How long it lasts. Curves run over it, 0 to 1. Every kind needs `life` or `until` but
        /// emitter, flipbook, shake and sound; an emitter without one goes by its own `duration`.
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        life: Option<f32>,
        /// End time instead of life; both together are a domain error.
        until: Option<VfxTime>,
        /// From the effect's origin, which is on the ground for most ([0, 0, 0]). +Y is up; the
        /// effect points along +Z.
        #[schemars(extend("x-og-unit" = "m"))]
        offset: Option<[f32; 3]>,
        /// About x, y and z ([0, 0, 0]): turned about z first, then y, then x. [-90, 0, 0] lays a
        /// ring or a quad on the ground.
        #[schemars(extend("x-og-unit" = "degrees"))]
        rotate: Option<[f32; 3]>,
        /// Moves it from there ([0, 0, 0]).
        #[schemars(extend("x-og-unit" = "m/s"))]
        velocity: Option<[f32; 3]>,
        /// And speeds that up ([0, 0, 0]).
        #[schemars(extend("x-og-unit" = "m/s²"))]
        acceleration: Option<[f32; 3]>,
        /// A param: it plays only where that is above 0.
        when: Option<String>,
        /// A param that multiplies how much of it there is.
        amount: Option<String>,
        /// What it is.
        node: VfxNode,
    }
}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum VfxNode {
    /// Particles: sparks, smoke, dust, embers, fire, motes, rain. Most of what an effect throws
    /// off.
    #[schemars(extend("x-og-aliases" = "particle effect, particle system, smoke, smoke puff, dust, dust cloud, embers, fire, sparks, snow, falling leaves"))]
    Emitter {
        /// Written here, or a `file.particles`.
        asset: EmitterInputOrRef,
        /// Emitters of one effect that share a seed throw alike. With the same rate or bursts,
        /// shape, speed, lifetime, drag and gravity their particles fly together: a `medium`
        /// smoke with an `emissive` fire inside it. Omit: a chance of its own.
        seed: Option<u32>,
        /// Times its colour (1), a curve over the effect's `duration` and again each loop: with the
        /// keys of a `light` that lasts as long, a fire and its light flicker as one.
        #[schemars(range(min = 0))]
        brightness: Option<EffectValue>,
    },
    /// A shape drawn with an effect material, unlit: a shock wave, a slash, a dome, a beam of
    /// energy, a flash of rays.
    #[schemars(extend("x-og-aliases" = "sword slash, slash effect, slash arc, shock wave, energy shield, force field bubble, magic circle"))]
    Mesh {
        shape: VfxShape,
        /// Written here, or a `file.effect`. `{}` is plain white.
        effect: EffectInputOrRef,
        /// How many times the shape's own width, height and depth ([1, 1, 1]): [0.7, 1, 1] makes a
        /// ring an oval, [0.04, 1, 1] a quad a strip. One negative number turns the shape inside
        /// out: a slightly larger dark copy, [-1.05, 1.05, 1.05], is its ink outline.
        size: Option<[f32; 3]>,
        /// Times its size, over its life (1): `[[0, 0.2], [0.2, 1], [1, 1.2]]` bursts out and settles.
        scale: Option<EffectValue>,
        /// [0, 0, 0].
        #[schemars(extend("x-og-unit" = "degrees/s"))]
        spin: Option<[f32; 3]>,
        /// Times the drawing (white).
        color: Option<ColorInput>,
        /// Where its effect material names none (emissive).
        look: Option<EffectLookInput>,
        /// Turns it to the camera (false): a flash, rays all round.
        face_camera: Option<bool>,
        /// Lays its +X along this direction from the element ([0, 0, 1] ahead) and turns it about
        /// that to the camera, instead of `faceCamera`: `rays` thrown one way, a drawn streak.
        along: Option<[f32; 3]>,
        /// A param that multiplies its length along +Y.
        stretch: Option<String>,
    },
    /// A ribbon along the path the element takes, in the world: a blade's wake, a bolt's tail. It
    /// draws nothing standing still: attach the effect to what moves, or give it `velocity` or
    /// `orbit`.
    Trail {
        effect: Option<EffectInputOrRef>,
        /// At its head and at its tail.
        #[schemars(extend("x-og-unit" = "m", "items" = {"type": "number", "format": "float", "minimum": 0}))]
        width: Option<[f32; 2]>,
        /// How long it stays behind (0.4).
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        lifetime: Option<f32>,
        color: Option<ColorInput>,
        /// Optional colour at the trail's tail.
        tail_color: Option<ColorInput>,
        /// How the trail draws when its effect material names no look.
        look: Option<EffectLookInput>,
        /// Radius in metres and turns per second about local Y.
        orbit: Option<[f32; 2]>,
        /// Upwards with that (0): a helix.
        #[schemars(extend("x-og-unit" = "m/s"))]
        rise: Option<f32>,
        /// Lays the strip on the og.Colliders under it, no further down than this: tyre marks, the
        /// scorch behind a dash, a slug's slime. Past that it leaves none, so a jump breaks it.
        /// Dark marks want look `multiply`, dust and mud a `medium`. Omit: it hangs in the air.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        ground: Option<f32>,
    },
    /// A strip from the element to `to`: a laser, a tether, lightning. A drawn one, which keeps
    /// its colours and its hard edge, is a `flipbook` with `along`.
    Beam {
        /// The picture's u runs along the beam and repeats every metre (`uv.tile` [0.25, 1]: every
        /// four), v across it. Curves run from its start to its end, not over its life. It fades
        /// in over its width at both ends, and out to its sides unless there is a `mask`, which
        /// is then its cross-section.
        effect: Option<EffectInputOrRef>,
        /// Its other end, from the element ([0, 1, 0]). og.Vfx.beamTarget puts it on an entity.
        #[schemars(extend("x-og-unit" = "m"))]
        to: Option<[f32; 3]>,
        /// 0.2.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        width: Option<f32>,
        color: Option<ColorInput>,
        /// How the beam draws when its effect material names no look.
        look: Option<EffectLookInput>,
        /// Straight runs it is made of (1; 32 with jitter or forks).
        #[schemars(range(min = 1, max = 256))]
        segments: Option<u32>,
        /// How far it strays sideways: lightning (0; a twentieth of its length with forks).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        jitter: Option<f32>,
        /// New jagged paths a second, at most one a tick (60); 0 keeps one. Lightning reads best at 8 to 20.
        #[schemars(range(min = 0))]
        jitter_rate: Option<f32>,
        /// Side branches that taper to nothing (0). Their life runs on from where they leave the
        /// beam, so a material that grows by its life grows them with it.
        #[schemars(range(min = 0, max = 16))]
        forks: Option<u32>,
        /// Ends it at the first collider on its way (`{}` is enough), and may play an effect
        /// there: a laser that burns what it touches, lightning that jumps to a wall.
        contact: Option<ContactInput>,
        /// A param that multiplies its length.
        stretch: Option<String>,
    },
    /// Lights the scene round it. It is what ties an effect to its place: give each bright beat
    /// one.
    Light {
        color: Option<RgbColorInput>,
        /// As og.PointLight.intensity, over its life (1): some 5 for a spell in the hand, 20 and
        /// more for a blast. End a curve at 0.
        intensity: Option<EffectValue>,
        /// How far it reaches (5).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        distance: Option<f32>,
        /// 0 (default): auto exposure brightens it with the scene only up to 16 times, so by day it
        /// is one light among others and at night it lights the few metres round it without burning
        /// them white. 1: a lamp of the scene, as og.PointLight, which a dark scene's exposure
        /// brightens by thousands: these intensities blind there.
        #[serde(rename = "exposureWeight")]
        #[schemars(range(min = 0, max = 1))]
        exposure_weight: Option<f32>,
        /// As og.PointLight.castShadow (false): a fire indoors, whose light is not to reach the next
        /// room through the wall. It takes one of the frame's shadowed lights while it is near.
        #[serde(rename = "castShadow")]
        cast_shadow: Option<bool>,
    },
    /// A mark laid on the ground under the element: scorch, blood, frost, a rune. It goes along the
    /// element's -Y on what its box holds: rotate [90, 0, 0] marks the wall towards -Z.
    Decal {
        /// Region of this decal's texture and normal, not a global atlas.
        uv: Option<[f32; 4]>,
        /// Width, how deep it reaches down and up, and length ([1, 1, 1]).
        #[schemars(extend("x-og-unit" = "m", "items" = {"type": "number", "format": "float", "minimum": 0}))]
        size: Option<[f32; 3]>,
        /// Fades out over this long at its end (0).
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        fade: Option<f32>,
        color: Option<ColorInput>,
        /// Omit: its whole box is filled with the colour, hard at the edges. A mark wants a
        /// picture with a soft alpha.
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        texture: Option<ContentRef>,
        /// Tangent-space glTF normal map: +X along U, +Y toward image top.
        /// Shares the colour texture's UV region; omitted leaves normals alone.
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        normal: Option<ContentRef>,
        /// 1.
        #[schemars(range(min = 0, max = 4))]
        normal_scale: Option<f32>,
        /// Linear emission; HDR values above one are allowed.
        #[schemars(extend("items" = {"type": "number", "format": "float", "minimum": 0}))]
        emissive: Option<[f32; 3]>,
        /// As an emissive look's: 0 (default) keeps `emissive` as bright at night as by day; 1 makes
        /// it the scene's own light.
        #[serde(rename = "exposureWeight")]
        #[schemars(range(min = 0, max = 1))]
        exposure_weight: Option<f32>,
        /// Omitted preserves the receiving surface's roughness.
        #[schemars(range(min = 0, max = 1))]
        roughness: Option<f32>,
        /// Omitted preserves the receiving surface's metallic value.
        #[schemars(range(min = 0, max = 1))]
        metallic: Option<f32>,
        /// Darkens and smooths what it lies on, as water does (false).
        wet: Option<bool>,
        /// Leaves surfaces turned further than this from it (75).
        #[schemars(range(min = 0, max = 90), extend("x-og-unit" = "degrees"))]
        angle_fade: Option<f32>,
        /// Seeded per-instance rotation interval about the projection axis.
        #[schemars(extend("x-og-unit" = "degrees"))]
        turn: Option<[f32; 2]>,
    },
    /// A soft ball of light seen from anywhere: a flash, a charge, a core. Cheap; one behind most
    /// bright beats. It fades out over its life: for one that holds, use a `mesh`.
    Glow {
        /// Its width (1).
        #[schemars(extend("x-og-unit" = "m"))]
        size: Option<EffectValue>,
        /// White. Brightest channel 1 to 2 by day and for an instant, 0.1 to 0.4 for one that
        /// lasts in the dark: brighter, it reads as a ball with an edge.
        color: Option<ColorInput>,
        /// A param that multiplies its length along +Y.
        stretch: Option<String>,
    },
    /// A lit, opaque object of the scene for the element's life: rock that
    /// breaks out of the ground, ice, a blade. It casts and takes shadows. Lay a
    /// `mesh` of the same shape over it for what glows on it.
    Solid {
        shape: VfxShape,
        surface: Option<VfxSurfaceInput>,
        /// How many times the shape's own width, height and depth ([1, 1, 1]).
        size: Option<[f32; 3]>,
        /// Times its size, over its life (1).
        scale: Option<EffectValue>,
        #[schemars(extend("x-og-unit" = "degrees/s"))]
        spin: Option<[f32; 3]>,
        /// Dissolves over this long at its end.
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        fade: Option<f32>,
    },
    /// Lit, opaque pieces thrown from where the element starts: rubble, splinters, shell
    /// cases, coins. They fall, bounce off the game's colliders and come to rest, on the
    /// effect's clock, so a hit stop holds them in the air. Only the picture has them.
    Debris {
        /// What each piece is, about 1 m across at size 1. Omit for broken stone in four shapes.
        shape: Option<VfxShape>,
        surface: Option<VfxSurfaceInput>,
        /// The shape scaled along its own axes ([1, 1, 1]): of a box, [0.12, 1, 0.2] is a
        /// splinter; of a cylinder, [1, 0.1, 1] a coin.
        proportions: Option<[f32; 3]>,
        /// How many (12).
        #[schemars(range(min = 1, max = 256))]
        count: Option<u32>,
        /// Each one's size, drawn from this range ([0.06, 0.2]), more small than large.
        #[schemars(extend("x-og-unit" = "m"))]
        size: Option<[f32; 2]>,
        /// How fast each leaves, drawn from this range ([3, 7]).
        #[schemars(extend("x-og-unit" = "m/s"))]
        speed: Option<[f32; 2]>,
        /// The cone round the element's own up they leave in, from its middle (60; 180 is every way).
        #[schemars(range(min = 0, max = 180), extend("x-og-unit" = "degrees"))]
        spread: Option<f32>,
        /// They start anywhere in a disc this wide round the element, its up the normal (0.2).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        radius: Option<f32>,
        /// The fastest any of them tumbles (720).
        #[schemars(range(min = 0), extend("x-og-unit" = "degrees/s"))]
        spin: Option<f32>,
        /// The share of its speed a piece keeps off what it hits (0.2).
        #[schemars(range(min = 0, max = 1))]
        bounce: Option<f32>,
        /// Dissolves over this long at its end (0.4).
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        fade: Option<f32>,
    },
    /// Changes the model the effect is on for the element's life, posed as it is and
    /// whatever it is made of: frozen, burning, charged, targeted, fading away. The model is
    /// the effect's own entity's or the nearest above it (og.Vfx.body names another), with
    /// the models attached under it. Not a crowd's members.
    Body {
        /// Laid over its surface: with `fresnel` a glowing rim, with `erosion` frost that
        /// spreads, with look `distortion` a cloak.
        effect: Option<EffectInputOrRef>,
        color: Option<ColorInput>,
        /// How the layer draws when its effect material names no look.
        look: Option<EffectLookInput>,
        /// How far off the surface the layer stands (0): a shell of flame, a shield.
        #[schemars(extend("x-og-unit" = "m"))]
        lift: Option<EffectValue>,
        /// Draw the layer where the model has dissolved too (false): a cloak that bends
        /// what stands behind the body it hides.
        whole: Option<bool>,
        outline: Option<VfxOutlineInput>,
        dissolve: Option<VfxDissolveInput>,
    },
    /// Shakes the camera once, at `at`.
    Shake {
        /// 0.2 a light hit, 0.5 heavy, 1 the most.
        #[schemars(range(min = 0, max = 1))]
        trauma: Option<f32>,
    },
    /// Stops the game's time for the element's life (og.time.hitStop), in the
    /// fixed step: the effect itself plays on unless pauseOnHitStop. og.Vfx.hitStop
    /// says when it may.
    HitStop {},
    /// Runs the game's time slower (or faster) for the element's life, in the fixed
    /// step; og.Vfx.hitStop and og.Vfx.timeGroups say when and for whom, as for a hit
    /// stop. The effect itself and other particles play on unless pauseOnHitStop.
    SlowMotion {
        /// The speed of time: 0.2 (the default) a fifth. A curve eases it back, such as
        /// `[[0, 0.1], [0.6, 0.1], [1, 1]]`. 0.05 to 10.
        pace: Option<EffectValue>,
    },
    /// Moves the air for the element's life (an og.WindMotor there), in the fixed step:
    /// grass and leaves lean, cloth, ropes and hair stream, smoke and sparks that take wind
    /// drift, and bodies with RigidBody.airDrag are carried.
    Wind {
        /// outward (the default), up (along the element's own up, so rotate aims it) or around
        /// (counter-clockwise seen from above).
        push: Option<VfxPushInput>,
        /// The fastest the air moves (10); below 0 turns it round: a gasp before a blast.
        #[schemars(extend("x-og-unit" = "m/s"))]
        strength: Option<EffectValue>,
        /// How far it reaches (6). A curve that grows, with a `band`, is a shock front.
        #[schemars(extend("x-og-unit" = "m"))]
        radius: Option<EffectValue>,
        /// Only the outer shell this thick pushes. Omit: the whole ball, less towards its edge.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        band: Option<f32>,
    },
    /// Finds what is in its way with a physics query in the fixed step, sends og.VfxHit there
    /// and may play an effect: the impact of a bolt, the splash of a jet, the shards of an ice
    /// lance. It meets og.Colliders but the effect's source's, and those it is on. Damage stays
    /// the game's, which reads og.VfxHit. For a beam that ends there, give the beam `contact`.
    Contact {
        /// How far it looks, from the element. Omit: from where it was the tick before, so an
        /// effect on a flying bolt meets what the bolt flies into, however fast.
        #[schemars(extend("x-og-unit" = "m"))]
        to: Option<[f32; 3]>,
        /// The effect it plays there, standing on the surface (its +Y out of it), in this one's
        /// size and colours. Its `body` elements change what was hit.
        #[schemars(extend("x-og-ref-kinds" = ["vfx"]))]
        vfx: Option<ContentRef>,
        /// Sweeps a ball this wide instead of a ray (0).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        radius: Option<f32>,
        /// Lands again this often on what it keeps touching. Omit: once on each thing it comes to.
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        every: Option<f32>,
        /// The og.Collider.layers it meets, as a bit mask (every one).
        layers: Option<u32>,
    },
    /// Accelerates what physics moves (an og.ForceField there), in the fixed step: dynamic
    /// bodies, ropes, cloths, fluids, particles that take force fields, and characters by its
    /// vertical part. That changes the game, so it acts only where the game plays the effect
    /// with `push: 1` (og.Vfx.push). Damage and a character's knockback stay the game's.
    Force {
        /// outward (the default), up (along the element's own up) or around it.
        push: Option<VfxPushInput>,
        /// Whatever the mass, as gravity is (20; gravity is 9.81). Below 0 pulls in: a vortex, a singularity.
        #[schemars(extend("x-og-unit" = "m/s²"))]
        strength: Option<EffectValue>,
        /// Full strength within it (3).
        #[schemars(extend("x-og-unit" = "m"))]
        radius: Option<EffectValue>,
        /// Fades to nothing over this far past the radius (1).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        fade: Option<f32>,
    },
    /// A column of light standing on the element (+Y): a blessing, a level gained, a loot beacon, a
    /// pillar of fire's glow. Soft at its sides, at both ends and against what it stands in, with
    /// bright streaks rising in it. It lights nothing: add a `light`. A `fog` with a spot light in
    /// it is a shaft that things cast shadows in.
    Shaft {
        /// At the foot and at the top ([0.8, 0.8]).
        #[schemars(extend("x-og-unit" = "m"))]
        radius: Option<[f32; 2]>,
        /// 6.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        height: Option<f32>,
        /// Brightest channel 0.3 to 0.5 in the dark: near 1 it is a solid pillar.
        color: Option<ColorInput>,
        /// Multiplies its colour over the element's life (1): start and end a curve at 0.
        brightness: Option<EffectValue>,
        /// The shares of its height it comes in over at the foot and goes out over at the top ([0.05, 0.7]).
        fade: Option<[f32; 2]>,
        /// How far the light parts into streaks, 0 (even) to 1, where only slivers are left (0.4).
        #[schemars(range(min = 0, max = 1))]
        streaks: Option<f32>,
        /// How fast they rise (0.8); below 0 they fall.
        #[schemars(extend("x-og-unit" = "m/s"))]
        rise: Option<f32>,
        /// Its size over the element's life (1).
        scale: Option<EffectValue>,
    },
    /// Fog in one place for the element's life (an og.FogVolume there), lit by the sun, the
    /// lights and this effect's own `light` elements, so shafts and glows show in it. For a
    /// perspective camera, where the device draws volumetric fog; the 16 nearest.
    Fog {
        /// What it tints the light it sends on (white).
        color: Option<RgbColorInput>,
        /// 0.05 is a haze, 0.3 (the default) thick smoke. Start and end a curve at 0.
        density: Option<EffectValue>,
        /// How much of the light it takes it sends on (0.8): 0 is black smoke, above 1 brighter shafts.
        #[schemars(range(min = 0, max = 4))]
        scattering: Option<f32>,
        /// Of the ball it fills (2).
        #[schemars(extend("x-og-unit" = "m"))]
        radius: Option<EffectValue>,
        /// A box this size about the element, instead of a ball: ground mist, a doorway.
        #[schemars(extend("x-og-unit" = "m"))]
        size: Option<[f32; 3]>,
        /// Thins out over this far past its edge (1).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        fade: Option<f32>,
    },
    /// Stirs the water under the element for its life (an og.WaterStir there): the surface is
    /// pressed down or raised, sends out waves and throws drops and foam. Seas, lakes and rivers
    /// within the radius of its height take it; elsewhere it does nothing. It is drawn only: no
    /// body floats differently, so push bodies with `force`. A blow is a life of 0.05; a column
    /// that rises is a strength below 0.
    #[schemars(extend("x-og-aliases" = "water splash, car splash, splash effect, water column, wake"))]
    Water {
        /// disc (the default), ring (a shock wave: grow the radius), or strip (a slash, a dash, a
        /// beam) along the element's -Z, the element in its middle.
        footprint: Option<VfxFootprintInput>,
        /// As the head of water that weighs as much (1), up to 2: held still, 1 presses a wide
        /// disc 1 m down. Below 0 the water rises.
        #[schemars(extend("x-og-unit" = "m"))]
        strength: Option<EffectValue>,
        /// The circle's, or half a strip's width (1). The waves are drawn in 0.5 m cells, so one
        /// under that is mostly drops.
        #[schemars(extend("x-og-unit" = "m"))]
        radius: Option<EffectValue>,
        /// A ring's thickness (1).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        band: Option<f32>,
        /// A strip's (4).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        length: Option<f32>,
        /// Which way it bears, turning with the element ([0, -1, 0], down). Along the water it
        /// drives a wave that way, as a dash does.
        direction: Option<[f32; 3]>,
        /// How much of the water flies up as drops and churns to foam, 0 to 1 (0.5).
        #[schemars(range(min = 0, max = 1))]
        splash: Option<f32>,
    },
    /// Changes the whole picture for the element's life. Of several at once the
    /// strongest of each field shows. brightness, contrast and saturation are added to
    /// og.PostEffects' own; the rest shows where it is stronger than og.PostEffects'.
    Screen {
        /// The share of `color` laid over the picture, 0 to 1.
        flash: Option<EffectValue>,
        /// The flash's linear colour (white).
        color: Option<[f32; 3]>,
        /// Zoom blur about the element's place on the screen (og.PostEffects.screenBlurStrength).
        /// 0.2 for a fifth of a second is a strong blow; 0.5 hides what is drawn.
        blur: Option<EffectValue>,
        /// Red and blue split at the corners, in pixels at 720p.
        aberration: Option<EffectValue>,
        /// Lens distortion about the element's place: barrel above 0, pincushion below, -1 to 1.
        lens: Option<EffectValue>,
        /// -1 to 1, as og.PostEffects. -0.1 already darkens a held moment: it is added,
        /// so dark places go black first.
        brightness: Option<EffectValue>,
        /// -1 to 1, as og.PostEffects; 0.15 is plain to see.
        contrast: Option<EffectValue>,
        /// -1 (grey) to 1, as og.PostEffects.
        saturation: Option<EffectValue>,
        /// 0 to 1.
        invert: Option<EffectValue>,
        /// How dark the corners go, 0 to 1.
        vignette: Option<EffectValue>,
        /// Fades with the camera's distance to nothing at this many metres. Omit: whole however far.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        reach: Option<f32>,
    },
    /// Plays a sound once, at `at`, from its place.
    Sound {
        #[schemars(extend("x-og-ref-kinds" = ["sound"]))]
        asset: ContentRef,
        /// 1.
        #[schemars(range(min = 0, max = 4))]
        volume: Option<f32>,
        /// Playback-rate interval; 1 is the recording's original pitch.
        #[schemars(extend("items" = {"type": "number", "format": "float", "minimum": 0.0625, "maximum": 16}))]
        pitch: Option<[f32; 2]>,
    },
    /// A drawn animation facing the camera, in the very colours it was drawn in, any size: cel
    /// and pixel effects are made of these. Its asset is a `file.vfx2d` or a `file.flipbook`
    /// (a sheet cut into frames, each with its own time) and its first clip plays, once through
    /// without a `life`.
    Flipbook {
        #[schemars(extend("x-og-ref-kinds" = ["flipbook"]))]
        asset: ContentRef,
        /// How tall a whole frame of the sheet stands (1), its empty border included; its width
        /// follows. In a pixel game write the frame's height in pixels / ArtPixels.unit.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        size: Option<f32>,
        /// Covers the whole screen instead, cropped to fit, over the scene and under the HUD
        /// (false): the black and white drawing of an impact, speed lines, a painted sky. Draw it
        /// 16 by 9 with what matters in its middle. og.Vfx.screen turns it down with the
        /// `screen` elements.
        fill: Option<bool>,
        /// Lays the drawing's width along this direction from the element ([0, 0, 1] ahead),
        /// turned about it to the camera, instead of facing the camera: a drawn jet, a slash, a
        /// laser. The sheet's `pivot` is the point of it that stands on the element, [0, 0.5] the
        /// left end.
        along: Option<[f32; 3]>,
        color: Option<ColorInput>,
        /// alpha (the default) lays the drawing over the scene in the colours it was drawn in, outside exposure, bloom, fog and the tone curve (a look that posterizes still rounds them); additive adds it as light, exposed and tone mapped with the scene.
        blend: Option<SpriteBlend>,
    },
}
words!(SpriteBlend { Alpha, Additive });
words!(VfxFootprintInput { Disc, Ring, Strip });
words!(VfxPushInput {
    Outward,
    Up,
    Around
});
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum VfxShape {
    /// Radius 0.5. A dome, a shield, a glow (`fresnel` with `invert`). u runs round it, v from
    /// its top down.
    Sphere,
    /// 1 m by 1 m, upright, facing +Z. `uv.polar` in its effect draws round its middle.
    Quad,
    /// 1 m each way.
    Box,
    /// 1 m tall about the origin, radius 0.5; open at both ends in a `mesh`. u runs round it, v up.
    Cylinder,
    /// Flat, radius 1, upright facing +Z: rotate [-90, 0, 0] lays it on the ground. A shock wave;
    /// part of one is a slash. u runs along it and v from its outer edge in, so `uv.scroll` turns
    /// it or draws it inwards without `polar`.
    Ring { ring: Option<RingInput> },
    /// A model's first mesh.
    Model {
        #[schemars(extend("x-og-ref-kinds" = ["model"]))]
        asset: ContentRef,
    },
    /// Jagged spires standing on the ground in a fan about +Z, tallest in its
    /// middle. u runs from a piece's root (0) to its tip (1) and v across it, plus the piece's
    /// index: floor(v) tells pieces apart.
    Spikes {
        /// 1 to 64 (9).
        #[schemars(range(min = 1, max = 64))]
        count: Option<u32>,
        /// How wide the fan opens (150; 360 all round).
        #[schemars(extend("x-og-unit" = "degrees"))]
        spread: Option<f32>,
        /// How far from the origin they stand, nearest and farthest ([0.3, 1]).
        #[schemars(extend("x-og-unit" = "m"))]
        radius: Option<[f32; 2]>,
        /// The lowest and the tallest ([0.6, 3]).
        #[schemars(extend("x-og-unit" = "m"))]
        height: Option<[f32; 2]>,
        /// Across the base of the lowest and of the tallest ([0.3, 0.8]).
        #[schemars(extend("x-og-unit" = "m"))]
        width: Option<[f32; 2]>,
        /// How far they lean outwards in the fan's middle and at its edge ([5, 45]).
        #[schemars(extend("x-og-unit" = "degrees"))]
        lean: Option<[f32; 2]>,
        /// How rough they are, 0 a clean cone to 1 (0.7).
        jag: Option<f32>,
        /// How broken they are, 0 whole and pointed to 1 (0.6): thick to the top, which is snapped
        /// off aslant, with ledges where slabs have split from their sides.
        broken: Option<f32>,
        seed: Option<u32>,
    },
    /// Cracks over the ground from the origin, in a fan about +Z. A `scale` from 0 spreads them.
    /// u is the distance over the longest reach, so a shader that hides what is past
    /// effect_life() runs them all outwards together; `erosion` eats them everywhere at once. v runs
    /// across a crack, 0.5 its middle.
    Cracks {
        /// 1 to 64, without their branches (7).
        #[schemars(range(min = 1, max = 64))]
        count: Option<u32>,
        #[schemars(extend("x-og-unit" = "degrees"))]
        spread: Option<f32>,
        /// The shortest and the longest ([1.5, 3]).
        #[schemars(extend("x-og-unit" = "m"))]
        length: Option<[f32; 2]>,
        /// At the root; it narrows to nothing at the tip (0.2).
        #[schemars(extend("x-og-unit" = "m"))]
        width: Option<f32>,
        /// How sharply they turn, 0 to 1 (0.6).
        jag: Option<f32>,
        /// Side cracks on each (2).
        #[schemars(range(min = 0, max = 8))]
        branches: Option<u32>,
        seed: Option<u32>,
    },
    /// Bands wound about +Y that swell and taper: part of a turn is a crescent, several turns a helix.
    /// u runs from root (0) to tip (1), v across, plus the band's index.
    Spiral {
        #[schemars(range(min = 1, max = 64))]
        count: Option<u32>,
        /// 0.5.
        turns: Option<f32>,
        /// At the root and at the tip ([1, 1]).
        #[schemars(extend("x-og-unit" = "m"))]
        radius: Option<[f32; 2]>,
        /// At the root and at the tip ([0, 0]).
        #[schemars(extend("x-og-unit" = "m"))]
        height: Option<[f32; 2]>,
        /// Where it is widest (0.4).
        #[schemars(extend("x-og-unit" = "m"))]
        width: Option<f32>,
        /// Where along it is widest, 0 to 1 (0.5).
        peak: Option<f32>,
        /// The band stands upright at 0 and lies flat at 90 (0).
        #[schemars(extend("x-og-unit" = "degrees"))]
        tilt: Option<f32>,
    },
    /// Thin spikes of light from the origin in the xy plane, few long among many short: all round
    /// with `faceCamera`, or a fan (`spread`) thrown one way with `along`. u runs from root (0) to tip (1), v across, plus the ray's index.
    Rays {
        /// 1 to 64 (24).
        #[schemars(range(min = 1, max = 64))]
        count: Option<u32>,
        /// How wide a fan about +X they open in, the longest in its middle (360: all round, the
        /// long ones wherever `seed` puts them).
        #[schemars(range(min = 0, max = 360), extend("x-og-unit" = "degrees"))]
        spread: Option<f32>,
        /// Where they start, from the origin (0).
        #[schemars(extend("x-og-unit" = "m"))]
        inner: Option<f32>,
        /// The shortest and the longest ([0.4, 2]).
        #[schemars(extend("x-og-unit" = "m"))]
        length: Option<[f32; 2]>,
        /// 0.06.
        #[schemars(extend("x-og-unit" = "m"))]
        width: Option<f32>,
        seed: Option<u32>,
    },
}
input! {
    /// A line round the model.
    VfxOutlineInput {
        /// Pixels at 720p (2).
        width: Option<EffectValue>,
        /// White.
        color: Option<ColorInput>,
    }
}
input! {
    /// Holes that open in the model, and in its shadow. It is whole again when the
    /// element ends: hide or despawn it by then.
    VfxDissolveInput {
        /// The share of it gone: `[[0, 0], [1, 1]]` takes it away, the other way round brings it in.
        amount: EffectValue,
        /// About how large the holes start (0.08).
        #[schemars(extend("x-og-unit" = "m"))]
        grain: Option<f32>,
        /// The light along their edges. Omit: none.
        edge: Option<ColorInput>,
        /// How far that light reaches into what is left, 0 to 1 (0.1).
        #[schemars(range(min = 0, max = 1))]
        edge_width: Option<f32>,
    }
}
input! {
    /// What ends a beam: the first og.Collider on its way, found in the fixed step (not its
    /// source's, nor one it is on). Each landing sends og.VfxHit.
    ContactInput {
        /// The effect it plays there, standing on the surface (its +Y out of it), in this one's
        /// size and colours. Its `body` elements change what was hit.
        #[schemars(extend("x-og-ref-kinds" = ["vfx"]))]
        vfx: Option<ContentRef>,
        /// Sweeps a ball this wide instead of a ray (0).
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        radius: Option<f32>,
        /// Lands again this often on what it keeps touching. Omit: once on each thing it comes to.
        #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
        every: Option<f32>,
        /// The og.Collider.layers it meets, as a bit mask (every one).
        layers: Option<u32>,
    }
}
input! {
    /// What a `solid` is made of; the textures tile over the shape's uv.
    VfxSurfaceInput {
        /// Linear, times `map` (white).
        color: Option<[f32; 3]>,
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        map: Option<ContentRef>,
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        normal: Option<ContentRef>,
        /// Occlusion, roughness and metalness in red, green and blue.
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        arm: Option<ContentRef>,
        /// Times `arm`'s (1).
        #[schemars(range(min = 0, max = 1))]
        roughness: Option<f32>,
        /// Times `arm`'s (0 without `arm`, 1 with it).
        #[schemars(range(min = 0, max = 1))]
        metalness: Option<f32>,
        /// Repeats along u and v ([1, 1]).
        tile: Option<[f32; 2]>,
    }
}
input! {
    RingInput {
        /// The inner radius (0.5); the outer is 1.
        #[schemars(range(min = 0, max = 16))]
        inner: Option<f32>,
        /// Where the middle colour lies, 0 at the inner edge to 1 at the outer (0.5). It is always
        /// at v 0.5: with band 1 the outer edge is, and what shows runs from there to v 1.
        #[schemars(range(min = 0, max = 1))]
        band: Option<f32>,
        /// How far the outer and the inner edge stand out along +Z ([0, 0]): a cone, a crown.
        height: Option<[f32; 2]>,
        /// Where the arc begins, counter-clockwise from +X (0).
        #[schemars(extend("x-og-unit" = "degrees"))]
        start: Option<f32>,
        /// 360 is the whole ring.
        #[schemars(extend("x-og-unit" = "degrees"))]
        length: Option<f32>,
        /// How wide the band is at the arc's start, middle and end, shares of its full width, drawn in
        /// towards the `band` line ([1, 1, 1]). [0, 1, 0] with band 1 is a slash: a crescent on the outer edge.
        width: Option<[f32; 3]>,
        /// 64.
        #[schemars(range(min = 3, max = 256))]
        segments: Option<u32>,
        /// Linear RGBA at the outer edge, the band and the inner edge (white).
        colors: Option<[[f32; 4]; 3]>,
    }
}

macro_rules! record {
    ($($marker:ident => $record:literal $(, [$($exclude:literal),*])?);* $(;)?) => {
        $(
            #[derive(Debug)]
            pub struct $marker;
            impl super::reflected::RecordMarker for $marker {
                const NAME: &'static str = $record;
                $(const EXCLUDED: &'static [&'static str] = &[$($exclude),*];)?
            }
        )*
    };
}
record! {
    RenderSettings => "RenderSettings";
    PostEffects => "PostEffects", ["flash"];
    Stylise => "Stylise";
    MaterialStyle => "MaterialStyle";
    Fog => "Fog";
    Sky => "Sky";
    DayNight => "DayNight";
    Aurora => "Aurora";
    WindowLight => "WindowLight";
    Environment => "Environment";
    GlobalIllumination => "GlobalIllumination", ["allowed"];
    ArtPalette => "ArtPalette";
    ArtPixels => "ArtPixels";
    ArtTexels => "ArtTexels";
    ArtShape => "ArtShape";
    ArtLine => "ArtLine";
    ArtMotion => "ArtMotion";
    ArtCamera => "ArtCamera";
}
use super::reflected::Reflected;
input! {
    /// A look overlays reflected resource patches on explicitly named bases.
    /// Inheritance order/cycles, preset variants and asset identities are domain checks.
    LookInput {
        name: Option<String>,
        extends: Option<Vec<LookBase>>,
        mood: Option<Mood>,
        #[schemars(regex(pattern = "^[a-z0-9]+(-[a-z0-9]+)*$"))]
        variant: Option<String>,
        antialias: Option<Antialias>,
        #[serde(rename = "RenderSettings")]
        render_settings: Option<Reflected<RenderSettings>>,
        #[serde(rename = "PostEffects")]
        post_effects: Option<Reflected<PostEffects>>,
        #[serde(rename = "Stylise")]
        stylise: Option<Reflected<Stylise>>,
        #[serde(rename = "MaterialStyle")]
        material_style: Option<Reflected<MaterialStyle>>,
        #[serde(rename = "Fog")]
        fog: Option<Reflected<Fog>>,
        #[serde(rename = "Sky")]
        sky: Option<Reflected<Sky>>,
        #[serde(rename = "DayNight")]
        day_night: Option<Reflected<DayNight>>,
        #[serde(rename = "Aurora")]
        aurora: Option<Reflected<Aurora>>,
        #[serde(rename = "WindowLight")]
        window_light: Option<Reflected<WindowLight>>,
        #[serde(rename = "Environment")]
        environment: Option<Reflected<Environment>>,
        #[serde(rename = "GlobalIllumination")]
        global_illumination: Option<Reflected<GlobalIllumination>>,
        #[serde(rename = "ArtPalette")]
        art_palette: Option<Reflected<ArtPalette>>,
        #[serde(rename = "ArtPixels")]
        art_pixels: Option<Reflected<ArtPixels>>,
        #[serde(rename = "ArtTexels")]
        art_texels: Option<Reflected<ArtTexels>>,
        #[serde(rename = "ArtShape")]
        art_shape: Option<Reflected<ArtShape>>,
        #[serde(rename = "ArtLine")]
        art_line: Option<Reflected<ArtLine>>,
        #[serde(rename = "ArtMotion")]
        art_motion: Option<Reflected<ArtMotion>>,
        #[serde(rename = "ArtCamera")]
        art_camera: Option<Reflected<ArtCamera>>,
    }
}
words!(Mood {
    Bright,
    Dark,
    Warm,
    Cold,
    Soft,
    HighContrast
});
words!(Antialias {
    Tier,
    Off,
    Msaa4,
    Taa
});
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum LookBase {
    Preset(String),
    Asset(#[schemars(extend("x-og-ref-kinds" = ["look"]))] ContentRef),
}
pub(super) const KINDS: &[Kind] = &[
    Kind {
        name: "effect-texture",
        schema: || EffectTextureInput::schema(),
    },
    Kind {
        name: "surface",
        schema: || SurfaceInput::schema(),
    },
    Kind {
        name: "ui-part",
        schema: || UiPartInput::schema(),
    },
    Kind {
        name: "sfx",
        schema: || SfxInput::schema(),
    },
    Kind {
        name: "scatter",
        schema: || ScatterInput::schema(),
    },
    Kind {
        name: "buildings",
        schema: || BuildingsInput::schema(),
    },
    Kind {
        name: "effect",
        schema: || EffectInput::schema(),
    },
    Kind {
        name: "particles",
        schema: || ParticlesInput::schema(),
    },
    Kind {
        name: "vfx",
        schema: || VfxInput::schema(),
    },
    Kind {
        name: "look",
        schema: || LookInput::schema(),
    },
    Kind {
        name: "terrain",
        schema: || TerrainInput::schema(),
    },
];

#[cfg(test)]
#[path = "procedural/tests.rs"]
mod tests;
