//! A laid road's stone bridges: og-shape's bridge stood under the road's
//! deck, for a tile's stretches and the cook's road model alike.

use og_api::wire;
use og_core::glam::DVec2;
use og_shape::generators::bridge::{Bridge, Site};
use og_shape::generators::masonry::Laid;
use og_worldgen::ground::Ground;
use og_worldgen::pavement::{Road, Works};

fn bridge_of(d: &wire::StoneBridgeDesc) -> Bridge {
    Bridge {
        span: d.span,
        rise: d.rise,
        pier: d.pier,
        ring: d.ring,
        cover: d.cover,
        abutment: d.abutment,
        footing: d.footing,
        parapet: [d.parapet, d.parapet_width],
        laid: crate::building::masonry(&d.masonry),
    }
}

/// What `road`'s bridges stand on, laid as `d` says.
pub fn stone_works(d: &wire::StoneBridgeDesc, road: &Road) -> Result<Works, String> {
    let bridge = bridge_of(d);
    bridge.check()?;
    let piers = |&[from, to]: &[f64; 2]| {
        let at = bridge.piers(to - from);
        at.into_iter().map(move |x| from + x)
    };
    Ok(Works {
        deck: bridge.cover,
        side: bridge.parapet[1],
        end: bridge.abutment,
        cuts: road.bridges.iter().flat_map(piers).collect(),
    })
}

/// The stonework under `road` between `range`'s distances along it (a
/// bridge, or one from cut to cut), on `ground`, about `origin`.
pub fn stone_bridge(
    d: &wire::StoneBridgeDesc,
    road: &Road,
    range: [f64; 2],
    ground: Ground,
    origin: [f64; 2],
) -> Result<Laid, String> {
    let mid = (range[0] + range[1]) / 2.0;
    let &[from, to] = (road.bridges.iter())
        .find(|b| (b[0]..=b[1]).contains(&mid))
        .ok_or("no bridge stands there")?;
    // A bridge runs straight from bank to bank.
    let [a, b] = [from, to].map(|at| road.line.at(at).at);
    let start = DVec2::new(a[0], a[2]);
    let along = (DVec2::new(b[0], b[2]) - start).normalize_or(DVec2::X);
    let right = DVec2::new(-along.y, along.x);
    // Under the deck's lowest part, and clear of it.
    let low = (road.section.laid(true))
        .flat_map(|(p, _)| p.top)
        .fold(0.0, f32::min);
    let site = Site {
        length: to - from,
        width: 2.0 * road.deck(),
        top: &|x| road.line.at(from + x).at[1] + f64::from(low) - 0.02,
        ground: &|x, z| {
            let q = start + along * x + right * z;
            f64::from(ground.clamped(q.x, q.y).height)
        },
        seed: a[0].to_bits() ^ a[2].to_bits().rotate_left(32),
    };
    let mut laid = bridge_of(d).lay(&site, range.map(|at| at - from))?;
    let to = start - DVec2::from_array(origin);
    for mesh in [
        &mut laid.stones,
        &mut laid.breaks,
        &mut laid.core,
        &mut laid.collision,
    ] {
        let turned = |x: f32, z: f32| along * f64::from(x) + right * f64::from(z);
        for p in &mut mesh.positions {
            let q = to + turned(p[0], p[2]);
            (p[0], p[2]) = (q.x as f32, q.y as f32);
        }
        for n in &mut mesh.normals {
            let q = turned(n[0], n[2]);
            (n[0], n[2]) = (q.x as f32, q.y as f32);
        }
    }
    Ok(laid)
}
