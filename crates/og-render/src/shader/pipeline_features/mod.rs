//! Lit pipelines specialised to the features a frame uses.
//!
//! The lit shaders carry every feature a scene can turn on: the weather on
//! surfaces, the local lights, rect lights, decals, the probe GI's gather
//! and the water's caustics. Each is behind a pipeline-overridable constant
//! (`OG_WEATHER`, `OG_LOCAL_LIGHTS`, `OG_AREA`, `OG_DECALS`, `OG_GI`, `OG_GI_OWN`,
//! `OG_CAUSTICS`, the terrain's diagnostic views' `OG_DEBUG`, the cover field on
//! the ground's `OG_COVER`, MaterialStyle's made surfaces' `OG_SURFACE` and the
//! shadow filter's `OG_SHADOW_FILTER`, cel shading's `OG_TOON`, the dissolve's
//! `OG_DISSOLVE`, what lies on things of themselves' `OG_WORN`, the marks in soft
//! ground's `OG_MARKS` and the effect shader's `EFFECTS`, true by default) as well
//! as its own runtime test (no rain, no light, no decal, no toon material,
//! no screen AO: the code is skipped). A pipeline made with a feature's
//! constant false has that code folded away before the backend sees it
//! (naga's `process_overrides`), so it compiles in a fraction of the time:
//! on DX12 DXC inlines every call, and the full lit fragment stages took
//! 1.6 to 2 s each.
//!
//! A pipeline made without a feature draws exactly what the full one draws
//! while the frame does not use that feature (its runtime test would have
//! skipped the code). So a [`Variants`] keeps, per pipeline, a few lean
//! variants, each made for one mask of features, and the full variant:
//!
//! - A display frame draws with the lean variant made for exactly its
//!   features once that is ready, whatever order the features turned on
//!   and off in: the steady state's GPU cost is that of the narrowest
//!   variant for the frame, never of the full one.
//! - Until it is ready the frame draws with the narrowest ready variant
//!   that has every feature it uses (another lean one, or the full one),
//!   and failing that with any ready lean variant, without the features it
//!   lacks: a feature that turns on never stalls a display frame or leaves
//!   a draw out while some variant of its pipeline is made.
//! - A mask that a ready variant already covers (a feature turned off) has
//!   its own variant made only once it has been the frame's for
//!   [`NARROW_AFTER`] frames in a row, and at [`Priority::Background`]: a
//!   feature flickering on and off compiles nothing more. A mask no ready
//!   variant covers has its variant made at once, at [`Priority::Frame`].
//! - At most [`MAX_LEAN_VARIANTS`] lean variants are kept. When a mask
//!   finds none free, the least recently drawn ready one unused for
//!   [`EVICT_AFTER`] frames is dropped at the next [`Variants::settle`]
//!   (the renderer's lit, prepass and OIT pipelines settle once a frame;
//!   the world systems' keep their slots); until a slot frees the mask
//!   draws as above, the full variant made for it if nothing covers it.
//!
//! The full variant is made ahead when the renderer warms
//! ([`Renderer::warm`](crate::Renderer::warm)), as the variant a feature
//! that turns on draws with meanwhile. Native scripted frames wait for the
//! variant made for exactly their features, as they wait for every other
//! pipeline they draw with. Before any pass, a frame asks each pipeline
//! drawn the frame before for its variant of the frame's features
//! ([`Variants::start_drawn`]): a feature that turns on compiles every
//! material's variant side by side on the compile workers, not one after
//! another as each pass first waits for its own. Diagnostic views wait for
//! the full variant: a beauty-only variant must never silently replace the requested
//! diagnostic or omit its inputs. A capture (`Renderer::render_capture`)
//! draws with the full variants, waiting for them: its bytes are a function
//! of the world and the presentation state, never of
//! which variants have compiled, and the variants' binaries differ in their
//! last bit. Web scripted frames use the capture variant from the start
//! so a cold driver never has to build both sets for a scripted run.
//!
//! A renderer made without some of them ([`LitFeatures`],
//! `RenderDesc::without`) has their overrides false in the text of every
//! module it makes ([`Features::leave_out`]): every pipeline made from it,
//! on every host, the full variant included, is made without their code,
//! and no pipeline switches them back on. It also stops feeding them (a
//! rect light is not kept, the probe GI does not run, decals are not
//! recorded, the shelter layer is not fitted), so a module that carries the
//! code still skips it at its runtime test.

// On the web the variants are made at their first use: starting them
// ahead is native.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

mod variants;

pub(crate) use variants::{Variants, begin_frame, weather_lacks};

/// A render pipeline's variants.
pub(crate) type RenderVariants = Variants<crate::deferred::Deferred<wgpu::RenderPipeline>>;

/// A set of the lit shaders' optional features.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub(crate) struct Features(u32);

/// Each feature's bit and its override's name.
const NAMES: [(Features, &str); 24] = [
    (Features::RELIEF, "OG_RELIEF"),
    (Features::SEAM, "OG_SEAM"),
    (Features::WEATHER, "OG_WEATHER"),
    (Features::DEPOSITS, "OG_DEPOSITS"),
    (Features::LOCAL_LIGHTS, "OG_LOCAL_LIGHTS"),
    (Features::DECALS, "OG_DECALS"),
    (Features::GI, "OG_GI"),
    (Features::GI_OWN, "OG_GI_OWN"),
    (Features::CAUSTICS, "OG_CAUSTICS"),
    (Features::DEBUG, "OG_DEBUG"),
    (Features::COVER, "OG_COVER"),
    (Features::EXPOSE_SOIL, "OG_EXPOSE_SOIL"),
    (Features::SURFACE, "OG_SURFACE"),
    (Features::AREA, "OG_AREA"),
    (Features::TOON, "OG_TOON"),
    (Features::DISSOLVE, "OG_DISSOLVE"),
    (Features::MATERIAL_WEAR, "OG_MATERIAL_WEAR"),
    (Features::STOCHASTIC, "OG_STOCHASTIC"),
    (Features::LEAF_DEPTH, "OG_LEAF_DEPTH"),
    (Features::EFFECTS, "EFFECTS"),
    (Features::WORN, "OG_WORN"),
    (Features::MOVES, "OG_MOVES"),
    (Features::AFFINE, "OG_AFFINE"),
    (Features::MARKS, "OG_MARKS"),
];

impl Features {
    pub(crate) const NONE: Features = Features(0);
    pub(crate) const WEATHER: Features = Features(1);
    pub(crate) const LOCAL_LIGHTS: Features = Features(2);
    pub(crate) const DECALS: Features = Features(4);
    pub(crate) const GI: Features = Features(8);
    pub(crate) const CAUSTICS: Features = Features(16);
    /// The diagnostic views (`RenderScene::debug`).
    pub(crate) const DEBUG: Features = Features(32);
    /// The cover field on the ground (cover/field.rs, terrain_cover.wgsl).
    pub(crate) const COVER: Features = Features(64);
    /// MaterialStyle's made surfaces (`Stylise::material`).
    pub(crate) const SURFACE: Features = Features(128);
    // One bit per mutually exclusive choice: another filter cannot cover this mask.
    pub(crate) const FILTERS: Features = Features(256 | 512 | 1024);

    /// Depth, motion and surface normals share a module with lighting, but
    /// their entry points never evaluate lights or sample shadow maps.
    pub(crate) fn prepass(self) -> Self {
        self & !(Self::LOCAL_LIGHTS | Self::AREA | Self::FILTERS | Self::GI_OWN)
    }

    /// The lighting's share of such a module: what only its prepass entry
    /// points read makes no variant of a lit pipeline.
    pub(crate) fn lit(self) -> Self {
        self & !(Self::SEAM | Self::MOVES)
    }

    pub(crate) fn with_filter(self, filter: crate::ShadowFilter) -> Features {
        (self & !Self::FILTERS) | Features(256 << filter as u32)
    }

    pub(crate) fn filter_constant(self) -> (&'static str, f64) {
        ("OG_SHADOW_FILTER", self.filter_index() as f64)
    }

    pub(crate) fn filter_index(self) -> usize {
        let mask = (self & Self::FILTERS).0 >> 8;
        if mask.is_power_of_two() {
            mask.trailing_zeros() as usize
        } else {
            crate::ShadowFilter::default() as usize
        }
    }
    /// Rect lights (`LightKind::Rect`; area.wgsl's linearly transformed
    /// cosines and their shadows).
    pub(crate) const AREA: Features = Features(4096);
    /// Cel shading: a material's `toon`, or the material style's
    /// (`material::styled`). Toon is most of the effect shader's code (its
    /// ramp, a metal's bands, the flat ambient): with it, a lit variant
    /// compiled in twice the time.
    pub(crate) const TOON: Features = Features(8192);
    /// A material's dissolve (`StandardMaterial::dissolve`), the frame's; or
    /// an instance's over its own surface (`InstanceFx::grain`), its batch's
    /// alone ([`crate::Batch::own`]).
    pub(crate) const DISSOLVE: Features = Features(16384);
    const DEPOSITS: Features = Features(32768);
    /// The full variant's: every feature.
    pub(crate) const ALL: Features = Features((1 << 28) - 1);
    /// Objects whose foot blends into the terrain (`InstanceFx::seam`), or
    /// that blend into each other (`InstanceFx::join`).
    pub(crate) const SEAM: Features = Features(1 << 22);
    /// A material's detail normal or height map (`StandardMaterial::relief`).
    pub(crate) const RELIEF: Features = Features(1 << 23);
    /// Where a point was the frame before, for the prepass's motion. Every
    /// frame has it; a batch none of whose instances moved
    /// ([`crate::Batch::moves`]) draws its prepass without.
    pub(crate) const MOVES: Features = Features(1 << 24);
    /// Retro 3D's affine texturing (`Retro3d::affine`).
    const AFFINE: Features = Features(1 << 25);
    /// The marks in the terrains' soft ground (terrain_marks.wgsl).
    pub(crate) const MARKS: Features = Features(1 << 26);
    /// A fragment's own gather from the probe GI's field (surface_shade.wgsl
    /// `surface_probes`), which costs a pipeline that never runs it too. Every
    /// frame has it; what the camera draws over the light its prepass gathered
    /// goes without ([`crate::Renderer::camera_features`]).
    pub(crate) const GI_OWN: Features = Features(1 << 27);
    /// What a prepass pipeline made outside the lit variants takes of a
    /// frame's.
    pub(crate) const PREPASS: Features = Features(Self::SEAM.0 | Self::RELIEF.0 | Self::MOVES.0);
    pub(crate) const EXPOSE_SOIL: Features = Features(1 << 20);
    const LEAF_DEPTH: Features = Features(1 << 19);
    /// What lies on things of themselves (`SceneObjects::worn`).
    const WORN: Features = Features(1 << 21);
    /// What a batch that may carry its own weather draws with, whatever the
    /// frame's: all that can lie on it.
    pub(crate) const CARRIED: Features =
        Features(Self::WORN.0 | Self::WEATHER.0 | Self::DEPOSITS.0);
    /// What batches add of their own to a frame's features
    /// ([`crate::Batch::own`]), in every combination.
    const OWN: [Features; 4] = [
        Features::NONE,
        Features::DISSOLVE,
        Features::CARRIED,
        Features(Self::CARRIED.0 | Self::DISSOLVE.0),
    ];
    pub(crate) const MATERIAL_WEAR: Features = Features(65536);
    pub(crate) const STOCHASTIC: Features = Features(131072);
    /// The effect shader (pbr.wgsl `EFFECTS`): the screen's AO and bent
    /// normal, decals, and a material's toon, rim, flash and dissolve. A
    /// frame has it when it binds screen AO or draws decals, or one of its
    /// materials has one of those (`GpuMaterial::effects`).
    pub(crate) const EFFECTS: Features = Features(262144);

    pub(crate) fn without(self, other: Features) -> Features {
        self & !other
    }

    pub(crate) fn contains(self, other: Features) -> bool {
        self.0 & other.0 == other.0
    }

    pub(crate) fn with(self, other: Features, on: bool) -> Features {
        if on { Features(self.0 | other.0) } else { self }
    }

    /// The features whose override `source` (a WGSL module) declares true:
    /// those a pipeline made from it can leave out. One that
    /// [`Self::leave_out`] set false is not among them: it is out of every
    /// pipeline already.
    pub(crate) fn declared(source: &str) -> Features {
        use og_gpu::shader_composer::lexer::{Token, TokenKind, WgslLexer};
        if !source.contains("override") {
            return Features::NONE;
        }
        let mut features = Features::NONE;
        let mut win = [Token {
            kind: TokenKind::Other,
            start: 0,
            end: 0,
        }; 6];
        let mut filled = 0usize;
        for tok in WgslLexer::new(source) {
            if matches!(tok.kind, TokenKind::Whitespace | TokenKind::Comment) {
                continue;
            }
            if filled < 6 {
                win[filled] = tok;
                filled += 1;
            } else {
                win.rotate_left(1);
                win[5] = tok;
            }
            if filled >= 3 {
                let b = filled - 3;
                if win[b].kind == TokenKind::Ident
                    && win[b].text(source) == "override"
                    && win[b + 1].kind == TokenKind::Ident
                    && win[b + 1].text(source) == "OG_SHADOW_FILTER"
                    && win[b + 2].text(source) == ":"
                {
                    features = features | Self::FILTERS;
                }
            }
            if filled == 6
                && win[0].kind == TokenKind::Ident
                && win[0].text(source) == "override"
                && win[1].kind == TokenKind::Ident
                && win[2].text(source) == ":"
                && win[3].kind == TokenKind::Ident
                && win[3].text(source) == "bool"
                && win[4].text(source) == "="
                && win[5].kind == TokenKind::Ident
                && win[5].text(source) == "true"
            {
                let name = win[1].text(source);
                if let Some(&(bit, _)) = NAMES.iter().find(|&&(_, n)| n == name) {
                    features = features | bit;
                }
                filled = 0;
            }
        }
        features
    }

    /// Names of boolean overrides disabled by `self`.
    pub(crate) fn disabled_override_names(self) -> Vec<&'static str> {
        if self == Features::NONE {
            return Vec::new();
        }
        NAMES
            .iter()
            .filter_map(|&(bit, name)| self.contains(bit).then_some(name))
            .collect()
    }
}

/// `Tier::Full`-only PCSS blocker-search + variable-penumbra PCF hooks
/// (`ShaderDefines::SHADOW_PCSS`, `shadow_filter.wgsl`, `shadow_sun.wgsl`,
/// `shadow_local.wgsl`), and the shelter map's depth loaded instead of
/// searched for (`weather_rain.wgsl` `shelter_depth`). Never enabled under
/// `Tier::Compat` where `textureLoad` on `texture_depth` is forbidden.
pub(crate) const SHADOW_PCSS_HOOKS: &[(&str, &str)] = &[
    (
        "shelter_depth_load",
        "  let side = i32(frame.weather_shelter.z);\n\
           let cell = clamp(vec2<i32>(floor(at)), vec2<i32>(0), vec2<i32>(side - 1));\n\
           let stored = textureLoad(shadow_atlas, cell, shelter_layer(layer), 0);\n\
           return clamp(stored, from_depth, to_depth);",
    ),
    (
        "shadow_pcss_impl",
        "fn shadow_depth_at(r: ShadowRect, uv: vec2<f32>) -> f32 {\n\
           let dims = vec2<i32>(textureDimensions(shadow_atlas));\n\
           let clamped = clamp(uv, r.lo, r.hi);\n\
           let coord = clamp(vec2<i32>(clamped * vec2<f32>(dims)), vec2<i32>(0), dims - vec2<i32>(1));\n\
           return textureLoad(shadow_atlas, coord, i32(r.layer), 0);\n\
         }\n\
         \n\
         fn shadow_blocker_search(r: ShadowRect, uv: vec2<f32>, ref_depth: f32, search_radius: f32, turn: f32) -> vec2<f32> {\n\
           let texel = shadow_texel();\n\
           var blocker_sum = 0.0;\n\
           var blocker_count = 0.0;\n\
           for (var i = 0u; i < 8u; i++) {\n\
             let d = shadow_depth_at(r, uv + vogel(i, 8u, search_radius, turn) * texel);\n\
             if (d < ref_depth) {\n\
               blocker_sum += d;\n\
               blocker_count += 1.0;\n\
             }\n\
           }\n\
           if (blocker_count <= 0.0) { return vec2<f32>(0.0, 0.0); }\n\
           return vec2<f32>(blocker_sum / blocker_count, blocker_count);\n\
         }\n\
         \n\
         fn shadow_pcss_pcf(r: ShadowRect, uv: vec2<f32>, ref_depth: f32, radius: f32, turn: f32, along: vec2<f32>) -> f32 {\n\
           if (radius <= 1.5) { return shadow_tents(r, uv, ref_depth, along); }\n\
           let texel = shadow_texel();\n\
           var lit = 0.0;\n\
           for (var i = 0u; i < 8u; i++) {\n\
             lit += shadow_read(r, uv + vogel(i, 8u, radius, turn) * texel, ref_depth);\n\
           }\n\
           return lit * 0.125;\n\
         }",
    ),
    (
        "shadow_sun_pcss",
        "  let turn = shadow_turn(at.uv / shadow_texel());\n\
           let search = clamp(frame.shadow.x * 6.0 / at.texel, 2.0, 24.0);\n\
           let blockers = shadow_blocker_search(r, at.uv, at.depth, search, turn);\n\
           if (blockers.y <= 0.0) {\n\
             lit = 1.0;\n\
           } else {\n\
             let blocker_dist = max((at.depth - blockers.x) / max(at.per_metre, 1e-6), 0.0);\n\
             let penumbra = clamp(frame.shadow.x * blocker_dist / at.texel, 1.0, 24.0);\n\
             lit = shadow_pcss_pcf(r, at.uv, at.depth, penumbra, turn + 0.785398, along);\n\
           }",
    ),
    (
        "shadow_local_pcss",
        "  let near = t.lens.y;\n\
           let far = t.lens.z;\n\
           let z_recv = (near * far) / max(far - a.depth * (far - near), 1e-6);\n\
           let search = clamp(size * max(z_recv - near, 0.0) / max(z_recv * texel, 1e-6), 2.0, LOCAL_MAX_PENUMBRA);\n\
           let blockers = shadow_blocker_search(r, a.uv, a.depth, search, turn);\n\
           if (blockers.y <= 0.0) { return 1.0; }\n\
           let z_block = (near * far) / max(far - blockers.x * (far - near), 1e-6);\n\
           let penumbra_world = size * max(z_recv - z_block, 0.0) / max(z_block, 1e-3);\n\
           let penumbra = clamp(penumbra_world / max(texel, 1e-6), 1.0, LOCAL_MAX_PENUMBRA);\n\
           return shadow_pcss_pcf(r, a.uv, a.depth, penumbra, turn + 0.785398, vec2<f32>(0.0));",
    ),
];

impl Features {
    /// `source` (a WGSL module) with the overrides of the features in
    /// `self` false: every pipeline made from it, natively and on the web,
    /// then has their code folded away. A renderer made without them
    /// (`RenderDesc::without`) makes each module that carries them so.
    /// The weather on surfaces also leaves the text via `WEATHER_EXCLUDED`:
    /// a false override's code still reaches the browser's shader compilers,
    /// and the weather's (its noise, masks, ripples and snow) is the largest,
    /// so [`crate::WEATHER_SURFACE_STUB`] takes its place via `ShaderComposer`.
    pub(crate) fn leave_out(self, source: String) -> String {
        self.compose_lit(source, false)
    }

    /// Composes `source` with `self` left out and optional `Tier::Full`
    /// PCSS blocker-search shadows (`ShaderDefines::SHADOW_PCSS`).
    pub(crate) fn compose_lit(self, source: String, pcss: bool) -> String {
        use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
        if !pcss && self == Features::NONE {
            return source;
        }
        let disabled = self.disabled_override_names();
        let defines = ShaderDefines::NONE
            .with(
                ShaderDefines::WEATHER_EXCLUDED,
                self.contains(Features::WEATHER),
            )
            .with(ShaderDefines::SHADOW_PCSS, pcss);
        if !pcss && disabled.is_empty() && defines == ShaderDefines::NONE {
            return source;
        }
        let mut hooks = Vec::with_capacity(1 + SHADOW_PCSS_HOOKS.len());
        hooks.push(("weather_surface_stub", crate::WEATHER_SURFACE_STUB));
        if pcss {
            hooks.extend_from_slice(SHADOW_PCSS_HOOKS);
        }
        compose(&ShaderComposeRequest {
            source: &source,
            defines,
            disabled_overrides: &disabled,
            hooks: &hooks,
            ..ShaderComposeRequest::new(&source)
        })
        .expect("valid pipeline_features WGSL composition")
    }

    /// The features `scene` draws with that no world system decides (each
    /// system adds its own: `systems::features`) and its materials do not
    /// (the renderer's material pass: [`Self::of_material`]), nor its batches
    /// add of their own ([`crate::Batch::own`]): every one whose runtime
    /// test could pass this frame (a superset is always safe; a missing
    /// one would leave it undrawn).
    pub(crate) fn of(scene: &crate::RenderScene) -> Features {
        (Features::MOVES | Features::GI_OWN)
            .with(
                Features::WEATHER,
                scene.atmosphere.surface_weather.is_some(),
            )
            .with(Features::SEAM, scene.has_seams() || scene.has_joins())
            .with(
                Features::DEPOSITS,
                scene
                    .atmosphere
                    .surface_weather
                    .is_some_and(|w| w.snow != 0.0 || w.dust != 0.0),
            )
            .with(
                Features::LOCAL_LIGHTS,
                scene.objects.prepare_local_lights
                    || scene.objects.prepare_area_lights
                    || !scene.lighting.lights.is_empty(),
            )
            .with(Features::MARKS, !scene.world.ground_marks.is_empty())
            .with(
                Features::AFFINE,
                scene.look.stylise.retro.is_some_and(|r| r.affine > 0.0),
            )
            .with(Features::DECALS, !scene.effects.decals.is_empty())
            .with(
                Features::GI,
                scene.look.post.gi.is_some()
                    || !scene.lighting.live_regions.is_empty()
                    || !scene.lighting.baked.volumes.is_empty(),
            )
            .with(Features::DEBUG, scene.frame.debug.lit_code() != 0.0)
            .with(
                Features::SURFACE,
                scene.look.stylise.material.surface_uniform()[0] > 0.5,
            )
            .with(
                Features::AREA,
                scene.objects.prepare_area_lights
                    || scene
                        .lighting
                        .lights
                        .iter()
                        .any(|l| matches!(l.kind, crate::LightKind::Rect { .. })),
            )
    }

    /// The features a material draws with (`m` styled, as uploaded): toon
    /// and the dissolve. A frame has those of every material of its scene.
    pub(crate) fn of_material(m: &crate::StandardMaterial) -> Features {
        Features::NONE
            .with(Features::TOON, m.toon != 0)
            .with(Features::DISSOLVE, m.dissolves())
            .with(Features::RELIEF, m.relief() != [0.0; 2])
            .with(
                Features::LEAF_DEPTH,
                m.thicknessFromRoughness != 0 && m.roughnessMap != 0,
            )
            .with(
                Features::STOCHASTIC,
                m.stochastic > 0.0 && !m.draws_array_maps(),
            )
            .with(Features::WEATHER | Features::DEPOSITS, m.snow > 0.0)
            .with(
                Features::MATERIAL_WEAR,
                ((m.grime > 0.0 || m.scuffs > 0.0) && m.grimeHeight > 0.0) || m.stains > 0.0,
            )
    }

    /// The constants of a pipeline made once for draws that all carry their
    /// own weather or all do not: without the code of it for the latter.
    pub(crate) fn worn_constants(worn: bool) -> Vec<(&'static str, f64)> {
        Features::NONE.with(Self::WORN, worn).constants(Self::WORN)
    }

    /// The constants of a prepass pipeline made in the variants of
    /// [`Self::PREPASS`]: those, and [`Self::worn_constants`].
    pub(crate) fn prepass_constants(
        off: &[(&'static str, f64)],
        worn: bool,
    ) -> Vec<(&'static str, f64)> {
        [off, &Self::worn_constants(worn)].concat()
    }

    /// The pipeline constants that leave out what `self` lacks, for a
    /// module declaring `declared` (a constant the module does not declare
    /// is an error).
    pub(crate) fn constants(self, declared: Features) -> Vec<(&'static str, f64)> {
        let mut constants: Vec<_> = NAMES
            .iter()
            .filter(|(bit, _)| declared.contains(*bit) && !self.contains(*bit))
            .map(|(_, name)| (*name, 0.0))
            .collect();
        if declared.contains(Self::FILTERS) {
            constants.push(self.filter_constant());
        }
        constants
    }
}

impl std::ops::BitOr for Features {
    type Output = Features;
    fn bitor(self, o: Features) -> Features {
        Features(self.0 | o.0)
    }
}

impl std::ops::BitAnd for Features {
    type Output = Features;
    fn bitand(self, o: Features) -> Features {
        Features(self.0 & o.0)
    }
}

impl std::ops::Not for Features {
    type Output = Features;
    fn not(self) -> Features {
        Features(!self.0 & Features::ALL.0)
    }
}

/// Optional lit features a renderer can be made without
/// ([`RenderDesc::without`](crate::RenderDesc::without), the IDL's
/// RenderOptions.without). Every lit module carries each of them, reachable
/// behind its runtime test; one left out is in no pipeline the renderer
/// makes (its override false, see the module's documentation) and is not
/// drawn: a scene that uses it draws as if it did not, and the log says so
/// once. Empty (the default): every one, as before the option.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct LitFeatures(Features);

impl LitFeatures {
    pub const NONE: LitFeatures = LitFeatures(Features::NONE);
    /// The weather on lit surfaces (`RenderScene::surface_weather`: wet
    /// ground, streaks, puddles, snow, dust) and the shore a sea's surf
    /// wets: weather_surface.wgsl, `OG_WEATHER`.
    pub const SURFACE_WEATHER: LitFeatures = LitFeatures(Features::WEATHER);
    /// The probe GI's gather (`PostEffects::gi_probes`): `OG_GI`.
    pub const GI: LitFeatures = LitFeatures(Features::GI);
    /// Rect lights (`LightKind::Rect`) and their shadows: `OG_AREA`.
    pub const AREA_LIGHTS: LitFeatures = LitFeatures(Features::AREA);
    /// Decals (`RenderScene::decals`): `OG_DECALS`.
    pub const DECALS: LitFeatures = LitFeatures(Features::DECALS);
    /// A body of water's caustics on what lies below it (`WaterBody::caustics`):
    /// `OG_CAUSTICS`.
    pub const CAUSTICS: LitFeatures = LitFeatures(Features::CAUSTICS);
    /// Each one by its IDL name (LitFeature), in the IDL's order.
    pub const NAMED: [(LitFeatures, &'static str); 5] = [
        (LitFeatures::SURFACE_WEATHER, "surfaceWeather"),
        (LitFeatures::GI, "gi"),
        (LitFeatures::AREA_LIGHTS, "areaLights"),
        (LitFeatures::DECALS, "decals"),
        (LitFeatures::CAUSTICS, "caustics"),
    ];

    pub fn contains(self, other: LitFeatures) -> bool {
        self.0.contains(other.0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == Features::NONE
    }

    /// The one named `name` (LitFeature), if there is one.
    pub fn named(name: &str) -> Option<LitFeatures> {
        LitFeatures::NAMED
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(f, _)| *f)
    }

    /// The IDL names of those in `self`, in the IDL's order.
    pub fn names(self) -> Vec<&'static str> {
        LitFeatures::NAMED
            .iter()
            .filter(|(f, _)| self.contains(*f))
            .map(|(_, n)| *n)
            .collect()
    }

    /// Their shaders' features.
    pub(crate) fn features(self) -> Features {
        self.0
    }
}

impl std::ops::BitOr for LitFeatures {
    type Output = LitFeatures;
    fn bitor(self, o: LitFeatures) -> LitFeatures {
        LitFeatures(self.0 | o.0)
    }
}
