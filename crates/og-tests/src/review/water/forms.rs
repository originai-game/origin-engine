//! The water scenes' bodies as og-runtime builds them from og.Water and its
//! form (`present::atmosphere::water`): og.Water's defaults, the medium
//! its form picks (`medium: auto`), the form's own defaults. A scene
//! changes only what its form needs (a sea's wind, a lake's size, a
//! river's course) and says why beside it.

use glam::{Mat4, Vec2, Vec3};
use og_env::ocean::{Ocean, SeaState, Shore, ShoreTrains};
use og_render::{
    LakeForm, LakeOutline, RiverForm, SeaForm, WaterBody, WaterForm, WaterMedium, WaterShore,
};
use std::sync::Arc;

/// A wind sea of `wind` (m/s, xz: the wind 10 m up), fully developed, no
/// swell, og.Sea's default choppiness.
pub fn wind_sea(wind: Vec2) -> SeaState {
    SeaState {
        wind,
        fetch: 0.0,
        swell: None,
        choppiness: 0.6,
    }
}

/// og.Water with og.Sea: `state`'s sea to the horizon, its rest level the
/// world's y = 0.
pub fn sea(state: SeaState) -> WaterBody {
    WaterBody {
        optics: WaterMedium::Ocean.optics(),
        form: WaterForm::Sea(SeaForm {
            state,
            endless: true,
            size: Vec2::splat(2000.0),
            shore: None,
            mist: 1.0,
        }),
        ..Default::default()
    }
}

/// The seabed `field` under `body`'s sea, with the trains og.Sea's
/// `shoreWaves` 1 rolls in on it (a quarter of the sea's significant
/// height, 40 m apart), as og-runtime's `sea_shore` makes them.
pub fn with_shore(mut body: WaterBody, field: Shore) -> WaterBody {
    if let WaterForm::Sea(sea) = &mut body.form {
        let hs = Ocean::of(&sea.state).map_or(0.0, |o| o.significant_height());
        sea.shore = Some(WaterShore {
            origin: field.origin,
            trains: ShoreTrains::new(hs, 1.0, 0.0),
            field: Arc::new(field),
        });
    }
    body
}

/// og.Water with og.Lake of `size` (m, xz) at `at`: the default lake's
/// medium and exposure.
pub fn lake(at: Vec3, size: Vec2) -> WaterBody {
    WaterBody {
        transform: Mat4::from_translation(at),
        form: WaterForm::Lake(LakeForm {
            outline: LakeOutline::Rect(size),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// og.Water with og.River along `course` (in the scene's frame, as the
/// tick records it: the body's frame is the scene's).
pub fn river(course: og_env::river::River) -> WaterBody {
    WaterBody {
        optics: WaterMedium::River.optics(),
        form: WaterForm::River(RiverForm {
            course: Arc::new(course),
            mist: 1.0,
            fluids: Vec::new(),
            air: Vec::new(),
        }),
        ..Default::default()
    }
}
