//! The weather drawn, as a frame takes it: its physical facts
//! (`og_env::weather::DrawnWeather`) and what its weathers are made of
//! ([`WeatherBody`]) turned into the clouds it closes, the fog it puts in
//! the air, the particles that fall in it, the sun its air takes and the
//! rain on the surfaces. A pure function of the drawn weather, the wind and
//! the camera's region.

use super::precipitation::{Precipitation, precipitation};
use super::preset::{Air, Deck, WeatherBody};
use crate::{Background, CirrusLayer, CloudForm, CloudLayer, Clouds, Fog, FogPatches};
use glam::Vec3;
use og_env::weather::{CLEAR_VISIBILITY, DrawnWeather, RAIN_RATE, WeatherForm};
use og_render_data::PrecipitationLayer;

/// What the weather drawn adds to a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherLook {
    /// The particles of each drawn weather that has any (the one building
    /// and the one fading), each from its weather's own emitter.
    pub precipitation: Vec<Precipitation>,
    /// Its fog: as far as one sees in it, beyond what clear air hides (the
    /// sky's own air draws that), lit as the scene is (added to a declared
    /// og.Fog).
    pub fog: Option<Fog>,
    /// The share of the sky its clouds cover.
    pub cover: f32,
    /// The deck its clouds close into, how much of its veil stands over it
    /// (0..1), its rain shafts, how far it has grown storm towers (0..1, by
    /// the lightning) and their form.
    deck: Option<Deck>,
    veil: f32,
    shafts: f32,
    storm: f32,
    towers: Option<CloudForm>,
    /// How hard it rains (the rate against a moderate rain's 4 mm an hour;
    /// 0 for every other weather): what ripples the puddles under it
    /// ([`crate::SurfaceWeather::under`]).
    pub rain: f32,
    /// The velocity what falls settles at, in m/s: the rain's or the
    /// snow's fall slanted by the level wind, straight down for what does
    /// not fall. The weather's shelter looks along it
    /// ([`crate::SurfaceWeather::under`]).
    pub fall: Vec3,
    /// The wind it blows in (m/s).
    pub wind: Vec3,
}

/// The weather `drawn`, made of `bodies` (the building weather's and the
/// fading one's), blown by `wind` (the world's, m/s), its particles filling
/// `radius` metres round a camera at `eye`; `sprite_layer` draws them as 2D
/// sprites in that layer (an orthographic camera).
pub fn weather(
    drawn: &DrawnWeather,
    bodies: [&WeatherBody; 2],
    wind: Vec3,
    eye: Vec3,
    radius: f32,
    sprite_layer: Option<i32>,
) -> WeatherLook {
    let facts = drawn.facts;
    let w = drawn.weight();
    let shares = drawn.shares();
    // Each drawn weather's particles take its share of what falls, or for
    // one with no precipitation of its own, of how thick the air is.
    let falls: Vec<_> = [&drawn.kind, &drawn.fading_kind]
        .into_iter()
        .zip(bodies)
        .zip(shares)
        .filter_map(|((form, body), share)| {
            let look = (form.fall.as_ref()?, body.fall.as_ref()?);
            Some((form, look, share, form.amount(&form.facts(1.0))))
        })
        .collect();
    let precipitation = falls
        .iter()
        .flat_map(|&(form, (falls, fall), share, unit)| {
            let amount = share * form.amount(&facts);
            let most = form.amount(&form.facts(2.0));
            let mut near = precipitation(
                form.id,
                falls,
                fall,
                amount,
                unit,
                most,
                wind,
                radius,
                sprite_layer,
            );
            let far = (sprite_layer.is_none() && falls.wet > 0.0).then(|| {
                near.emitter.precipitation = PrecipitationLayer::Rain;
                near.distant_rain()
            });
            std::iter::once(near).chain(far)
        })
        .collect();
    // The air: what it hides beyond clear air's, of the drawn weathers'
    // stuff by their shares, the share lying low anchored at the eye (so
    // the visibility drawn is the eye's).
    let airs = [(bodies[0].air, w), (bodies[1].air, 1.0 - w)];
    let mix = |f: &dyn Fn(&Air) -> f32| airs[0].1 * f(&airs[0].0) + airs[1].1 * f(&airs[1].0);
    let extinction = (facts.extinction() - 3.0 / CLEAR_VISIBILITY).max(0.0);
    let ground = mix(&|a| a.ground);
    let depth = mix(&|a| a.depth).max(1.0);
    // Each weather's air keeps its own patches and only their share changes.
    // A shower hangs in curtains along its fall; what does not fall lies in
    // flat banks.
    let patches = |form: &WeatherForm, body: &WeatherBody, share: f32| {
        let falls = form.fall.as_ref().filter(|f| f.speed > 0.0);
        let falls = falls.filter(|_| body.fall.is_some());
        FogPatches {
            id: form.id,
            share,
            amount: body.air.patches,
            size: body.air.patch_size,
            lean: falls.map_or(glam::Vec2::ZERO, |fall| {
                let unit = form.amount(&form.facts(1.0));
                let v = fall.velocity(form.amount(&facts), unit, wind);
                // (A gale carries snow all but level: no patch is drawn out
                // past twice its height.)
                (glam::Vec2::new(v.x, v.z) / v.y).clamp_length_max(2.0)
            }),
            tall: if falls.is_some() { 3.0 } else { 0.4 },
            blown: body.fall.is_some() && form.fall.as_ref().is_some_and(|f| f.speed <= 0.0),
        }
    };
    let patches = [
        patches(&drawn.kind, bodies[0], w),
        patches(&drawn.fading_kind, bodies[1], 1.0 - w),
        FogPatches::NONE,
    ];
    let fog = (extinction > 0.0).then(|| Fog {
        color: airs[0].0.albedo * airs[0].1 + airs[1].0.albedo * airs[1].1,
        density: extinction * (1.0 - ground),
        height_density: extinction * ground,
        height: eye.y,
        falloff: 1.0 / depth,
        sky: mix(&|a| a.sky),
        anisotropy: mix(&|a| a.phase),
        patches,
        ..Fog::default()
    });
    // The deck: the fading weather's turning into the building one's as it
    // takes over; the only one's where the other has none, which its cover
    // clears. The towers: the building weather's, else the fading one's.
    let deck = match (bodies[1].deck, bodies[0].deck) {
        (Some(from), Some(to)) => Some(from.turned(&to, w)),
        (from, to) => to.or(from),
    };
    let veiled = |d: Option<Deck>| d.map(|d| f32::from(u8::from(d.veil.is_some())));
    let veil = match (veiled(bodies[1].deck), veiled(bodies[0].deck)) {
        (Some(from), Some(to)) => from + (to - from) * w,
        (from, to) => to.or(from).unwrap_or(0.0),
    };
    let towers = bodies[0].towers.or(bodies[1].towers);
    let liquid = facts.precipitation * drawn.fall(|f| f.wet);
    WeatherLook {
        precipitation,
        fog,
        cover: facts.cover,
        deck,
        veil,
        shafts: (liquid / 8.0).clamp(0.0, 1.0),
        storm: (facts.lightning / 6.0).clamp(0.0, 1.0),
        towers,
        rain: liquid / RAIN_RATE,
        fall: drawn.velocity(wind),
        wind,
    }
}

/// The rain and snow a scene's weather may turn to. What they are drawn
/// with compiles behind the scene's own, once no loading screen waits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherAhead {
    /// A loading screen waits for the scene's own: nothing compiles yet.
    pub waits: bool,
    /// Whether they wet and cover what they fall on.
    pub lies: bool,
    /// Whether some already lies undrawn: what draws it then compiles before
    /// anything else that waits.
    pub due: bool,
}

impl WeatherLook {
    /// The rain or snow it has falling now, on surfaces that stay dry under
    /// it; `None` while none falls. (What drifts, dust and sand, blows in under a roof:
    /// [`WeatherLook::blown`]; a flat view's has no roofs.)
    pub fn falling(&self) -> Option<crate::SurfaceWeather> {
        let falls = |l| !matches!(l, PrecipitationLayer::None | PrecipitationLayer::Dust);
        self.has(falls)
            .then(|| crate::SurfaceWeather::default().under(self))
    }

    /// The wind the dust or sand it has in the air blows along on; `None`
    /// without any.
    pub fn blown(&self) -> Option<Vec3> {
        self.has(|l| l == PrecipitationLayer::Dust)
            .then_some(self.wind)
    }

    /// Whether it has particles of such a layer in the air.
    fn has(&self, layer: impl Fn(PrecipitationLayer) -> bool) -> bool {
        self.precipitation
            .iter()
            .any(|p| layer(p.emitter.precipitation) && p.emitter.emission > 0.0)
    }

    /// Lights `scene` under this weather, as every scene with a weather is
    /// lit (in place of [`Clouds::light_scene`]). The sky closes to its
    /// cover ([`WeatherLook::close`]): the scene's clouds, and a deck of the
    /// weather's own where the sky (or the environment map drawn as it) has
    /// none. The light dims as under those clouds, and the sun's beam
    /// through the weather's own air as a slab of its depth passes it
    /// ([`WeatherLook::beam`]). A scene whose background is a plain colour
    /// keeps it, and its sun takes the air alone. Call once, after the
    /// scene's light.
    pub fn light_scene(&self, scene: &mut crate::RenderScene) {
        let sky = !matches!(scene.lighting.background(), Background::Color(_));
        if scene.atmosphere.clouds.is_none() && sky && self.cover > 0.0 {
            scene.atmosphere.clouds = Some(Clouds {
                low: CloudLayer {
                    coverage: 0.0,
                    ..CloudLayer::default()
                },
                middle: CloudLayer {
                    coverage: 0.0,
                    ..CloudLayer::middle()
                },
                high: CirrusLayer {
                    coverage: 0.0,
                    ..CirrusLayer::default()
                },
                ..Clouds::default()
            });
        }
        if let Some(clouds) = &mut scene.atmosphere.clouds {
            self.close(clouds);
            let clouds = *clouds;
            clouds.light_scene(scene);
        }
        let up = scene.lighting.light.direction_to_light.y;
        scene.lighting.light.cover(self.beam(up));
    }

    /// The sun's light through the weather's air, `up` the sine of its
    /// height: the column its fog stands in (the distance fog filling the
    /// lowest kilometre, the low part its depth) seen along the sun as a
    /// diffusing slab passes it, 1 / (1 + 0.75 (1 - g) τ) (what it takes
    /// out of the beam it scatters on, mostly forward, as the clouds'
    /// light does, `Clouds::light`): a thin haze keeps the sun, a
    /// sandstorm leaves a sixth of it, dim and diffuse.
    pub fn beam(&self, up: f32) -> f32 {
        let Some(fog) = self.fog else {
            return 1.0;
        };
        let column = fog.density * 1000.0 + fog.height_density / fog.falloff.max(1e-3);
        let tau = column / up.max(0.1);
        1.0 / (1.0 + 0.75 * (1.0 - fog.anisotropy) * tau)
    }

    /// The sky closing over this weather: the low layer covers at least
    /// [`WeatherLook::cover`], and as it closes it turns to the form of the
    /// weather's deck (fair cumulus, broken stratocumulus, a stratus
    /// overcast, the dark, ragged nimbostratus that rain and snow fall
    /// from: its second form, in patches, then everywhere), its base
    /// lowering to the deck's; rain falls from it in shafts as hard as it
    /// rains; under a deck with a veil the middle layer thickens into it
    /// (altostratus over rain and snow); lightning builds the weather's
    /// towers into it ([`Clouds::storm`]: cumulonimbus). The clouds keep
    /// their albedo: a rain cloud is dark by its depth.
    pub fn close(&self, clouds: &mut Clouds) {
        let cover = self.cover.clamp(0.0, 1.0);
        if clouds.unasked {
            // They shade the world as the weather takes them for its own,
            // and no less than they did under a clear sky.
            clouds.shadows = clouds.shadows.max((cover / 0.4).min(1.0));
        }
        if let Some(deck) = self.deck.filter(|_| cover > 0.0) {
            let low = &mut clouds.low;
            low.coverage = low.coverage.max(cover);
            let share = ((cover - 0.3) / 0.6).clamp(0.0, 1.0);
            let share = share * share * (3.0 - 2.0 * share);
            turn(low, deck.form, share);
            low.base = low.base.min(low.base + (deck.base - low.base) * share);
            low.thickness = low.thickness.max(deck.thickness);
            low.density = low.density.max(deck.density);
            low.rain = low.rain.max(self.shafts * share);
            if let Some(veil) = deck.veil {
                let middle = &mut clouds.middle;
                middle.coverage = middle.coverage.max(0.8 * cover * self.veil);
                turn(middle, veil, share * self.veil);
            }
        }
        if let Some(towers) = &self.towers {
            clouds.storm(self.storm, towers);
        }
    }
}

/// `layer` turned towards `form` by `share`: its second form becomes
/// `form` (from none of it), taking at least `share` of the layer.
fn turn(layer: &mut CloudLayer, form: CloudForm, share: f32) {
    if layer.form == form {
        return;
    }
    if layer.mix_form != form {
        layer.mix_form = form;
        layer.mix = 0.0;
    }
    layer.mix = layer.mix.max(share);
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use og_env::weather::{WeatherFacts, WeatherKind};

    #[test]
    fn roofs_and_walls_are_looked_for_only_against_what_they_keep_off() {
        let look = |kind: WeatherKind, intensity: f32, layer: Option<i32>| {
            let drawn = DrawnWeather::now(&kind.form(), intensity, &WeatherFacts::default());
            let bodies = [&WeatherBody::of(kind), &WeatherBody::CLEAR];
            weather(&drawn, bodies, Vec3::X * 30.0, Vec3::ZERO, 20.0, layer)
        };
        let falling = |kind, intensity, layer| look(kind, intensity, layer).falling();
        for kind in [WeatherKind::Rain, WeatherKind::Blizzard] {
            let on_dry = falling(kind, 1.0, None).unwrap();
            assert_eq!(on_dry.rain > 0.0, kind == WeatherKind::Rain, "{kind:?}");
            let fall = on_dry.fall;
            assert!(fall.x > 0.5 && fall.y < -0.7, "{kind:?}: {fall}");
            assert_eq!(falling(kind, 0.0, None), None);
            assert_eq!(falling(kind, 1.0, Some(3)), None);
        }
        for kind in [WeatherKind::Overcast, WeatherKind::Sandstorm] {
            assert_eq!(falling(kind, 1.0, None), None);
        }
        // And walls only while dust blows.
        for kind in WeatherKind::ALL {
            let dust = matches!(kind, WeatherKind::Dust | WeatherKind::Sandstorm);
            let wind = dust.then_some(Vec3::X * 30.0);
            assert_eq!(look(kind, 1.0, None).blown(), wind, "{kind:?}");
            assert_eq!(look(kind, 1.0, Some(3)).blown(), None);
        }
    }

    #[test]
    fn clouds_no_game_asked_for_leave_the_sun_alone_until_a_weather_closes_them() {
        let unasked = Clouds {
            shadows: 0.0,
            unasked: true,
            ..Clouds::default()
        };
        let closed = |kind: WeatherKind, mut clouds: Clouds| {
            let now = DrawnWeather::now(&kind.form(), 1.0, &WeatherFacts::default());
            let bodies = [&WeatherBody::of(kind), &WeatherBody::CLEAR];
            weather(&now, bodies, Vec3::ZERO, Vec3::ZERO, 20.0, None).close(&mut clouds);
            clouds
        };
        let clear = closed(WeatherKind::Clear, unasked);
        assert_eq!((clear.light().0, clear.shadow()), (1.0, 0.0));
        let asked = closed(WeatherKind::Overcast, Clouds::default());
        let taken = closed(WeatherKind::Overcast, unasked);
        assert_eq!(taken.light(), asked.light());
        assert_eq!(taken.shadow(), asked.shadow());
    }

    /// The clouds a weather that changes from `from` to `to` closes, tick by
    /// tick.
    fn change(from: WeatherKind, to: WeatherKind) -> Vec<Clouds> {
        let none = WeatherFacts::default();
        let mut drawn = DrawnWeather::now(&from.form(), 1.0, &none);
        let mut clouds = Vec::new();
        for _ in 0..25 * 60 {
            let body = |form: &WeatherForm| {
                let kind = WeatherKind::ALL.into_iter().find(|k| k.index() == form.id);
                WeatherBody::of(kind.unwrap())
            };
            let bodies = [body(&drawn.kind), body(&drawn.fading_kind)];
            let look = weather(
                &drawn,
                [&bodies[0], &bodies[1]],
                Vec3::ZERO,
                Vec3::ZERO,
                20.0,
                None,
            );
            let mut sky = Clouds::default();
            look.close(&mut sky);
            clouds.push(sky);
            drawn = drawn.follow(&to.form(), 1.0, &none, 10.0, 1.0 / 60.0);
        }
        clouds
    }

    #[test]
    fn a_change_of_weather_moves_its_clouds_without_a_jump() {
        use WeatherKind::{Fog, Overcast, Rain, Snow, Storm};
        for (from, to) in [(Rain, Fog), (Fog, Snow), (Overcast, Rain), (Rain, Storm)] {
            let clouds = change(from, to);
            for (i, pair) in clouds.windows(2).enumerate() {
                let [a, b] = pair else { unreachable!() };
                let dimmed = Vec2::from(a.light()) - Vec2::from(b.light());
                assert!(
                    dimmed.abs().max_element() < 0.015,
                    "{from:?} to {to:?}, tick {i}: light {:?} then {:?}",
                    a.light(),
                    b.light()
                );
                for (a, b) in [(a.low, b.low), (a.middle, b.middle)] {
                    let step = (a.coverage - b.coverage).abs().max((a.mix - b.mix).abs());
                    let sunk = (a.base - b.base).abs();
                    let climbed = (a.height() - b.height()).abs();
                    assert!(
                        climbed < 50.0,
                        "{from:?} to {to:?}, tick {i}: tops {climbed} m apart"
                    );
                    // (A storm's towers take the first place at once, from none.)
                    let handed = a.mix > 0.9 && b.mix < 0.1;
                    assert!(
                        (step < 0.03 || handed) && sunk < 5.0,
                        "{from:?} to {to:?}, tick {i}: {a:?} then {b:?}"
                    );
                }
            }
            let mut settled = Clouds::default();
            let body = WeatherBody::of(to);
            let now = DrawnWeather::now(&to.form(), 1.0, &WeatherFacts::default());
            weather(
                &now,
                [&body, &WeatherBody::CLEAR],
                Vec3::ZERO,
                Vec3::ZERO,
                20.0,
                None,
            )
            .close(&mut settled);
            assert_eq!(clouds.last(), Some(&settled), "{from:?} to {to:?}");
        }
    }
}
