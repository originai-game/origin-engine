//! Deterministic low-poly VFX particle mesh & minimal binary glTF 2.0 (`.glb`)
//! generator (migrated from `scripts/vfx-toy.ts` and `scripts/gltf.ts` into
//! `og-generation`).
//!
//! All meshes are generated in canonical engine coordinates (`m`, `+Y-up`, `+Z-front`)
//! using `og_core::math` (zero host libm).

use og_core::math::{cos, pow, sin};

/// Procedural VFX particle mesh kind from the toy / low-poly effect pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VfxPieceKind {
    Puff,
    Chip,
    Bit,
    Drop,
    Star,
    Coin,
    Heart,
    Flame,
    Ribbon,
    Gem,
}

/// Generated indexed triangle mesh in canonical `m + +Y-up + +Z-front` coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct VfxMesh {
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub base_color_linear: [f32; 4],
    pub roughness: f32,
}

/// Converts sRGB channel `[0, 1]` to linear light deterministically.
#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        pow((c + 0.055) / 1.055, 2.4)
    }
}

fn push_tri(
    positions: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    indices: &mut Vec<u32>,
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
) {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let n = if len > 1e-6 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0, 1.0, 0.0]
    };
    let base = positions.len() as u32;
    positions.extend_from_slice(&[a, b, c]);
    normals.extend_from_slice(&[n, n, n]);
    indices.extend_from_slice(&[base, base + 1, base + 2]);
}

/// Builds a closed extruded / bipyramid polygon mesh from a 2D XY ring and half depth `hz`.
fn build_bipyramid(
    ring: &[[f32; 2]],
    hz: f32,
    center_y: f32,
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let front = [0.0, center_y, hz];
    let back = [0.0, center_y, -hz];
    let n = ring.len();
    for i in 0..n {
        let p0 = ring[i];
        let p1 = ring[(i + 1) % n];
        let a = [p0[0], p0[1], 0.0];
        let b = [p1[0], p1[1], 0.0];
        push_tri(&mut positions, &mut normals, &mut indices, front, a, b);
        push_tri(&mut positions, &mut normals, &mut indices, back, b, a);
    }
    (positions, normals, indices)
}

/// Generates a deterministic low-poly VFX piece mesh (`m`, `+Y-up`, `+Z-front`).
pub fn generate_vfx_piece(kind: VfxPieceKind, srgb_color: [f32; 3], roughness: f32) -> VfxMesh {
    let base_color_linear = [
        srgb_to_linear(srgb_color[0]),
        srgb_to_linear(srgb_color[1]),
        srgb_to_linear(srgb_color[2]),
        1.0,
    ];
    let (name, (positions, normals, indices)) = match kind {
        VfxPieceKind::Star => {
            let mut ring = Vec::with_capacity(10);
            for i in 0..10 {
                let r = if i % 2 == 0 { 0.5 } else { 0.22 };
                let a = core::f32::consts::FRAC_PI_2 + i as f32 * (core::f32::consts::TAU / 10.0);
                ring.push([cos(a) * r, sin(a) * r]);
            }
            ("star", build_bipyramid(&ring, 0.14, 0.0))
        }
        VfxPieceKind::Coin => {
            let mut ring = Vec::with_capacity(12);
            for i in 0..12 {
                let a = i as f32 * (core::f32::consts::TAU / 12.0);
                ring.push([cos(a) * 0.45, sin(a) * 0.45]);
            }
            ("coin", build_bipyramid(&ring, 0.08, 0.0))
        }
        VfxPieceKind::Heart => {
            let ring = [
                [0.0, -0.45],
                [0.42, 0.05],
                [0.34, 0.36],
                [0.14, 0.42],
                [0.0, 0.24],
                [-0.14, 0.42],
                [-0.34, 0.36],
                [-0.42, 0.05],
            ];
            ("heart", build_bipyramid(&ring, 0.14, 0.05))
        }
        VfxPieceKind::Drop => {
            let ring = [
                [0.0, 0.55],
                [0.24, 0.05],
                [0.28, -0.22],
                [0.16, -0.42],
                [0.0, -0.48],
                [-0.16, -0.42],
                [-0.28, -0.22],
                [-0.24, 0.05],
            ];
            ("drop", build_bipyramid(&ring, 0.24, -0.10))
        }
        VfxPieceKind::Flame => {
            let ring = [
                [0.0, 0.72],
                [0.24, 0.22],
                [0.30, -0.15],
                [0.18, -0.42],
                [0.0, -0.48],
                [-0.18, -0.42],
                [-0.30, -0.15],
                [-0.24, 0.22],
            ];
            ("flame", build_bipyramid(&ring, 0.22, -0.05))
        }
        VfxPieceKind::Gem => {
            let ring = [
                [0.0, 0.55],
                [0.32, 0.12],
                [0.24, -0.35],
                [0.0, -0.55],
                [-0.24, -0.35],
                [-0.32, 0.12],
            ];
            ("gem", build_bipyramid(&ring, 0.26, 0.0))
        }
        VfxPieceKind::Ribbon => {
            let ring = [[-0.5, -0.08], [0.5, -0.08], [0.5, 0.08], [-0.5, 0.08]];
            ("ribbon", build_bipyramid(&ring, 0.03, 0.0))
        }
        VfxPieceKind::Puff => {
            let mut ring = Vec::with_capacity(8);
            for i in 0..8 {
                let a = i as f32 * (core::f32::consts::TAU / 8.0);
                ring.push([cos(a) * 0.48, sin(a) * 0.48]);
            }
            ("puff", build_bipyramid(&ring, 0.42, 0.0))
        }
        VfxPieceKind::Chip => {
            let ring = [[-0.35, -0.22], [0.38, -0.18], [0.28, 0.26], [-0.32, 0.20]];
            ("chip", build_bipyramid(&ring, 0.12, 0.0))
        }
        VfxPieceKind::Bit => {
            let ring = [[-0.18, -0.18], [0.18, -0.18], [0.18, 0.18], [-0.18, 0.18]];
            ("bit", build_bipyramid(&ring, 0.18, 0.0))
        }
    };
    VfxMesh {
        name: name.to_string(),
        positions,
        normals,
        indices,
        base_color_linear,
        roughness: roughness.clamp(0.04, 1.0),
    }
}

/// Packs a [`VfxMesh`] into a minimal, valid, 4-byte-aligned binary glTF 2.0
/// (`.glb`) payload (deterministic equivalent of `scripts/gltf.ts`).
pub fn pack_glb_minimal(mesh: &VfxMesh) -> Vec<u8> {
    let mut bin = Vec::new();
    let mut push_aligned = |bytes: &[u8]| -> (usize, usize) {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let off = bin.len();
        bin.extend_from_slice(bytes);
        (off, bytes.len())
    };

    let mut mn = [f32::MAX; 3];
    let mut mx = [f32::MIN; 3];
    let mut pos_bytes = Vec::with_capacity(mesh.positions.len() * 12);
    for p in &mesh.positions {
        for a in 0..3 {
            mn[a] = mn[a].min(p[a]);
            mx[a] = mx[a].max(p[a]);
            pos_bytes.extend_from_slice(&p[a].to_le_bytes());
        }
    }
    if mesh.positions.is_empty() {
        mn = [0.0; 3];
        mx = [0.0; 3];
    }
    let mut norm_bytes = Vec::with_capacity(mesh.normals.len() * 12);
    for n in &mesh.normals {
        for &v in n {
            norm_bytes.extend_from_slice(&v.to_le_bytes());
        }
    }
    let mut idx_bytes = Vec::with_capacity(mesh.indices.len() * 4);
    for &i in &mesh.indices {
        idx_bytes.extend_from_slice(&i.to_le_bytes());
    }

    let (pos_off, pos_len) = push_aligned(&pos_bytes);
    let (norm_off, norm_len) = push_aligned(&norm_bytes);
    let (idx_off, idx_len) = push_aligned(&idx_bytes);
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }

    let c = mesh.base_color_linear;
    let json = format!(
        concat!(
            "{{\"accessors\":[",
            "{{\"bufferView\":0,\"componentType\":5126,\"count\":{},\"max\":[{:.6},{:.6},{:.6}],\"min\":[{:.6},{:.6},{:.6}],\"type\":\"VEC3\"}},",
            "{{\"bufferView\":1,\"componentType\":5126,\"count\":{},\"type\":\"VEC3\"}},",
            "{{\"bufferView\":2,\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"}}",
            "],\"asset\":{{\"generator\":\"og-generation\",\"version\":\"2.0\"}},",
            "\"bufferViews\":[",
            "{{\"buffer\":0,\"byteLength\":{},\"byteOffset\":{},\"target\":34962}},",
            "{{\"buffer\":0,\"byteLength\":{},\"byteOffset\":{},\"target\":34962}},",
            "{{\"buffer\":0,\"byteLength\":{},\"byteOffset\":{},\"target\":34963}}",
            "],\"buffers\":[{{\"byteLength\":{}}}],",
            "\"materials\":[{{\"name\":\"{}\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{:.6},{:.6},{:.6},{:.6}],\"metallicFactor\":0.0,\"roughnessFactor\":{:.6}}}}}],",
            "\"meshes\":[{{\"name\":\"{}\",\"primitives\":[{{\"attributes\":{{\"NORMAL\":1,\"POSITION\":0}},\"indices\":2,\"material\":0}}]}}],",
            "\"nodes\":[{{\"mesh\":0,\"name\":\"{}\"}}],\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}]}}"
        ),
        mesh.positions.len(),
        mx[0],
        mx[1],
        mx[2],
        mn[0],
        mn[1],
        mn[2],
        mesh.normals.len(),
        mesh.indices.len(),
        pos_len,
        pos_off,
        norm_len,
        norm_off,
        idx_len,
        idx_off,
        bin.len(),
        mesh.name,
        c[0],
        c[1],
        c[2],
        c[3],
        mesh.roughness,
        mesh.name,
        mesh.name,
    );
    let mut json_bytes = json.into_bytes();
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&0x4654_6C67u32.to_le_bytes()); // "glTF"
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total_len as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes()); // "JSON"
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes()); // "BIN\0"
    out.extend_from_slice(&bin);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flipbook::{FlipbookPreset, FluidFlipbookDesc, generate_fluid_flipbook};
    use crate::pixel_art::{PixelCanvas, parse_hex_rgb};
    use crate::road_surface::{RoadSurfaceDesc, RoadSurfaceKind, generate_road_surface};

    #[test]
    fn migrated_procgen_determinism() {
        let fb_desc = FluidFlipbookDesc {
            preset: FlipbookPreset::Fire,
            grid_n: 8,
            frames: 4,
            cell_px: 8,
            seed: 99,
        };
        let fb1 = generate_fluid_flipbook(&fb_desc).expect("flipbook 1");
        let fb2 = generate_fluid_flipbook(&fb_desc).expect("flipbook 2");
        assert_eq!(fb1, fb2);
        assert_eq!(fb1.width, 16);
        assert_eq!(fb1.height, 16);

        let road_desc = RoadSurfaceDesc {
            kind: RoadSurfaceKind::Asphalt,
            size: 32,
            seed: 7,
        };
        let r1 = generate_road_surface(&road_desc).expect("road 1");
        let r2 = generate_road_surface(&road_desc).expect("road 2");
        assert_eq!(r1, r2);
        assert_eq!(r1.albedo_rgba.len(), 32 * 32 * 4);

        let mut canvas = PixelCanvas::new(8, 8);
        let col = parse_hex_rgb("#ff8822");
        canvas.rect(2, 2, 4, 4, [col[0], col[1], col[2], 255]);
        canvas.outlined([20, 20, 20]);
        assert_eq!(canvas.bounds(), [1, 1, 7, 7]);

        let star = generate_vfx_piece(VfxPieceKind::Star, [1.0, 0.9, 0.2], 0.3);
        let glb = pack_glb_minimal(&star);
        assert_eq!(&glb[0..4], b"glTF");
        assert!(!star.indices.is_empty());
    }
}
