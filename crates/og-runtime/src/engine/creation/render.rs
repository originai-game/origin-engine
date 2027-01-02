//! The engine's renderer: installed, warmed and described.

use super::*;

/// Attach (or detach, with `None`) a renderer to an engine; the probe's
/// `capture` draws through it.
pub fn set_render_backend(id: u32, backend: Option<Box<dyn RenderBackend>>) -> Result<(), String> {
    let eng = engine(id)?;
    rprobe::attach(&eng, backend);
    Ok(())
}

/// Waits up to `limit` for the frame the engine's renderer draws on its
/// thread, and takes it back. False when it is still drawn: nothing it may
/// wait for is then to be taken away.
pub fn finish_frame(id: u32, limit: std::time::Duration) -> bool {
    let Ok(eng) = engine(id) else { return true };
    let drawn = !eng.render.is_in_flight()
        || eng.render.try_borrow_mut_detached().is_ok_and(|mut rs| {
            let backend = rs.backend.as_mut();
            backend.is_none_or(|b| b.drawn_within(limit))
        });
    if drawn {
        eng.render.flush();
    }
    drawn
}

/// Make one pipeline of the engine's renderer that no frame has used yet
/// (og-render's `Renderer::warm`), when the host has idle time: the web
/// page behind its play gate or its own loading screen (while the game
/// loads, those it already draws with; once the screen only waits for the
/// player's press, all of them). False when every one is made, or
/// without a renderer.
pub fn warm_renderer(id: u32) -> bool {
    engine(id).is_ok_and(|e| {
        e.render.try_borrow_mut().is_ok_and(|mut rs| {
            let rs = &mut *rs;
            let full = !rs.loading || rs.opening.whole();
            (rs.backend.as_mut()).is_some_and(|b| b.warm(&rs.scene, full))
        })
    })
}

/// The game's RenderOptions (`GameDesc.render`), for a host creating a renderer.
pub fn render_options(id: u32) -> Value {
    engine(id).map_or(Value::Null, |e| e.render.borrow().options.clone())
}

/// `base` with the game's RenderOptions applied (GameDesc.render):
/// antialias, shadowMapSize, pointShadows, taaSharpen,
/// planarReflections, transparency, transparencyLayers and without; antialias left
/// out (or tier) is 4x MSAA in a 2D project (`create { form "2d" }`). Both hosts
/// create their renderer from it, so the options mean the same on each.
pub fn render_desc(id: u32, base: og_render::RenderDesc) -> og_render::RenderDesc {
    use crate::host::wire::{
        self, Antialias, DisplayOutput, RenderOptions, Transparency, WireValue,
    };
    let given = render_options(id);
    // Options og.game refused (it refuses the engine) read as none given.
    let bytes = wire::encode_value(&WireValue::from(given.clone()));
    let options: RenderOptions = wire::decode(Some(&bytes), "render").unwrap_or_default();
    // A NaN reads as left out.
    let number = |v: f32, or: f32| if v.is_nan() { or } else { v };
    let mut desc = base;
    desc.allow_software = base.allow_software
        || engine(id).is_ok_and(|e| e.render.borrow().display.kind == crate::FrameKind::Recorded);
    desc.output = match options.output {
        DisplayOutput::Best => og_render::DisplayOutput::Best,
        DisplayOutput::Wide => og_render::DisplayOutput::Wide,
        DisplayOutput::Srgb => og_render::DisplayOutput::Srgb,
    };
    desc.paper_white_nits = number(options.paper_white_nits, 0.0);
    desc.peak_nits = number(options.peak_nits, 0.0);
    let profile = engine(id).map_or(og_physics::PROFILE_3D, |e| e.state.borrow().profile);
    desc.antialias = match options.antialias {
        Antialias::Off => og_render::Antialias::Off,
        Antialias::Msaa4 => og_render::Antialias::Msaa4,
        Antialias::Taa => og_render::Antialias::Taa,
        Antialias::Fxaa => og_render::Antialias::Fxaa,
        Antialias::Smaa => og_render::Antialias::Smaa,
        Antialias::SmaaT2x => og_render::Antialias::SmaaT2x,
        Antialias::Tier if profile == og_physics::PROFILE_2D => og_render::Antialias::FLAT,
        Antialias::Tier => og_render::Antialias::Tier,
    };
    // Left out, the host's size stays (a phone's is smaller than the
    // option's default).
    if given["shadowMapSize"].is_u64() {
        desc.shadow_map_size = options.shadow_map_size.clamp(256, 4096);
    }
    desc.taa_sharpen = number(options.taa_sharpen, 0.0).clamp(0.0, 1.0);
    desc.planar_reflections = options
        .planar_reflections
        .clamp(1, og_render::MAX_PLANAR_REFLECTIONS);
    desc.transparency = match options.transparency {
        Transparency::LinkedList => og_render::Transparency::LinkedList,
        Transparency::Weighted => og_render::Transparency::Weighted,
    };
    desc.transparency_layers = options
        .transparency_layers
        .min(og_render::MAX_TRANSPARENCY_LAYERS);
    desc.without = options
        .without
        .iter()
        .filter_map(|f| og_render::LitFeatures::named(f.as_str()))
        .fold(og_render::LitFeatures::NONE, |a, f| a | f);
    desc
}

/// og-render's Antialias by its IDL name (RenderCapabilities.antialias).
pub fn antialias_name(a: og_render::Antialias) -> &'static str {
    match a {
        og_render::Antialias::Msaa4 => "msaa4",
        og_render::Antialias::Taa => "taa",
        og_render::Antialias::Fxaa => "fxaa",
        og_render::Antialias::Smaa => "smaa",
        og_render::Antialias::SmaaT2x => "smaaT2x",
        og_render::Antialias::Off | og_render::Antialias::Tier => "off",
    }
}

/// og-render's Transparency by its IDL name (RenderCapabilities.transparency).
pub fn transparency_name(t: og_render::Transparency) -> &'static str {
    match t {
        og_render::Transparency::Weighted => "weighted",
        og_render::Transparency::LinkedList => "linkedList",
    }
}
