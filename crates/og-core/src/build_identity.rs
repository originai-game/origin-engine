//! Source-derived 3-way build identities shared by every host (Seam 6).
//!
//! - [`sim_abi`]: covers strictly deterministic simulation crates + reflection
//!   layouts (`SIM_ABI_ID`), governing snapshots, replays, and lockstep peers.
//! - [`host_build`] (also returned by [`engine`]): covers host + JS runtime ABI
//!   (`HOST_BUILD_ID`), governing CLI <-> `.node`/`.wasm`/`og-host-c` handshakes.
//! - [`cook`]: 18 Cargo-DAG-derived cook area hashes (`COOK_AREA_ID[18]`).
//!
//! Top-level entry points (`og-cli`, `og-host-node`, `og-host-web`, `og-host-c`)
//! link `og-build-id` and call [`register`] on startup. Standalone library test
//! binaries fall back to fixed-length deterministic test identities.

use std::sync::OnceLock;

/// Byte length of each hex-encoded SHA-256 build identity.
pub const HASH_LEN: usize = 64;

/// Byte length of the hex-encoded SHA-256 engine host build identity.
pub const ENGINE_LEN: usize = HASH_LEN;

/// Number of cook source areas tracked by [`cook`].
pub const COOK_COUNT: usize = 18;

/// Snapshot of the three-way source-derived build identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildIdentity {
    pub sim_abi: &'static str,
    pub host_build: &'static str,
    pub cook_areas: &'static [&'static str; COOK_COUNT],
}

const TEST_SIM_ABI: &str = "0000000000000000000000000000000000000000000000000000000000000001";
const TEST_HOST_BUILD: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const TEST_COOK: [&str; COOK_COUNT] = [
    "0000000000000000",
    "0000000000000001",
    "0000000000000002",
    "0000000000000003",
    "0000000000000004",
    "0000000000000005",
    "0000000000000006",
    "0000000000000007",
    "0000000000000008",
    "0000000000000009",
    "000000000000000a",
    "000000000000000b",
    "000000000000000c",
    "000000000000000d",
    "000000000000000e",
    "000000000000000f",
    "0000000000000010",
    "0000000000000011",
];

static IDENTITY: OnceLock<BuildIdentity> = OnceLock::new();

/// Installs the exact 3-way source-derived build identities from `og-build-id`.
pub fn register(
    sim_abi: &'static str,
    host_build: &'static str,
    cook_areas: &'static [&'static str; COOK_COUNT],
) {
    debug_assert_eq!(sim_abi.len(), HASH_LEN);
    debug_assert_eq!(host_build.len(), HASH_LEN);
    let _ = IDENTITY.set(BuildIdentity {
        sim_abi,
        host_build,
        cook_areas,
    });
}

/// Whether the identities are this build's own ([`register`]), not the test
/// fallback's, which is the same for every source.
pub fn registered() -> bool {
    IDENTITY.get().is_some()
}

/// Complete 3-way [`BuildIdentity`].
pub fn identity() -> BuildIdentity {
    IDENTITY.get().copied().unwrap_or(BuildIdentity {
        sim_abi: TEST_SIM_ABI,
        host_build: TEST_HOST_BUILD,
        cook_areas: &TEST_COOK,
    })
}

/// Simulation ABI identity (`SIM_ABI_ID`): governs snapshots, replays, and lockstep peers.
pub fn sim_abi() -> &'static str {
    identity().sim_abi
}

/// Host ABI build identity (`HOST_BUILD_ID`): governs CLI <-> host library handshakes.
pub fn host_build() -> &'static str {
    identity().host_build
}

/// Exact source-derived identity of this host build (`HOST_BUILD_ID`).
pub fn engine() -> &'static str {
    host_build()
}

/// Content hash of one cook source area (`0..COOK_COUNT`).
pub fn cook(index: usize) -> &'static str {
    identity().cook_areas[index]
}

/// A part of the cook, with its own source identity. Every cook stamp and cache
/// key names the areas whose code wrote its output ([`identities`]), so a
/// changed area cooks again only its own outputs: a font change leaves
/// every texture as encoded. [`Area::Blob`], the container and writers
/// every area shares, is in every stamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// The blob container, the KTX2 and meshopt writers every area uses.
    Blob,
    /// Texture decode, conform and encode (Basis Universal, mips, cut-outs).
    Texture,
    /// Model meshes, LOD, meshlets, proxies and impostors.
    Model,
    /// Skeletal clips, skins, morphs, rigs (3D and 2D) and motion.
    Anim,
    /// Prefracture.
    Fracture,
    /// Sounds and synthesized effects.
    Audio,
    /// Fonts, font packs and icon fonts.
    Font,
    /// Video frames, streams, chunks and posters.
    Video,
    /// Scenes, prefabs and timelines.
    Scene,
    /// Text data: behaviours, dialogue, quests, tables, strings, tilesets
    /// and tilemaps.
    Data,
    /// Navigation meshes.
    Nav,
    /// Looks, LUTs and palettes.
    Look,
    /// Shaders, post passes and UI materials.
    Shader,
    /// Style packs.
    Ui,
    /// Emitters, effects, VFX graphs and flipbooks.
    Effect,
    /// Environment maps, lightmaps and probes.
    Lighting,
    /// Terrains.
    Terrain,
    /// HLOD trees, proxies and pages.
    Hlod,
}

impl Area {
    pub const ALL: [Area; COOK_COUNT] = [
        Area::Blob,
        Area::Texture,
        Area::Model,
        Area::Anim,
        Area::Fracture,
        Area::Audio,
        Area::Font,
        Area::Video,
        Area::Scene,
        Area::Data,
        Area::Nav,
        Area::Look,
        Area::Shader,
        Area::Ui,
        Area::Effect,
        Area::Lighting,
        Area::Terrain,
        Area::Hlod,
    ];

    /// The content identity of the source that writes this area.
    pub fn identity(self) -> &'static str {
        cook(self as usize)
    }
}

/// The identities of [`Area::Blob`] and of `areas`, hashed: what a cook
/// stamp or a cache key of an output those areas write starts from.
pub fn identities(areas: &[Area]) -> u64 {
    let mut h = crate::hash::StableHasher::new();
    h.write_str(Area::Blob.identity());
    for &a in areas {
        h.write_str(a.identity());
    }
    h.finish()
}
