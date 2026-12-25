//! A triangle mesh collider's shape and its bake.

use og_core::build_identity::{Area, identities};
use og_core::glam::Vec3;
use og_core::{Error, ErrorKind, Result};
use rapier3d::prelude as rp;

/// The triangle mesh (rapier's, with its BVH) over `mesh` scaled by `s`:
/// a SHAPE_TRIMESH collider's shape, and what [`bake_collider`] bakes.
pub fn trimesh(mesh: &crate::MeshDesc, s: Vec3) -> Result<rp::SharedShape> {
    let points: Vec<rp::Vector> = mesh
        .positions
        .iter()
        .map(|p| {
            let p = *p * s;
            rp::Vector::new(p.x, p.y, p.z)
        })
        .collect();
    let indices = if s.x * s.y * s.z < 0.0 {
        mesh.indices.iter().map(|&[a, b, c]| [a, c, b]).collect()
    } else {
        mesh.indices.clone()
    };
    rp::SharedShape::trimesh_with_flags(
        points,
        indices,
        rp::TriMeshFlags::ORIENTED | rp::TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED,
    )
    .map_err(|e| {
        Error::new(
            ErrorKind::Invalid,
            format!("the mesh is not a valid triangle mesh: {e}"),
        )
    })
}

/// Baked collider discriminator; the following identity covers its codec.
pub const BAKED: &[u8; 4] = b"OGPC";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum BakeKind {
    #[default]
    Trimesh,
    Convex,
    Vhacd,
    Coacd,
}

pub struct BakedCollider {
    pub hash: u64,
    pub convex: bool,
    pub shape: rp::SharedShape,
}

/// Authored local-space capsule chains, independent of the render mesh and its LODs.
pub fn bake_capsules(rows: &[[f32; 7]]) -> Result<Vec<u8>> {
    if rows.is_empty() {
        return Err(Error::new(
            ErrorKind::Invalid,
            "ogCapsules needs at least one segment",
        ));
    }
    let mut parts = Vec::with_capacity(rows.len());
    for (i, &[x, y, z, u, v, w, radius]) in rows.iter().enumerate() {
        let a = rp::Vector::new(x, y, z);
        let b = rp::Vector::new(u, v, w);
        if !a.is_finite() || !b.is_finite() || a == b || !radius.is_finite() || radius <= 0.0 {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "ogCapsules[{i}] needs distinct finite endpoints and a positive finite radius"
                ),
            ));
        }
        parts.push((rp::Pose::IDENTITY, rp::SharedShape::capsule(a, b, radius)));
    }
    encode_baked(0, false, &rp::SharedShape::compound(parts))
}

impl BakedCollider {
    pub fn capsules(&self) -> Option<&rapier3d::parry::shape::Compound> {
        // Hull decompositions are convex bakes; ordinary non-convex bakes are triangle meshes.
        if self.convex {
            return None;
        }
        self.shape.as_compound()
    }
}

/// Build the collider between ticks, in the cook. A convex decomposition
/// is serialized as its compound of real convex hulls, not voxel samples.
pub fn bake_collider(mesh: &crate::MeshDesc, kind: BakeKind) -> Result<Vec<u8>> {
    mesh.check(0)?;
    let hash = mesh.content_hash();
    let points: Vec<_> = mesh
        .positions
        .iter()
        .map(|p| rp::Vector::new(p.x, p.y, p.z))
        .collect();
    let shape = match kind {
        BakeKind::Trimesh => trimesh(mesh, Vec3::ONE)?,
        BakeKind::Convex => rp::SharedShape::convex_hull(&points).ok_or_else(|| {
            Error::new(
                ErrorKind::Invalid,
                "the collider's convex hull is degenerate",
            )
        })?,
        BakeKind::Vhacd | BakeKind::Coacd => {
            if mesh.indices.is_empty() {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    "VHACD/CoACD needs a closed triangle mesh",
                ));
            }
            rp::SharedShape::convex_decomposition(&points, &mesh.indices)
        }
    };
    encode_baked(hash, kind != BakeKind::Trimesh, &shape)
}

/// Bakes a compound convex-hull collider directly from pre-computed CoACD
/// convex hulls (each entry is one hull's vertices in local metres).
pub fn bake_compound_hulls(mesh: &crate::MeshDesc, hulls: &[Vec<[f32; 3]>]) -> Result<Vec<u8>> {
    mesh.check(0)?;
    let hash = mesh.content_hash();
    let mut parts: Vec<(rp::Pose, rp::SharedShape)> = Vec::with_capacity(hulls.len());
    for hull in hulls {
        let pts: Vec<rp::Vector> = hull
            .iter()
            .map(|p| rp::Vector::new(p[0], p[1], p[2]))
            .collect();
        if let Some(shape) = rp::SharedShape::convex_hull(&pts) {
            parts.push((rp::Pose::IDENTITY, shape));
        }
    }
    let shape = if parts.is_empty() {
        let pts: Vec<rp::Vector> = mesh
            .positions
            .iter()
            .map(|p| rp::Vector::new(p.x, p.y, p.z))
            .collect();
        rp::SharedShape::convex_hull(&pts).ok_or_else(|| {
            Error::new(
                ErrorKind::Invalid,
                "the CoACD collider produced no valid convex hulls",
            )
        })?
    } else if parts.len() == 1 {
        parts.pop().unwrap().1
    } else {
        rp::SharedShape::compound(parts)
    };
    encode_baked(hash, true, &shape)
}

fn encode_baked(hash: u64, convex: bool, shape: &rp::SharedShape) -> Result<Vec<u8>> {
    let mut out = BAKED.to_vec();
    // This shape lives in the cached model, not in a host snapshot.
    og_core::bytes::ByteWriter::new(&mut out).u64(identities(&[Area::Model]));
    out.extend_from_slice(&hash.to_le_bytes());
    out.push(u8::from(convex));
    crate::encode(&mut out, shape)
        .map_err(|e| Error::new(ErrorKind::Invalid, format!("baking a triangle mesh: {e}")))?;
    Ok(out)
}

/// A [`bake_collider`]'s shape.
pub fn unbake(bytes: &[u8]) -> Result<BakedCollider> {
    let body = bytes.strip_prefix(BAKED.as_slice()).ok_or_else(|| {
        Error::new(
            ErrorKind::Invalid,
            "not a baked triangle mesh of this engine's format (cook the model again)",
        )
    })?;
    let mut header = og_core::bytes::ByteReader::new(body, "baked collider");
    if header.u64()? != identities(&[Area::Model]) {
        return Err(header.error("model cook identity changed; cook the model again"));
    }
    let body = &body[header.position()..];
    let (hash, body) = body
        .split_first_chunk::<8>()
        .ok_or_else(|| Error::new(ErrorKind::Invalid, "a baked triangle mesh is cut short"))?;
    let (convex, body) = body
        .split_first()
        .ok_or_else(|| Error::new(ErrorKind::Invalid, "a baked collider is cut short"))?;
    if *convex > 1 {
        return Err(Error::new(
            ErrorKind::Invalid,
            "invalid baked collider kind",
        ));
    }
    let shape: rp::SharedShape = crate::decode(body)
        .map_err(|e| Error::new(ErrorKind::Invalid, format!("a baked triangle mesh: {e}")))?;
    Ok(BakedCollider {
        hash: u64::from_le_bytes(*hash),
        convex: *convex != 0,
        shape,
    })
}
