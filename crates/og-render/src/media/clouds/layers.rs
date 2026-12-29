//! What the clouds are: the low and the middle volumetric layer, the high
//! sheet and what they share ([`Clouds`]), and how a storm turns them.

use super::kinds::{CirrusForm, CirrusKind, CloudForm, CloudKind};
use glam::{Vec2, Vec3};

/// A volumetric layer of clouds. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudLayer {
    /// Its form, and a second form that takes `mix` of the layer in patches.
    pub form: CloudForm,
    pub mix_form: CloudForm,
    pub mix: f32,
    /// How much of the sky it covers (0: none, 1: overcast).
    pub coverage: f32,
    /// The extinction per metre of a cloud's body (0.04 for cumulus; a form
    /// scales it: a storm's denser, a veil's thinner).
    pub density: f32,
    /// Its base and how tall it may grow, in metres above the world's y 0:
    /// a form's clouds stand as tall as the form does, never past the top
    /// (where a storm's tower spreads into its anvil).
    pub base: f32,
    pub thickness: f32,
    /// How far the wind carries it per second (x and z).
    pub wind: Vec2,
    /// How far its clouds lean downwind per metre they rise (0: upright).
    pub shear: f32,
    /// How much rain falls from its thickest clouds (0: none, 1: heavy):
    /// shafts to the ground, a light rain's evaporating on the way (virga).
    pub rain: f32,
}

/// The high sheet: cirrus, cirrostratus, cirrocumulus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CirrusLayer {
    /// Its form, and a second form that takes `mix` of it in patches.
    pub form: CirrusForm,
    pub mix_form: CirrusForm,
    pub mix: f32,
    /// How much of the sky it covers.
    pub coverage: f32,
    /// How opaque its thickest parts are (0 to 1).
    pub opacity: f32,
    /// Its height in metres above the world's y 0 (kept over the layers
    /// under it).
    pub altitude: f32,
    /// How far the wind carries it per second (x and z), along which its
    /// fibres are drawn out.
    pub wind: Vec2,
}

/// Clouds over the scene. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    pub low: CloudLayer,
    pub middle: CloudLayer,
    pub high: CirrusLayer,
    /// The size of the largest cloud shapes, in metres: the cloud field
    /// repeats every four of it, a heap is a fifteenth of it to a sixth
    /// across and a storm's tower half of it.
    pub scale: f32,
    /// Their albedo (white for water clouds; a grey for storm clouds).
    pub color: Vec3,
    /// How much the noise erodes their surface (0: smooth lumps, 0.35:
    /// billows, 1: ragged and wispy).
    pub detail: f32,
    /// How dark their shadow falls on the world: 1 the shadow they cast, 0
    /// none (`clouds/shadow.rs`).
    pub shadows: f32,
    /// Fair-weather clouds no game asked for: they dim nothing, and shade
    /// it only by [`Clouds::shadows`], until a weather closes them
    /// ([`crate::WeatherLook::close`]).
    pub unasked: bool,
    /// How long a heap lives, from forming to gone, in seconds of the clock
    /// (0: the clouds never change).
    pub lifetime: f32,
    /// Seed driving the cloud map and the 3D billow and detail fields.
    pub seed: u32,
    /// A lightning flash lighting the cloud from inside: where (frame
    /// coordinates, xyz) and how bright (w; 0: none). Set by
    /// [`crate::add_lightning`].
    pub flash: glam::Vec4,
}

impl Default for CloudLayer {
    /// Fair-weather cumulus two fifths over the sky, a few of them towering.
    fn default() -> Self {
        CloudLayer {
            form: CloudKind::Cumulus.form(),
            mix_form: CloudKind::Congestus.form(),
            mix: 0.15,
            coverage: 0.4,
            density: 0.04,
            base: 1500.0,
            thickness: 8000.0,
            wind: Vec2::ZERO,
            shear: 0.1,
            rain: 0.0,
        }
    }
}

impl CloudLayer {
    /// The middle layer of a fair day: patches of altocumulus with a veil
    /// of altostratus here and there.
    pub fn middle() -> CloudLayer {
        CloudLayer {
            form: CloudKind::Altocumulus.form(),
            mix_form: CloudKind::Altostratus.form(),
            mix: 0.25,
            coverage: 0.25,
            density: 0.03,
            base: 4500.0,
            thickness: 1500.0,
            wind: Vec2::ZERO,
            shear: 0.0,
            rain: 0.0,
        }
    }

    /// Whether it draws anything.
    pub fn drawn(&self) -> bool {
        self.coverage > 0.0 && self.density > 0.0 && self.thickness > 0.0
    }

    /// The share of its second form a column can take: none when the layer
    /// holds one form.
    pub(super) fn second(&self) -> f32 {
        if self.mix_form == self.form {
            0.0
        } else {
            self.mix.clamp(0.0, 1.0)
        }
    }

    /// How far over its base its tallest clouds' tops stand.
    pub fn height(&self) -> f32 {
        let room = self.thickness.max(1.0);
        let second = self.second();
        let a = self.form.top(room);
        let b = self.mix_form.top(room);
        if second <= 0.0 {
            a
        } else if second >= 1.0 {
            b
        } else {
            a.max(b)
        }
    }

    /// `of` its forms, each by its share of the layer.
    fn mean(&self, of: impl Fn(&CloudForm) -> f32) -> f32 {
        let second = self.second();
        of(&self.form) * (1.0 - second) + of(&self.mix_form) * second
    }

    /// How much of the sun and the sky it hides when it covers the sky:
    /// its depth against a cumulus layer's (0 to 1.5).
    pub(super) fn thick(&self) -> f32 {
        let height = self.mean(|form| form.top(self.thickness.max(1.0)));
        (self.density / 0.04).clamp(0.0, 1.5) * (height / 1800.0).clamp(0.0, 1.5)
    }

    /// How much of the sky's light its clouds let through: a diffusing slab
    /// of their depth, 1 / (1 + 0.75 (1 - g) τ).
    pub(super) fn through(&self) -> f32 {
        self.mean(|form| {
            let height = form.top(self.thickness.max(1.0));
            1.0 / (1.0 + 0.1125 * self.density.max(0.0) * height * 0.7 * form.density)
        })
    }
}

impl Default for CirrusLayer {
    /// A few streaks of cirrus, a veil of cirrostratus in patches.
    fn default() -> Self {
        CirrusLayer {
            form: CirrusKind::Cirrus.form(),
            mix_form: CirrusKind::Cirrostratus.form(),
            mix: 0.3,
            coverage: 0.3,
            opacity: 0.35,
            altitude: 9000.0,
            wind: Vec2::ZERO,
        }
    }
}

impl CirrusLayer {
    /// Whether it draws anything.
    pub fn drawn(&self) -> bool {
        self.coverage > 0.0 && self.opacity > 0.0
    }
}

impl Default for Clouds {
    fn default() -> Self {
        Clouds {
            low: CloudLayer::default(),
            middle: CloudLayer::middle(),
            high: CirrusLayer::default(),
            scale: 9000.0,
            color: Vec3::ONE,
            detail: 0.35,
            shadows: 1.0,
            unasked: false,
            lifetime: 900.0,
            seed: 1,
            flash: glam::Vec4::ZERO,
        }
    }
}

impl Clouds {
    /// Towards the light that keys the clouds in `scene`, which their own
    /// shadow is baked along (`clouds/shadow.rs`): under the procedural sky
    /// its sun or its moon, whichever is the brighter at the cloud base, as
    /// sky.wgsl `cloud_key` chooses; under any other sky the scene's
    /// directional light.
    pub(crate) fn key_direction(&self, scene: &crate::RenderScene) -> Vec3 {
        if scene.lighting.background() != crate::Background::Procedural {
            return scene.lighting.light.direction_to_light;
        }
        let p = &scene.lighting.environment.sky;
        let air = &p.sky.air;
        let sun = p.sun_direction.normalize_or(Vec3::Y);
        let moon_light = p.moon_light();
        if moon_light == Vec3::ZERO {
            return sun;
        }
        let moon = p.sky.moon_toward(sun);
        let base = self.low_base() + air.altitude.max(0.0);
        let luma = Vec3::new(0.2126, 0.7152, 0.0722);
        let s = (p.sun_light * air.sun_transmittance(base, sun.y)).dot(luma);
        let m = (moon_light * air.sun_transmittance(base, moon.y)).dot(luma);
        if m > s { moon } else { sun }
    }

    /// The lowest layer's base: the low one's when it draws, else the
    /// middle one's, else the high sheet's.
    pub fn low_base(&self) -> f32 {
        if self.low.drawn() {
            self.low.base
        } else if self.middle.drawn() {
            self.middle.base
        } else {
            self.high.altitude
        }
    }
}

impl Clouds {
    /// A storm `share` strong (0 none, 1 and more a full storm): the low
    /// layer's second form turns to `towers` (cumulonimbus: up to 11 km,
    /// their tops spreading into anvils) in that share of it, the layer
    /// given the room they stand in. The first form turns to a second one
    /// that had taken most of the layer (a deck rain closed into
    /// nimbostratus).
    pub fn storm(&mut self, share: f32, towers: &CloudForm) {
        let share = share.clamp(0.0, 1.0);
        if share <= 0.0 {
            return;
        }
        // The first towers grow in over a fifth of it.
        let grown = (share / 0.2).min(1.0);
        let low = &mut self.low;
        let height = low.height();
        if low.mix_form != *towers {
            low.form = low.form.turned(&low.mix_form, 2.0 * low.second() - 0.5);
            low.mix_form = *towers;
            low.mix = 0.0;
        }
        low.mix = low.mix.max(grown * (0.25 + 0.5 * share));
        // They rise out of the layer as the storm builds: its top climbs from
        // where its clouds stand to theirs. (At full height from the first,
        // the middle layer, which stands over them, was gone from the deck to
        // over them in a frame, and the light on the deck with it.)
        let top = low.thickness.max(towers.lift + towers.height);
        low.thickness = height + (top - height) * share;
        low.coverage = low.coverage.max(grown * (0.35 + 0.3 * share));
    }
}
