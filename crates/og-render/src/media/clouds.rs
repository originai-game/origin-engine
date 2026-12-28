//! Clouds: two volumetric layers raymarched in the sky pass over curved
//! shells around the planet, and a high sheet over them, every one with
//! its own cover, heights, wind and forms of cloud ([`Clouds`]).
//!
//! The layers ([`CloudLayer`]: the low one and the middle one; the high
//! sheet a [`CirrusLayer`]) each hold two forms of cloud ([`CloudForm`],
//! [`CirrusForm`]: numbers a scene writes, the kinds the renderer names
//! presets of them, [`CloudKind`], [`CirrusKind`]) and how much of the
//! second: a column of the layer takes the second form where the map's
//! kinds field is under that share, its form's numbers mixed over the
//! patches' soft edges, so cumulus grow towers in patches and a broken sky
//! closes into a sheet. A form is a height-density profile and a shape
//! (clouds/kinds.rs): where its base and
//! its tallest tops stand over the layer's base, how its envelope rounds,
//! whether a tower spreads into an anvil under the layer's top, which of
//! the map's fields place it (broad decks, heaps, great heaps, rolls, the
//! small cells of the shape noise) and how deep the noise erodes it.
//!
//! Their shape is a dimensional profile eroded by noise, after Schneider's
//! "Nubis, Evolved" and "Nubis³": a baked
//! map of three layers (`clouds_noise.wgsl`) says how far inside a cloud each
//! column of a layer stands, how tall the cloud is there, its forms' share,
//! where its heap is in its life and where rain falls from it; the form's
//! numbers stand it on a flat base and round its top into a crowd of
//! turrets of their own heights, the column read moved by the shape noise
//! as it rises so a tall cloud swells in lobes, and two tiling noise
//! volumes (billows of some hundreds of metres, and of some tens) cut its
//! surface into bulges and creases (`clouds_shape.wgsl`). A layer's cover
//! is the share of the ground its clouds cover seen from straight over them. All are made once
//! on the GPU the first frame that has clouds ([`CloudNoise`]). Every layer
//! reads the one map and the one noise at a place of its own in the field.
//!
//! They live: each heap grows up from nothing, stands and dissolves over
//! [`Clouds::lifetime`] at its own phase, its top rising as it grows and its
//! billows fraying as it goes. The wind carries each layer by its own
//! [`CloudLayer::wind`] and leans its envelope downwind with height by its
//! [`CloudLayer::shear`] (towers lean, an anvil streams out downwind); the
//! billows' noise is never sheared.
//!
//! The sky pass marches them per pixel at half or a quarter of the frame's
//! size (by the quality), one texel of each two by two a frame, the history reprojected by each layer's own
//! wind (`CloudsTemporal`): along a view ray the rain shafts, the layers'
//! shells and the high sheet in the order the ray meets them, front to back
//! until what is in front hides the rest, then drawn back to front, each
//! through the air in front of it (sky.wgsl `clouds_march`). A sample of a
//! layer costs a map read (two layers, three in a layer of storms; four
//! reads near the eye) and one or
//! two noise reads, and where it is in a cloud its light: the cloud towards
//! the key marched over a few samples out to some kilometre and a half (the
//! first with the detail near the eye; how many by the quality), its Beer
//! shadow map past them, the layers over it's shadow maps, and its baked
//! sky.
//!
//! They are lit by the sun (under the physical sky, the sunlight through
//! the air down to each sample's own height, so a sunset lights low clouds
//! orange from below; else the frame's directional light) through the cloud
//! between, scattered by a phase function fitted to cloud droplets and by
//! octaves of multiple scattering, the light scattered many times shaded
//! by the cloud's envelope and not by each billow; by the sky above them,
//! the low sky all round and the ground below, each through the cloud
//! between; and by a lightning strike's flash inside them
//! ([`Clouds::flash`]). Each volumetric layer bakes, over one
//! period of the field (`clouds/shadow.rs`), its shadow (the key's beam
//! through it, which the world and the layers under it read), its Beer
//! shadow map, and its sky: the cloud over and under every point of it
//! straight up, so a thick core's base is dark and a thin cloud's and a
//! gap's edges light. The high sheet bakes its shadow. Rain falls in
//! shafts under a layer's thickest clouds ([`CloudLayer::rain`]), slanted
//! by its wind, a light rain's evaporating before it reaches the ground.
//!
//! The clock, the seed and the layers alone decide them: they look the same
//! on every run and after a restore; nothing in the simulation reads them.
//! [`crate::RenderQuality`] sets their cost (the steps, the fine work, how
//! many volumetric layers are marched).
//!
//! They are drawn over any background, including authored environment
//! maps: the sky pass draws them, so they do not light the scene by
//! themselves; [`Clouds::light`] is how much a cover dims the sun and the
//! sky's light under it, which the runtime applies.
//!
//! Here: the layers (clouds/layers.rs) and their forms' numbers
//! (clouds/kinds.rs), the frame uniform's block (clouds/block.rs), what the
//! cover does to the scene's light (clouds/cover.rs), the baked fields
//! (clouds/noise.rs), the shadows and skies (clouds/shadow.rs), the bounds
//! the march strides over empty air by (clouds/bounds.rs), the cloud
//! pass's targets and pipelines (clouds/low.rs) and its history
//! (clouds/temporal.rs). The shaders: clouds_noise.wgsl (the fields),
//! clouds_shape.wgsl and clouds_cirrus.wgsl (the density), clouds_light.wgsl,
//! clouds_march.wgsl, clouds_rain.wgsl, clouds_temporal.wgsl (the cloud
//! pass), cloud_shadow_bake.wgsl, cloud_shadow_follow.wgsl and
//! cloud_bounds.wgsl.

mod block;
mod bounds;
mod cover;
mod kinds;
mod layers;
mod low;
mod noise;
mod shadow;
mod temporal;
pub(crate) use block::{
    CLEAR_SKY_ROW, CLOUD_VEC4S, CloudDrift, CloudQuality, MARCH_ROW, SHADOW_ROW, for_capture,
    leapt, on, set_captured, shift_viewer_xz, still,
};
pub(crate) use bounds::BOUNDS_WGSL;
pub use kinds::{CirrusForm, CirrusKind, CloudForm, CloudKind};
pub use layers::{CirrusLayer, CloudLayer, Clouds};
pub(crate) use low::{
    CloudsDraw, CloudsLow, MIRROR_TEXEL, cloud_depth_format, low_size, quarter_size, texel_of,
};
pub(crate) use noise::{CloudNoise, NOISE_WGSL};
pub(crate) use shadow::{CloudShadow, FOLLOW_WGSL, bake_source};
pub(crate) use temporal::{CloudsSave, CloudsTemporal};
