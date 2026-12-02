//! The light the whole display sends the clouds under it, per line: the
//! cosine-weighted mean radiance from above, and round the horizon from
//! the side, as the clouds' clear sky light holds the sky's
//! (`sky_look.wgsl` `clear_sky_light`; read by `sky_aurora.wgsl`
//! `aurora_cloud_light`). A cloud under a bright display is lit green from
//! above and by the red of its tops: a night cloud is the aurora's
//! grey-green, never a black cut-out against it.
//!
//! A thin emitting shell of column J (the line's emission summed up the
//! column) is seen at a radiance J / cos of its tilt to the ray, and a
//! patch dA of it subtends dA cos / r², so it sends J dA / r² along the
//! ray, times the ray's cosine to the normal. Each stretch of a curtain is
//! such a patch: its length times the sheet's column across it.

use super::curtains::Curtain;
use super::*;

/// The light of `curtains` (the frame's) on the clouds about a viewer
/// `viewer` km up on a planet of `radius` km: [0] from above, [1] from the
/// side, each per line (prompt nitrogen, green, red) over π. `mean` is the
/// strip's mean dye per snapshot ([`strip_mean`]), `columns` the table's
/// ([`columns`]).
pub(super) fn cloud_light(
    aurora: &Aurora,
    curtains: &[Curtain],
    mean: [f32; 4],
    columns: &[[f32; 4]; 2 * TABLE_ROWS as usize],
    radius: f32,
    viewer: f32,
) -> [[f32; 4]; 2] {
    let snap = aurora.snapshot();
    let dye: f32 = (0..4)
        .map(|k| mean[k] * (1.0 - (snap - k as f32).abs()).max(0.0))
        .sum();
    // The sheet's column across (km of unit flux) and the red line's.
    let sheet = dye * 2.0 * aurora.half_width();
    let red = aurora.red_scale() * RED_SIGMA * (2.0 * std::f32::consts::PI).sqrt();
    let mut out = [Vec3::ZERO; 2];
    for curtain in curtains {
        for pair in curtain.points.windows(2) {
            let (a, b) = (
                Vec2::new(pair[0][0], pair[0][1]),
                Vec2::new(pair[1][0], pair[1][1]),
            );
            let w = 0.5 * (pair[0][2] + pair[1][2]);
            if w <= 0.0 {
                continue;
            }
            let length = a.distance(b);
            let energy = 0.5 * (pair[0][3] + pair[1][3]);
            let rho = ((a + b) * 0.5).length();
            let shed = patch_light(
                w * sheet * length,
                w * red * length,
                energy,
                rho,
                columns,
                radius,
                viewer,
            );
            out[0] += shed[0];
            out[1] += shed[1];
        }
    }
    [out[0].extend(0.0).to_array(), out[1].extend(0.0).to_array()]
}

/// The light a patch `rho` km out on the ground sends the viewer, per line:
/// [0] from above, [1] round the horizon from the side, each over π.
/// `sheet` and `red` are its flux times its area (km²) for the sheet's
/// lines and the red line's.
fn patch_light(
    sheet: f32,
    red: f32,
    energy: f32,
    rho: f32,
    columns: &[[f32; 4]; 2 * TABLE_ROWS as usize],
    radius: f32,
    viewer: f32,
) -> [Vec3; 2] {
    let mut out = [Vec3::ZERO; 2];
    // The table's row by the characteristic energy, as the sky reads it.
    let row = ((energy.max(0.01) / TABLE_E0 as f32).log2() / TABLE_OCTAVES as f32)
        .clamp(0.0, (TABLE_ROWS - 1) as f32);
    let r0 = row as usize;
    let r1 = (r0 + 1).min(TABLE_ROWS as usize - 1);
    let f = row - r0 as f32;
    let at = |k: usize, base: usize| columns[base + r0][k] * (1.0 - f) + columns[base + r1][k] * f;
    let rows = TABLE_ROWS as usize;
    let j = [sheet * at(0, 0), sheet * at(1, 0), red * at(2, 0)];
    let eye = radius + viewer;
    let angle = rho / radius;
    let pi = std::f32::consts::PI;
    for k in 0..3 {
        let height = at(k, rows);
        let up = (radius + height) * angle.cos() - eye;
        // Under the viewer's horizon it lights nothing.
        if up <= 0.0 {
            continue;
        }
        let across = (radius + height) * angle.sin();
        let r2 = up * up + across * across;
        let r = r2.sqrt();
        // The patch at its height, wider than on the ground.
        let lift = (radius + height) / radius;
        let sent = j[k] * lift * lift / r2;
        out[0][k] = sent * (up / r) / pi;
        // Round the horizon a vertical surface's cosine averages 1/π of the
        // ray's horizontal part.
        out[1][k] = sent * (across / r) / (pi * pi);
    }
    out
}
