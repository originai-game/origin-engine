//! The grading stack the post scenes and the showcase finish with: a
//! teal-and-orange LUT, vignette, chromatic fringing and film grain.

use glam::Vec3;
use og_render::{ChromaticAberration, ColorGrading, ColorLut, FilmGrain, RenderScene, Vignette};

/// A teal-and-orange grade with lifted blacks: shadows towards teal,
/// highlights towards orange, a little more contrast.
fn teal_orange() -> ColorLut {
    ColorLut::from_fn(|c| {
        let l = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let shadow = Vec3::new(-0.02, 0.03, 0.06) * (1.0 - l);
        let high = Vec3::new(0.06, 0.02, -0.05) * l;
        let s = |x: f32| x * x * (3.0 - 2.0 * x);
        let graded = c + shadow + high;
        Vec3::new(s(graded.x), s(graded.y), s(graded.z)) * 0.92 + Vec3::splat(0.03)
    })
}

/// `scene` graded teal and orange, vignetted, fringed and grained.
pub fn grade(scene: &mut RenderScene) {
    let lut = scene.add_lut(teal_orange());
    scene.look.post.color_grading = Some(ColorGrading {
        lut,
        intensity: 1.0,
    });
    scene.look.post.vignette = Some(Vignette::default());
    scene.look.post.chromatic_aberration = Some(ChromaticAberration { intensity: 2.5 });
    scene.look.post.film_grain = Some(FilmGrain::default());
}
