//! A style's shape language, as every generator takes it: how far its
//! shapes stand from life. The cook reads it from the project's look
//! (`og.ArtShape`'s `roundness`, `simplicity` and `exaggeration`) and hands
//! it to each generator beside the description of what to make; the
//! generator decides what the three mean for its own shape. So one
//! description makes a true-to-life oak or a storybook one, and no
//! description says which.

/// Three shares, 0..1 each. All at 0 ([`Form::LIFE`]) a generator makes
/// exactly what its description says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Form {
    /// How soft its volumes are: 0 edges and corners as the material breaks
    /// or is cut, 1 full round masses.
    pub roundness: f64,
    /// How much secondary detail is left out, and with it triangles: 0 all
    /// of it, 1 only the shapes that read from afar.
    pub simplicity: f64,
    /// How far proportions are pushed: 0 life's, 1 a stout trunk under a
    /// wide crown, a heavy roof on a low wall.
    pub exaggeration: f64,
}

impl Form {
    pub const LIFE: Form = Form {
        roundness: 0.0,
        simplicity: 0.0,
        exaggeration: 0.0,
    };

    pub fn is_life(&self) -> bool {
        *self == Form::LIFE
    }

    /// `life` at no exaggeration, `pushed` at all of it.
    pub fn push(&self, life: f64, pushed: f64) -> f64 {
        life + (pushed - life) * self.exaggeration
    }

    /// A count of secondary features: all at simplicity 0, `least` at 1.
    pub fn count(&self, life: u32, least: u32) -> u32 {
        let least = least.min(life);
        let kept = f64::from(life - least) * (1.0 - self.simplicity);
        least + kept.round() as u32
    }
}
