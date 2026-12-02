//! The look's screen primitives (`Stylise`), each over a set of
//! [`super::sets`]: quantize on a pixel grid, print (hatching and ink),
//! halftone, paint, depth bands and retro 3D.

use super::sets::{curio_stall, toon_square};
use crate::harness::compare::Tolerance;
use crate::registry::GfxScene;
use og_render::{
    DepthBands, DitherPattern, Exposure, Halftone, HalftoneMode, HalftoneRegion, Hatching, Ink,
    Paint, Palette, PixelScale, Quantize, Retro3d, StyliseSpace, Tonemap,
};

/// A 16-colour palette: a dusk ramp from near-black through purples and
/// oranges to cream (sRGB).
fn dusk_palette() -> Palette {
    Palette {
        colors: vec![
            [16, 12, 24],
            [40, 24, 56],
            [72, 36, 88],
            [112, 48, 104],
            [160, 64, 104],
            [200, 88, 96],
            [232, 128, 88],
            [248, 176, 96],
            [252, 216, 136],
            [255, 244, 200],
            [48, 72, 96],
            [64, 112, 128],
            [96, 160, 152],
            [152, 208, 176],
            [208, 240, 208],
            [255, 255, 255],
        ],
    }
}

/// The frame quantized on a pixel grid, as the pixel look draws: the toon
/// market corner on a 240-row grid scaled up by whole numbers and snapped
/// (`PixelScale`), every pixel the nearest of a 16-colour dusk palette
/// (the palette's OKLab LUT) through a blue-noise dither. Exposure and tone
/// are the pixel look's (`templates/looks/pixel.ts`: `autoExposure` false,
/// which og-runtime draws as a manual exposure of 0 EV, and `toneMapping`
/// none), so the palette is matched against the scene's linear colours.
pub(super) fn quantize(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = toon_square()?;
    let palette = scene.add_palette(dusk_palette());
    scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
    scene.look.post.tonemap = Tonemap::None;
    scene.look.stylise.pixel = Some(PixelScale {
        height: 240,
        upscale: 0,
        snap: true,
    });
    scene.look.stylise.quantize = Some(Quantize {
        posterize: 0,
        mode: Default::default(),
        palette: Some(palette),
        dither: DitherPattern::BlueNoise,
        dither_strength: 1.0,
        dither_scale: 1,
        space: StyliseSpace::Screen,
    });
    g.scene = scene;
    Ok(())
}

/// `@posterize`: the quantize's other mode: a coarser 180-row grid, six
/// tones per channel (no palette) through a Bayer 4 dither.
pub(super) fn posterize(g: &mut GfxScene) -> Result<(), String> {
    let stylise = &mut g.scene.look.stylise;
    stylise.pixel = Some(PixelScale {
        height: 180,
        upscale: 0,
        snap: true,
    });
    stylise.quantize = Some(Quantize {
        posterize: 6,
        mode: Default::default(),
        palette: None,
        dither: DitherPattern::Bayer4,
        dither_strength: 1.0,
        dither_scale: 1,
        space: StyliseSpace::Screen,
    });
    Ok(())
}

/// A pencil drawing in screen space: the curio stall ([`curio_stall`])
/// cross-hatched in four levels on white paper, the hatching fading out
/// past 60 m (`distance`, which reads the prepass's depth edges), and
/// inked on luminance edges only (ink `depth` 0).
pub(super) fn print(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = curio_stall();
    scene.look.stylise.hatching = Some(Hatching {
        strength: 0.9,
        scale: 6.0,
        levels: 4,
        angle_degrees: 45.0,
        color: [0.04, 0.035, 0.03],
        paper: [1.0; 3],
        space: StyliseSpace::Screen,
        depth: 0.0,
        distance: 60.0,
        keep_color: false,
    });
    scene.look.stylise.ink = Some(Ink {
        threshold: 0.12,
        width: 1.5,
        color: [0.02, 0.02, 0.03],
        depth: 0.0,
        ..Default::default()
    });
    g.scene = scene;
    // Its hatching thresholds turn one level of rounding into a whole ink
    // line: RMSE 0.0164, 0.414 % outliers on Vulkan (0.0105 / 0.11 % on
    // DX12) against Metal.
    g.cross_tolerance = Tolerance {
        channel: 32,
        rmse: 0.025,
        ..Tolerance::CROSS_PLATFORM
    };
    Ok(())
}

/// Halftone dots in screen space (`StyliseSpace::Screen`): the toon market
/// corner printed in 7 px ink dots on a 30° screen, larger where the tone
/// is darker.
pub(super) fn halftone(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = toon_square()?;
    scene.look.stylise.halftone = Some(Halftone {
        strength: 1.0,
        size: 7.0,
        angle_degrees: 30.0,
        color: [0.05, 0.02, 0.08],
        space: StyliseSpace::Screen,
        mode: HalftoneMode::Ink,
        misregistration: 0.0,
        region: HalftoneRegion::All,
    });
    g.scene = scene;
    Ok(())
}

/// `@surface`: the dots laid on the surfaces (`StyliseSpace::Surface`, from
/// the prepass): dot grids on the three world planes, foreshortened on the
/// setts and wrapping round the forms, with ink on luminance and depth
/// edges: a comic print given depth.
pub(super) fn halftone_surface(g: &mut GfxScene) -> Result<(), String> {
    let stylise = &mut g.scene.look.stylise;
    if let Some(h) = stylise.halftone.as_mut() {
        h.size = 9.0;
        h.space = StyliseSpace::Surface;
    }
    stylise.ink = Some(Ink {
        threshold: 0.4,
        width: 1.0,
        color: [0.02, 0.02, 0.03],
        depth: 1.0,
        ..Default::default()
    });
    Ok(())
}

/// The painterly filter: the curio stall smoothed along its edges
/// (radius 4, anisotropy 0.6), the edges darkened and the colours bled,
/// with no canvas.
pub(super) fn paint(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = curio_stall();
    scene.look.stylise.paint = Some(Paint {
        radius: 4.0,
        anisotropy: 0.6,
        edge_darkening: 0.6,
        bleed: 0.4,
        canvas: None,
        canvas_strength: 0.0,
        canvas_scale: 1.0,
        canvas_space: StyliseSpace::Screen,
        canvas_world_scale: 0.0,
        ..Paint::DEFAULT
    });
    g.scene = scene;
    Ok(())
}

/// Depth bands fitted to the scene (`DepthBands::fit`, which adds the
/// depth-range reduction pass): the toon market corner in five flat
/// silhouettes from near-black to haze, split logarithmically over the
/// square's own depths, so the wares, the lamp and the trickster each
/// stand in a band of their own in front of the floor's, as a papercut
/// theatre's flats do.
pub(super) fn bands(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = toon_square()?;
    scene.look.stylise.depth_bands = Some(DepthBands {
        count: 5,
        fit: true,
        near: 4.0,
        far: 30.0,
        near_color: [0.03, 0.02, 0.06],
        far_color: [0.6, 0.65, 0.8],
        flatten: 1.0,
    });
    g.scene = scene;
    Ok(())
}

/// `@tint`: five linear bands (no fit) as a tint (`flatten` 0) from plum to
/// gold over 3 to 40 m: each layer keeps its shading, its shadows and its
/// own hues under its filter, the steps passing through rose and amber,
/// never grey.
pub(super) fn bands_tint(g: &mut GfxScene) -> Result<(), String> {
    g.scene.look.stylise.depth_bands = Some(DepthBands {
        count: 5,
        fit: false,
        near: 3.0,
        far: 40.0,
        near_color: [0.042, 0.012, 0.07],
        far_color: [1.0, 0.62, 0.24],
        flatten: 0.0,
    });
    Ok(())
}

/// Retro 3D: the curio stall on a 240-row grid (not snapped) with its
/// vertices snapped to it, its textures mapped affinely and its depth cut
/// to 12 bits (`Retro3d`), as a first-generation console drew.
pub(super) fn retro(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = curio_stall();
    scene.look.stylise.pixel = Some(PixelScale {
        height: 240,
        upscale: 0,
        snap: false,
    });
    scene.look.stylise.retro = Some(Retro3d {
        vertex_snap: 2.0,
        affine: 1.0,
        depth_bits: 12,
    });
    g.scene = scene;
    Ok(())
}
