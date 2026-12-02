//! The gfx scenes, by id: what `og-gfx` renders, the reference check holds
//! to its frames (`docs/ci.md` §Reference frames), `tests/perf.rs` times and
//! the browser (og-tests-web) draws.
//!
//! A scene is a [`SceneDef`] declared beside its builder in `review/` (the
//! frames reviewed by eye and held to references) or [`crate::perf`] (timed
//! only). Its id is its name, or `name@variant`: one of the scene's
//! [`Variant`]s, or a [`Tier`] it is also drawn at (`@compat` against the
//! scene's own frame, `@mini-game` with a frame of its own). A reference
//! frame is `references/<backend-tier>/<id>.png`.
//!
//! Every scene starts as a game draws by default (og-render's defaults
//! are a game's): the default [`RenderDesc`] at 1280x720, TAA settled over
//! [`DEFAULT_FRAMES`]. A scene sets only what its subject needs, with the
//! reason beside it.

use crate::harness::compare::Tolerance;
use og_render::{Antialias, Exposure, RenderDesc, RenderScene, Tonemap};

/// The frames a scene draws before its capture unless it says otherwise:
/// TAA's jitter cycles over eight.
pub const DEFAULT_FRAMES: u32 = 8;

/// A per-frame change (frame index from 0): moving sprites, an orbiting camera.
pub type Update = fn(&mut RenderScene, u32);

/// Builds a scene (or a variant's change) into the harness's defaults.
pub type Build = fn(&mut GfxScene) -> Result<(), String>;

/// A scene as the harness draws it.
pub struct GfxScene {
    pub desc: RenderDesc,
    pub scene: RenderScene,
    /// Against a reference recorded on its own backend tier.
    pub tolerance: Tolerance,
    /// Against another tier's reference (`compare::tolerance_for`): widens
    /// [`Self::tolerance`]; `Tolerance::CROSS_PLATFORM` unless the scene's
    /// spread across backends is wider by nature, with the reason beside it.
    pub cross_tolerance: Tolerance,
    /// Frames rendered before the capture ([`DEFAULT_FRAMES`]: TAA needs
    /// its history).
    pub frames: u32,
    pub update: Option<Update>,
    /// The renderer's render scale (`Renderer::set_render_scale`; 1).
    pub render_scale: f32,
}

impl GfxScene {
    /// The harness's defaults: an empty scene, the default description.
    pub fn new() -> Self {
        GfxScene {
            desc: default_desc(),
            scene: RenderScene::new(),
            tolerance: Tolerance::default(),
            cross_tolerance: Tolerance::CROSS_PLATFORM,
            frames: DEFAULT_FRAMES,
            update: None,
            render_scale: 1.0,
        }
    }
}

impl Default for GfxScene {
    fn default() -> Self {
        Self::new()
    }
}

/// The renderer description every scene starts from: the default (a game's,
/// 1280x720 with TAA) on the adapter `OG_GFX_BACKEND` names (`metal`,
/// `vulkan`; default: the platform's).
pub fn default_desc() -> RenderDesc {
    let backend = match std::env::var("OG_GFX_BACKEND").as_deref() {
        Ok("metal") => og_render::Backend::Metal,
        Ok("vulkan") => og_render::Backend::Vulkan,
        _ => og_render::Backend::Auto,
    };
    RenderDesc {
        backend,
        ..Default::default()
    }
}

/// A tier a scene is also drawn at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// WebGPU's compatibility tier (what a GLES or D3D11 device's browser
    /// gives): the device's limits and the passes' fallbacks, held to the
    /// scene's own frame.
    Compat,
    /// The mini-game tier (no MRT, asynchronous pipelines or timestamps),
    /// with a frame of its own.
    MiniGame,
}

impl Tier {
    pub const ALL: [Tier; 2] = [Tier::Compat, Tier::MiniGame];

    /// Its id suffix.
    pub fn name(self) -> &'static str {
        match self {
            Tier::Compat => "compat",
            Tier::MiniGame => "mini-game",
        }
    }

    fn render(self) -> og_render::Tier {
        match self {
            Tier::Compat => og_render::Tier::Compat,
            Tier::MiniGame => og_render::Tier::MiniGame,
        }
    }
}

/// One change to a scene, drawn as `name@variant`.
pub struct Variant {
    pub name: &'static str,
    /// Applied after the scene's build.
    pub apply: Build,
    /// Whether a reference frame holds it: a variant that is the only one
    /// to take a path of the engine (a fallback, a storage, a method) has
    /// one; one that only changes what the frame shows (the hour, the
    /// view) is drawn for review on demand.
    pub reference: bool,
}

impl Variant {
    /// A variant that takes an engine path no other frame takes: held to a reference.
    pub const fn path(name: &'static str, apply: Build) -> Self {
        Variant {
            name,
            apply,
            reference: true,
        }
    }

    /// A variant drawn for review only.
    pub const fn look(name: &'static str, apply: Build) -> Self {
        Variant {
            name,
            apply,
            reference: false,
        }
    }
}

/// A scene: its name, its build, and how it is checked.
pub struct SceneDef {
    pub name: &'static str,
    pub build: Build,
    /// Held to a reference frame (every reviewed scene; perf-only ones are not).
    pub reference: bool,
    /// Timed by `tests/perf.rs` (and the browser's `--time`).
    pub perf: bool,
    pub variants: &'static [Variant],
    pub tiers: &'static [Tier],
}

impl SceneDef {
    /// A reviewed scene held to a reference frame.
    pub const fn new(name: &'static str, build: Build) -> Self {
        SceneDef {
            name,
            build,
            reference: true,
            perf: false,
            variants: &[],
            tiers: &[],
        }
    }

    /// A scene timed only (no reference frame).
    pub const fn perf_only(name: &'static str, build: Build) -> Self {
        SceneDef {
            reference: false,
            perf: true,
            ..SceneDef::new(name, build)
        }
    }

    /// Also timed by the perf suite.
    pub const fn timed(self) -> Self {
        SceneDef { perf: true, ..self }
    }

    pub const fn variants(self, variants: &'static [Variant]) -> Self {
        SceneDef { variants, ..self }
    }

    pub const fn tiers(self, tiers: &'static [Tier]) -> Self {
        SceneDef { tiers, ..self }
    }
}

/// Every scene, review and perf, in the order `og-gfx --all` draws them.
pub fn scenes() -> impl Iterator<Item = &'static SceneDef> {
    crate::review::SCENES
        .iter()
        .chain(crate::review::NATIVE)
        .chain(std::iter::once(&crate::perf::SCENES))
        .chain(std::iter::once(&crate::dev_clouds::SCENES))
        .chain(dev_trees())
        .flat_map(|list| list.iter())
}

/// TEMPORARY (tree work): `trees-dev`, native only.
fn dev_trees() -> impl Iterator<Item = &'static &'static [SceneDef]> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::iter::once(&crate::dev_trees::SCENES);
    #[cfg(target_arch = "wasm32")]
    std::iter::empty()
}

/// The scene called `name`.
pub fn find(name: &str) -> Option<&'static SceneDef> {
    scenes().find(|s| s.name == name)
}

/// What `og-gfx --all` draws: every scene, and each variant that takes a
/// path of its own.
pub fn all() -> Vec<String> {
    scenes()
        .flat_map(|s| {
            std::iter::once(s.name.to_string()).chain(
                s.variants
                    .iter()
                    .filter(|v| v.reference)
                    .map(move |v| format!("{}@{}", s.name, v.name)),
            )
        })
        .collect()
}

/// The names of every scene.
pub fn names() -> Vec<&'static str> {
    scenes().map(|s| s.name).collect()
}

/// Every id held to a reference frame: each reviewed scene, its variants
/// that take a path of their own, and the tiers it is drawn at.
pub fn checked() -> Vec<String> {
    let mut ids = Vec::new();
    for s in scenes().filter(|s| s.reference) {
        ids.push(s.name.to_string());
        for v in s.variants.iter().filter(|v| v.reference) {
            ids.push(format!("{}@{}", s.name, v.name));
        }
        for t in s.tiers {
            ids.push(format!("{}@{}", s.name, t.name()));
        }
    }
    let mut seen = std::collections::HashSet::new();
    for id in &ids {
        assert!(seen.insert(id.as_str()), "gfx scene id {id} declared twice");
    }
    ids
}

/// The scenes the perf suite times.
pub fn timed() -> Vec<&'static str> {
    scenes().filter(|s| s.perf).map(|s| s.name).collect()
}

/// The id whose reference frame `id` is held to: a `@compat` frame is held
/// to its scene's, every other id to its own.
pub fn reference_id(id: &str) -> &str {
    match id.split_once('@') {
        Some((name, tier)) if tier == Tier::Compat.name() => name,
        _ => id,
    }
}

/// Builds the scene `id` (`name` or `name@variant`).
pub fn build(id: &str) -> Result<GfxScene, String> {
    let (name, suffix) = match id.split_once('@') {
        Some((name, suffix)) => (name, Some(suffix)),
        None => (id, None),
    };
    let Some(def) = find(name) else {
        return Err(format!(
            "unknown gfx scene '{name}' (known: {})",
            names().join(", ")
        ));
    };
    let mut g = GfxScene::new();
    (def.build)(&mut g)?;
    if let Some(suffix) = suffix {
        if let Some(v) = def.variants.iter().find(|v| v.name == suffix) {
            (v.apply)(&mut g)?;
        } else if let Some(t) = def.tiers.iter().find(|t| t.name() == suffix) {
            g.desc.tier = t.render();
        } else {
            let known: Vec<&str> = def
                .variants
                .iter()
                .map(|v| v.name)
                .chain(def.tiers.iter().map(|t| t.name()))
                .collect();
            return Err(format!(
                "gfx scene '{name}' has no variant or tier '{suffix}' (it has: {})",
                known.join(", ")
            ));
        }
    }
    // A scene in the flat look draws as a 2D project does, with its
    // antialiasing too, unless it chose its own.
    if flat_look(&g.scene) && g.desc.antialias == RenderDesc::default().antialias {
        g.desc.antialias = Antialias::FLAT;
    }
    Ok(g)
}

/// Whether `scene` is in the flat look ([`RenderScene::flat`]): no tone
/// curve, no bloom and a fixed exposure of 0 EV.
fn flat_look(scene: &RenderScene) -> bool {
    scene.look.post.tonemap == Tonemap::None
        && scene.look.post.bloom.is_none()
        && scene.frame.camera.exposure == Exposure::Manual { ev: 0.0 }
}
